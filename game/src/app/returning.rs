//! A table clock common to every admissible branch of the same launch.
use super::{Cx, Go, Host, Reply, Screen, touch::Key};
use crate::returning::{Desk, Ledger, Mark, SLOT, Task, interval};
use inf_audio::{Cmd, Hit, Kind};
use inf_physics::returning::{RADIUS, Setting};
use inf_renderer::Look;
mod dial;
mod draw;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Act {
    #[default]
    None,
    Back,
    Guide,
    Play,
    Record,
    Recall,
    Hint,
    Task(Task),
    Shift(Setting),
    Choose(usize),
    Seek(f64),
}
pub(super) struct Port {
    d: Desk,
    running: bool,
    guide: bool,
    hint: Option<Setting>,
    message: &'static str,
    pulse: f32,
    grip: Option<(f32, i8)>,
}
impl Port {
    pub(super) fn open(host: &dyn Host) -> Self {
        let page = host
            .load(SLOT)
            .and_then(|b| Ledger::read(&b))
            .unwrap_or_default();
        Self {
            d: Desk::open(page),
            running: false,
            guide: false,
            hint: None,
            message: "",
            pulse: 0.,
            grip: None,
        }
    }
    fn save(&self, host: &mut dyn Host) {
        host.save(SLOT, Some(&self.d.page().write()))
    }
    fn nudge(&self, dy: i8, dt: i8) -> Act {
        let k = self.d.setting();
        Act::Shift(
            Setting::new(
                (k.level() + dy).clamp(-42, 42),
                k.ticks().saturating_add_signed(dt).clamp(32, 80),
            )
            .unwrap(),
        )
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
            (Key::Left, self.nudge(0, -1)),
            (Key::Right, self.nudge(0, 1)),
            (Key::Down, self.nudge(-1, 0)),
            (Key::Up, self.nudge(1, 0)),
            (Key::Tab, Act::Choose((d.rank() + 1) % d.all().len())),
            (Key::Enter, Act::Seek(d.selected().next(d.time()))),
            (Key::Space, Act::Play),
            (Key::R, Act::Recall),
            (Key::C, Act::Record),
            (Key::Z, Act::Seek(0.)),
            (Key::G, Act::Hint),
            (Key::Minus, Act::Seek(d.time() - 0.01)),
            (Key::Equal, Act::Seek(d.time() + 0.01)),
        ] {
            if key(k) {
                return a;
            }
        }
        for (i, task) in Task::ALL.into_iter().enumerate() {
            if key(Key::Digit(i as u8 + 1)) {
                return Act::Task(task);
            }
        }
        Act::None
    }
    fn seek(&mut self, cx: &mut Cx, t: f64) {
        let old = self.d.time();
        self.d.seek(t);
        let h = self.d.selected();
        for (i, time) in h.times().into_iter().enumerate() {
            if old < time && time <= self.d.time() {
                let x = match i {
                    0 => h.trip.unwrap().returning.x,
                    1 => h.event.unwrap().young.x,
                    2 => h.trip.unwrap().entrance.x,
                    _ => h.final_run.last().x,
                };
                cx.sound.push(Cmd::Hit(Hit {
                    kind: [Kind::Cross, Kind::Plate, Kind::Cross, Kind::Star][i],
                    gain: 0.49,
                    pan: (x / RADIUS) as f32 * 0.93,
                    pitch: [0.76, 1.11, 1.34, 0.94][i],
                }))
            }
        }
    }
    fn message(&mut self, s: &'static str) {
        self.pulse = 1.;
        self.message = s
    }
    fn act(&mut self, cx: &mut Cx, mut a: Act) -> Go {
        if a == Act::None {
            return Go::Stay;
        }
        if a == Act::Back && self.guide {
            a = Act::Guide
        }
        if a == Act::Record && self.d.done() {
            a = Act::Task(self.d.task().next())
        }
        if a != Act::Play {
            self.running = false
        }
        self.pulse = 0.;
        match a {
            Act::None => (),
            Act::Back => {
                self.save(cx.host);
                return Go::Pop(Reply::Left);
            }
            Act::Guide => self.guide = !self.guide,
            Act::Task(task) => {
                self.d.select(task);
                self.hint = None;
                cx.play(Kind::Choose, 0.6, 0.85 + task as u8 as f32 * 0.07)
            }
            Act::Play => {
                if !self.running && self.d.time() >= self.d.selected().duration() {
                    self.d.seek(0.)
                }
                self.running = !self.running;
                cx.play(Kind::Tick, 0.44, if self.running { 1.11 } else { 0.85 })
            }
            Act::Seek(t) => self.seek(cx, t),
            Act::Shift(k) => {
                if !self.d.shift(k) {
                    return Go::Stay;
                }
                cx.play(
                    Kind::Tick,
                    0.22,
                    0.83 + f32::from(k.level()) * 0.005 + f32::from(k.ticks()) * 0.003,
                );
            }
            Act::Choose(i) => {
                self.hint = None;
                if !self.d.choose(i) {
                    return Go::Stay;
                }
                cx.play(Kind::Cross, 0.46, 0.88 + 0.15 * i as f32)
            }
            Act::Record => {
                self.hint = None;
                let mark = self.d.record();
                let (msg, sound) = match mark {
                    Mark::Wait => ("尚未闭合 · 播到最后一幕再收录", Kind::Deny),
                    Mark::Miss => ("没有命中 · 看看其他历史或移动门", Kind::Deny),
                    Mark::Repeat => ("已收录 · 换一条历史", Kind::Tick),
                    Mark::Hit => ("已点亮 · 保持门位，换一条历史", Kind::Star),
                    Mark::Seal => ("全部点亮 · 已存入回看", Kind::Goal),
                };
                self.message(msg);
                cx.play(sound, 0.62, 1.09)
            }
            Act::Recall => {
                self.hint = None;
                if self.d.recall() {
                    cx.play(Kind::Cross, 0.49, 0.81)
                } else {
                    self.message("本关尚未集齐，点提示寻找门位")
                }
            }
            Act::Hint => {
                if self.hint.is_some() {
                    self.hint = None
                } else {
                    self.hint = self.d.task().closest(self.d.setting())
                }
            }
        }
        self.save(cx.host);
        Go::Stay
    }
}
impl Screen for Port {
    fn name(&self) -> &'static str {
        SLOT
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.pulse = (self.pulse - cx.dt * 0.47).max(0.);
        if self.running {
            let end = self.d.selected().duration();
            let t = (self.d.time() + f64::from(cx.dt) * 4.).min(end);
            self.seek(cx, t);
            if t == end {
                self.running = false;
                self.save(cx.host)
            }
        }
        let calm = cx.profile.calm;
        let action = self.draw(&mut cx.pen(), calm);
        let k = self.keys(cx);
        let go = self.act(cx, if k == Act::None { action } else { k });
        cx.show(&[], Look::default(), false);
        go
    }
    fn hide(&mut self, cx: &mut Cx) {
        self.running = false;
        self.save(cx.host)
    }
    fn peek(&self) -> String {
        let d = &self.d;
        let h = d.selected();
        let k = d.setting();
        let xy = h.at(d.time());
        let pair = |a: Option<Setting>| {
            a.map_or([-99, -1], |s| [i32::from(s.level()), i32::from(s.ticks())])
        };
        format!(
            r#"{{"task":{},"setting":{:?},"rank":{},"angles":{:?},"arrivals":{:?},"t":{},"times":{:?},"duration":{},"horizon":{},"alive":{:?},"points":{:?},"target":{},"gap":{},"seen":{},"done":{},"seals":{},"record":{:?},"hint":{:?},"running":{},"guide":{}}}"#,
            d.task() as u8,
            pair(Some(k)),
            d.rank(),
            d.all().iter().map(|s| s.angle()).collect::<Vec<_>>(),
            d.all().iter().map(|s| s.final_run.stop).collect::<Vec<_>>(),
            d.time(),
            h.times(),
            h.duration(),
            d.horizon(),
            xy.map(|p| p.is_some()),
            xy.map(|p| p.map_or([0., 0.], |v| [v.x, v.z])),
            d.target().map_or(-1, |v| v as i32),
            interval(d.all()).unwrap_or(-1.),
            d.seen(),
            d.done(),
            d.page().count(),
            pair(d.page().seal(d.task())),
            pair(self.hint),
            self.running,
            self.guide
        )
    }
}
