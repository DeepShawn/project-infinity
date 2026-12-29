//! A trajectory puzzle with a player-built destination. Nothing sent to
//! another device can specify the score, physics constants or target state.
mod chart;
mod draw;
mod logbook;
mod post;
use crate::harbor::Folio;

use super::{Cx, Go, Reply, Screen, sandbox::Sandbox};
use crate::harbor::{Card, Dial, Error, Flight, Goal, LENGTH, MISSIONS, Sky};
use inf_audio::{Cmd, Hit, Kind};
use inf_core::{hash, m};

const FIRST_BIT: u8 = 40;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Mission(usize),
    Author,
    Letter,
}
#[derive(Clone, Copy)]
enum Action {
    Back,
    Post,
    Select(usize),
    New,
    Course,
    Axis(u8),
    Set(i16),
    Hint,
    Launch,
    Pause,
    Speed,
    Seek(u16),
    Refine,
    Enter,
    Copy,
    Export,
    Solve,
    Center,
    Project,
    Log,
    Charts,
    Shelf(usize),
    Send(usize, bool),
}

#[derive(Clone, Copy)]
struct Lens {
    azimuth: f64,
    tilt: f64,
    zoom: f64,
    fourth: f64,
}
impl Lens {
    fn new(sky: Sky) -> Self {
        Self {
            azimuth: 0.,
            tilt: 1.08,
            zoom: 1.,
            fourth: if sky.course == 2 { 1.12 } else { 0. },
        }
    }
}

pub(super) struct Harbor {
    mode: Mode,
    goal: Option<Goal>,
    // Replaced on dial changes. Only this field knows the forecast orbit.
    plan: Flight,
    // Only a separately flown trajectory can award progress or make a card.
    flight: Option<Flight>,
    paused: bool,
    slow: bool,
    due: f64,
    axis: u8,
    seed: u64,
    lens: Lens,
    notice: (&'static str, f32),
    passed: u8,
    // Closed, instructions and measurements, or previous creations.
    page: u8,
    folio: Folio,
    interrupted: bool,
}

impl Harbor {
    /// The star chart uses the same unmodified sky as the first voyage.
    pub(super) fn office() -> Option<Box<dyn Screen>> {
        Some(Box::new(post::Mailbox::new((MISSIONS[0].sky, Dial::FIRST), false)?))
    }
    pub(super) fn new(seed: u64) -> Option<Self> {
        Self::build(Mode::Mission(0), Some(MISSIONS[0]), MISSIONS[0].sky, seed)
    }
    pub(super) fn letter(card: Card) -> Option<Self> {
        Self::build(Mode::Letter, Some(card), card.sky, card.sky.seed)
    }
    fn build(mode: Mode, card: Option<Card>, sky: Sky, seed: u64) -> Option<Self> {
        let goal = match card {
            Some(c) => Some(c.objective()?),
            None => None,
        };
        Some(Self {
            mode,
            goal,
            plan: Flight::new(sky, Dial::FIRST)?,
            flight: None,
            paused: true,
            slow: false,
            due: 0.,
            axis: 0,
            seed,
            lens: Lens::new(sky),
            notice: ("", 0.),
            passed: 0,
            page: 0,
            folio: Folio::default(),
            interrupted: false,
        })
    }
    fn select(&mut self, i: usize) -> Option<()> {
        if let Some(c) = MISSIONS.get(i) {
            *self = Self::build(Mode::Mission(i), Some(*c), c.sky, self.seed)?;
        } else {
            let seed = hash::seed(self.seed, 0xfeed);
            let sky = Sky { course: 2, seed };
            *self = Self::build(Mode::Author, None, sky, seed)?;
        }
        Some(())
    }
    fn current(&self) -> &Flight {
        self.flight.as_ref().unwrap_or(&self.plan)
    }
    fn final_goal(&self) -> Option<Goal> {
        self.flight.as_ref()?.goal()
    }
    fn error(&self) -> Option<Error> {
        self.current().result(self.goal?)
    }
    fn arrived(&self) -> bool {
        self.flight.is_some() && self.error().is_some_and(Error::arrived)
    }
    fn bounds(&self) -> (i16, i16, i16) {
        let d = self.plan.dial;
        match self.axis {
            1 => (-8, 8, d.thrust.into()),
            2 => (-12, 12, d.turn.into()),
            _ => (0, 30, d.index.into()),
        }
    }
    fn adjust(&mut self, value: i16) -> Option<()> {
        let (lo, hi, old) = self.bounds();
        if value == old || value < lo || value > hi || self.flight.is_some() {
            return Some(());
        }
        let mut d = self.plan.dial;
        match self.axis {
            1 => d.thrust = value as i8,
            2 => d.turn = value as i8,
            _ => d.index = value as u8,
        }
        self.plan = Flight::new(self.plan.sky, d)?;
        self.interrupted = false;
        self.notice.1 = 0.;
        Some(())
    }
    fn say(&mut self, s: &'static str) {
        self.notice = (s, 3.6)
    }
    fn assist(&mut self) {
        if self.error().is_some_and(Error::arrived) {
            self.say("两项偏差都在许可内，可以出发了");
        } else if let Some(goal) = self.goal {
            // The witness is one possible route. Give a directional hint,
            // without changing any of the player's controls.
            let (axis, msg) = goal.card.nudge(self.plan.dial);
            self.axis = axis;
            self.say(msg);
        }
    }
    fn act(&mut self, cx: &mut Cx, a: Action) -> Option<Go> {
        match a {
            Action::Back => return Some(Go::Pop(Reply::Left)),
            Action::Log => {
                self.page = if self.page > 0 { 0 } else { 1 };
                if self.page != 0 {
                    self.paused = true;
                    self.folio = cx
                        .host
                        .load(Folio::SLOT)
                        .as_deref()
                        .and_then(Folio::read)
                        .unwrap_or_default();
                }
                self.notice.1 = 0.;
            }
            Action::Charts => {
                self.page = if self.page == 1 { 2 } else { 1 };
                self.notice.1 = 0.;
            }
            Action::Shelf(i) => {
                let c = *self.folio.0.get(i)?;
                *self = Self::letter(c)?;
                self.say("已重建航图 · 请寻找一条可行航路")
            }
            Action::Send(i, copy) => {
                let c = *self.folio.0.get(i)?;
                self.send(cx, c, copy);
            }
            Action::Post => {
                let current = (self.plan.sky, self.plan.dial);
                let custom = self.flight.is_some() || !matches!(self.mode, Mode::Mission(_));
                let office = post::Mailbox::new(current, custom)?;
                self.paused = true;
                return Some(Go::Push(Box::new(office)));
            }
            Action::Select(i) => self.select(i)?,
            Action::Course | Action::New => {
                let mut sky = self.plan.sky;
                if matches!(a, Action::New) {
                    sky.seed = hash::seed(self.seed, 1);
                } else {
                    sky.course = (sky.course + 1) % 3;
                }
                *self = Self::build(Mode::Author, None, sky, sky.seed)?;
            }
            Action::Axis(i) => self.axis = i.min(self.plan.sky.course),
            Action::Set(v) => self.adjust(v)?,
            Action::Hint => self.assist(),
            Action::Launch => {
                if self.interrupted {
                    return Some(Go::Stay);
                }
                self.flight = Some(Flight::new(self.plan.sky, self.plan.dial)?);
                self.paused = false;
                self.due = 0.;
                self.notice.1 = 0.;
                cx.play(Kind::Throw, 0.58, 0.8);
            }
            Action::Pause => {
                let f = self.flight.as_mut()?;
                if f.time() == LENGTH {
                    f.seek(0);
                }
                self.paused = !self.paused;
                self.due = 0.;
            }
            Action::Speed => self.slow = !self.slow,
            Action::Seek(t) => {
                self.paused = true;
                self.due = 0.;
                self.flight.as_mut()?.seek(t);
                self.notice.1 = 0.;
            }
            Action::Refine => {
                self.flight = None;
                self.paused = true;
                self.notice.1 = 0.;
            }
            Action::Enter => {
                let s = Sandbox::crossing(&self.flight.as_ref()?.world, cx.gov.tier)?;
                self.paused = true;
                return Some(Go::Push(Box::new(s)));
            }
            Action::Copy | Action::Export | Action::Solve => {
                let target = self.final_goal()?;

                match a {
                    Action::Solve => {
                        *self = Self::letter(target.card)?;
                        self.say("已复算终点 · 换一条路抵达它");
                    }
                    _ => self.send(cx, target.card, matches!(a, Action::Copy)),
                }
            }
            Action::Center => self.lens = Lens::new(self.plan.sky),
            Action::Project => {
                self.lens.fourth = if self.lens.fourth.abs() > 0.05 {
                    0.
                } else {
                    1.12
                };
            }
        }
        Some(Go::Stay)
    }
    fn tick(&mut self, cx: &mut Cx) -> Option<()> {
        self.notice.1 = (self.notice.1 - cx.dt).max(0.);
        if !self.interrupted && self.plan.end() < LENGTH {
            // No more than a few dozen turns at a time when dragging.
            let start = cx.host.clock();
            while !self.plan.advance(45)? && cx.host.clock() - start < 0.003 {}
        }
        if self.paused || cx.veil > 0.0 {
            return Some(());
        }
        let f = self.flight.as_mut()?;
        self.due += (cx.dt as f64).min(0.12) * if self.slow { 18. } else { 72. };
        let steps = self.due.floor() as u16;
        if steps == 0 {
            return Some(());
        }
        self.due -= f64::from(steps);
        let old = f.time();
        let next = (old + steps).min(LENGTH);
        // A retrospective playhead runs through the observed past before
        // extending the two histories at their common frontier.
        if old < f.end() {
            f.seek(next.min(f.end()));
        }
        if next > f.end() {
            f.advance(next - f.end())?;
        }
        if old < f.dial.gate() && next >= f.dial.gate() {
            cx.sound.push(Cmd::Hit(Hit {
                kind: Kind::Cross,
                gain: 0.76,
                pan: (f.sample().state.pos.x * 0.72).clamp(-1., 1.) as f32,
                pitch: 1. + f.dial.turn as f32 * 0.018,
            }));
            if cx.profile.buzz {
                cx.host.buzz(19)
            }
        }
        if next == LENGTH {
            self.paused = true;
            if self.mode == Mode::Author {
                let goal = self.final_goal()?;
                let mut folio = cx
                    .host
                    .load(Folio::SLOT)
                    .as_deref()
                    .and_then(Folio::read)
                    .unwrap_or_default();
                if folio.0.first() != Some(&goal.card) {
                    folio.retain(goal);
                    cx.host.save(Folio::SLOT, Some(&folio.store()));
                }
                self.folio = folio;
            }
            if self.arrived() {
                cx.play(Kind::Goal, 0.7, 1.);
                if let Mode::Mission(i) = self.mode
                    && cx.profile.once(FIRST_BIT + i as u8)
                {
                    cx.keep();
                }
                if cx.profile.buzz {
                    cx.host.buzz(38)
                }
            } else {
                cx.play(
                    if self.goal.is_some() {
                        Kind::Stone
                    } else {
                        Kind::Star
                    },
                    0.5,
                    0.94,
                );
            }
        }
        Some(())
    }
}

impl Lens {
    fn gestures(&mut self, cx: &Cx, four_d: bool) {
        let g = cx.touch.gesture();
        if g.n > 0 {
            self.azimuth -= f64::from(g.pan[0] / cx.u) * 0.009;
            self.tilt = (self.tilt + f64::from(g.pan[1] / cx.u) * 0.008).clamp(-1.56, 1.56);
        }
        self.zoom = (self.zoom * m::exp(f64::from(g.zoom))).clamp(0.45, 3.5);
        if four_d {
            self.fourth = (self.fourth + f64::from(g.twist)).clamp(-1.571, 1.571);
        }
    }
}

impl Screen for Harbor {
    fn name(&self) -> &'static str {
        "harbor"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        None
    }
    fn hide(&mut self, _: &mut Cx) {
        self.paused = true
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.tick(cx).is_none() {
            self.paused = true;
            self.interrupted = true;
            self.flight = None;
            self.say("冰星失去联络 · 重新调节航路");
        }
        self.passed = ((cx.profile.told >> FIRST_BIT) & 7) as u8;
        if self.page == 0 {
            self.lens.gestures(cx, self.plan.sky.course == 2);
        }
        let layout = draw::Layout::new(cx);
        let view = chart::Scene::new(self, cx, &layout);
        view.markers(self, cx, &layout);
        let action = if self.page > 0 {
            self.logbook(&mut cx.pen())
        } else {
            self.controls(&mut cx.pen(), &layout)
        };
        view.show(cx);
        if let Some(a) = action {
            self.act(cx, a).unwrap_or_else(|| {
                self.say("航图无效或无法重建");
                Go::Stay
            })
        } else {
            Go::Stay
        }
    }
    fn peek(&self) -> String {
        let f = self.current();
        let s = f.sample();
        let d = f.dial;
        let miss = self.error().map_or(-1., |e| e.ratio);
        let target = self.goal.map_or(0, |g| g.digest);
        format!(
            r#"{{"mode":"{}","course":{},"passed":{},"page":{},"charts":{},"axis":{},"index":{},"thrust":{},"turn":{},"gate":{},"flying":{},"paused":{},"slow":{},"time":{},"end":{},"tick":{},"line":{},"w":{:.8},"vw":{:.8},"ratio":{:.8},"success":{},"target":"{:016x}","hash":"{:016x}","zoom":{:.4},"projection":{:.4},"angle":{:.4}}}"#,
            match self.mode {
                Mode::Mission(_) => "mission",
                Mode::Author => "author",
                Mode::Letter => "letter",
            },
            f.sky.course,
            self.passed,
            self.page,
            self.folio.0.len(),
            self.axis,
            d.index,
            d.thrust,
            d.turn,
            d.gate(),
            self.flight.is_some(),
            self.paused,
            self.slow,
            f.time(),
            f.end(),
            s.tick,
            s.line,
            s.state.pos.w,
            s.state.vel.w,
            miss,
            self.arrived(),
            target,
            f.digest(),
            self.lens.zoom,
            self.lens.fourth,
            self.lens.azimuth
        )
    }
}
