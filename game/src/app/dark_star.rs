//! A hand-held observatory. Controls affect the model or the measuring
//! instrument, never an answer index. The live board is shared by all hosts.
use super::{Cx, Go, Host, Reply, Screen, sandbox::Sandbox, touch::Key};
use crate::dark_star::{Balance, Guess, Instrument, Log, SLOT, Stage, Step, Verdict};
use inf_audio::Kind;
use inf_renderer::Look;
mod draw;
mod sky;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Act {
    #[default]
    None,
    Back,
    Guide,
    Inspect,
    Hint,
    Next,
    Enter,
    Recall,
    New,
    Stage(Stage),
    Nudge(Step),
    Place(i8, i8),
    Flip,
    Frame(u8),
    Aim(u8),
    Expose(Instrument),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Modal {
    #[default]
    Closed,
    Guide,
    Replace,
}

pub(super) struct Watch {
    desk: Balance,
    modal: Modal,
    inspect: bool,
    helper: bool,
    advice: Option<(Step, u16)>,
    flare: f32,
    arrival: f32,
    bad: f32,
}
impl Watch {
    pub(super) fn open(host: &dyn Host) -> Self {
        let log = host
            .load(SLOT)
            .and_then(|data| Log::read(&data))
            .unwrap_or_else(|| Log::new(0));
        Self {
            desk: Balance::open(log),
            modal: Modal::Closed,
            inspect: false,
            helper: false,
            advice: None,
            flare: 0.,
            arrival: 0.,
            bad: 0.,
        }
    }
    fn hint(&mut self) {
        self.advice = if self.helper { self.desk.hint() } else { None };
    }
    fn keyboard(&self, cx: &Cx) -> Act {
        let key = |key| cx.touch.struck(key);
        if key(Key::Escape) || cx.touch.back {
            return Act::Back;
        }
        if self.modal != Modal::Closed {
            return Act::None;
        }
        for (k, action) in [
            (Key::Left, Act::Nudge(Step::West)),
            (Key::Right, Act::Nudge(Step::East)),
            (Key::Up, Act::Nudge(Step::Up)),
            (Key::Down, Act::Nudge(Step::Down)),
            (Key::Minus, Act::Nudge(Step::Lighter)),
            (Key::Equal, Act::Nudge(Step::Heavier)),
            (Key::Space, Act::Flip),
            (Key::H, Act::Hint),
            (Key::Tab, Act::Inspect),
        ] {
            if key(k) {
                return action;
            }
        }
        Act::None
    }
    fn act(&mut self, a: Act, cx: &mut Cx) -> Go {
        if a == Act::None {
            return Go::Stay;
        }
        let before = self.desk.verdict();
        let changed = match a {
            Act::None => false,
            Act::Back if self.modal != Modal::Closed => {
                self.modal = Modal::Closed;
                return Go::Stay;
            }
            Act::Back if self.inspect => {
                self.inspect = false;
                return Go::Stay;
            }
            Act::Back => return Go::Pop(Reply::Left),
            Act::Guide => {
                self.modal = Modal::Guide;
                return Go::Stay;
            }
            Act::Inspect => {
                self.inspect = !self.inspect;
                cx.play(Kind::Plate, 0.45, 1.12);
                return Go::Stay;
            }
            Act::Hint => {
                self.helper = !self.helper;
                self.hint();
                cx.play(Kind::Tick, 0.36, 1.2);
                return Go::Stay;
            }
            Act::Stage(s) => self.visit(s),
            Act::Nudge(d) => self.desk.step(d),
            Act::Place(x, z) => {
                let next = Guess {
                    x,
                    z,
                    ..self.desk.guess()
                };
                if next == self.desk.guess() {
                    return Go::Stay;
                }
                self.desk.try_guess(next)
            }
            Act::Flip => self.desk.try_guess(self.desk.guess().mirror()),
            Act::Aim(i) => self.desk.aim(i),
            Act::Frame(epoch) => self.desk.epoch(epoch),
            Act::Expose(lens) => self.desk.expose(lens),
            Act::Recall => self.desk.recall(),
            Act::Enter => {
                let tier = cx.gov.tier;
                if let Some(universe) = self.desk.universe(tier)
                    && let Some(scene) = Sandbox::dark(&universe, tier)
                {
                    cx.play(Kind::Cross, 0.68, 0.87);
                    return Go::Push(Box::new(scene));
                }
                false
            }
            Act::Next => {
                if self.desk.log().count() == 3 {
                    self.modal = Modal::Replace;
                    return Go::Stay;
                }
                let following = (self.desk.stage() as usize + 1) % 3;
                let target = (0..3)
                    .map(|delta| Stage::ALL[(following + delta) % 3])
                    .find(|&s| self.desk.log().receipt(s).is_none())
                    .unwrap_or(Stage::Plane);
                self.visit(target)
            }
            Act::New if self.modal == Modal::Replace && self.desk.log().count() == 3 => {
                let seed =
                    inf_core::hash::seed(cx.profile.seed, self.desk.log().seed() ^ 0x53544152)
                        .max(1);
                self.desk = Balance::open(Log::new(seed));
                self.arrival = 0.;
                self.helper = false;
                self.inspect = false;
                self.modal = Modal::Closed;
                true
            }
            Act::New => false,
        };
        if changed {
            if !matches!(a, Act::Frame(_) | Act::Aim(_)) {
                self.hint();
                if matches!(a, Act::Expose(_) | Act::Flip | Act::Recall) {
                    let best = self.desk.strongest();
                    self.desk.epoch(best.epoch as u8);
                }
            }
            cx.host.save(SLOT, Some(&self.desk.log().write()));
            if self.desk.verdict() == Verdict::Resolved && before != Verdict::Resolved {
                self.flare = 1.;
                cx.play(
                    Kind::Goal,
                    0.68,
                    0.95 + 0.08 * self.desk.stage() as u8 as f32,
                );
            } else if matches!(a, Act::Expose(_)) {
                cx.play(Kind::Star, 0.53, 0.93);
            } else {
                cx.play(
                    Kind::Tick,
                    0.33,
                    1.25 - (f32::from(self.desk.miss()) / 250.).min(0.59),
                );
            }
        } else if matches!(a, Act::Nudge(_) | Act::Enter) {
            self.bad = 0.38;
            cx.play(Kind::Deny, 0.37, 1.);
        }
        Go::Stay
    }
    fn visit(&mut self, stage: Stage) -> bool {
        if !self.desk.visit(stage) {
            return false;
        }
        self.inspect = false;
        self.helper = false;
        self.arrival = 0.;
        self.flare = 0.;
        true
    }
}
impl Screen for Watch {
    fn name(&self) -> &'static str {
        "dark-star"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(SLOT)
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.flare = (self.flare - cx.dt * 1.5).max(0.);
        self.bad = (self.bad - cx.dt).max(0.);
        self.arrival = (self.arrival + cx.dt).min(1.);
        let calm = cx.profile.calm;
        let mut action = self.draw(&mut cx.pen(), calm);
        let key = self.keyboard(cx);
        if key != Act::None {
            action = key
        }
        let outcome = self.act(action, cx);
        cx.show(&[], Look::default(), false);
        outcome
    }
    fn peek(&self) -> String {
        let b = &self.desk;
        let k = b.guess();
        let m = b.model();
        let log = b.log();
        let signal = b.strongest();
        let sample = b.detail(usize::from(log.epoch())).expect("six epochs");
        let lens = match b.evidence().instrument {
            Instrument::Camera => 0,
            Instrument::Spectrograph => 1,
            Instrument::PushY(i) => 2 + i,
            Instrument::PushW(i) => 5 + i,
        };
        format!(
            r#"{{"stage":{},"seed":"{:016x}","stars":{},"x":{},"z":{},"mass":{},"side":{},"day":{},"aim":{},"instrument":{},"state":"{:?}","miss":{},"passive":{},"pixels":{},"spectrum":{},"mirrorPixels":{},"mirrorSpectrum":{},"signal":[{},{},{},{},{},{}],"sample":[{},{},{},{},{},{}],"helper":{},"hint":{},"inspect":{},"modal":"{:?}"}}"#,
            b.stage() as u8,
            log.seed(),
            log.count(),
            k.x,
            k.z,
            k.mass,
            k.side,
            (log.epoch() + 1) * 10,
            log.aim(),
            lens,
            b.verdict(),
            b.miss(),
            m.passive.pixels,
            m.residual.pixels,
            m.residual.spectrum,
            m.separation.pixels,
            m.separation.spectrum,
            signal.epoch,
            signal.star,
            signal.axis,
            signal.seen,
            signal.predicted,
            signal.mirror,
            sample.epoch,
            sample.star,
            sample.axis,
            sample.seen,
            sample.predicted,
            sample.mirror,
            self.helper,
            self.advice.map_or(-1, |(step, _)| step as i32),
            self.inspect,
            self.modal
        )
    }
}
