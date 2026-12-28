//! Short geometric acoustic paths through a frozen portal network.
//!
//! Unfold a candidate listener-to-source sequence. An image alone is
//! insufficient: follow it back through the actual apertures, in order,
//! accounting for the walls and the changing units on each leg.
use super::{Arena, SpaceId, V4, What, until_boundary};

pub const SOUND_SPEED: f64 = 343.;
pub const MAX_HOPS: usize = 4;
pub const VOICES: usize = 5;
const ROUTES: usize = 64;
const FAR: f64 = SOUND_SPEED * 1.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub space: SpaceId,
    pub pos: V4,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arrival {
    /// Physical metres: sum in the local chart of each segment.
    pub length: f64,
    /// Metres in the listener's chart, also used for distance falloff.
    pub apparent: f64,
    /// Direction from the ear to the source image.
    pub direction: V4,
    pub gates: [u16; MAX_HOPS],
    pub hops: u8,
}
impl Arrival {
    pub fn seconds(self) -> f64 {
        self.length / SOUND_SPEED
    }
    pub fn pan(self, right: V4) -> f32 {
        self.direction.dot(right).clamp(-1., 1.) as f32
    }
    pub fn level(self, scale: f64) -> f32 {
        let range = self.apparent / (5. * scale.max(1e-6));
        let mut gain = 1. / (1. + range * range);
        for _ in 0..self.hops {
            gain *= 0.74
        }
        gain as f32
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Paths {
    front: [Arrival; VOICES],
    len: usize,
    /// At least one candidate or arrival was outside our fixed budget.
    pub limited: bool,
}
impl Paths {
    pub fn arrivals(&self) -> &[Arrival] {
        &self.front[..self.len]
    }
    fn add(&mut self, v: Arrival) {
        let k = self.arrivals().partition_point(|a| a.length <= v.length);
        if self.len == VOICES {
            self.limited = true
        }
        if k < VOICES {
            self.len = (self.len + 1).min(VOICES);
            self.front.copy_within(k..self.len - 1, k + 1);
            self.front[k] = v;
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Route {
    space: SpaceId,
    hops: u8,
    gates: [u16; MAX_HOPS],
}
impl Route {
    fn measure(self, ar: &Arena, ear: Point, source: Point) -> Option<Arrival> {
        let n = self.hops as usize;
        let mut aims = [source.pos; MAX_HOPS + 1];
        for j in (0..n).rev() {
            let (map, _) = ar.net.map(self.gates[j])?;
            if !map.s.is_finite() || map.s <= 0. {
                return None;
            }
            aims[j] = map.inv().point(aims[j + 1]);
        }
        let offset = aims[0] - ear.pos;
        let apparent = offset.len();
        if !apparent.is_finite() {
            return None;
        }
        let mut distance = 0.;
        let mut start = ear.pos;
        let mut space = ear.space;
        for (k, &end) in aims[..=n].iter().enumerate() {
            let delta = end - start;
            let len = delta.len();
            if !len.is_finite() {
                return None;
            }
            let last = k == n;
            if len < 1e-9 {
                if !last {
                    return None;
                }
                break;
            }
            let dir = delta / len;
            let ray = until_boundary(ar, &[], space, start, dir, len, None);
            if let Some((t, _, what)) = ray.hit {
                // A plate or a door can emit from its own centre.
                let emits = last
                    && match what {
                        What::Solid(i) => {
                            let wall = ar.solids.get(i as usize)?;
                            let q = wall.rot.tmul_v(end - wall.center);
                            (0..4).all(|j| q[j].abs() <= wall.half[j] + 1e-7)
                        }
                        What::Body(_) => false,
                    };
                if !emits && (!last || t + 1e-7 < len) {
                    return None;
                }
            }
            if last {
                if ray.cross.is_some() || space != source.space {
                    return None;
                }
                distance += len;
                break;
            }
            let jump = ray.cross?;
            if jump.gate != self.gates[k] || ray.lim <= 1e-8 {
                return None;
            }
            distance += ray.lim;
            if distance > FAR {
                return None;
            }
            let exit = jump.map.point(start + dir * ray.lim);
            // Step off the exact seam without shortening flight time.
            let eps = (aims[k + 1] - exit).len().min(1e-7);
            start = exit + jump.map.dir(dir) * eps;
            distance += eps;
            space = jump.space;
        }
        if !distance.is_finite() || distance > FAR {
            return None;
        }
        let direction = if apparent > 1e-9 {
            offset / apparent
        } else {
            V4::ZERO
        };
        Some(Arrival {
            length: distance,
            apparent,
            direction,
            gates: self.gates,
            hops: self.hops,
        })
    }
}

/// The earliest arrivals within the bounded search. Coordinates from two
/// rooms are never subtracted until a sequence of maps has linked them.
pub fn listen(ar: &Arena, ear: Point, source: Point) -> Paths {
    let mut out = Paths::default();
    let mut queue = [Route::default(); ROUTES];
    queue[0].space = ear.space;
    let (mut next, mut end) = (0, 1);
    while next < end {
        let route = queue[next];
        next += 1;
        if route.space == source.space
            && let Some(sound) = route.measure(ar, ear, source)
        {
            out.add(sound)
        }
        let n = route.hops as usize;
        let blocked = if n > 0 {
            ar.net.gates[route.gates[n - 1] as usize].link
        } else {
            None
        };
        for (j, g) in ar.net.gates.iter().enumerate() {
            if g.space != route.space || g.link.is_none() {
                continue;
            }
            let Ok(i) = u16::try_from(j) else {
                out.limited = true;
                break;
            };
            if Some(i) == blocked {
                continue;
            }
            if end == ROUTES || n == MAX_HOPS {
                out.limited = true;
                break;
            }
            let Some((_, space)) = ar.net.map(i) else {
                continue;
            };
            let mut to = Route {
                space,
                hops: route.hops + 1,
                ..route
            };
            to.gates[n] = i;
            queue[end] = to;
            end += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests;
