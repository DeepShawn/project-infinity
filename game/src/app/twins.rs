//! An interactive first crossing. Start with any face instead of following a
//! fixed sequence. Neither opening a letter nor practising changes the log.
use super::{Cx, Go, Reply, Screen, armillary::Chart, touch::Key};
use crate::armillary::{PORTS, ports, twins::Course};
use inf_audio::{Cmd, Hit, Kind};
use inf_renderer::Look;

mod draw;
mod sky;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Play,
    Help,
    Mail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    None,
    Back,
    Help,
    Mail,
    Hint,
    Again,
    Undo,
    Launch,
    Dock,
    Restart,
    Prev,
    Next,
    Copy,
    Send,
    File,
    Hop(usize),
}

pub(super) struct Ports {
    c: Course,
    page: Page,
    received: bool,
    hint: bool,
    cursor: Option<usize>,
    trial: Option<usize>,
    notice: Option<(&'static str, f32)>,
    // Flight time is visual only. A tap always advances the exact state first.
    flight: f32,
    entering: bool,
}

impl Ports {
    pub(super) fn new(c: Course) -> Self {
        Self {
            c,
            page: Page::Play,
            received: c.count() > 0,
            hint: false,
            cursor: None,
            trial: None,
            notice: None,
            flight: 1.,
            entering: true,
        }
    }
    fn floor(&self) -> usize {
        if self.received { 3 } else { 0 }
    }
    fn key(&mut self, cx: &Cx) -> Act {
        let pressed = |k| cx.touch.struck(k);
        if cx.touch.back || pressed(Key::Escape) {
            return Act::Back;
        }
        if pressed(Key::H) {
            return Act::Help;
        }
        if self.page != Page::Play {
            if self.page == Page::Mail && pressed(Key::C) {
                return Act::Copy;
            }
            return if pressed(Key::Enter) || pressed(Key::Backspace) {
                Act::Back
            } else {
                Act::None
            };
        }
        if pressed(Key::Backspace) || pressed(Key::Z) {
            return Act::Undo;
        }
        if pressed(Key::R) {
            return Act::Again;
        }
        if pressed(Key::G) {
            return Act::Hint;
        }
        if pressed(Key::S) {
            return Act::Mail;
        }
        if self.c.count() == 0 {
            if pressed(Key::Q) {
                return Act::Prev;
            }
            if pressed(Key::E) {
                return Act::Next;
            }
        }
        if pressed(Key::Left) || pressed(Key::Right) || pressed(Key::Tab) {
            let active = self.c.choices();
            let reverse = pressed(Key::Left);
            let p = self.cursor.unwrap_or(if reverse { 0 } else { PORTS - 1 });
            self.cursor = (1..=PORTS)
                .map(|k| {
                    if reverse {
                        (p + PORTS - k) % PORTS
                    } else {
                        (p + k) % PORTS
                    }
                })
                .find(|&q| active & (1 << q) != 0);
            self.notice = None;
        }
        if pressed(Key::Enter) || pressed(Key::Space) {
            if self.c.solved() {
                return Act::Launch;
            }
            if self.c.count() == 6 {
                return Act::Again;
            }
            if let Some(next) = self.cursor {
                return Act::Hop(next);
            }
            if self.c.choices().count_ones() == 1 {
                return Act::Hop(self.c.home());
            }
        }
        Act::None
    }
    fn message(&mut self, s: &'static str) {
        self.notice = Some((s, 2.8));
    }
    fn act(&mut self, cx: &mut Cx, a: Act) -> Go {
        if a == Act::None {
            return Go::Stay;
        }
        self.cursor = None;
        self.trial = None;
        self.notice = None;
        self.flight = 1.;
        let n = self.c.count();
        match a {
            Act::None => {}
            Act::Back if self.page != Page::Play => self.page = Page::Play,
            Act::Back => return Go::Pop(Reply::Left),
            Act::Help => {
                self.page = if self.page == Page::Help {
                    Page::Play
                } else {
                    Page::Help
                }
            }
            Act::Mail => self.page = Page::Mail,
            Act::Prev | Act::Next => {
                let offset = if a == Act::Next { 1 } else { PORTS - 1 };
                *self = Self::new(Course::new((self.c.home() + offset) % PORTS).unwrap());
            }
            Act::Restart => *self = Self::new(Course::new(self.c.home()).unwrap()),
            Act::Dock => {
                if let Some(goal) = crate::righting::Dock::transfer(self.c) {
                    let flight = crate::righting::Flight::new(goal);
                    return Go::Push(Box::new(super::righting::Bridge::new(flight)));
                }
            }
            Act::Launch => return Go::Push(Box::new(Chart::open(cx.host, "star-loop"))),
            Act::Undo => {
                if n > self.floor() {
                    self.c = self.c.undo().unwrap();
                    if n <= 3 {
                        self.hint = false;
                    }
                } else if self.received {
                    self.message("来信保留去程。点「自己出发」另开一题。");
                }
            }
            Act::Again => {
                self.c = self.c.prefix(if n > 3 { 3 } else { self.floor() }).unwrap();
                self.hint = false;
            }
            Act::Hint => {
                if (3..6).contains(&n) {
                    self.hint = !self.hint;
                } else {
                    self.page = Page::Help;
                }
            }
            Act::Hop(to) => {
                if let Some(next) = self.c.step(to) {
                    self.c = next;
                    if !cx.profile.calm {
                        self.flight = 0.;
                    }
                    let pan = next
                        .corner(to)
                        .map_or(0., |[x, _, z]| 0.22 * (2 * x + z) as f32);
                    cx.sound.push(Cmd::Hit(Hit {
                        kind: if next.solved() {
                            Kind::Goal
                        } else {
                            Kind::Glass
                        },
                        gain: 0.72,
                        pan,
                        pitch: 1.,
                    }));
                    if next.solved() {
                        cx.host.buzz(22);
                    }
                } else if self.c.blocked() & (1 << to) != 0 {
                    self.message("金色两站已关闭，换一条蓝线。");
                    cx.play(Kind::Deny, 0.31, 0.8);
                } else if n < 6 {
                    self.message("轻点带蓝环的星港。");
                    cx.play(Kind::Deny, 0.31, 0.8);
                }
            }
            Act::Copy | Act::Send | Act::File => {
                let packet = self.c.card();
                let (ok, msg) = match a {
                    Act::Send => (
                        cx.host
                            .share("掌中无限 · 双生星港", &cx.host.link(&packet.to_code())),
                        "已请求分享链接",
                    ),
                    Act::File => (
                        cx.host.export("twins.infinity", &packet.encode()),
                        "已请求导出文件",
                    ),
                    _ => (cx.host.copy(&packet.to_code()), "已请求复制分享码"),
                };
                self.message(if ok {
                    msg
                } else {
                    "此处不可用，请手动抄下分享码。"
                });
            }
        }
        Go::Stay
    }
}

impl Screen for Ports {
    fn name(&self) -> &'static str {
        "twins"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        None
    }
    fn guest_attempt(&self) -> bool {
        true
    }
    fn handles_back(&self) -> bool {
        self.page != Page::Play
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.entering {
            self.entering = false;
            cx.sound.push(Cmd::Space(0.78));
            cx.sound.push(Cmd::Dive { at: 0., gain: 0. });
        }
        if let Some((_, time)) = &mut self.notice {
            *time -= cx.dt;
            if *time <= 0. {
                self.notice = None;
            }
        }
        let calm = cx.profile.calm;
        self.flight = if calm {
            1.
        } else {
            (self.flight + cx.dt / 0.55).min(1.)
        };
        let key = self.key(cx);
        let tap = self.draw(&mut cx.pen(), calm);
        let a = if key == Act::None { tap } else { key };
        let go = self.act(cx, a);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let c = self.c;
        let stops: Vec<usize> = (0..=c.count()).map(|k| c.stop(k).unwrap()).collect();
        let shown = if self.hint { c.clue() } else { None };
        let trial = self.trial.and_then(|i| c.step(i));
        format!(
            r#"{{"page":"{:?}","received":{},"path":{:?},"home":{},"next":{:?},"blocked":{:?},"angle":{:.12},"north":{:?},"solved":{},"guide":{},"clue":{},"trial":{},"aim":{:.12},"moving":{}}}"#,
            self.page,
            self.received,
            stops,
            c.home(),
            ports(c.choices()).collect::<Vec<_>>(),
            ports(c.blocked()).collect::<Vec<_>>(),
            c.route().angle(),
            c.route().here().raw(),
            c.solved(),
            self.hint,
            shown.map_or(-1, |i| i as i32),
            trial.map_or(-1, |q| q.here() as i32),
            trial.map_or(-1., |q| q.route().angle()),
            self.flight < 1.
        )
    }
}
