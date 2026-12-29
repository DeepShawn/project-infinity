//! Pocket astrodynamics, with a launch compass on the sky itself.
use super::{Cx, Go, Host, Reply, Screen, sandbox::Sandbox, touch::Key};
use crate::narrows::{Desk, Ledger, Mission, SLOT};
use inf_audio::Kind;
use inf_physics::jacobi::{Burn, DURATION, End, necks};
use inf_renderer::Look;
mod chart;
mod draw;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
enum Act {
    #[default]
    None,
    Back,
    Guide,
    Mission(Mission),
    Speed(u8),
    Turn(u8),
    Time(f64),
    Pin,
    Recall,
    Shift,
    Fly,
    Zero,
    Universe,
}

pub(super) struct Port {
    desk: Desk,
    running: bool,
    guide: bool,
    flare: f32,
    bad: f32,
}

impl Port {
    pub(super) fn open(host: &dyn Host) -> Self {
        let page = host
            .load(SLOT)
            .and_then(|b| Ledger::read(&b))
            .unwrap_or_default();
        Self {
            desk: Desk::open(page),
            running: false,
            guide: false,
            flare: 0.,
            bad: 0.,
        }
    }
    fn save(&self, host: &mut dyn Host) {
        host.save(SLOT, Some(&self.desk.page().write()))
    }
    fn nudge(&self, delta: i16, turn: bool) -> Act {
        let k = self.desk.arc().burn;
        if turn {
            Act::Turn((i16::from(k.heading()) + delta).rem_euclid(72) as u8)
        } else {
            Act::Speed((i16::from(k.speed()) + delta * 2).clamp(60, 124) as u8)
        }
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
        for (k, v) in [
            (Key::Up, self.nudge(1, false)),
            (Key::Down, self.nudge(-1, false)),
            (Key::Right, self.nudge(1, true)),
            (Key::Left, self.nudge(-1, true)),
            (Key::Space, Act::Fly),
            (Key::Enter, Act::Time(self.desk.next_mark())),
            (Key::Tab, Act::Shift),
            (Key::C, Act::Pin),
            (Key::R, Act::Recall),
            (Key::Z, Act::Zero),
            (Key::Minus, Act::Time(self.desk.time() - 0.05)),
            (Key::Equal, Act::Time(self.desk.time() + 0.05)),
        ] {
            if key(k) {
                return v;
            }
        }
        for (i, m) in Mission::ALL.into_iter().enumerate() {
            if key(Key::Digit(i as u8 + 1)) {
                return Act::Mission(m);
            }
        }
        Act::None
    }
    fn seek(&mut self, t: f64, cx: &mut Cx) -> bool {
        let then = self.desk.time();
        let delivered = self.desk.is_delivered();
        let saved = self.desk.seek(t);
        let now = self.desk.time();
        if !delivered && self.desk.is_delivered() {
            self.flare = 1.;
            cx.play(Kind::Goal, 0.66, 0.94);
        } else if now > then
            && self
                .desk
                .arc()
                .log
                .times()
                .iter()
                .any(|&e| e > then && e <= now)
        {
            cx.play(Kind::Star, 0.55, 1.24);
        } else if now > then && now == self.desk.arc().duration {
            cx.play(Kind::Plate, 0.49, 0.82);
        }
        saved
    }
    fn advance(&mut self, cx: &mut Cx) {
        let end = self.desk.arc().duration;
        let target = self
            .desk
            .mission()
            .delivery(self.desk.arc())
            .filter(|&t| t > self.desk.time())
            .unwrap_or(end);
        let stop = target.min(self.desk.time() + f64::from(cx.dt) * 0.76);
        let changed = self.seek(stop, cx);
        if stop >= target {
            self.running = false;
        }
        if changed || !self.running {
            self.save(cx.host)
        }
    }
    fn act(&mut self, action: Act, cx: &mut Cx) -> Go {
        let mut tone = false;
        match action {
            Act::None => return Go::Stay,
            Act::Back if self.guide => self.guide = false,
            Act::Back => {
                self.save(cx.host);
                return Go::Pop(Reply::Left);
            }
            Act::Guide => {
                self.guide = !self.guide;
                self.running = false
            }
            Act::Pin => {
                if self.desk.twin().is_some() {
                    self.desk.clear()
                } else {
                    self.desk.pin();
                }
                cx.play(Kind::Plate, 0.54, 1.04);
            }
            Act::Recall => {
                self.running = false;
                if !self.desk.recall() {
                    self.bad = 0.5;
                    return Go::Stay;
                }
                self.flare = 0.;
            }
            Act::Shift => {
                self.desk.flip();
                cx.play(Kind::Cross, 0.46, 1.19);
            }
            Act::Fly => {
                if !self.running && self.desk.time() >= self.desk.arc().duration {
                    self.desk.seek(0.);
                }
                self.running = !self.running;
                cx.play(Kind::Tick, 0.47, if self.running { 1.16 } else { 0.87 });
            }
            Act::Zero => {
                self.running = false;
                self.desk.seek(0.);
                self.flare = 0.;
            }
            Act::Time(t) => {
                self.running = false;
                if self.desk.time() == t {
                    return Go::Stay;
                }
                self.seek(t, cx);
            }
            Act::Universe => {
                self.running = false;
                self.save(cx.host);
                let tier = cx.gov.tier;
                if let Some(world) = self.desk.sandbox(tier)
                    && let Some(s) = Sandbox::binary(&world, tier)
                {
                    cx.play(Kind::Cross, 0.63, 0.9);
                    return Go::Push(Box::new(s));
                }
                self.bad = 0.5;
                cx.play(Kind::Deny, 0.43, 0.95);
                return Go::Stay;
            }
            Act::Speed(_) | Act::Turn(_) => {
                let k = self.desk.arc().burn;
                let s = if let Act::Speed(v) = action {
                    v
                } else {
                    k.speed()
                };
                let h = if let Act::Turn(v) = action {
                    v
                } else {
                    k.heading()
                };
                let Some(b) = Burn::new(s, h) else {
                    return Go::Stay;
                };
                if !self.desk.set(b) {
                    return Go::Stay;
                }
                self.running = false;
                self.flare = 0.;
                tone = true;
            }
            Act::Mission(m) => {
                self.running = false;
                self.flare = 0.;
                self.desk.select(m);
                tone = true;
            }
        }
        if tone {
            cx.play(
                Kind::Tick,
                0.35,
                0.61 + f32::from(self.desk.arc().burn.speed()) * 0.006,
            )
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
        self.flare = (self.flare - cx.dt * 1.2).max(0.);
        self.bad = (self.bad - cx.dt).max(0.);
        if self.running {
            self.advance(cx)
        }
        let calm = cx.profile.calm;
        let mut act = self.draw(&mut cx.pen(), calm);
        let k = self.keys(cx);
        if k != Act::None {
            act = k
        }
        let go = self.act(act, cx);
        cx.show(&[], Look::default(), false);
        go
    }
    fn hide(&mut self, cx: &mut Cx) {
        self.running = false;
        self.save(cx.host)
    }
    fn peek(&self) -> String {
        let d = &self.desk;
        let f = d.arc();
        let k = f.burn;
        let t = d.time();
        let p = f.at(t);
        let z = p.inertial(t);
        let mission = d.mission();
        let pair = |b: Option<Burn>| {
            b.map_or([-1, -1], |x| {
                [i32::from(x.speed()), i32::from(x.heading()) * 5]
            })
        };
        format!(
            r#"{{"mission":{},"speed":{},"angle":{},"frame":{},"running":{},"guide":{},"t":{},"duration":{},"end":"{:?}","level":{},"drift":{},"times":{:?},"gates":{:?},"rotating":{:?},"inertial":{:?},"target":{},"solved":{},"stamps":{},"best":{:?},"pinned":{:?},"parallel":{}}}"#,
            mission as u8,
            k.speed(),
            u16::from(k.heading()) * 5,
            d.inertial(),
            self.running,
            self.guide,
            t,
            f.duration,
            f.end,
            f.level,
            f.drift,
            f.log.times(),
            necks().map(|n| n.level > f.level),
            [p.x, p.y, p.u, p.v],
            [z.x, z.y, z.u, z.v],
            mission.delivery(f).unwrap_or(-1.),
            d.is_delivered(),
            d.page().count(),
            pair(d.page().stamp(mission)),
            pair(d.twin().map(|q| q.burn)),
            d.parallel()
        )
    }
}
