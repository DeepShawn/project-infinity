//! The town one can walk through at the dot on the globe.
//!
//! There is no second simulation to save. Each plot has a place and a builder of its own,
//! independent of the year. The local census, crafts and events decide what stands on it.
//! All distances are in metres in the town's tangent plane, with Y pointing up.

pub mod houses;
pub mod record;
pub mod walkers;

use crate::folk::{History, Kind, STEP, of};
use inf_core::{Quat, Rng, V3, hash, m, v3};

/// The centre of the first row, the space between rows and the level ground they fit on.
/// The paths lie between the rows. Four avenues run out from the square.
pub const FIRST: f64 = 18.0;
pub const PITCH: f64 = 13.0;
pub const SITE: f64 = 136.0;
const ROWS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum House {
    Fire,
    Well,
    Stele,
    Shrine,
    Orrery,
    Hut,
    Farm,
    Shop,
    Hall,
    Kiln,
    Mill,
    Block,
    Spire,
    Ruin,
    Lamp,
}

impl House {
    pub const ALL: [Self; 15] = [
        Self::Fire,
        Self::Well,
        Self::Stele,
        Self::Shrine,
        Self::Orrery,
        Self::Hut,
        Self::Farm,
        Self::Shop,
        Self::Hall,
        Self::Kiln,
        Self::Mill,
        Self::Block,
        Self::Spire,
        Self::Ruin,
        Self::Lamp,
    ];

    /// Half widths and full height of the solid part of the building, excluding eaves.
    pub fn bounds(self) -> V3 {
        match self {
            Self::Fire => v3(1.10, 1.35, 1.10),
            Self::Well => v3(1.52, 3.55, 1.25),
            Self::Stele => v3(1.65, 5.5, 1.65),
            Self::Shrine => v3(2.1, 11.3, 2.1),
            Self::Orrery => v3(2.25, 6.8, 2.25),
            Self::Hut => v3(2.65, 4.2, 2.65),
            Self::Farm => v3(3.10, 4.65, 2.65),
            Self::Shop => v3(3.05, 5.2, 3.0),
            Self::Hall => v3(3.25, 8.6, 2.9),
            Self::Kiln => v3(3.0, 7.8, 2.6),
            Self::Mill => v3(3.2, 12.5, 2.9),
            Self::Block => v3(3.4, 14.0, 3.2),
            Self::Spire => v3(3.1, 33.0, 3.1),
            Self::Ruin => v3(3.0, 2.7, 2.5),
            Self::Lamp => v3(0.22, 4.1, 0.22),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    pub house: House,
    pub at: V3,
    pub turn: Quat,
    pub scale: V3,
    pub tint: [u8; 3],
    /// Light behind windows, or in a street lamp.
    pub light: f64,
}

impl Plot {
    pub fn bounds(&self) -> V3 {
        self.house.bounds().mul_v(self.scale)
    }

    /// Distance to the first wall along a ray. A building can hide another building or a passer-by.
    pub fn hit(&self, from: V3, ray: V3) -> Option<f64> {
        let (p, d, b) = (self.turn.conj().rot(from - self.at).arr(), self.turn.conj().rot(ray).arr(), self.bounds().arr());
        let (mut near, mut far) = (0.0f64, f64::MAX);
        for i in 0..3 {
            let lo = if i == 1 { 0.0 } else { -b[i] };
            if d[i].abs() < 1e-12 {
                if p[i] < lo || p[i] > b[i] {
                    return None;
                }
            } else {
                let (x, y) = ((lo - p[i]) / d[i], (b[i] - p[i]) / d[i]);
                near = near.max(x.min(y));
                far = far.min(x.max(y));
            }
        }
        (far >= near).then_some(near)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Town {
    pub seed: u64,
    /// Thousands in the whole region. Only its centre is drawn.
    pub population: f64,
    pub age: usize,
    pub ruler: u16,
    pub know: u32,
    /// The most recent local monument and sign up to this point in time.
    pub wonder: Option<(u16, bool)>,
    pub sign: Option<(u16, u8)>,
    /// First settlement, and when habitation last ceased, in steps.
    pub first: Option<u16>,
    pub deserted: Option<u16>,
    pub radius: f64,
    pub homes: usize,
    pub ruins: usize,
    /// The centrepiece always comes first, then houses, then street furniture.
    pub plots: Vec<Plot>,
}

fn dwellings(population: f64) -> usize {
    if population <= 0.0 { 0 } else { (4.0 + 6.3 * m::sqrt(population)).round() as usize }
}

/// The same direction for every epoch of this place.
pub fn orientation(up: V3, seed: u64) -> Quat {
    let x = up.any_perp();
    Quat::from_basis(x, up, x.cross(up)) * Quat::axis_angle(V3::Y, m::TAU * (seed % 997) as f64 / 997.0)
}

impl Town {
    /// Sample at the beginning of a decade, exactly like the chronicle. In particular, the
    /// first homes must not arrive by interpolation before the first settlers.
    pub fn at(h: &History, i: usize, year: f64) -> Option<Self> {
        let p = h.places.get(i)?;
        let step = History::step(year);
        let year = step as f64 * STEP;
        let population = h.folk(i, year);
        let mut town = Self {
            seed: p.seed,
            population,
            age: h.age(i, year),
            ruler: h.ruler(i, year),
            know: h.know(i, year),
            wonder: None,
            sign: None,
            first: None,
            deserted: None,
            radius: 0.0,
            homes: 0,
            ruins: 0,
            plots: vec![],
        };
        let mut stood = 0.0f64;
        let mut last = 0;
        for t in 0..=step {
            let n = h.folk(i, t as f64 * STEP);
            if n > 0.0 {
                town.first.get_or_insert(t as u16);
                last = t;
                // A deserted quarter crumbles gradually. A few foundations endure.
                let lost = (step - t) as f64;
                stood = stood.max(dwellings(n) as f64 * (1.0 / (1.0 + lost * 0.012)));
            }
        }
        if town.first.is_none() {
            return Some(town);
        }
        if population == 0.0 {
            town.deserted = Some((last + 1) as u16)
        }
        for e in h.events.iter().filter(|e| e.place as usize == i && e.step as usize <= step) {
            match e.kind {
                Kind::Wonder => town.wonder = Some((e.step, e.b == 1)),
                Kind::Sign => town.sign = Some((e.step, e.a as u8)),
                _ => {}
            }
        }
        town.build(stood.round().max(2.0) as usize, p.wet, h.hue(town.ruler));
        Some(town)
    }

    pub fn has(&self, craft: u8) -> bool {
        self.know & (1 << craft) != 0
    }

    fn build(&mut self, peak: usize, wet: f64, hue: f64) {
        use House::*;
        let lit = self.has(of::SPARK);
        let night = if lit {
            0.78
        } else if self.age >= 2 {
            0.16
        } else {
            0.06
        };
        let centre = match self.wonder {
            Some((_, true)) => Shrine,
            Some(_) => Stele,
            _ if self.deserted.is_some() => Ruin,
            _ if self.has(of::LENS) => Orrery,
            _ if self.has(of::LAW) => Stele,
            _ if self.age >= 2 => Well,
            _ => Fire,
        };
        let light = if self.deserted.is_some() {
            0.0
        } else if centre == Fire {
            1.0
        } else {
            night
        };
        self.plots.push(Plot { house: centre, at: V3::ZERO, turn: Quat::ID, scale: V3::splat(1.0), tint: [128; 3], light });
        let count = dwellings(self.population);
        let mut budget = peak.max(count);
        let mut lots = vec![];
        for row in 0..ROWS {
            if budget == 0 {
                break;
            }
            let radius = FIRST + PITCH * row as f64;
            let gap = 4.4 / radius;
            let arc = m::PI * 0.5 - 2.0 * gap;
            let many = (arc * radius / 10.7).floor().max(1.0) as usize;
            let mut r = Rng::new(hash::seed(self.seed ^ 0x2d54, row as u64));
            let mut order: Vec<usize> = (0..4 * many).collect();
            r.shuffle(&mut order);
            for j in order.into_iter().take(budget) {
                let mut b = Rng::new(hash::seed(self.seed ^ 0xcafe, (row * 128 + j) as u64));
                let a = (j / many) as f64 * (m::PI * 0.5)
                    + gap
                    + (j % many) as f64 * arc / many as f64
                    + (0.5 * arc / many as f64)
                    + b.range(-0.26, 0.26) / radius;
                let (s, c) = m::sincos(a);
                let at = v3(s, 0.0, c) * (radius + b.range(-0.42, 0.42));
                let turn = Quat::axis_angle(V3::Y, a + m::PI + b.range(-0.055, 0.055));
                let lot = b.f64();
                // The market, hall and workshop open on different sides of the square.
                // Farther out, individual builders choose what to put on their land.
                let house = if lots.len() >= count {
                    Ruin
                } else if self.age == 1 {
                    Hut
                } else if row == 0 && self.age >= 3 && !lit {
                    match j % 4 {
                        0 => Shop,
                        1 if self.age >= 4 => Hall,
                        2 if self.has(of::POTS) => Kiln,
                        _ => Farm,
                    }
                } else if self.age >= 8 && lot < 0.28 + 0.16 * (row < 3) as u8 as f64 {
                    Spire
                } else if lit && lot < 0.72 {
                    Block
                } else if self.age >= 6 && lot < 0.5 {
                    Mill
                } else if self.age >= 4 && lot < 0.19 {
                    Hall
                } else if self.has(of::POTS) && lot > 0.87 {
                    Kiln
                } else if self.age >= 3 && lot > 0.70 {
                    Shop
                } else if self.age == 2 && lot < 0.3 {
                    Hut
                } else {
                    Farm
                };
                let height = match house {
                    Spire => b.range(0.72, 1.76),
                    Block => b.range(0.74, 1.34),
                    Ruin => b.range(0.3, 1.24),
                    _ => b.range(0.9, 1.14),
                };
                let scale = v3(b.range(0.84, 1.05), height, b.range(0.86, 1.06));
                let tone = b.range(0.86, 1.10);
                let tint = [0, 1, 2].map(|k| {
                    let tint = m::cos(hue * m::TAU - k as f64 * 2.094) * 0.12;
                    (128.0 * tone * (1.0 + tint + (wet - 0.5) * (k as f64 - 1.0) * 0.15)) as u8
                });
                let light = if house == Ruin { 0.0 } else { night * b.range(0.38, 1.35) };
                lots.push(Plot { house, at, turn, scale, tint, light });
                budget -= 1;
            }
            self.radius = radius + PITCH * 0.5;
        }
        self.homes = count.min(lots.len());
        self.ruins = lots.len() - self.homes;
        self.plots.extend(lots);
        if lit && self.population > 0.0 {
            for side in 0..4 {
                let turn = Quat::axis_angle(V3::Y, side as f64 * m::PI * 0.5);
                for row in (0..ROWS).step_by(2) {
                    let r = FIRST + PITCH * (row as f64 - 0.5);
                    if r > self.radius - 2.0 {
                        break;
                    }
                    self.plots.push(Plot {
                        house: Lamp,
                        at: turn.rot(v3(3.3, 0.0, r)),
                        turn,
                        scale: V3::splat(1.0),
                        tint: [128; 3],
                        light: 1.8,
                    });
                }
            }
        }
    }

    /// Push a walker to the nearest outside face. This is also used when the years have
    /// changed underfoot and a new wall has gone up around the walker.
    pub fn clear(&self, mut p: V3, width: f64) -> V3 {
        if p.x * p.x + p.z * p.z > (self.radius + 2.0) * (self.radius + 2.0) {
            return p;
        }
        for b in &self.plots {
            let d = p - b.at;
            if d.x * d.x + d.z * d.z > 36.0 {
                continue;
            }
            let q = b.turn.conj().rot(d);
            let h = b.bounds();
            let x = h.x + width - q.x.abs();
            let z = h.z + width - q.z.abs();
            if x > 0.0 && z > 0.0 && p.y < h.y + 0.15 {
                let push = if x < z { V3::X * x.copysign(q.x) } else { V3::Z * z.copysign(q.z) };
                p += b.turn.rot(push);
            }
        }
        p
    }

    /// Break long steps into pieces so a slow frame cannot take a walker through a wall.
    pub fn walk(&self, from: V3, to: V3) -> V3 {
        let d = to - from;
        let steps = (d.len() / 0.40).ceil().clamp(1.0, 64.0) as usize;
        let mut p = from;
        for _ in 0..steps {
            p = self.clear(p + d / steps as f64, 0.31)
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folk::{Gifts, Sign, places};
    use inf_universe::planet::{Air, Climate, Land};

    fn history(signs: &[Sign]) -> History {
        let mut r = Rng::new(91);
        let l = Land::new(7919, "归来".into(), Climate::Garden, 6e6, 289.0, 0.64, Air::new(Climate::Garden, 1.0, 288.0, &mut r));
        History::of(&l, places(&l, None), &Gifts { herds: 0.75, danger: 0.2, moons: 1, escape: 9.0, air: 1.0 }, signs)
    }

    #[test]
    fn a_town_has_no_future_memories() {
        let h = history(&[]);
        let i = h.cradle as usize;
        let a = Town::at(&h, i, 0.0).unwrap();
        assert_eq!(a.plots[0].house, House::Fire);
        assert!(a.homes > 0 && a.first == Some(0));
        let j = (i + 1) % h.places.len();
        assert!(Town::at(&h, j, 9.99).unwrap().plots.is_empty());
        let log = record::Record::new(&h, j).unwrap();
        assert!(log.at(0).is_none() && log.turn(0, false).is_none());
        let mut last = None;
        for (s, c) in &log.changes {
            assert_eq!(log.at(*s), Some((*s, *c)));
            assert_eq!(log.turn(*s, false), last);
            assert_eq!(log.turn(s.saturating_sub(1), true), Some(*s));
            assert!(!c.tell(&h, j).is_empty());
            last = Some(*s);
        }
        assert!(Town::at(&h, h.places.len(), 0.0).is_none());
        let sign = Sign { year: 1200.0, place: i as u16, kind: 4 };
        let b = history(&[sign]);
        assert_eq!(Town::at(&h, i, 1199.99), Town::at(&b, i, 1199.99));
        let hit = Town::at(&b, i, 1200.0).unwrap();
        assert_eq!(hit.sign, Some((120, 4)));
        assert!(hit.ruins > 0 && hit.homes < Town::at(&h, i, 1200.0).unwrap().homes);
        assert_eq!(a, Town::at(&b, i, 0.0).unwrap());
    }

    #[test]
    fn roads_stay_open_and_walls_are_solid() {
        let h = history(&[]);
        for i in 0..6 {
            let mut t = Town::at(&h, i, 0.0).unwrap();
            t.population = 20_000.0;
            t.age = 9;
            t.know = u32::MAX;
            t.plots.clear();
            t.build(512, 0.55, 0.3);
            assert!(t.homes > 200 && t.plots.len() < 400 && t.radius < SITE);
            for lot in &t.plots {
                let b = lot.bounds();
                assert!(lot.at.len() + v3(b.x, 0.0, b.z).len() < SITE);
                let over = lot.at + V3::Y * 100.0;
                assert!((lot.hit(over, -V3::Y).unwrap() - (100.0 - b.y)).abs() < 1e-7);
                assert!(lot.hit(over, V3::Y).is_none());
            }
            for j in 0..4 {
                let way = Quat::axis_angle(V3::Y, j as f64 * 0.5 * m::PI).rot(V3::Z);
                for m in 3..135 {
                    let p = way * m as f64 + V3::Y * 1.7;
                    assert_eq!(t.clear(p, 0.35), p);
                }
            }
            let lot = &t.plots[1];
            let start = lot.at + V3::Y * 1.7;
            let axis = lot.turn.rot(V3::Z);
            let stop = t.walk(start + axis * 5.0, start - axis * 5.0);
            assert!((stop - start).dot(axis) > lot.bounds().z);
            assert!((t.clear(start, 0.3) - start).len() > 1.0);
            for j in 0..60 {
                for w in t.walkers(j as f64 * 1.93, false) {
                    let p = w.at + V3::Y;
                    assert_eq!(t.clear(p, 0.25), p, "a path led through the wall");
                }
            }
        }
    }
}
