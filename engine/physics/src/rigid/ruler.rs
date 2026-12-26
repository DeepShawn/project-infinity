//! A survey of one instant in a possibly non-Euclidean arena. Geometry is
//! queried locally, lengths accumulate in the units of the launch frame.
//! A periodic ray needs the same oriented aperture, point AND direction.
//! A repeated room or a reached recursion budget is not such a proof.
use super::{Arena, Rigid, SpaceId, V4, What, until_boundary};

pub const MAX_LEGS: usize = 24;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub space: SpaceId,
    pub a: V4,
    pub b: V4,
    pub dir: V4,
    /// One metre at the launch site expressed in this chart's units.
    pub scale: f64,
    pub length: f64,
    /// Cumulative distance up to b in launch units.
    pub total: f64,
    pub exit: Option<u16>,
}
impl Leg {
    pub fn apparent(&self) -> f64 {
        self.length / self.scale
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Extent {
    /// Extrapolated limit for a ray with an exactly repeating path.
    Finite(f64),
    Infinite,
    /// A ratio too close to one for a stable extrapolation.
    Indeterminate,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circuit {
    /// Earlier leg at whose endpoint the path closes.
    pub anchor: usize,
    pub period: usize,
    pub ratio: f64,
    pub first: f64,
    pub lap: f64,
    pub extent: Extent,
    pub position_error: f64,
    pub direction_error: f64,
}
impl Circuit {
    /// Distance to the repeated point after traversing n full circuits.
    /// Returns None on overflow. This is a geometric prediction, not a
    /// claim that enumerating or simulating all n crossings took place.
    pub fn after(self, n: u32) -> Option<f64> {
        let mut count = n;
        let (mut step, mut factor) = (self.lap, 1. / self.ratio);
        let mut d = self.first;
        while count > 0 {
            if count & 1 == 1 {
                d += step;
                step *= factor;
            }
            count >>= 1;
            if count > 0 {
                step *= 1. + factor;
                factor *= factor;
            }
        }
        d.is_finite().then_some(d)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    Hit(What),
    Loop(Circuit),
    /// No return within the requested length.
    Range,
    /// Unresolved, either too many distinct legs or an extreme local scale.
    Budget,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub legs: Vec<Leg>,
    pub end: End,
}
impl Reading {
    pub fn distance(&self) -> f64 {
        self.legs.last().map_or(0., |p| p.total)
    }
    pub fn crossings(&self) -> usize {
        self.legs.iter().filter(|p| p.exit.is_some()).count()
    }
    /// Walk the visible part of the path, in eye units. A seam belongs to
    /// its entry side. The caller can advance a small positive distance to
    /// see the next side. Extrapolation beyond measured legs is explicit.
    pub fn point(&self, d: f64) -> Option<(SpaceId, V4)> {
        if d < 0. || !d.is_finite() {
            return None;
        }
        let mut v = 0.;
        for leg in &self.legs {
            if d <= leg.total {
                let t = ((d - v) * leg.scale).clamp(0., leg.length);
                return Some((leg.space, leg.a + leg.dir * t));
            }
            v = leg.total;
        }
        None
    }
}

fn closed(path: &[Leg]) -> Option<Circuit> {
    let last = path.last()?;
    let gate = last.exit?;
    let (tail, initial) = path.split_last()?;
    for (anchor, old) in initial.iter().enumerate().rev() {
        if old.exit != Some(gate) || old.space != tail.space {
            continue;
        }
        let se = (tail.b - old.b).len();
        let de = (tail.dir - old.dir).len();
        // Scene geometry is measured in local metres. Never inflate the
        // tolerance according to the absolute world origin or player size.
        if se > 1e-9 || de > 1e-11 {
            continue;
        }
        let delta = tail.total - old.total;
        if !delta.is_finite() || delta <= 1e-10 {
            return None;
        }
        let ratio = tail.scale / old.scale;
        let extent = if ratio == 1. || ratio < 1. - 1e-10 {
            Extent::Infinite
        } else if ratio > 1. + 1e-10 {
            let limit = old.total + delta * ratio / (ratio - 1.);
            if limit.is_finite() {
                Extent::Finite(limit)
            } else {
                Extent::Indeterminate
            }
        } else {
            Extent::Indeterminate
        };
        return Some(Circuit {
            anchor,
            period: initial.len() - anchor,
            ratio,
            first: old.total,
            lap: delta,
            extent,
            position_error: se,
            direction_error: de,
        });
    }
    None
}

/// Trace a static spatial snapshot. Re-query after a world step, time
/// jump, change of viewpoint, or reconnection. A repeated geometric path
/// predicts the ideal limit only while this geometry stays unchanged.
pub fn measure(
    ar: &Arena,
    bodies: &[Rigid],
    mut space: SpaceId,
    mut o: V4,
    dir: V4,
    max: f64,
    skip: Option<u16>,
) -> Option<Reading> {
    let mut d = dir.norm();
    if !(o.is_finite() && d.is_finite() && d.len2() > 0.5 && max.is_finite() && max > 0.) {
        return None;
    }
    let mut scale = 1.;
    let mut total = 0.;
    let mut legs = Vec::with_capacity(4);
    let end = loop {
        if legs.len() >= MAX_LEGS || !(1e-10..=1e10).contains(&scale) {
            break End::Budget;
        }
        let span = (max - total) * scale;
        if span <= 0. {
            break End::Range;
        }
        if !span.is_finite() || !(o + d * span).is_finite() {
            return None;
        }
        let part = until_boundary(ar, bodies, space, o, d, span, skip);
        let length = part.hit.map_or(part.lim, |h| h.0);
        let cross = part.cross.filter(|_| part.hit.is_none());
        let b = o + d * length;
        total += length / scale;
        if !(b.is_finite() && total.is_finite() && length >= 0.) {
            return None;
        }
        legs.push(Leg {
            space,
            a: o,
            b,
            dir: d,
            scale,
            length,
            total,
            exit: cross.map(|c| c.gate),
        });
        if let Some((_, _, what)) = part.hit {
            break End::Hit(what);
        }
        let Some(c) = cross else {
            break End::Range;
        };
        if let Some(circuit) = closed(&legs) {
            break End::Loop(circuit);
        }
        // A freshly emerged ray points outwards. Do not skip a fixed
        // epsilon along it; that would accumulate a spurious length in
        // tiny rooms. Coincident seams are bounded by MAX_LEGS.
        o = c.map.point(b);
        d = c.map.dir(d).norm();
        scale *= c.map.s;
        if !o.is_finite() || !d.is_finite() || d.len2() < 0.5 || !scale.is_finite() || scale <= 0. {
            return None;
        }
        space = c.space;
    };
    Some(Reading { legs, end })
}

#[cfg(test)]
mod tests;
