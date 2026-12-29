//! A docking compass and a map of internal shapes. Only the selected
//! vertices are authoritative. The visible rig follows the selected strokes.
use super::{Cx, Go, Reply, Screen, touch::Key};
use crate::righting::{Dock, Flight, LEVELS, Track};
use inf_audio::{Cmd, Hit, Kind};
use inf_physics::righting::{POINTS, SIDE, Shape};
use inf_renderer::Look;
use std::fmt::Write;

mod draw;
mod instrument;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Pilot,
    Help,
    Replay,
    Mail,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    None,
    Back,
    Help,
    Mail,
    File,
    Send,
    Copy,
    Flip,
    Prev,
    Next,
    Repair,
    Undo,
    Again,
    Hint,
    Replay,
    Running,
    Move(Shape),
    Trace(Shape),
    Select(Shape),
}

pub(super) struct Bridge {
    flight: Flight,
    page: Page,
    hint: bool,
    damage: bool,
    share_reply: bool,
    time: f64,
    play: bool,
    dragging: Option<i64>,
    preview: Option<Shape>,
    note: Option<(&'static str, f32)>,
    entering: bool,
}

impl Bridge {
    pub(super) fn new(flight: Flight) -> Self {
        let time = flight.track().count() as f64;
        Self {
            flight,
            page: Page::Pilot,
            hint: false,
            damage: false,
            share_reply: false,
            time,
            play: false,
            dragging: None,
            preview: None,
            note: None,
            entering: true,
        }
    }
    fn key(&self, cx: &Cx) -> Act {
        let k = |v| cx.touch.struck(v);
        if cx.touch.back || k(Key::Escape) {
            return Act::Back;
        }
        if k(Key::H) {
            return Act::Help;
        }
        if self.page == Page::Replay {
            return if k(Key::Space) {
                Act::Running
            } else if k(Key::Left) {
                Act::Prev
            } else if k(Key::Right) {
                Act::Next
            } else if k(Key::Enter) {
                Act::Back
            } else {
                Act::None
            };
        }
        if self.page != Page::Pilot {
            if self.page == Page::Mail {
                if k(Key::C) {
                    return Act::Copy;
                }
                if k(Key::F) {
                    return Act::File;
                }
                if k(Key::Tab) {
                    return Act::Flip;
                }
            }
            return if k(Key::Enter) || k(Key::Backspace) {
                Act::Back
            } else {
                Act::None
            };
        }
        for (key, action) in [
            (Key::Backspace, Act::Undo),
            (Key::Z, Act::Undo),
            (Key::R, Act::Again),
            (Key::Q, Act::Prev),
            (Key::E, Act::Next),
            (Key::Space, Act::Replay),
            (Key::G, Act::Hint),
            (Key::C, Act::Mail),
            (Key::X, Act::Repair),
        ] {
            if k(key) {
                return action;
            }
        }
        let pos = self.flight.track().hull().shape();
        for p in pos.neighbours() {
            if (p.x() > pos.x() && (k(Key::Right) || k(Key::D)))
                || (p.x() < pos.x() && (k(Key::Left) || k(Key::A)))
                || (p.y() > pos.y() && (k(Key::Up) || k(Key::W)))
                || (p.y() < pos.y() && (k(Key::Down) || k(Key::S)))
            {
                return Act::Move(p);
            }
        }
        Act::None
    }

    fn message(&mut self, msg: &'static str) {
        self.note = Some((msg, 2.6));
    }

    fn move_to(&mut self, cx: &mut Cx, target: Shape, drag: bool) {
        let here = self.flight.track().hull().shape();
        if here == target {
            return;
        }
        let aligned = here.x() == target.x() || here.y() == target.y();
        if !aligned || !drag && !here.adjacent(target) {
            if !drag {
                self.message("每次横走或竖走一格。");
            }
            return;
        }
        let mut at = here;
        while at != target {
            let step = if at.y() == target.y() { 1 } else { SIDE };
            let next = if at.id() < target.id() {
                at.id() + step
            } else {
                at.id() - step
            };
            let Some(p) = Shape::at(next) else {
                return;
            };
            if !self.flight.step(p) {
                if !self.flight.dock().active(p) {
                    self.message("红叉处卡住了，从旁边绕行。");
                }
                return;
            }
            at = p;
        }
        // Queue neighbouring strokes when drawing quickly. Never interpolate
        // across a diagonal if more than one vertex arrived in this frame.
        let end = self.flight.track().count() as f64;
        self.time = self.time.min(end - 1.).max(0.);
        let solved = self.flight.solved();
        cx.sound.push(Cmd::Hit(Hit {
            kind: if solved { Kind::Goal } else { Kind::Glass },
            gain: 0.52,
            pan: f32::from(target.x()) * 0.36 - 0.72,
            pitch: 0.8 + f32::from(target.y()) * 0.09,
        }));
        if solved {
            cx.host.buzz(24);
        }
    }

    fn act(&mut self, cx: &mut Cx, a: Act) -> Go {
        if a == Act::None {
            return Go::Stay;
        }
        if !matches!(a, Act::Trace(_)) {
            self.dragging = None;
        }
        self.preview = None;
        self.note = None;
        let dock = self.flight.dock();
        let len = self.flight.track().count();
        match a {
            Act::None => {}
            Act::Back if self.page == Page::Pilot => return Go::Pop(Reply::Left),
            Act::Back => {
                self.time = len as f64;
                self.page = Page::Pilot;
                self.play = false;
            }
            Act::Help => {
                self.time = len as f64;
                self.page = if self.page == Page::Help {
                    Page::Pilot
                } else {
                    Page::Help
                };
            }
            Act::Mail => {
                if dock.editable() && self.flight.seal().is_none() {
                    self.message("围出面积再回到起点，才能出题。");
                } else {
                    self.page = Page::Mail;
                    self.share_reply = self.flight.solved();
                }
            }
            Act::Flip if self.flight.solved() => self.share_reply = !self.share_reply,
            Act::Flip => {}
            Act::Copy | Act::Send | Act::File => {
                let Some(packet) = self.flight.card(self.share_reply) else {
                    return Go::Stay;
                };
                let (ok, msg) = match a {
                    Act::Send => (
                        cx.host
                            .share("掌中无限 · 无火转身", &cx.host.link(&packet.to_code())),
                        "已请求分享链接",
                    ),
                    Act::File => (
                        cx.host.export("keel.infinity", &packet.encode()),
                        "已请求导出文件",
                    ),
                    _ => (cx.host.copy(&packet.to_code()), "已请求复制分享码"),
                };
                self.message(if ok {
                    msg
                } else {
                    "当前设备无法完成，请换一种方式。"
                });
            }
            Act::Next | Act::Prev if self.page == Page::Replay => {
                self.play = false;
                self.time = if a == Act::Next {
                    (self.time.floor() + 1.).min(len as f64)
                } else {
                    (self.time.ceil() - 1.).max(0.)
                };
            }
            Act::Next | Act::Prev => {
                if dock.stage().is_none() && !dock.editable() {
                    return Go::Stay;
                }
                let i = dock.stage().unwrap_or(LEVELS);
                let j = (i + if a == Act::Next { 1 } else { LEVELS }) % (LEVELS + 1);
                *self = Self::new(Flight::new(Dock::level(j).unwrap_or_else(Dock::maker)));
            }
            Act::Repair if dock.editable() && len == 0 => self.damage = !self.damage,
            Act::Repair => self.message("在自由画里重画后可以设置坏点。"),
            Act::Undo => {
                self.flight.undo();
                self.time = self.flight.track().count() as f64;
            }
            Act::Again => {
                self.flight.reset();
                self.time = 0.;
                self.damage = false;
                self.hint = false;
            }
            Act::Hint => self.hint = !self.hint,
            Act::Replay if len > 0 => {
                self.page = Page::Replay;
                self.time = 0.;
                self.play = !cx.profile.calm;
            }
            Act::Replay => self.message("先走一格，就能回看动作。"),
            Act::Running => {
                if self.time >= len as f64 {
                    self.time = 0.;
                }
                self.play = !self.play;
            }
            Act::Select(p) => {
                self.flight.toggle(p);
            }
            Act::Move(p) | Act::Trace(p) if !self.damage => {
                self.move_to(cx, p, matches!(a, Act::Trace(_)))
            }
            Act::Move(_) | Act::Trace(_) => {}
        }
        Go::Stay
    }

    fn visible(&self) -> (Track, f64) {
        if let Some(next) = self.preview.and_then(|p| self.flight.next(p)) {
            (next, next.count() as f64)
        } else {
            (self.flight.track(), self.time)
        }
    }
}

impl Screen for Bridge {
    fn name(&self) -> &'static str {
        "righting"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        None
    }
    fn guest_attempt(&self) -> bool {
        true
    }
    fn handles_back(&self) -> bool {
        self.page != Page::Pilot
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.entering {
            self.entering = false;
            cx.sound.push(Cmd::Space(0.68));
            cx.sound.push(Cmd::Dive { at: 0., gain: 0. });
        }
        if let Some((_, left)) = &mut self.note {
            *left -= cx.dt;
            if *left <= 0. {
                self.note = None;
            }
        }
        let end = self.flight.track().count() as f64;
        let dt = f64::from(cx.dt);
        if self.page == Page::Replay {
            if self.play {
                self.time = (self.time + dt * 1.65).min(end);
                if self.time >= end {
                    self.play = false;
                }
            }
        } else {
            self.time = if cx.profile.calm {
                end
            } else {
                (self.time + dt * (3.2 + (end - self.time) * 1.8)).min(end)
            };
        }
        let key = self.key(cx);
        let tap = self.draw(&mut cx.pen());
        let go = self.act(cx, if key == Act::None { tap } else { key });
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let d = self.flight.dock();
        let t = self.flight.track();
        let (track, time) = self.visible();
        let p = track.sample(time).unwrap();
        let points: Vec<_> = t.path().iter().map(|s| s.id()).collect();
        let mut out = format!(
            r#"{{"page":"{:?}","stage":{},"path":{:?},"limit":{},"blocked":{},"maker":{},"editing":{},"home":{},"area":{},"degrees":{:.12},"target":{},"source":{},"solved":{},"hint":{},"preview":{},"reply":{},"playing":{},"time":{:.9},"#,
            self.page,
            d.stage().map_or(-1, |n| n as i32),
            points,
            d.limit(),
            d.broken(),
            d.editable(),
            self.damage,
            t.closed(),
            t.area(),
            t.hull().degrees(),
            d.target().map_or("null".into(), |x| format!("{x:.12}")),
            d.source().is_some(),
            self.flight.solved(),
            self.hint
                .then(|| self.flight.suggestion())
                .flatten()
                .map_or(-1, |q| i32::from(q.id())),
            self.preview.map_or(-1, |q| i32::from(q.id())),
            self.share_reply,
            self.play,
            time
        );
        let _ = write!(
            out,
            r#""theta":{:.12},"arm":{:.12},"radius":{:.12},"momentum":{:?},"kinetic":{:.12}}}"#,
            p.hull,
            p.arm,
            p.radius,
            p.angular_momentum(),
            p.kinetic()
        );
        out
    }
}
