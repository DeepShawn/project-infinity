//! One plane in the record of a year, seen in the X-Z-W subspace.
//! Time here is a display coordinate, not a fourth force or a Lorentz boost.
use crate::{
    axiom::{Flight, Point, TICKS, board::LESSONS},
    chime::Score,
    facets::{self, Pose},
    levels,
};
use inf_core::{V3, m, v3, v4};

pub mod exposure;
pub const MAX: i16 = 180;
pub const CAPTURE: f64 = 0.028;
pub const STARS: usize = 3;
const EPS: f64 = 1e-10;
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub n: V3,
    pub height: f64,
}
impl Cut {
    pub fn distance(self, p: V3) -> f64 {
        self.n.dot(p) - self.height
    }
    pub fn project(self, p: V3) -> V3 {
        p - self.n * self.distance(p)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub pos: V3,
    pub tick: f64,
    pub until: f64,
}
impl Event {
    pub fn span(self) -> bool {
        self.until > self.tick
    }
}

/// At most one interval per connected piece of a curve in the cut.
/// A change of sign inside a segment is an isolated intersection.
pub fn crossings(line: &[V3], cut: Cut, mut push: impl FnMut(Event)) {
    let mut flat: Option<Event> = None;
    let mut prev = 0.;
    for (i, &p) in line.iter().enumerate() {
        let at = i as f64;
        let d = cut.distance(p);
        if d.abs() <= EPS {
            if let Some(b) = &mut flat {
                b.until = at;
            } else {
                flat = Some(Event {
                    pos: p,
                    tick: at,
                    until: at,
                });
            }
        } else if let Some(e) = flat.take() {
            push(e)
        } else if i > 0 && prev * d < 0. {
            let f = prev / (prev - d);
            let tick = at - 1. + f;
            push(Event {
                pos: line[i - 1].lerp(p, f),
                tick,
                until: tick,
            });
        }
        prev = d;
    }
    if let Some(e) = flat {
        push(e)
    }
}

pub fn schedule() -> Option<[usize; 3]> {
    let s = Score::parse(&levels::build(levels::stage("chime")?))?;
    let &[a, b] = s.periods.as_slice() else {
        return None;
    };
    let v = [s.target.checked_sub(a)?, s.target.checked_sub(b)?, s.target]
        .map(|t| t as usize * s.ticks as usize);
    (v[2] <= TICKS).then_some(v)
}
pub struct Record {
    pub point: Point,
    pub pose: Pose,
    pub stars: [Vec<V3>; 3],
    pub ticks: [usize; 3],
    pub pulses: [V3; 3],
    radial: V3,
    up: V3,
    across: V3,
    final_n: V3,
}
impl Record {
    pub fn make(point: Point, pose: Pose) -> Option<Self> {
        if pose[1] != 0 || pose[2] != 0 || pose[0].unsigned_abs() > facets::LIMIT as u8 {
            return None;
        }
        let ticks = schedule()?;
        let mut orbit = Flight::begin(point);
        let facts = orbit.advance(TICKS)?;
        if facts.stars != 3 || LESSONS[0].claim.compile()?.evaluate(facts)? {
            return None;
        }
        let basis = facets::orient(pose);
        let mut stars: [Vec<V3>; 3] = std::array::from_fn(|_| Vec::with_capacity(TICKS + 1));
        for (i, s) in orbit.samples.iter().enumerate() {
            for (line, id) in stars.iter_mut().zip(orbit.samples[0].ids) {
                let p = s.at(id)?;
                if p.y.abs() > EPS || p.w.abs() > EPS {
                    return None;
                }
                let q = basis.dir(v4(p.x, 0., p.z, 2. * i as f64 / TICKS as f64 - 1.));
                line.push(v3(q.x, q.z, q.w));
            }
        }
        let pulses = std::array::from_fn(|i| stars[i][ticks[i]]);
        let [a, b, c] = pulses;
        let ab = b - a;
        let radial = v3(ab.x, ab.y, 0.);
        let tri = ab.cross(c - a);
        if radial.len() < 1e-6 || tri.len() < 1e-6 {
            return None;
        }
        let axis = ab.norm();
        let up = (V3::Z - axis * axis.z).norm();
        let across = axis.cross(up).norm();
        let final_n = tri.norm();
        Some(Self {
            point,
            pose,
            stars,
            ticks,
            pulses,
            radial: radial.norm(),
            up,
            across,
            final_n,
        })
    }
    pub fn plane(&self, pins: usize, mark: i16) -> Cut {
        let k = mark.clamp(-MAX, MAX) as f64 / MAX as f64;
        if pins == 0 {
            return Cut {
                n: V3::Z,
                height: k * 1.8,
            };
        }
        let (s, c) = m::sincos(k * m::TAU * 0.25);
        let n = match pins {
            1 => V3::Z * c + self.radial * s,
            2 => self.up * c + self.across * s,
            _ => self.final_n,
        };
        Cut {
            n,
            height: n.dot(self.pulses[0]),
        }
    }
    pub fn gap(&self, pins: usize, mark: i16) -> f64 {
        self.pulses
            .get(pins)
            .map_or(0., |p| self.plane(pins, mark).distance(*p))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_boundary_disproof_has_a_non_degenerate_observation() {
        assert_eq!(schedule(), Some([108, 90, 162]));
        let mut n = 0;
        for k in 0..49 {
            let Some(r) = Record::make(Point::new(k).unwrap(), [2, 0, 0]) else {
                continue;
            };
            n += 1;
            let tri = (r.pulses[1] - r.pulses[0]).cross(r.pulses[2] - r.pulses[0]);
            let mut info = vec![];
            for i in 0..3 {
                let mut min = (f64::MAX, 0);
                let mut available = 0;
                for mark in -MAX..=MAX {
                    let cut = r.plane(i, mark);
                    assert!((cut.n.len() - 1.).abs() < EPS);
                    for &p in &r.pulses[..i] {
                        assert!(cut.distance(p).abs() < EPS);
                    }
                    let d = cut.distance(r.pulses[i]).abs();
                    if d < min.0 {
                        min = (d, mark)
                    }
                    if d <= CAPTURE {
                        available += 1;
                    }
                }
                info.push((min.1, available, (min.0 * 1e6).round() as i64));
                assert!(min.0 <= CAPTURE);
            }
            let cut = r.plane(3, 0);
            let mut counts = [0; 3];
            for (i, v) in counts.iter_mut().enumerate() {
                let mut found = 0;
                crossings(&r.stars[i], cut, |e| {
                    assert!(cut.distance(e.pos).abs() < EPS);
                    if e.tick == r.ticks[i] as f64 {
                        found += 1;
                    }
                    *v += 1;
                });
                assert_eq!(found, 1)
            }
            eprintln!(
                "record {k} area {:.4} dial {info:?} crossings {counts:?}",
                tri.len()
            );
        }
        assert_eq!(n, 10)
    }
    #[test]
    fn boundary_contacts_and_intervals_have_one_connected_hit_each() {
        let cut = Cut {
            n: V3::Z,
            height: 0.,
        };
        for (z, target) in [
            (vec![0., 1., 0., 1., 0.], vec![(0., 0.), (2., 2.), (4., 4.)]),
            (
                vec![1., 0., 0., -1., 1., 0., 0.],
                vec![(1., 2.), (3.5, 3.5), (5., 6.)],
            ),
            (vec![1., -3., -4., -2.], vec![(0.25, 0.25)]),
            (vec![0.], vec![(0., 0.)]),
            (vec![], vec![]),
        ] {
            let line: Vec<_> = z
                .iter()
                .enumerate()
                .map(|(i, &h)| v3(i as f64, 0., h))
                .collect();
            let mut values = vec![];
            crossings(&line, cut, |e| {
                values.push((e.tick, e.until));
                assert_eq!(e.pos.x, e.tick);
                assert!(cut.distance(e.pos).abs() < EPS);
            });
            assert_eq!(values, target);
        }
    }
}
