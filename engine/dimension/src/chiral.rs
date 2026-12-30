//! Signed coordinate frames in four dimensions. A legal detent can be
//! stored exactly even after thousands of turns. Contacts, on the other
//! hand, depend on every intermediate angle, including tangencies.
use inf_core::{M4, Rot4, V4, m};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quarter {
    a: usize,
    b: usize,
    positive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Both times are fractions of the requested quarter turn.
    pub first: f64,
    pub closest: f64,
    pub distance: f64,
}

impl Quarter {
    pub const fn new(a: usize, b: usize, positive: bool) -> Option<Self> {
        if a >= 4 || b >= 4 || a == b {
            return None;
        }
        Some(Self { a, b, positive })
    }
    pub const fn inverse(self) -> Self {
        Self {
            positive: !self.positive,
            ..self
        }
    }
    pub const fn axes(self) -> (usize, usize, bool) {
        (self.a, self.b, self.positive)
    }
    pub fn at(self, fraction: f64) -> Rot4 {
        let angle = m::PI * 0.5 * fraction.clamp(0., 1.);
        Rot4::plane(self.a, self.b, if self.positive { angle } else { -angle })
    }

    /// First contact between a rotating four-ball at `p` and a stationary
    /// one at `q`. The radius is the sum of the two nonnegative radii.
    /// In the plane of rotation the dot product is A cos(t) + B sin(t).
    /// Its maximum on the quadrant lies at an endpoint or at atan2(B,A).
    /// A successful test also returns the first and closest contacts.
    pub fn sweep(self, p: V4, q: V4, radius: f64) -> Option<Hit> {
        if !p.is_finite() || !q.is_finite() || !radius.is_finite() || radius < 0. {
            return None;
        }
        // A dot product is quadratic. Its squared amplitude is quartic.
        // Change the common length unit outside a comfortable range so
        // identical puzzles remain equivalent across scene scales.
        let mut unit = radius;
        for k in 0..4 {
            unit = unit.max(p[k].abs()).max(q[k].abs());
        }
        if unit != 0. && !(1e-65..=1e65).contains(&unit) {
            let mut hit = self.sweep(p / unit, q / unit, radius / unit)?;
            hit.distance *= unit;
            return Some(hit);
        }
        let (i, j, positive) = self.axes();
        let a = p[i] * q[i] + p[j] * q[j];
        let cross = p[i] * q[j] - p[j] * q[i];
        let b = if positive { cross } else { -cross };
        let mut distance = 0.;
        for k in 0..4 {
            if k != i && k != j {
                let d = p[k] - q[k];
                distance += d * d;
            }
        }
        let total = distance + p[i] * p[i] + p[j] * p[j] + q[i] * q[i] + q[j] * q[j];
        if !total.is_finite() {
            return None;
        }
        let required = (total - radius * radius) * 0.5;
        let peak = if a > 0. && b > 0. {
            (a * a + b * b).sqrt()
        } else {
            a.max(b)
        };
        if peak < required {
            return None;
        }
        let quarter = m::PI * 0.5;
        let closest = if a > 0. && b > 0. {
            m::atan2(b, a) / quarter
        } else if a >= b {
            0.
        } else {
            1.
        };
        let first = if a >= required {
            0.
        } else {
            let angle = m::atan2(b, a);
            let centre = if angle < 0. { angle + m::TAU } else { angle };
            let width = m::acos(required / (a * a + b * b).sqrt());
            ((centre - width) / quarter).clamp(0., 1.)
        };
        Some(Hit {
            first,
            closest,
            distance: (total - 2. * peak).max(0.).sqrt(),
        })
    }
}

/// Each signed row describes one output coordinate. `[2,-1,3,4]`
/// maps (X,Y,Z,W) to (Y,-X,Z,W). Only direct isometries are admitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame([i8; 4]);

impl Frame {
    pub const ID: Self = Self([1, 2, 3, 4]);
    pub const COUNT: usize = 192;
    pub fn from_rows(rows: [i8; 4]) -> Option<Self> {
        let mut seen = 0u8;
        let mut negative = false;
        for (i, &axis) in rows.iter().enumerate() {
            let v = axis.unsigned_abs();
            if !(1..=4).contains(&v) || (seen >> v) & 1 != 0 {
                return None;
            }
            seen |= 1 << v;
            negative ^= axis < 0;
            for earlier in &rows[..i] {
                negative ^= earlier.unsigned_abs() > v;
            }
        }
        (!negative).then_some(Self(rows))
    }
    pub const fn rows(self) -> [i8; 4] {
        self.0
    }
    pub fn apply(self, p: V4) -> V4 {
        let mut out = V4::ZERO;
        for (i, k) in self.0.into_iter().enumerate() {
            out[i] = p[k.unsigned_abs() as usize - 1] * k.signum() as f64;
        }
        out
    }
    pub fn matrix(self) -> M4 {
        M4 {
            c: V4::AXES.map(|v| self.apply(v)),
        }
    }
    pub fn turn(self, by: Quarter) -> Self {
        let mut r = self.0;
        let (a, b, positive) = by.axes();
        r.swap(a, b);
        r[if positive { a } else { b }] *= -1;
        Self(r)
    }
    /// A dense index into 24 permutations × 8 sign patterns. The last
    /// sign is determined by orientation and needs no storage.
    pub fn index(self) -> usize {
        let mut order = 0;
        let mut sign = 0;
        for i in 0..3 {
            let rank = self.0[i + 1..]
                .iter()
                .filter(|v| v.unsigned_abs() < self.0[i].unsigned_abs())
                .count();
            order = order * (4 - i) + rank;
            sign = (sign << 1) | usize::from(self.0[i] < 0);
        }
        8 * order + sign
    }
    /// Relative orientation of a body initially in XYZ. Zero when the
    /// visible projection collapses to a plane, -1 for a mirror image.
    pub fn hand(self) -> i8 {
        if self.0[3].unsigned_abs() == 4 {
            self.0[3].signum()
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests;
