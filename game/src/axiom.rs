//! A conjecture is about a finite family of actual three-body systems.
//! A reply names initial conditions, never a trajectory or a verdict.
use crate::sandbox::{
    World,
    scenes::{Recipe, find},
};
use inf_core::V4;
use inf_physics::cosmos::{Cmd, Collide, Cosmos};

pub mod board;
pub mod book;
pub mod rule;

pub const WIDTH: usize = 7;
pub const WORLDS: usize = WIDTH * WIDTH;
pub const TICKS: usize = 240;
pub const DT: f64 = 1. / 240.;
const SEED: u64 = 0x8358_3658;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point(u8);

impl Point {
    pub const CENTER: Self = Self(24);
    pub fn new(i: usize) -> Option<Self> {
        (i < WORLDS).then_some(Self(i as u8))
    }
    pub fn index(self) -> usize {
        self.0 as usize
    }
    pub fn gravity(self) -> u16 {
        88 + 4 * (self.0 as u16 % 7)
    }
    pub fn speed(self) -> u16 {
        94 + 2 * (self.0 as u16 / 7)
    }
    pub fn shift(self, axis: usize, by: i32) -> Self {
        let mut v = [self.0 as i32 % 7, self.0 as i32 / 7];
        if let Some(k) = v.get_mut(axis) {
            *k = k.saturating_add(by).clamp(0, 6)
        }
        Self((v[0] + 7 * v[1]) as u8)
    }
    pub fn initial(self, tier: usize) -> World {
        // Use sandbox inputs, including its treatment of clock changes.
        // The guest can always rewind back across these same commands.
        let r = Recipe::new(find("eight").expect("three-body recipe"), SEED, 0);
        let mut w = World::new(r, tier);
        let mut l = w.now().laws.clone();
        l.g = f64::from(self.gravity()) / 100.;
        l.collide = Collide::Merge;
        w.set_laws(l);
        let k = f64::from(self.speed()) / 100.;
        for i in 0..3 {
            let b = &w.now().bodies[i];
            w.act(Cmd::Launch {
                id: b.id,
                vel: b.vel * k,
            });
        }
        w
    }
}

/// Distances are milli-AU rounded only at the boundary of the experiment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    pub peak: u32,
    pub closest: u32,
    pub outer: u32,
    pub stars: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub ids: [u32; 3],
    pub p: [V4; 3],
    pub count: usize,
}
impl Sample {
    fn from(c: &Cosmos) -> Self {
        let mut s = Self {
            ids: [0; 3],
            p: [V4::ZERO; 3],
            count: c.bodies.len(),
        };
        for (i, b) in c.bodies.iter().enumerate() {
            s.ids[i] = b.id;
            s.p[i] = b.pos;
        }
        s
    }
    pub fn points(&self) -> impl Iterator<Item = (u32, V4)> + '_ {
        (0..self.count).map(|i| (self.ids[i], self.p[i]))
    }
    pub fn at(&self, id: u32) -> Option<V4> {
        self.points().find(|(k, _)| *k == id).map(|(_, p)| p)
    }
    fn outer(&self) -> f64 {
        self.points().map(|(_, p)| p.len()).fold(0., f64::max)
    }
}

pub struct Flight {
    pub point: Point,
    world: Cosmos,
    pub samples: Vec<Sample>,
    peak: f64,
    approach: f64,
}

impl Flight {
    pub fn begin(point: Point) -> Self {
        let world = point.initial(0).now().clone();
        let mut f = Self {
            point,
            world,
            samples: Vec::with_capacity(TICKS + 1),
            peak: 0.,
            approach: f64::INFINITY,
        };
        f.sample();
        f
    }
    fn sample(&mut self) {
        let s = Sample::from(&self.world);
        self.peak = self.peak.max(s.outer());
        for i in 0..s.count {
            for j in 0..i {
                self.approach = self.approach.min((s.p[i] - s.p[j]).len());
            }
        }
        self.samples.push(s);
    }
    pub fn tick(&self) -> usize {
        self.samples.len() - 1
    }
    pub fn advance(&mut self, budget: usize) -> Option<Facts> {
        for _ in 0..budget.min(TICKS - self.tick()) {
            self.world.advance(DT, None);
            self.sample();
        }
        self.facts()
    }
    pub fn facts(&self) -> Option<Facts> {
        if self.tick() != TICKS {
            return None;
        }
        let milli = |d: f64| (1000. * d).round() as u32;
        let s = self.samples.last()?;
        Some(Facts {
            peak: milli(self.peak),
            closest: milli(self.approach),
            outer: milli(s.outer()),
            stars: s.count as u8,
        })
    }
}

#[cfg(test)]
mod tests;
