//! 渡星. A four-dimensional rendezvous across two histories. The preview,
//! the flight and the world opened in the sandbox all use the same integrator.
use crate::sandbox::{
    World,
    realm::Turn,
    scenes::{Recipe, find},
};
use inf_core::{
    Codec, Rng, V4, codec_struct, m,
    save::{Kind, Save},
    v4,
};
use inf_physics::cosmos::{Body, BodyKind, Cmd, G0, Input, Laws};
use inf_spacetime::World as _;

const FORMAT: u16 = 1;
pub const LENGTH: u16 = 270;
pub const STEP: f64 = 1. / 432.;
pub const MISSION_COUNT: usize = 3;
pub const KEY: &[u8; 4] = b"FERY";
const CARGO_MASS: f64 = 3.003e-6;

/// All settings are small integers on the player's actual controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dial {
    /// Crossing at tick 30 + 6 * index.
    pub index: u8,
    /// Speed in steps of 2.5% around the incoming speed.
    pub thrust: i8,
    /// Angle from the incident tangent toward +W, in steps of five degrees.
    pub turn: i8,
}
codec_struct!(Dial {
    index,
    thrust,
    turn
});
impl Dial {
    pub const FIRST: Self = Self {
        index: 3,
        thrust: 0,
        turn: 0,
    };
    pub fn gate(self) -> u16 {
        30 + 6 * u16::from(self.index)
    }
    pub fn degrees(self) -> i16 {
        i16::from(self.turn) * 5
    }
    pub fn factor(self) -> f64 {
        1. + f64::from(self.thrust) * 0.025
    }
    fn valid(self, course: u8) -> bool {
        self.index <= 30
            && (-8..=8).contains(&self.thrust)
            && (-12..=12).contains(&self.turn)
            && (course >= 1 || self.thrust == 0)
            && (course >= 2 || self.turn == 0)
    }
}

/// The seed specifies the two systems. The game has three constellations
/// of allowed controls. No downloaded mass, equation or vector is trusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sky {
    pub course: u8,
    pub seed: u64,
}
codec_struct!(Sky { course, seed });
impl Sky {
    pub fn permits(self, d: Dial) -> bool {
        usize::from(self.course) < MISSION_COUNT && d.valid(self.course)
    }
    pub fn tolerance(self) -> (f64, f64) {
        match self.course {
            0 => (0.096, 0.32),
            1 => (0.123, 0.42),
            _ => (0.145, 0.54),
        }
    }
    pub fn title(self) -> &'static str {
        match self.course {
            0 => "初渡",
            1 => "双星潮",
            _ => "越过第四轴",
        }
    }
    pub fn configure(self, tier: usize) -> Option<World> {
        if self.course >= MISSION_COUNT as u8 {
            return None;
        }
        let mut w = World::new(Recipe::new(find("void")?, self.seed, 0), tier);
        w.lever = 0.;
        w.rate = 0.11;
        let other = w.many.fork()?;
        w.twin = Some(other);
        let mut rng = Rng::new(self.seed);
        let base = rng.range(0., 2. * m::PI);
        let (p, v) = plane(base);
        let orbital = (G0 * (1. + CARGO_MASS)).sqrt() / (1. + CARGO_MASS);
        let a = star(1., rng.next_u32()).at(
            -p * (CARGO_MASS / (1. + CARGO_MASS)),
            -v * (orbital * CARGO_MASS),
        );
        let mut ice =
            Body::new(BodyKind::Ice, CARGO_MASS, 1.).at(p / (1. + CARGO_MASS), v * orbital);
        ice.look = rng.next_u32() | 1;
        let left = vec![a, ice];
        let m0 = if self.course == 0 {
            rng.range(0.48, 0.64)
        } else {
            rng.range(0.65, 0.78)
        };
        let mut right = vec![star(m0, rng.next_u32())];
        if self.course >= 1 {
            let m1 = rng.range(0.12, 0.26);
            let radius = rng.range(2.65, 3.25);
            let (p, v) = plane(base + rng.range(0., 2. * m::PI));
            let speed = (G0 * (m0 + m1) / radius).sqrt();
            right[0].vel = -v * (speed * m1 / (m0 + m1));
            right.push(star(m1, rng.next_u32()).at(p * radius, v * (speed * m0 / (m0 + m1))));
        }
        for (k, bodies) in [left, right].into_iter().enumerate() {
            let laws = Laws {
                dim: if k == 1 && self.course >= 2 { 4 } else { 3 },
                relativity: false,
                ..Default::default()
            };
            w.many.lines[k].time.step(Turn {
                matter: Input {
                    dt: 0.,
                    cmds: vec![Cmd::Laws(laws), Cmd::Many(bodies)],
                },
                ..Default::default()
            });
        }
        Some(w)
    }
}
fn plane(a: f64) -> (V4, V4) {
    let (s, c) = m::sincos(a);
    (v4(c, 0., s, 0.), v4(-s, 0., c, 0.))
}
fn star(mass: f64, look: u32) -> Body {
    let mut b = Body::new(BodyKind::Star, mass, 1.);
    b.look = look | 1;
    b
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub sky: Sky,
    witness: Dial,
}
codec_struct!(Card { sky, witness });
pub const MISSIONS: [Card; MISSION_COUNT] = [
    Card {
        sky: Sky {
            course: 0,
            seed: 0x5097,
        },
        witness: Dial {
            index: 18,
            thrust: 0,
            turn: 0,
        },
    },
    Card {
        sky: Sky {
            course: 1,
            seed: 0xce19,
        },
        witness: Dial {
            index: 10,
            thrust: 4,
            turn: 0,
        },
    },
    Card {
        sky: Sky {
            course: 2,
            seed: 0x7147,
        },
        witness: Dial {
            index: 15,
            thrust: -2,
            turn: 7,
        },
    },
];
impl Card {
    pub fn store(self) -> Save {
        let mut s = Save::new(Kind::World);
        s.put(KEY, &(FORMAT, self));
        s
    }
    pub fn read(s: &Save) -> Option<Self> {
        if s.kind != Kind::World || s.chunks.len() != 1 || s.raw(KEY)?.len() > 32 {
            return None;
        }
        let (format, card): (u16, Self) = s.get(KEY).ok()??;
        (format == FORMAT && card.sky.permits(card.witness) && card.store().raw(KEY) == s.raw(KEY))
            .then_some(card)
    }
    /// A witness is input to a simulation, not a score. No foreign state
    /// can be installed by opening a card.
    pub fn objective(self) -> Option<Goal> {
        self.flight()?.complete()?.goal()
    }
    pub fn flight(self) -> Option<Flight> {
        Flight::new(self.sky, self.witness)
    }
    pub fn course(self) -> Option<usize> {
        MISSIONS.iter().position(|m| *m == self)
    }
    /// A hint towards one valid route. The win test is still based only on
    /// the final phase-space distance, so alternative solutions also work.
    pub(crate) fn nudge(self, dial: Dial) -> (u8, &'static str) {
        let d = self.witness;
        if d.turn != dial.turn {
            (
                2,
                if d.turn > dial.turn {
                    "朝正 W 多转一点"
                } else {
                    "朝负 W 多转一点"
                },
            )
        } else if d.thrust != dial.thrust {
            (
                1,
                if d.thrust > dial.thrust {
                    "穿越时再快一点"
                } else {
                    "穿越时再慢一点"
                },
            )
        } else if d.index > dial.index {
            (0, "再晚几拍穿越 · 向右调")
        } else if d.index < dial.index {
            (0, "再早几拍穿越 · 向左调")
        } else {
            (0, "已找到原航路")
        }
    }
}

/// The last four distinct, locally flown charts. Order is independent of
/// wall-clock time and no outside document gets to write one by itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Folio(pub Vec<Card>);
impl Folio {
    pub const SLOT: &'static str = "charts";
    pub const MAX: usize = 4;
    pub fn read(data: &[u8]) -> Option<Self> {
        if data.len() > 96 {
            return None;
        }
        let (fmt, cards) = <(u16, Vec<Card>)>::from_bytes(data).ok()?;
        if fmt != FORMAT
            || cards.is_empty()
            || cards.len() > Self::MAX
            || cards
                .iter()
                .enumerate()
                .any(|(i, c)| !c.sky.permits(c.witness) || cards[..i].contains(c))
        {
            return None;
        }
        let folio = Self(cards);
        (folio.store() == data).then_some(folio)
    }
    pub fn store(&self) -> Vec<u8> {
        (FORMAT, self.0.clone()).to_bytes()
    }
    pub fn retain(&mut self, goal: Goal) {
        self.0.retain(|c| *c != goal.card);
        self.0.insert(0, goal.card);
        self.0.truncate(Self::MAX);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub pos: V4,
    pub vel: V4,
}
impl State {
    pub fn read(w: &World) -> Option<Self> {
        let b = w
            .now()
            .bodies
            .iter()
            .find(|b| b.kind == BodyKind::Ice && b.mass == CARGO_MASS)?;
        Some(Self {
            pos: b.pos,
            vel: b.vel,
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub state: State,
    pub tick: u64,
    pub line: usize,
}
#[derive(Clone, Copy, Debug)]
pub struct Goal {
    pub card: Card,
    pub target: State,
    pub digest: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct Error {
    pub range: f64,
    pub speed: f64,
    pub ratio: f64,
}
impl Error {
    pub fn arrived(self) -> bool {
        self.ratio <= 1.
    }
}
impl Goal {
    pub fn miss(self, q: State) -> Error {
        let range = (self.target.pos - q.pos).len();
        let speed = (self.target.vel - q.vel).len();
        let (r, v) = self.card.sky.tolerance();
        Error {
            range,
            speed,
            ratio: (range / r).max(speed / v),
        }
    }
    pub fn needs_w(self) -> bool {
        let (r, v) = self.card.sky.tolerance();
        self.target.pos.w.abs() > r || self.target.vel.w.abs() > v
    }
}

/// The histories include zero-time turns, e.g. the removal and arrival of
/// cargo. The displayed clock counts only ordinary fixed steps.
pub struct Flight {
    pub world: World,
    pub sky: Sky,
    pub dial: Dial,
    pub route: Vec<Sample>,
    pub impulse: f64,
    shown: u16,
}
impl Flight {
    pub fn new(sky: Sky, dial: Dial) -> Option<Self> {
        sky.permits(dial).then_some(())?;
        let world = sky.configure(0)?;
        let state = State::read(&world)?;
        let mut route = Vec::with_capacity(usize::from(LENGTH) + 1);
        route.push(Sample {
            state,
            tick: world.tick(),
            line: 0,
        });
        Some(Self {
            world,
            sky,
            dial,
            route,
            impulse: 0.,
            shown: 0,
        })
    }
    pub fn time(&self) -> u16 {
        self.shown
    }
    pub fn end(&self) -> u16 {
        self.route.len() as u16 - 1
    }
    pub fn sample(&self) -> Sample {
        self.route[self.shown as usize]
    }
    pub fn last(&self) -> Sample {
        *self.route.last().expect("initial orbit")
    }
    pub fn digest(&self) -> u64 {
        self.world.now().hash()
    }
    fn transfer(&mut self) -> Option<()> {
        let w = &mut self.world;
        let id = w.now().bodies.iter().find(|b| b.kind == BodyKind::Ice)?.id;
        let before = State::read(w)?;
        w.send(&[id]).then_some(())?;
        w.enter(1);
        if State::read(w)? != before || w.ghost()?.bodies.iter().any(|b| b.kind == BodyKind::Ice) {
            return None;
        }
        let id = w.now().bodies.iter().find(|b| b.kind == BodyKind::Ice)?.id;
        let (s, c) = m::sincos(f64::from(self.dial.degrees()) * m::PI / 180.);
        // +W and the incident unit tangent span an orthonormal plane
        // because the departure universe only has three spatial axes.
        let velocity = (before.vel * c + V4::W * (s * before.vel.len())) * self.dial.factor();
        self.impulse = (velocity - before.vel).len();
        w.many.lines[0].time.step(Turn::default());
        w.many.lines[1]
            .time
            .step(Turn::of(Cmd::Launch { id, vel: velocity }));
        Some(())
    }
    fn step(&mut self) -> Option<()> {
        let turn = Turn {
            matter: Input {
                dt: STEP,
                cmds: vec![],
            },
            ..Default::default()
        };
        for line in &mut self.world.many.lines {
            line.time.step(turn.clone());
        }
        self.shown += 1;
        if self.shown == self.dial.gate() {
            self.transfer()?;
        }
        let state = State::read(&self.world)?;
        if !state.pos.is_finite() || !state.vel.is_finite() {
            return None;
        }
        self.route.push(Sample {
            state,
            tick: self.world.tick(),
            line: self.world.many.active,
        });
        Some(())
    }
    /// Adds at most `budget` *simulated* steps. Exactly the same method is
    /// used for the trajectory preview and a running attempt.
    pub fn advance(&mut self, budget: u16) -> Option<bool> {
        if self.end() != self.shown {
            self.seek(self.end());
        }
        for _ in 0..budget.min(LENGTH - self.shown) {
            let valid = self.end();
            if self.step().is_none() {
                // A collision can consume the ice world. Never leave the
                // UI indexing a sample that did not land in the log.
                self.seek(valid);
                return None;
            }
        }
        Some(self.shown == LENGTH)
    }
    pub fn complete(mut self) -> Option<Self> {
        self.advance(LENGTH)?;
        Some(self)
    }
    pub fn seek(&mut self, t: u16) {
        let t = t.min(self.end());
        let sample = self.route[usize::from(t)];
        for line in &mut self.world.many.lines {
            line.time.seek(sample.tick);
        }
        self.world.many.active = sample.line;
        self.world.twin = Some(1 - sample.line);
        self.shown = t;
    }
    /// Only a flight that actually reached the final instant can become
    /// the destination of a new puzzle.
    pub fn goal(&self) -> Option<Goal> {
        if self.end() != LENGTH || self.shown != LENGTH {
            return None;
        }
        Some(Goal {
            card: Card {
                sky: self.sky,
                witness: self.dial,
            },
            target: self.last().state,
            digest: self.digest(),
        })
    }
    pub fn result(&self, goal: Goal) -> Option<Error> {
        if self.sky != goal.card.sky || self.end() != LENGTH || self.shown != LENGTH {
            return None;
        }
        Some(goal.miss(self.last().state))
    }
}

#[cfg(test)]
mod tests;
