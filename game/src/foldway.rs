//! A scale-changing walk round a closed route. The two directions of
//! every individual portal are inverses, but the pair of streets have
//! different scales. A full lap need not be an isometry.
use crate::{fix::Pair, level::*};
use inf_core::{M4, V4, m};
use inf_life::{
    folk::{History, STEP},
    town::{House, Town},
};

pub const RATIO: f64 = 1.25;
pub const LETTER: f64 = 12.;
pub const LOAD: [f64; 3] = [18., 33., 67.];

/// Kept with the receiver, without retaining an entire history.
pub struct Crossings {
    pub cities: [Town; 2],
    pub metres: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub names: [String; 2],
    pub homes: [usize; 2],
    pub km: u32,
    pub limit: u16,
}

impl Crossings {
    pub fn at(p: &Pair, h: &History) -> Option<Self> {
        let at = |v: usize| {
            let visit = p.cities[v];
            Town::at(h, visit.city, visit.decade as f64 * STEP)
        };
        let angle = m::acos(p.directions[0].dot(p.directions[1]).clamp(-1., 1.));
        Some(Self {
            cities: [at(0)?, at(1)?],
            metres: angle * p.radius,
        })
    }

    /// The first street belongs to the other city. Return the seal to
    /// the square that sent the call, even when a guest swapped sources.
    pub fn bridge(&self, p: &Pair, home: usize) -> Option<(Level, Route)> {
        if home > 1 {
            return None;
        }
        let min = *LOAD.get(p.site)?;
        let order = [1 - home, home];
        let r = Route {
            names: order.map(|i| p.names[i].clone()),
            homes: order.map(|i| self.cities[i].homes),
            km: (self.metres / 1000.).round() as u32,
            limit: min as u16,
        };
        let mut l = Level::new("折返增重");
        l.places[0].mood = Mood::Dawn;
        l.space(V4::Y, Mood::Night);
        l.intro = format!(
            "从{}寄往{}，相隔 {} 千米。\n带着方印穿过拱门，压住夜城的秤。",
            r.names[0], r.names[1], r.km
        );
        for (i, city) in order.into_iter().enumerate() {
            let s = i as u16;
            skyline(&mut l, s, &self.cities[city]);
            street(&mut l, s);
        }
        for (i, (s, z, q)) in [(0, -6., 1.), (1, 6., RATIO), (1, -6., 1.), (0, 6., 1.)]
            .into_iter()
            .enumerate()
        {
            let g = l.gate(
                s,
                at(0., 0., z),
                if z < 0. { V4::Z } else { -V4::Z },
                4.5 * q,
                4.4 * q,
                (i / 2) as u8,
                false,
            );
            l.frame(g);
        }
        l.link(0, 1);
        l.link(2, 3);
        l.thing(0, at(0., 0.36, 1.), V4::splat(0.35), Form::Cube, LETTER, 0);
        l.start.pos = at(0., 0., 3.35);
        let pan = l.plate(1, at(0., 0., 0.), 1.9, 0);
        pan.things = true;
        pan.keep = true;
        pan.needs = min;
        l.goal = Goal {
            space: 1,
            pos: at(0., 1., -3.3),
            reach: 1.4,
            logic: Logic::all(1),
        };
        l.note(
            0,
            at(0., 0.5, 1.),
            3.2,
            "点方印拿起。向前走过第一道门，别放手。",
        );
        l.note(
            1,
            at(0., 0.7, 0.),
            3.4,
            "还不够重？沿原方向走，绕一圈再来。",
        );
        l.fault().is_none().then_some((l, r))
    }
}

fn street(l: &mut Level, s: u16) {
    use Stuff::*;
    let floor = if s == 0 { Ivory } else { Ink };
    l.block(s, (-45., -1.45, -45.), (45., -1., 45.), Ink);
    l.block(s, (-6., -1., -7.), (6., 0., 7.), floor);
    for a in [-1., 1.] {
        let x = 5.4 * a;
        let z = 6.5 * a;
        // Short side walls leave the skyline visible through the arches.
        l.block(s, (x - 0.4, 0., -7.), (x + 0.4, 1.32, 7.), Ink);
        l.block(s, (-5., 0., z - 0.5), (5., 1.32, z + 0.5), Ink);
        for k in -2..=2 {
            let b = k as f64 * 2.6;
            l.block(
                s,
                (x - 0.22, 1.32, b - 0.22),
                (x + 0.22, 1.85, b + 0.22),
                Brass,
            );
            l.block(
                s,
                (x - 0.14, 1.85, b - 0.14),
                (x + 0.14, 2.12, b + 0.14),
                Light,
            );
        }
        let t = a * 2.1;
        // Shallow inlay with a bevel-free top. Do not put obstacles in
        // the strip on which the load has to come to rest.
        l.block(s, (t - 0.033, -0.08, -6.), (t + 0.033, 0.006, 6.), Brass);
    }
}

/// A small architectural cut-out of the same town at this date. Use
/// the original footprints and orientations, not the order houses
/// happen to be drawn in on the large planetary renderer.
fn skyline(l: &mut Level, s: u16, town: &Town) {
    let mut rows = town
        .plots
        .iter()
        .skip(1)
        .filter(|p| {
            let d = p.bounds();
            let radius = (d.x * d.x + d.z * d.z).sqrt();
            p.house != House::Lamp && p.at.x.abs().max(p.at.z.abs()) - radius > 7.8
        })
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| a.at.len2().total_cmp(&b.at.len2()));
    for (i, p) in rows.into_iter().take(36).enumerate() {
        let d = p.bounds();
        let u = p.turn.rot(inf_core::V3::X);
        let v = p.turn.rot(inf_core::V3::Z);
        let rot = M4 {
            c: [at(u.x, u.y, u.z), V4::Y, at(v.x, v.y, v.z), V4::W],
        };
        let x = p.at.x;
        let z = p.at.z;
        let h = d.y - 1.;
        let kind = match p.house {
            House::Ruin => Stuff::Ink,
            House::Hall | House::Shrine => Stuff::Brass,
            House::Spire | House::Block => Stuff::Glass,
            _ if p.tint[1] > p.tint[0] => Stuff::Moss,
            _ => Stuff::Ivory,
        };
        l.block(s, (x - d.x, -1., z - d.z), (x + d.x, h, z + d.z), kind)
            .rot = Some(rot);
        if i < 16 && h > 1.4 && p.house != House::Ruin {
            let w = (d.x - 0.05).max(0.1);
            let r = (d.z - 0.05).max(0.1);
            l.block(
                s,
                (x - w, h, z - r),
                (x + w, h + 0.14, z + r),
                if s == 1 { Stuff::Light } else { Stuff::Brass },
            )
            .rot = Some(rot);
        }
    }
}

/// Straight ahead is a touch alternative to the analogue stick. Test
/// at 60 Hz, before each physics tick. No positional or velocity writes.
/// Stop on *every* pass, including the ones that are still too light.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Stride {
    #[default]
    Off,
    Walking,
    Braking,
    Leaving,
}

use crate::chamber::{Chamber, Target, tap_at};

impl Stride {
    pub fn over(c: &Chamber, radius: f64) -> bool {
        let Some(a) = c.me() else { return false };
        let Some(b) = a.held.and_then(|id| c.body(id)) else {
            return false;
        };
        a.space == 1 && b.space == 1 && b.pos.x.abs() <= radius && b.pos.z.abs() <= radius
    }

    /// A new press near the pan lets a light seal continue round.
    /// Keep the wider release zone separate from the braking zone.
    pub fn press(&mut self, c: &Chamber, held: bool) {
        if !held {
            *self = Self::Off;
        } else if *self == Self::Off {
            *self = if Self::over(c, 1.1) {
                Self::Leaving
            } else {
                Self::Walking
            };
        }
    }
    pub fn next_input(&mut self, c: &Chamber, manual: [i8; 2]) -> [i8; 2] {
        if *self == Self::Off || manual != [0, 0] {
            return manual;
        }
        if *self == Self::Leaving && !Self::over(c, 1.65) {
            *self = Self::Walking;
        }
        if *self == Self::Walking && Self::over(c, 0.65) {
            *self = Self::Braking;
        }
        if *self == Self::Braking {
            [0, 0]
        } else {
            [0, 127]
        }
    }
    /// The small-screen alternative to tapping a foreshortened cube.
    /// Require the standard interactive ray to hit the actual seal.
    pub fn reach(c: &Chamber) -> Option<[i16; 2]> {
        let a = c.me()?;
        let b = c.bodies.first()?;
        if a.held.is_some() || a.space != b.space {
            return None;
        }
        let tap = tap_at(a, b.pos)?;
        matches!(c.target(a, Chamber::aim(a,tap)), Some(Target::Thing(id)) if id==b.id)
            .then_some(tap)
    }
}

#[cfg(test)]
mod tests;

mod measure;
pub use measure::{Sample, measure};
