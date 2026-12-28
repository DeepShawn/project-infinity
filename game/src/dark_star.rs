//! Inverse astrometry. The observer gets integer plates, never a body id or
//! an answer key. Launches made in the past use the ordinary sandbox input log.
use crate::sandbox::{World, realm::Turn, scenes};
use inf_core::{V4, v4};
use inf_physics::{
    cosmos::{Body, BodyKind, Cmd, Collide, Cosmos, Input, Laws},
    force::Force,
};
use inf_spacetime::World as _;

pub const DAYS: usize = 60;
pub const PULSE_DAY: usize = 16;
pub const GRID: f64 = 0.2;
pub const SCALE: f64 = 512.;
pub const MASSES: [f64; 5] = [1., 1.5, 2., 2.5, 3.];
const OFFSET: f64 = 0.8;
const DT: f64 = 1. / 365.25;
const KICK: f64 = 5.2;
const EPS: f64 = 0.012;

// x, z, vx, vz, mass. The initial state of the luminous bodies is public.
// The positive Y axis points towards the observer.
const BRIGHT: [(f64, f64, f64, f64, f64); 3] = [
    (-2.20, -1.15, 3.4, -5.3, 0.18),
    (2.05, -1.12, 3.0, 5.0, 0.25),
    (0.17, 2.21, -6.2, -0.5, 0.12),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Plane,
    Spectrum,
    Fourth,
}
impl Stage {
    pub const ALL: [Self; 3] = [Self::Plane, Self::Spectrum, Self::Fourth];
    pub fn initial(self) -> Guess {
        Guess {
            x: 0,
            z: 0,
            mass: 2,
            side: if self == Self::Plane { 0 } else { 1 },
        }
    }
    fn laws(self) -> Laws {
        Laws {
            dim: if self == Self::Fourth { 4 } else { 3 },
            force: Force::Power(if self == Self::Fourth { 3. } else { 2. }),
            collide: Collide::Pass,
            softening: EPS,
            relativity: false,
            ..Laws::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guess {
    pub x: i8,
    pub z: i8,
    pub mass: u8,
    pub side: i8,
}
impl Guess {
    pub fn valid(self, stage: Stage) -> bool {
        (-4..=4).contains(&self.x)
            && (-4..=4).contains(&self.z)
            && if stage == Stage::Plane {
                self.mass == 2 && self.side == 0
            } else {
                usize::from(self.mass) < MASSES.len() && matches!(self.side, -1 | 1)
            }
    }
    pub fn mirror(self) -> Self {
        Self {
            side: self.side.saturating_neg(),
            ..self
        }
    }
    pub fn position(self, stage: Stage) -> V4 {
        let side = OFFSET * f64::from(self.side);
        v4(
            f64::from(self.x) * GRID,
            if stage == Stage::Spectrum { side } else { 0. },
            f64::from(self.z) * GRID,
            if stage == Stage::Fourth { side } else { 0. },
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instrument {
    Camera,
    Spectrograph,
    // Index of the luminous body to push on day 16, numbered from zero.
    PushY(u8),
    PushW(u8),
}
impl Instrument {
    pub fn valid(self, stage: Stage) -> bool {
        match self {
            Self::Camera => true,
            Self::Spectrograph => stage == Stage::Spectrum,
            Self::PushY(i) | Self::PushW(i) => i < 3 && stage == Stage::Fourth,
        }
    }
    fn input(self, day: usize, c: &Cosmos) -> Input {
        let mut cmds = vec![];
        if day == PULSE_DAY {
            let delta = match self {
                Self::PushY(i) => Some((i, V4::Y)),
                Self::PushW(i) => Some((i, V4::W)),
                _ => None,
            };
            if let Some((i, axis)) = delta {
                let b = &c.bodies[usize::from(i)];
                cmds.push(Cmd::Launch {
                    id: b.id,
                    vel: b.vel + axis * KICK,
                });
            }
        }
        Input { dt: DT, cmds }
    }
}

fn stars() -> Vec<Body> {
    BRIGHT
        .iter()
        .enumerate()
        .map(|(i, &(x, z, u, v, m))| {
            let mut star = Body::new(BodyKind::Star, m, 10.).at(v4(x, 0., z, 0.), v4(u, 0., v, 0.));
            star.look = 0xd45c + i as u32;
            star
        })
        .collect()
}
fn setup(stage: Stage, k: Guess) -> Input {
    let mut bodies = stars();
    let laws = stage.laws();
    let mut hidden =
        Body::new(BodyKind::Hole, MASSES[usize::from(k.mass)], 1.).at(k.position(stage), V4::ZERO);
    // The command is kept too. Supply the same finite radius that Cosmos
    // computes on insertion so both the log and the snapshot can be opened.
    hidden.radius = laws.schwarzschild(hidden.mass);
    bodies.push(hidden);
    Input {
        dt: 0.,
        cmds: vec![Cmd::Laws(laws), Cmd::Many(bodies)],
    }
}

/// Only the three luminous sources are measured, at six epochs on one
/// orthographic detector. Spectral shifts use first order v/c, in 1/10000.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub xy: [i16; 2],
    pub redshift: i16,
}
pub type Plate = [[Reading; 3]; 6];
pub(crate) fn detector(pos: V4) -> [i16; 2] {
    [pos.x, pos.z].map(|x| (x * SCALE).round() as i16)
}
fn read(c: &Cosmos, instrument: Instrument) -> [Reading; 3] {
    std::array::from_fn(|i| {
        let b = &c.bodies[i];
        Reading {
            xy: detector(b.pos),
            redshift: if instrument == Instrument::Spectrograph {
                (-b.vel.y * 10000. / c.laws.light()).round() as i16
            } else {
                0
            },
        }
    })
}

/// Positions are for tracing a hypothesis or exporting it after the test.
/// They are discarded before scoring an observer's guess.
#[derive(Clone)]
pub struct Flight {
    pub plate: Plate,
    pub path: Box<[[V4; 4]; DAYS + 1]>,
}
impl Flight {
    pub fn trace(stage: Stage, k: Guess, instrument: Instrument) -> Option<Self> {
        if !k.valid(stage) || !instrument.valid(stage) {
            return None;
        }
        let mut c = Cosmos::new(0);
        c.tick(&setup(stage, k));
        let mut plate = Plate::default();
        let mut path = Box::new([[V4::ZERO; 4]; DAYS + 1]);
        for (day, points) in path.iter_mut().enumerate() {
            if day > 0 {
                c.tick(&instrument.input(day - 1, &c));
                if day % 10 == 0 {
                    plate[day / 10 - 1] = read(&c, instrument);
                }
            }
            *points = std::array::from_fn(|i| c.bodies[i].pos);
        }
        Some(Self { plate, path })
    }
}

/// Carry the actual initial conditions and each daily command into the
/// sandbox. The reference history never gets the impulse. A player can
/// rewind to the last common position, branch and make a different choice.
pub fn sandbox(stage: Stage, k: Guess, instrument: Instrument, tier: usize) -> Option<World> {
    if !k.valid(stage) || !instrument.valid(stage) {
        return None;
    }
    let mut w = World::new(scenes::Recipe::new(scenes::find("void")?, 0, 0), tier);
    w.lever = 0.;
    w.rate = 0.04;
    w.many.cur_mut().step(Turn {
        matter: setup(stage, k),
        ..Turn::default()
    });
    for day in 0..DAYS {
        if day == PULSE_DAY && matches!(instrument, Instrument::PushY(_) | Instrument::PushW(_)) {
            let other = w.many.fork()?;
            w.twin = Some(other);
        }
        for (index, line) in w.many.lines.iter_mut().enumerate() {
            let action = if index == 0 {
                instrument
            } else {
                Instrument::Camera
            };
            let matter = action.input(day, &line.time.now.cosmos);
            line.time.step(Turn {
                matter,
                ..Turn::default()
            });
        }
    }
    Some(w)
}

/// Evidence carried over from a single experiment. These are the only
/// values that scoring can see. Keeping an unaffected exposure alongside
/// a new one requires a proposed mass to explain BOTH histories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub stage: Stage,
    pub instrument: Instrument,
    pub before: Plate,
    pub after: Plate,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Difference {
    pub pixels: u16,
    pub spectrum: u16,
    pub energy: u64,
}
impl Difference {
    fn between(a: &Plate, b: &Plate) -> Self {
        let mut pixels = 0;
        let mut spectrum = 0;
        let mut energy = 0;
        for (left, right) in a.iter().flatten().zip(b.iter().flatten()) {
            for (x, y) in left.xy.into_iter().zip(right.xy) {
                let d = x.abs_diff(y);
                pixels = pixels.max(d);
                energy += u64::from(d).pow(2);
            }
            let dz = left.redshift.abs_diff(right.redshift);
            spectrum = spectrum.max(dz);
            energy += u64::from(dz).pow(2);
        }
        Difference {
            pixels,
            spectrum,
            energy,
        }
    }
}
pub struct Measurement {
    stage: Stage,
    pub mirror: Plate,
    pub old: Flight,
    pub trial: Flight,
    pub passive: Difference,
    pub residual: Difference,
    pub separation: Difference,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Track,
    Ambiguous,
    OtherSide,
    Resolved,
}
impl Measurement {
    pub fn verdict(&self) -> Verdict {
        let stage = self.stage;
        if self.passive.energy != 0 {
            return Verdict::Track;
        }
        if (stage == Stage::Spectrum && self.separation.spectrum < 2)
            || (stage == Stage::Fourth && self.separation.pixels < 2)
        {
            return Verdict::Ambiguous;
        }
        if self.residual.energy != 0 {
            Verdict::OtherSide
        } else {
            Verdict::Resolved
        }
    }
}
impl Evidence {
    pub fn record(stage: Stage, k: Guess, instrument: Instrument) -> Option<Self> {
        let before = Flight::trace(stage, k, Instrument::Camera)?.plate;
        let after = if instrument == Instrument::Camera {
            before
        } else {
            Flight::trace(stage, k, instrument)?.plate
        };
        Some(Self {
            stage,
            instrument,
            before,
            after,
        })
    }
    pub fn measure(&self, k: Guess) -> Option<Measurement> {
        let old = Flight::trace(self.stage, k, Instrument::Camera)?;
        let trial = if self.instrument == Instrument::Camera {
            old.clone()
        } else {
            Flight::trace(self.stage, k, self.instrument)?
        };
        let mirror = if self.instrument == Instrument::Camera {
            trial.plate
        } else {
            Flight::trace(self.stage, k.mirror(), self.instrument)?.plate
        };
        let separation = Difference::between(&trial.plate, &mirror);
        Some(Measurement {
            stage: self.stage,
            mirror,
            passive: Difference::between(&old.plate, &self.before),
            residual: Difference::between(&trial.plate, &self.after),
            separation,
            old,
            trial,
        })
    }
}

/// Compare the bends of the three arcs separately. Using just the sum of
/// squared pixel errors can trap the player at a wrong cell even when the
/// photograph has a unique explanation. This hint never decides success.
pub struct Scale(Plate);
#[derive(Debug, Clone, Copy)]
pub struct Bend([[f64; 13]; 3]);
impl Scale {
    pub fn new(stage: Stage) -> Self {
        let mut c = Cosmos::new(0);
        c.tick(&Input {
            dt: 0.,
            cmds: vec![Cmd::Laws(stage.laws()), Cmd::Many(stars())],
        });
        let mut plate = Plate::default();
        for epoch in &mut plate {
            for _ in 0..10 {
                c.advance(DT, None)
            }
            *epoch = read(&c, Instrument::Camera);
        }
        Self(plate)
    }
    pub fn free(&self) -> &Plate {
        &self.0
    }
    pub fn bend(&self, plate: &Plate) -> Bend {
        Bend(std::array::from_fn(|i| {
            let mut arc = [0.; 13];
            for (j, (frame, base)) in plate.iter().zip(&self.0).enumerate() {
                for axis in 0..2 {
                    arc[j * 2 + axis] = f64::from(frame[i].xy[axis]) - f64::from(base[i].xy[axis]);
                }
            }
            let length = arc.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.);
            for x in &mut arc[..12] {
                *x /= length;
            }
            arc[12] = 0.5 * inf_core::m::ln(length);
            arc
        }))
    }
}
impl Bend {
    pub fn distance(&self, other: &Self) -> u16 {
        let e = self
            .0
            .iter()
            .flatten()
            .zip(other.0.iter().flatten())
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f64>();
        (100. * e.sqrt()).round() as u16
    }
}

mod notebook;
pub use notebook::{Attempt, Balance, Detail, Log, SLOT, Step};
#[cfg(test)]
mod tests;
