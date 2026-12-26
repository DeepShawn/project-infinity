//! Propagation in a homogeneous medium. Query either time direction.
//!
//! A signal moves at a finite coordinate speed in 1 to 4 spatial dimensions.
//! Sources or receivers may outrun it, so endpoint sign changes and a single
//! retarded-time iteration are insufficient. A segment may be tangent, be
//! entirely on the cone or intersect it twice. Caller separates timelines.
use inf_core::V4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub t: f64,
    pub x: V4,
}
impl Event {
    pub const fn new(t: f64, x: V4) -> Self {
        Self { t, x }
    }
    fn valid(self) -> bool {
        self.t.is_finite() && self.x.is_finite()
    }
    fn between(self, other: Self, u: f64) -> Self {
        if u <= 0.0 {
            self
        } else if u >= 1.0 {
            other
        } else {
            Self::new(self.t + (other.t - self.t) * u, self.x.lerp(other.x, u))
        }
    }
}

/// Continuous contact with a cone for a luminous trajectory moving radially
/// at precisely the signal speed. For a single contact, both events coincide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub first: Event,
    pub last: Event,
}
impl Contact {
    fn point(e: Event) -> Self {
        Self { first: e, last: e }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Direction {
    /// Where do pulses from the focus reach a moving receiver?
    Future,
    /// Which moments on a moving source can the focus observe?
    Past,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    focus: Event,
    speed: f64,
    direction: Direction,
}

impl Cone {
    pub fn new(focus: Event, speed: f64, direction: Direction) -> Option<Self> {
        (focus.valid() && speed.is_finite() && speed > 0.0).then_some(Self {
            focus,
            speed,
            direction,
        })
    }

    /// Earliest to latest, with exact shared vertices included only once.
    /// Empty means no intersection. Invalid inputs and overflow return None.
    pub fn contacts(self, path: &[Event]) -> Option<Vec<Contact>> {
        let mut result = Vec::new();
        if path.iter().any(|p| !p.valid()) {
            return None;
        }
        if let [only] = path {
            self.segment(*only, *only, &mut result)?;
        }
        for ab in path.windows(2) {
            if ab[0].t >= ab[1].t {
                return None;
            }
            self.segment(ab[0], ab[1], &mut result)?;
        }
        Some(result)
    }

    fn segment(self, a: Event, b: Event, out: &mut Vec<Contact>) -> Option<()> {
        let t = self.focus.t;
        if (self.direction == Direction::Past && a.t > t)
            || (self.direction == Direction::Future && b.t < t)
        {
            return Some(());
        }
        // Start at the temporal endpoint closest to the apex. Clip at the
        // apex first, before squaring. Otherwise a stationary body a small
        // distance from us loses both roots to cancellation in Δt² - r².
        let dt = b.t - a.t;
        if !dt.is_finite() {
            return None;
        }
        let cut = if a.t < t && t < b.t {
            Event::new(t, a.x.lerp(b.x, (t - a.t) / dt))
        } else if t <= a.t {
            a
        } else {
            b
        };
        let (a, b) = match self.direction {
            Direction::Past => (cut, a),
            Direction::Future => (cut, b),
        };
        let p = a.x - self.focus.x;
        let v = b.x - a.x;
        let r = (a.t - t).abs() * self.speed;
        let dr = (b.t - a.t).abs() * self.speed;
        if !v.is_finite() || !p.is_finite() || !r.is_finite() || !dr.is_finite() {
            return None;
        }
        // Translate first. Scaling by a common length keeps even very large
        // and very small problem coordinates away from squared overflow.
        let extent = p.abs().max_v(v.abs());
        let h = extent
            .x
            .max(extent.y)
            .max(extent.z)
            .max(extent.w)
            .max(r.abs())
            .max(dr);
        let scale = if h == 0.0 { 1.0 } else { h };
        let (p, v, r, dr) = (p / scale, v / scale, r / scale, dr / scale);
        // |p + u v|² = (r + u dr)². Work in the segment's unit interval.
        let qa = v.len2() - dr * dr;
        let qb = p.dot(v) - r * dr;
        let qc = p.len2() - r * r;
        const EPS: f64 = 64. * f64::EPSILON;
        // An input time is rounded in the original epoch, before we
        // subtract the apex time. Allow one representable clock increment
        // at an endpoint, bounded relative to this segment's extent.
        let epoch = t.abs().max(a.t.abs()).max(b.t.abs());
        let arrival_eps = EPS + (epoch * f64::EPSILON * self.speed / scale).min(1e-9);
        let mut append = |hit: Contact| {
            if let Some(previous) = out.last_mut()
                && previous.last == hit.first
            {
                previous.last = hit.last;
            } else {
                out.push(hit);
            }
        };
        let mut accept = |u: f64| {
            if !(-EPS..=1.0 + EPS).contains(&u) {
                return;
            }
            let u = if u < EPS {
                0.0
            } else if u > 1.0 - EPS {
                1.0
            } else {
                u
            };
            // Check the original, unsquared equation.
            if ((r + u * dr) - (p + v * u).len()).abs() > 4. * arrival_eps {
                return;
            }
            append(Contact::point(a.between(b, u)));
        };
        // Factor known endpoint contacts out before computing the discriminant.
        // This keeps the same event on both segments even at a grazing joint.
        let at_start = (p.len() - r).abs() <= arrival_eps;
        let at_end = ((p + v).len() - (r + dr)).abs() <= arrival_eps;
        if at_start && at_end && qa.abs() <= EPS {
            append(match self.direction {
                Direction::Past => Contact { first: b, last: a },
                Direction::Future => Contact { first: a, last: b },
            });
            return Some(());
        }
        let roots = if at_start && at_end {
            [0., 1.]
        } else if at_start {
            [0., if qa.abs() > EPS { -2. * qb / qa } else { 0. }]
        } else if at_end {
            [1., if qa.abs() > EPS { qc / qa } else { 1. }]
        } else if qa.abs() <= EPS {
            if qb.abs() > EPS {
                accept(-qc / (2. * qb))
            }
            return Some(());
        } else {
            // Stable quadratic formula. Opposite signs would cancel when a
            // root lies very near an endpoint.
            let d = qb * qb - qa * qc;
            let error = EPS * (qb * qb + (qa * qc).abs());
            if d.abs() <= error {
                accept(-qb / qa);
                return Some(());
            } else if d < 0.0 {
                return Some(());
            }
            let q = -(qb + d.sqrt().copysign(qb));
            [q / qa, qc / q]
        };
        let [u, w] = roots;
        let (lo, hi) = (u.min(w), u.max(w));
        if self.direction == Direction::Past {
            accept(hi);
            accept(lo);
        } else {
            accept(lo);
            accept(hi);
        }
        Some(())
    }
}

#[cfg(test)]
mod tests;
