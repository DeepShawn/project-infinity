//! The stamp actually moves through W. Stop a rejected turn at the first
//! touching configuration. Only complete, reversible turns reach the desk.
mod paint;
mod panel;

use super::{Cx, Go, Reply, Screen};
use crate::seal::{BEADS, Contact, Desk, Seal, turn};
use inf_audio::{Cmd, Hit, Kind};
use inf_core::V4;
use inf_dimension::chiral::Frame;
use inf_renderer::Look;

const NAMES: [&str; 6] = ["XY +", "XY −", "YZ +", "YZ −", "XW +", "XW −"];
const PLACES: [&str; 3] = ["空台", "双楔", "高塔"];
const COLOURS: [&str; 3] = ["金", "蓝", "红"];
#[derive(Clone, Copy, PartialEq)]
enum Act {
    Stay,
    Back,
    Move(usize),
    Undo,
    Hint,
    Reset,
    Next,
    Edit,
    Place(usize),
    Mould(bool),
    Try,
    Copy,
    Share,
    File,
}
#[derive(Clone, Copy)]
struct Swing {
    from: Frame,
    a: usize,
    phase: f32,
    impact: Option<Contact>,
}
impl Swing {
    fn fraction(self) -> f64 {
        use super::pen::smooth;
        let t = self.phase;
        self.impact.map_or_else(
            || smooth(t) as f64,
            |c| {
                let f = if t <= 0.40 {
                    smooth(t / 0.40)
                } else if t < 0.59 {
                    1.
                } else {
                    smooth((1. - t) / 0.41)
                };
                c.arc.first * f as f64
            },
        )
    }
    fn apply(self, v: V4) -> V4 {
        turn(self.a)
            .unwrap()
            .at(self.fraction())
            .apply(self.from.apply(v))
    }
}

pub(super) struct Workshop {
    desk: Desk,
    guest: bool,
    edit: Option<Seal>,
    camera: [f64; 2],
    flight: Option<Swing>,
    collision: Option<Contact>,
    queue: Option<usize>,
    tip: Option<usize>,
    note: String,
}
impl Workshop {
    pub(super) fn open(s: Seal, guest: bool) -> Self {
        Self {
            desk: Desk::start(s),
            guest,
            edit: None,
            camera: [-0.62, 0.38],
            flight: None,
            collision: None,
            queue: None,
            tip: None,
            note: String::new(),
        }
    }
    fn puzzle(&self) -> Seal {
        self.edit.unwrap_or(self.desk.seal)
    }
    fn view(&self, v: V4) -> V4 {
        if self.edit.is_some() {
            return self.puzzle().target().apply(v);
        }
        self.flight
            .map_or_else(|| self.desk.frame().apply(v), |s| s.apply(v))
    }
    fn mould(s: Seal) -> usize {
        Seal::moulds()
            .iter()
            .position(|&t| t == s.target())
            .unwrap()
    }
    fn sound(cx: &mut Cx, kind: Kind, pitch: f32, pan: f32) {
        cx.sound.push(Cmd::Hit(Hit {
            kind,
            pan,
            gain: 0.65,
            pitch,
        }));
    }
    fn begin(&mut self, cx: &mut Cx, a: usize, undo: bool) {
        let Some(k) = turn(a) else { return };
        let from = self.desk.frame();
        let impact = self.desk.seal.obstructed(from, k);
        if impact.is_none() && !self.desk.try_turn(a, undo) {
            return;
        }
        self.note.clear();
        self.tip = None;
        self.collision = None;
        self.flight = Some(Swing {
            from,
            a,
            phase: 0.,
            impact,
        });
        Self::sound(
            cx,
            Kind::Turn,
            if a >= 4 { 0.8 } else { 1.11 },
            if a.is_multiple_of(2) { 0.27 } else { -0.27 },
        );
    }
    fn update(&mut self, cx: &mut Cx) {
        let Some(f) = &mut self.flight else { return };
        f.phase += cx.dt / if f.impact.is_some() { 0.84 } else { 0.34 };
        if let Some(hit) = f.impact
            && f.phase >= 0.40
            && self.collision.is_none()
        {
            self.collision = Some(hit);
            self.note = format!(
                "{}珠转到 {:.1}° 碰楔，已退回",
                COLOURS[hit.bead],
                90. * hit.arc.first
            );
            Self::sound(cx, Kind::Metal, 0.78, 0.);
            cx.host.buzz(26);
        }
        if f.phase < 1. {
            return;
        }
        self.flight = None;
        if self.desk.solved() {
            Self::sound(cx, Kind::Goal, 1., 0.);
            cx.host.buzz(33);
            self.queue = None;
        } else if let Some(a) = self.queue.take() {
            self.begin(cx, a, false)
        }
    }
    fn act(&mut self, cx: &mut Cx, a: Act) -> Go {
        if a == Act::Back {
            if self.edit.take().is_none() {
                return Go::Pop(Reply::Left);
            }
            self.note.clear();
            return Go::Stay;
        }
        if let Some(f) = self.flight {
            if let Act::Move(n) = a
                && f.impact.is_none()
                && !self.desk.solved()
            {
                self.queue = Some(n);
            }
            return Go::Stay;
        }
        let s = self.puzzle();
        match a {
            Act::Stay | Act::Back => {}
            Act::Move(n) => self.begin(cx, n, false),
            Act::Undo => {
                if let Some(n) = self.desk.undo() {
                    self.begin(cx, n, true)
                } else {
                    self.note = "还没有可以撤销的转动".into();
                }
            }
            Act::Hint => {
                self.tip = self.desk.hint();
                self.collision = None;
                if let Some(n) = self.tip {
                    self.note = format!("还差 {} 步，试试 {}", self.desk.rest(), NAMES[n]);
                }
            }
            Act::Reset | Act::Try => *self = Self::open(s, self.guest),
            Act::Next => *self = Self::open(Seal::story((s.site() + 1) % 3).unwrap(), self.guest),
            Act::Edit => {
                self.edit = Some(s);
                self.note.clear();
            }
            Act::Place(i) => {
                self.edit = Seal::new(i, s.target());
                self.note.clear();
            }
            Act::Mould(forward) => {
                let all = Seal::moulds();
                let i = (Self::mould(s) + if forward { 1 } else { all.len() - 1 }) % all.len();
                self.edit = Seal::new(s.site(), all[i]);
                self.note.clear();
            }
            Act::Copy | Act::File | Act::Share => {
                let save = s.save();
                let ok = match a {
                    Act::Share => cx
                        .host
                        .share("掌中无限 · 四维翻印", &cx.host.link(&save.to_code())),
                    Act::File => cx.host.export("seal.infinity", &save.encode()),
                    _ => cx.host.copy(&save.to_code()),
                };
                self.note = if !ok {
                    "没能送出，请换一种方式"
                } else if a == Act::Copy {
                    "已请求复制翻印码"
                } else if a == Act::File {
                    "已请求导出印模"
                } else {
                    "已请求分享链接"
                }
                .into();
            }
        }
        Go::Stay
    }
}
impl Screen for Workshop {
    fn name(&self) -> &'static str {
        "seal"
    }
    fn guest_attempt(&self) -> bool {
        self.guest
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.update(cx);
        let a = self.panel(&mut cx.pen());
        let go = self.act(cx, a);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let s = self.puzzle();
        let d = &self.desk;
        let w = BEADS.map(|v| self.view(v).w);
        let impact = self.collision.map_or("null".to_owned(), |c| {
            format!("[{},{},{:.8}]", c.bead, c.obstacle, 90. * c.arc.first)
        });
        let tip = self.tip.map_or(-1, |a| a as i32);
        let arc = self.flight.map_or(0., |f| 90. * f.fraction());
        format!(
            r#"{{"site":{},"guest":{},"edit":{},"mould":{},"target":{:?},"now":{:?},"hand":{},"matched":{},"moving":{},"steps":{},"rest":{},"done":{},"tip":{tip},"impact":{impact},"arc":{arc},"w":{w:?},"camera":{:?},"note":{:?}}}"#,
            s.site(),
            self.guest,
            self.edit.is_some(),
            Self::mould(s),
            s.target().rows(),
            d.frame().rows(),
            d.frame().hand(),
            d.matched(),
            self.flight.is_some(),
            d.steps(),
            d.rest(),
            d.solved() && self.flight.is_none(),
            self.camera,
            self.note
        )
    }
}
