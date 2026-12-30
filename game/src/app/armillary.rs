//! The same instrument is a directory and a playable transport experiment.
//! Movement commits a port immediately. The interpolated pointer is never
//! read back for a decision, even on a second tap in the middle of a hop.
use super::{Cx, Go, Host, Reply, Screen, touch::Key};
use crate::armillary::{
    Guide, Log, Route, SLOT, Test, chart,
    detour::{self, Desk},
    spin::{self, Plate, Spin, Task},
};
use inf_audio::{Cmd, Hit, Kind};
use inf_renderer::Look;

mod dial;
mod dispatch;
mod draw;
mod interferometer;
mod places;
use dispatch::Post;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
enum Mode {
    #[default]
    Map,
    Loop,
    Light,
    Mail,
}

impl Mode {
    const ALL: [Self; 4] = [Self::Map, Self::Loop, Self::Light, Self::Mail];
    fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Act {
    #[default]
    None,
    Back,
    Help,
    Select(Mode),
    Launch,
    Page(i32),
    Port(usize),
    Pick(usize),
    Capture,
    SwapArms,
    Clear,
    Phase,
    Undo,
    Reset,
    Hint,
    Recall,
    Exchange,
    Retry,
    Post(Post),
}

#[derive(Clone, Copy)]
struct Flight {
    start: Route,
    end: usize,
    t: f32,
}

#[derive(Default)]
pub(super) struct Chart {
    desk: Desk,
    outbox: bool,
    notice: Option<&'static str>,
    place: usize,
    mode: Mode,
    plate: Plate,
    phase: u8,
    log: Log,
    help: bool,
    hint: bool,
    entry: bool,
    warning: Option<(&'static str, f32)>,
    flight: Option<Flight>,
    preview: Option<Route>,
}

impl Chart {
    pub(super) fn open(host: &dyn Host, screen: &str) -> Self {
        Self {
            place: 0,
            outbox: false,
            notice: None,
            desk: host
                .load(detour::SLOT)
                .and_then(|d| Desk::read(&d, false))
                .unwrap_or_default(),
            mode: match screen {
                "star-loop" => Mode::Loop,
                "star-light" => Mode::Light,
                detour::SLOT => Mode::Mail,
                _ => Mode::Map,
            },
            plate: host
                .load(spin::SLOT)
                .and_then(|d| Plate::read(&d))
                .unwrap_or_default(),
            phase: 0,
            log: host
                .load(SLOT)
                .and_then(|b| Log::read(&b))
                .unwrap_or_default(),
            help: false,
            hint: false,
            entry: true,
            warning: None,
            flight: None,
            preview: None,
        }
    }
    fn playing(&self) -> bool {
        self.mode != Mode::Map
    }
    fn light(&self) -> bool {
        self.mode == Mode::Light
    }
    fn mail(&self) -> bool {
        self.mode == Mode::Mail
    }
    fn route(&self) -> Route {
        if self.mail() {
            self.desk.route()
        } else if self.light() {
            self.plate.book.route()
        } else {
            self.log.route()
        }
    }
    fn point(&self) -> usize {
        if self.playing() {
            self.route().here().port()
        } else {
            self.place
        }
    }
    fn limit(&self) -> usize {
        if self.light() {
            self.plate.book.test().limit()
        } else {
            self.log.test().limit()
        }
    }
    fn index_of_task(&self) -> usize {
        if self.light() {
            self.plate.book.test() as usize
        } else {
            self.log.test() as usize
        }
    }
    fn preview_to(&self, to: usize) -> Option<Route> {
        if self.mail() {
            self.desk.step(to)
        } else if self.light() {
            self.plate.book.test().step(self.route(), to)
        } else {
            self.route().follow(self.log.test(), to)
        }
    }
    fn guidance(&self) -> Option<Guide> {
        if self.mail() {
            return (self.hint && self.desk.testing() && self.route().count() < 6)
                .then(|| self.desk.hint());
        }
        if !self.playing()
            || !self.hint
            || self.index_of_task() == 4
            || self.route().count() >= self.limit()
        {
            return None;
        }
        Some(if self.light() {
            self.plate.book.test().guidance(self.route())
        } else {
            self.route().guidance(self.log.test())
        })
    }
    fn pick(&mut self, i: usize) {
        self.hint = false;
        self.phase = 0;
        if self.light() {
            self.plate.book.select(Task::ALL[i]);
        } else {
            self.log.select(Test::ALL[i]);
        }
    }
    fn aligned(&self) -> bool {
        if self.light() {
            self.plate.book.test().solved(self.route())
        } else {
            self.route().meets(self.log.test())
        }
    }
    fn warn(&mut self, cx: &mut Cx, what: &'static str) {
        self.warning = Some((what, 2.4));
        cx.play(Kind::Deny, 0.5, 0.9)
    }
    fn keyboard(&self, cx: &Cx) -> Act {
        let key = |k| cx.touch.struck(k);
        if key(Key::Escape) || cx.touch.back {
            return Act::Back;
        }
        if self.outbox {
            return Act::None;
        }
        if key(Key::H) {
            return Act::Help;
        }
        if self.help {
            return Act::None;
        }
        if key(Key::Tab) {
            return Act::Select(self.mode.next());
        }
        if key(Key::Left) {
            return Act::Page(-1);
        }
        if key(Key::Right) {
            return Act::Page(1);
        }
        if !self.playing() && key(Key::Enter) {
            return Act::Launch;
        }
        if self.playing() {
            if key(Key::Backspace) || key(Key::Z) {
                return Act::Undo;
            }
            if key(Key::R) {
                return Act::Reset;
            }
            if key(Key::Space) {
                return Act::Hint;
            }
        }
        for i in 0..5 {
            if key(Key::Digit(i as u8 + 1)) {
                return if self.playing() {
                    Act::Pick(i)
                } else if i < 4 {
                    Act::Port(places::page(places::group(self.place))[i])
                } else {
                    Act::None
                };
            }
        }
        Act::None
    }
    fn act(&mut self, cx: &mut Cx, a: Act) -> Go {
        if a == Act::None {
            return Go::Stay;
        }
        self.warning = None;
        self.flight = None;
        self.preview = None;
        if self.mail() && !matches!(a, Act::Back | Act::Help | Act::Select(_)) {
            return self.dispatch(cx, a);
        }
        let was = self.log;
        let plate = self.plate;
        match a {
            Act::Back if self.outbox => self.outbox = false,
            Act::Back if self.help => self.help = false,
            Act::Back => return Go::Pop(Reply::Left),
            Act::Help => self.help = !self.help,
            Act::Select(_) if self.desk.received().is_some() => return Go::Stay,
            Act::Select(page) => {
                if self.playing() && page == Mode::Map && self.route().count() != 0 {
                    self.place = self.point()
                }
                self.hint = false;
                self.phase = 0;
                self.mode = page;
            }
            Act::Launch => {
                if let Some(s) = places::open(cx, self.place) {
                    return Go::Push(s);
                }
                self.warn(cx, "未能打开这一站。可返回后重试。")
            }
            Act::Page(delta) if self.playing() => {
                let i = (self.index_of_task() as i32 + delta).rem_euclid(5) as usize;
                self.pick(i)
            }
            Act::Page(delta) => {
                let g = (places::group(self.place) as i32 + delta).rem_euclid(6);
                self.place = 2 * g as usize;
            }
            Act::Pick(i) => self.pick(i),
            Act::Capture => {
                if self.plate.replace() {
                    self.phase = 0
                } else {
                    self.warn(cx, "先绕一圈回到 01，才能留下光路。")
                }
            }
            Act::SwapArms => {
                if !self.plate.exchange() {
                    self.warn(cx, "回到 01 才能交换两条光路。")
                }
            }
            Act::Clear => self.plate.clear(),
            Act::Phase => self.phase = (self.phase + 1) % 4,
            Act::Port(i) if !self.playing() => {
                self.place = i;
                cx.play(Kind::Tick, 0.72, 1.);
            }
            Act::Port(to) => {
                let start = self.route();
                let step = start.count() + 1;
                let moved = if self.light() {
                    self.plate.book.sail(to)
                } else {
                    self.log.sail(to)
                };
                if moved {
                    if !cx.profile.calm {
                        self.flight = Some(Flight {
                            start,
                            end: to,
                            t: 0.,
                        });
                    }
                    let done = self.aligned();
                    let [_, x] = crate::armillary::diagram(chart().point(to).expect("legal hop"));
                    cx.sound.push(Cmd::Hit(Hit {
                        kind: if done { Kind::Goal } else { Kind::Glass },
                        pan: x as f32 * 0.78,
                        gain: 0.77,
                        pitch: 1.,
                    }));
                } else if step > self.limit() {
                    self.warn(cx, "已到步数上限。撤回一步或重走。");
                } else if self.light() && self.plate.book.test() == Task::Double && step == 6 {
                    self.warn(cx, "第六步要回到 01。无路时请撤回。");
                } else if !self.light() && was.test().split(step) {
                    self.warn(cx, "第三步要回到 01。无路时请撤回。");
                } else {
                    self.warn(cx, "两星之间没有航线。点亮着的星。");
                }
            }
            Act::Retry | Act::Reset => {
                if self.light() {
                    self.plate.book.reset();
                } else {
                    self.log.reset();
                }
                if a == Act::Retry {
                    self.hint = true;
                }
            }
            Act::Undo => {
                if self.light() {
                    self.plate.book.undo();
                } else {
                    self.log.undo();
                }
            }
            Act::Exchange => {
                if !self.log.exchange() {
                    self.warn(cx, "两圈走的是同一条路。")
                }
            }
            Act::Recall => {
                if self.light() {
                    self.plate.book.recall();
                } else {
                    self.log.recall();
                }
            }
            Act::Hint => {
                if self.index_of_task() != 4 {
                    self.hint = !self.hint
                }
            }
            Act::None | Act::Post(_) => {}
        }
        if plate != self.plate {
            cx.host.save(spin::SLOT, Some(&self.plate.write()));
        }
        if was != self.log {
            cx.host.save(SLOT, Some(&self.log.write()));
        }
        Go::Stay
    }
}

impl Screen for Chart {
    fn name(&self) -> &'static str {
        SLOT
    }
    fn chapter(&self) -> String {
        match self.mode {
            Mode::Map => "map",
            Mode::Loop => "triangle",
            Mode::Light => "spin",
            Mode::Mail => "mail",
        }.into()
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(match self.mode {
            Mode::Map => SLOT,
            Mode::Loop => "star-loop",
            Mode::Light => "star-light",
            Mode::Mail if self.desk.received().is_some() => detour::VISIT,
            Mode::Mail => detour::SLOT,
        })
    }
    fn back(&mut self, _: &mut Cx, _: &Reply) {
        self.entry = true;
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.entry {
            self.entry = false;
            if self.desk.received().is_some() {
                self.store_post(cx.host)
            }
            cx.sound.push(Cmd::Pad {
                root: 55.,
                scale: 4,
                bright: 0.31,
                gain: 0.35,
            });
            cx.sound.push(Cmd::Space(0.85));
            cx.sound.push(Cmd::Dive { at: 0., gain: 0. });
        }
        if let Some((_, t)) = &mut self.warning {
            *t -= cx.dt;
            if *t <= 0. {
                self.warning = None
            }
        }
        if let Some(f) = &mut self.flight {
            f.t += cx.dt / 0.55;
            if f.t >= 1. || cx.profile.calm {
                self.flight = None
            }
        }
        let calm = cx.profile.calm;
        let action = self.draw(&mut cx.pen(), calm);
        let from_key = self.keyboard(cx);
        let result = self.act(
            cx,
            if from_key != Act::None {
                from_key
            } else {
                action
            },
        );
        cx.show(&[], Look::default(), false);
        result
    }
    fn peek(&self) -> String {
        if self.mail() {
            return self.post_state();
        }
        if self.light() {
            return self.light_state();
        }
        let r = self.log.route();
        let t = self.log.test();
        let g = self.guidance();
        let kept: [bool; 4] = std::array::from_fn(|i| self.log.kept(Test::ALL[i]).is_some());
        format!(
            r#"{{"loop":{},"help":{},"place":{},"group":{},"test":{},"count":{},"port":{},"to":{},"steps":{:?},"raw":{:?},"bearing":{:?},"angle":{:.8},"error":{:.8},"met":{},"marks":{},"kept":{:?},"hint":{},"next":{},"routes":{},"warning":{},"trial":{},"trialRaw":{:?}}}"#,
            self.playing(),
            self.help,
            self.place,
            places::group(self.place),
            t as u8,
            r.count(),
            self.point(),
            chart().neighbours(self.point()),
            r.hops(),
            r.here().raw(),
            r.here().bearing(),
            r.angle(),
            r.error(t).unwrap_or(-1.),
            r.meets(t),
            self.log.count(),
            kept,
            self.hint,
            g.unwrap_or_default().next,
            g.unwrap_or_default().count,
            self.warning.is_some(),
            self.preview.map_or(-1, |r| r.here().port() as i32),
            self.preview.map_or([0; 4], |r| r.here().raw()),
        )
    }
}
