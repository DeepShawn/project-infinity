//! The same instrument is a directory and a playable transport experiment.
//! Movement commits a port immediately. The interpolated pointer is never
//! read back for a decision, even on a second tap in the middle of a hop.
use super::{Cx, Go, Host, Reply, Screen, touch::Key};
use crate::armillary::{Guide, Log, Needle, Route, SLOT, Test, chart};
use inf_audio::{Cmd, Hit, Kind};
use inf_renderer::Look;

mod dial;
mod draw;
mod places;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Act {
    #[default]
    None,
    Back,
    Help,
    Mode,
    Launch,
    Page(i32),
    Port(usize),
    Pick(Test),
    Undo,
    Reset,
    Hint,
    Recall,
    Exchange,
    Retry,
}

#[derive(Clone, Copy)]
struct Flight {
    start: Needle,
    end: usize,
    t: f32,
}

pub(super) struct Chart {
    place: usize,
    playing: bool,
    log: Log,
    help: bool,
    hint: bool,
    entry: bool,
    warning: Option<(&'static str, f32)>,
    flight: Option<Flight>,
    preview: Option<Route>,
}

impl Chart {
    pub(super) fn open(host: &dyn Host, playing: bool) -> Self {
        Self {
            place: 0,
            playing,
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
    fn point(&self) -> usize {
        if self.playing {
            self.log.route().here().port()
        } else {
            self.place
        }
    }
    fn guidance(&self) -> Option<Guide> {
        let t = self.log.test();
        let r = self.log.route();
        (self.playing && self.hint && t != Test::Free && r.count() < t.limit())
            .then(|| r.guidance(t))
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
        if key(Key::H) {
            return Act::Help;
        }
        if self.help {
            return Act::None;
        }
        if key(Key::Tab) {
            return Act::Mode;
        }
        if key(Key::Left) {
            return Act::Page(-1);
        }
        if key(Key::Right) {
            return Act::Page(1);
        }
        if !self.playing && key(Key::Enter) {
            return Act::Launch;
        }
        if self.playing {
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
                return if self.playing {
                    Act::Pick(Test::ALL[i])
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
        let was = self.log;
        match a {
            Act::Back if self.help => self.help = false,
            Act::Back => return Go::Pop(Reply::Left),
            Act::Help => self.help = !self.help,
            Act::Mode => {
                if self.playing && self.log.route().count() != 0 {
                    self.place = self.point();
                }
                self.playing = !self.playing;
            }
            Act::Launch => {
                if let Some(s) = places::open(cx, self.place) {
                    return Go::Push(s);
                }
                self.warn(cx, "未能打开这一站。可返回后重试。")
            }
            Act::Page(delta) if self.playing => {
                let i = (self.log.test() as i32 + delta).rem_euclid(5) as usize;
                self.log.select(Test::ALL[i]);
                self.hint = false;
            }
            Act::Page(delta) => {
                let g = (places::group(self.place) as i32 + delta).rem_euclid(6);
                self.place = 2 * g as usize;
            }
            Act::Pick(t) => {
                self.log.select(t);
                self.hint = false;
            }
            Act::Port(i) if !self.playing => {
                self.place = i;
                cx.play(Kind::Tick, 0.72, 1.);
            }
            Act::Port(to) => {
                let start = was.route().here();
                let step = was.route().count() + 1;
                if self.log.sail(to) {
                    if !cx.profile.calm {
                        self.flight = Some(Flight {
                            start,
                            end: to,
                            t: 0.,
                        });
                    }
                    let done = self.log.route().meets(self.log.test());
                    let [_, x] = crate::armillary::diagram(chart().point(to).expect("legal hop"));
                    cx.sound.push(Cmd::Hit(Hit {
                        kind: if done { Kind::Goal } else { Kind::Glass },
                        pan: x as f32 * 0.78,
                        gain: 0.77,
                        pitch: 1.,
                    }));
                } else if step > was.test().limit() {
                    self.warn(cx, "已到步数上限。撤回一步或重走。");
                } else if was.test().split(step) {
                    self.warn(cx, "第三步要回到 01。无路时请撤回。");
                } else {
                    self.warn(cx, "两星之间没有航线。点亮着的星。");
                }
            }
            Act::Retry => {
                self.log.reset();
                self.hint = true;
            }
            Act::Reset => {
                self.log.reset();
            }
            Act::Undo => {
                self.log.undo();
            }
            Act::Exchange => {
                if !self.log.exchange() {
                    self.warn(cx, "两圈走的是同一条路。")
                }
            }
            Act::Recall => {
                self.log.recall();
            }
            Act::Hint => {
                if was.test() != Test::Free {
                    self.hint = !self.hint
                }
            }
            Act::None => {}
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
    fn checkpoint(&self) -> Option<&'static str> {
        Some(if self.playing { "star-loop" } else { SLOT })
    }
    fn back(&mut self, _: &mut Cx, _: &Reply) {
        self.entry = true;
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.entry {
            self.entry = false;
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
        let r = self.log.route();
        let t = self.log.test();
        let g = self.guidance();
        let kept: [bool; 4] = std::array::from_fn(|i| self.log.kept(Test::ALL[i]).is_some());
        format!(
            r#"{{"loop":{},"help":{},"place":{},"group":{},"test":{},"count":{},"port":{},"to":{},"steps":{:?},"raw":{:?},"bearing":{:?},"angle":{:.8},"error":{:.8},"met":{},"marks":{},"kept":{:?},"hint":{},"next":{},"routes":{},"warning":{},"trial":{},"trialRaw":{:?}}}"#,
            self.playing,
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
