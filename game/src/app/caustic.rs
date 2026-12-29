//! 一星五影 · an arrival-time camera. Both the telescope and the control
//! chart can move the same source. Neither view can directly create an image.
use super::{Cx, Go, Host, Reply, Screen, touch::Key};
use crate::{
    caustic::{Desk, Ledger, SLOT, Task},
    narrows,
};
use inf_audio::{Cmd, Hit, Kind};
use inf_physics::{
    caustic::{Fold, SPACING, Source, X_MAX, Y_MAX},
    jacobi::Burn,
};
use inf_renderer::Look;
mod draw;
mod sky;
mod table;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    None,
    Back,
    Guide,
    Play,
    Hint,
    Recall,
    Shoot,
    Invite,
    Glass,
    Table,
    Dock,
    Catch(usize),
    Task(Task),
    Aim(Source),
    Seek(f64),
    Inspect(usize),
}

pub(super) struct Camera {
    d: Desk,
    guest: Option<Burn>,
    folds: Vec<[Fold; 2]>,
    focus: usize,
    playing: bool,
    guide: bool,
    hint: bool,
    glass: bool,
    table: bool,
    message: &'static str,
    toast: f32,
    dirty: bool,
    quiet: f32,
}

impl Camera {
    pub(super) fn open(host: &dyn Host) -> Self {
        let d = Desk::open(
            host.load(SLOT)
                .and_then(|b| Ledger::read(&b))
                .unwrap_or_default(),
        );
        let guest = host
            .load(narrows::SLOT)
            .and_then(|b| narrows::Ledger::read(&b))
            .map(|v| v.command());
        let folds = d.source().folds().unwrap_or_default();
        let focus = d
            .plate()
            .echoes()
            .iter()
            .rev()
            .find(|e| e.arrival <= d.time())
            .map_or(0, |e| e.path);
        Self {
            d,
            guest,
            folds,
            focus,
            playing: false,
            guide: false,
            hint: false,
            glass: false,
            table: false,
            message: "",
            toast: 0.,
            dirty: false,
            quiet: 0.,
        }
    }
    fn save(&mut self, host: &mut dyn Host) {
        host.save(SLOT, Some(&self.d.page().write()));
        self.dirty = false;
    }
    fn message(&mut self, m: &'static str) {
        self.toast = 1.8;
        self.message = m
    }
    fn nudge(&self, dx: i8, dy: i8) -> Act {
        let s = self.d.source();
        Act::Aim(
            Source::new(
                s.span(),
                (s.x() + dx).clamp(-X_MAX, X_MAX),
                (s.y() + dy).clamp(-Y_MAX, Y_MAX),
            )
            .unwrap(),
        )
    }
    fn spacing(&self, dir: i8) -> Act {
        let s = self.d.source();
        let n = (s.span() as i8 + dir).rem_euclid(SPACING.len() as i8);
        Act::Aim(Source::new(n as u8, s.x(), s.y()).unwrap())
    }
    fn keys(&self, cx: &Cx) -> Act {
        let key = |k| cx.touch.struck(k);
        if key(Key::Escape) || cx.touch.back {
            return Act::Back;
        }
        if key(Key::H) {
            return Act::Guide;
        }
        if self.guide {
            return Act::None;
        }
        let d = &self.d;
        for (k, a) in [
            (Key::Left, self.nudge(-1, 0)),
            (Key::Right, self.nudge(1, 0)),
            (Key::Down, self.nudge(0, -1)),
            (Key::Up, self.nudge(0, 1)),
            (
                Key::Tab,
                Act::Inspect((self.focus + 1) % d.plate().sky.images().len()),
            ),
            (Key::Enter, Act::Seek(d.plate().next(d.time()))),
            (Key::Space, Act::Play),
            (Key::R, Act::Recall),
            (Key::C, Act::Shoot),
            (Key::Z, Act::Seek(0.)),
            (Key::G, Act::Hint),
            (Key::F, Act::Invite),
            (Key::T, Act::Glass),
            (Key::Q, Act::Table),
            (Key::E, Act::Dock),
            (Key::Minus, self.spacing(-1)),
            (Key::Equal, self.spacing(1)),
        ] {
            if key(k) {
                return a;
            }
        }
        for (i, k) in Task::ALL.into_iter().enumerate() {
            if key(Key::Digit(i as u8 + 1)) {
                return Act::Task(k);
            }
        }
        Act::None
    }
    fn seek(&mut self, cx: &mut Cx, t: f64) {
        let old = self.d.time();
        self.d.seek(t);
        let p = self.d.plate();
        self.focus = 0;
        for e in p.echoes().iter().take_while(|e| e.arrival <= self.d.time()) {
            self.focus = e.path;
            if old < e.arrival {
                let image = p.sky.images()[e.path];
                cx.sound.push(Cmd::Hit(Hit {
                    kind: if image.gain > 0. {
                        Kind::Star
                    } else {
                        Kind::Tick
                    },
                    pan: (image.point[0] as f32 * 0.47).clamp(-1., 1.),
                    gain: (0.23 + image.gain.abs().min(4.) * 0.06) as f32,
                    pitch: 0.78 + e.pulse as f32 * 0.25 + image.point[1] as f32 * 0.12,
                }));
            }
        }
    }
    fn act(&mut self, cx: &mut Cx, a: Act) -> Go {
        if a == Act::None {
            return Go::Stay;
        }
        let old = self.d.source();
        self.toast = 0.;
        if a != Act::Play {
            self.playing = false
        }
        match a {
            Act::None => (),
            Act::Guide => self.guide = !self.guide,
            Act::Back if self.guide => self.guide = false,
            Act::Back if self.table => self.table = false,
            Act::Back => {
                self.save(cx.host);
                return Go::Pop(Reply::Left);
            }
            Act::Task(task) => {
                self.d.select(task);
                self.focus = 0;
                self.hint = false;
                self.glass = false;
                self.table = false;
                cx.play(Kind::Choose, 0.5, 0.84 + 0.06 * (task as u8) as f32);
            }
            Act::Aim(s) => {
                if !self.d.shift(s) {
                    return Go::Stay;
                }
                self.focus = 0;
                let count = self.d.plate().sky.images().len();
                cx.play(
                    Kind::Tick,
                    0.17,
                    0.67 + 0.12 * count as f32 + 0.004 * f32::from(s.y()),
                );
            }
            Act::Play => {
                if !self.playing && self.d.time() >= self.d.plate().end() {
                    self.seek(cx, 0.)
                }
                self.playing = !self.playing
            }
            Act::Seek(t) => self.seek(cx, t),
            Act::Inspect(i) => {
                let t = self
                    .d
                    .plate()
                    .echoes()
                    .iter()
                    .find(|e| e.path == i)
                    .unwrap()
                    .arrival;
                self.seek(cx, t);
                self.focus = i;
            }
            Act::Hint => self.hint = !self.hint,
            Act::Glass => self.glass = !self.glass,
            Act::Table => self.table = !self.table,
            Act::Catch(index) => {
                if let Some(&e) = self.d.plate().echoes().get(index) {
                    self.seek(cx, e.arrival);
                    self.focus = e.path;
                }
            }
            Act::Dock if self.d.task() == Task::Free => {
                self.save(cx.host);
                return Go::Push(Box::new(super::narrows::Port::open(cx.host)));
            }
            Act::Dock => return Go::Stay,
            Act::Invite if self.d.task() == Task::Free => {
                if self.d.plate().signal.burn.is_some() {
                    self.d.guest(None);
                } else if let Some(b) = self.guest {
                    self.d.guest(Some(b));
                } else {
                    self.message("先到星路的引力渡口，调好一条航线")
                }
                self.focus = 0
            }
            Act::Invite => (),
            Act::Recall => {
                if self.d.recall() {
                    self.seek(cx, self.d.time());
                    self.hint = false;
                    self.message("已重放底片")
                } else {
                    self.message("这一关还没有底片")
                }
            }
            Act::Shoot => {
                self.hint = false;
                if self.d.record() {
                    cx.play(Kind::Star, 0.7, 1.32);
                    self.message("已收进相册")
                } else {
                    self.message("还没拍齐，试试点下一束或提示")
                }
            }
        }
        if old.span() != self.d.source().span() {
            self.folds = self.d.source().folds().unwrap_or_default()
        }
        // Drag at input speed, debounce writes. Hide and Back flush immediately.
        self.dirty = true;
        self.quiet = 0.;
        if !matches!(a, Act::Seek(_) | Act::Aim(_)) {
            self.save(cx.host)
        }
        Go::Stay
    }
}
impl Screen for Camera {
    fn name(&self) -> &'static str {
        SLOT
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.toast = (self.toast - cx.dt).max(0.);
        self.quiet += cx.dt;
        if self.playing {
            let end = self.d.plate().end();
            let t = (self.d.time() + f64::from(cx.dt) * (end * 0.14).clamp(0.32, 1.65)).min(end);
            self.seek(cx, t);
            if t >= end {
                self.playing = false;
                self.save(cx.host)
            }
        }
        if self.dirty && self.quiet > 0.18 {
            self.save(cx.host)
        }
        let calm = cx.profile.calm;
        let action = self.draw(&mut cx.pen(), calm);
        let k = self.keys(cx);
        let go = self.act(cx, if k == Act::None { action } else { k });
        cx.show(&[], Look::default(), false);
        go
    }
    fn back(&mut self, cx: &mut Cx, _: &Reply) {
        if self.d.task() != Task::Free {
            return;
        }
        // The child desk owns its save. Reconstruct flashes from its command,
        // leaving the aiming grid and the photographic album untouched.
        self.guest = cx
            .host
            .load(narrows::SLOT)
            .and_then(|b| narrows::Ledger::read(&b))
            .map(|v| v.command());
        if let Some(b) = self.guest {
            if self.d.guest(Some(b)) {
                self.focus = 0;
                self.save(cx.host);
            }
            self.message("已接通渡口 · 点时刻表看每次闪光")
        }
    }
    fn hide(&mut self, cx: &mut Cx) {
        self.playing = false;
        self.save(cx.host)
    }
    fn peek(&self) -> String {
        let d = &self.d;
        let p = d.plate();
        let key = |s: Source| [s.span() as i8, s.x(), s.y()];
        let source = |s: Option<Source>| s.map_or([-1, 0, 0], key);
        let burn = |b: Option<Burn>| b.map_or([0, 0], |v| [v.speed(), v.heading()]);
        let imgs = p
            .sky
            .images()
            .iter()
            .map(|i| [i.point[0], i.point[1], i.gain, i.delay])
            .collect::<Vec<_>>();
        let pulses = p
            .signal
            .pulses()
            .iter()
            .map(|u| [f64::from(u.tag), u.time])
            .collect::<Vec<_>>();
        let echoes = p
            .echoes()
            .iter()
            .map(|e| [e.pulse as f64, e.path as f64, e.arrival])
            .collect::<Vec<_>>();
        let lit = p
            .closed(d.task(), d.time())
            .iter()
            .map(|e| [e.pulse, e.path])
            .collect::<Vec<_>>();
        format!(
            r#"{{"task":{},"source":{:?},"images":{imgs:?},"pulses":{pulses:?},"events":{echoes:?},"burn":{:?},"guest":{:?},"t":{},"duration":{},"lit":{lit:?},"score":{},"ready":{},"album":{},"record":{:?},"running":{},"guide":{},"hint":{},"glass":{},"table":{},"focus":{},"edges":{}}}"#,
            d.task() as u8,
            key(d.source()),
            burn(p.signal.burn),
            burn(self.guest),
            d.time(),
            p.end(),
            p.score(d.task(), d.time()),
            d.ready(),
            d.page().count(),
            source(d.page().photo(d.task()).map(|f| f.source)),
            self.playing,
            self.guide,
            self.hint,
            self.glass,
            self.table,
            self.focus,
            self.folds.len()
        )
    }
}
