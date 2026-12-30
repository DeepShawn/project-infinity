//! Trace incoming and outgoing mass elements from a displayed cosmic web.
//! The same twenty-four Lagrangian samples are followed at every growth factor.
use super::Parcel;
use inf_core::{V3, v3};

pub const HALF: usize = 6;
pub const COUNT: usize = HALF * 2;
pub const LAST: u16 = 1000;
// The software renderer already makes the first stride. The hardware
// renderer retains a small matching sample after uploading its buffers.
pub const PAPER_LIMIT: usize = 44_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trace {
    pub q: [f32; 3],
    pub psi: [f32; 3],
}
impl Trace {
    fn unpack([x, y, z]: [f32; 3]) -> V3 {
        v3(f64::from(x), f64::from(y), f64::from(z))
    }
    pub fn at(self, d: f64) -> V3 {
        Self::unpack(self.q) + Self::unpack(self.psi) * d
    }
    fn offset(self, p: V3, k: u16) -> f64 {
        // Subtract after scaling to integral steps. For a unit ray,
        // 1 - 0.92 and 0.5 - 0.5 * 0.84 straddle the same mathematical
        // boundary (0.08) if the growth factor is rounded first.
        let scale = f64::from(LAST);
        let delta = (Self::unpack(self.q) - p) * scale + Self::unpack(self.psi) * f64::from(k);
        delta.len2() / (scale * scale)
    }
    /// Find the first representable crossing step. A segment from outside
    /// to inside a sphere crosses the surface once by convexity.
    fn cross(self, p: V3, squared: f64, outgoing: bool) -> u16 {
        let (mut a, mut b) = (0, LAST);
        while a + 1 < b {
            let m = (a + b) / 2;
            let d = self.offset(p, m);
            if (!outgoing && d <= squared) || (outgoing && d >= squared) {
                b = m
            } else {
                a = m
            }
        }
        b
    }
}

pub fn sample(parcels: &[Parcel]) -> Vec<Trace> {
    let stride = parcels.len().div_ceil(PAPER_LIMIT).max(1);
    parcels
        .iter()
        .step_by(stride * 2)
        .map(|a| Trace { q: a.q, psi: a.psi })
        .collect()
}

#[derive(Clone, Debug)]
pub struct Current {
    pub grains: [Trace; COUNT],
    pub events: [u16; COUNT],
}

#[derive(Clone, Debug)]
pub struct Infall {
    pub centre: V3,
    pub radius: f64,
    /// [arrivals, departures] from the same spherical aperture.
    pub currents: [Current; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proof {
    Together,
    Apart,
}

impl Current {
    /// Choose from the nearest two dozen inside endpoints. Retaining
    /// early and late crossings gives a finger-sized interval in D.
    fn select(
        samples: &[Trace],
        nearby: &mut Vec<(f64, usize)>,
        peak: V3,
        r2: f64,
        outgoing: bool,
    ) -> Option<Self> {
        if nearby.len() < COUNT {
            return None;
        }
        if nearby.len() > 2 * COUNT {
            nearby
                .select_nth_unstable_by(2 * COUNT, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            nearby.truncate(2 * COUNT);
        }
        let mut ranked: Vec<_> = nearby
            .iter()
            .map(|&(_, i)| (samples[i].cross(peak, r2, outgoing), i))
            .collect();
        ranked.sort_unstable();
        let n = ranked.len();
        let selected: [(u16, usize); COUNT] = std::array::from_fn(|i| {
            if i < HALF {
                ranked[i]
            } else {
                ranked[n - COUNT + i]
            }
        });
        Some(Self {
            grains: selected.map(|(_, i)| samples[i]),
            events: selected.map(|(step, _)| step),
        })
    }
    /// Inclusive bounds. At the second event in a pair the seventh
    /// element has already crossed.
    pub fn window(&self) -> [u16; 2] {
        [self.events[HALF - 1], self.events[HALF] - 1]
    }
}

impl Infall {
    /// Both streams refer to one physical sphere and one web. Search
    /// only the displayed neighbourhood and refuse unresolvable cases.
    pub fn find(samples: &[Trace], peak: V3) -> Option<Self> {
        if samples.len() < 2 * COUNT || !peak.is_finite() {
            return None;
        }
        let mut inside = Vec::new();
        let mut outside = Vec::new();
        for radius in [
            0.08, 0.11, 0.15, 0.2, 0.27, 0.36, 0.48, 0.64, 0.1, 0.125, 0.18, 0.23, 0.31, 0.41,
            0.55, 0.72, 0.8, 0.9, 1.0, 1.15,
        ] {
            let r2 = radius * radius;
            inside.clear();
            outside.clear();
            for (i, &grain) in samples.iter().enumerate() {
                let q = grain.offset(peak, 0);
                let end = grain.offset(peak, LAST);
                if q > r2 && end < r2 && q.is_finite() {
                    inside.push((end, i))
                }
                if q < r2 && end > r2 && end.is_finite() {
                    outside.push((q, i))
                }
            }
            let (Some(a), Some(b)) = (
                Current::select(samples, &mut inside, peak, r2, false),
                Current::select(samples, &mut outside, peak, r2, true),
            ) else {
                continue;
            };
            let found = Self {
                centre: peak,
                radius,
                currents: [a, b],
            };
            if found.has_clear_reading() {
                return Some(found);
            }
        }
        None
    }
    fn has_clear_reading(&self) -> bool {
        let [[a, b], [c, d]] = self.currents.each_ref().map(Current::window);
        let lo = a.max(c);
        let hi = b.min(d) + 1;
        // Two half-windows need at least eight samples of overlap
        // or eight unequivocal samples between them.
        b + 1 >= a + 8 && d + 1 >= c + 8 && lo.abs_diff(hi) >= 8
    }
    pub fn counts(&self, k: u16) -> [usize; 2] {
        let r2 = self.radius * self.radius;
        std::array::from_fn(|j| {
            self.currents[j]
                .grains
                .iter()
                .filter(|g| {
                    let d = g.offset(self.centre, k.min(LAST));
                    if j == 0 { d <= r2 } else { d >= r2 }
                })
                .count()
        })
    }
    pub fn evidence(&self, k: u16) -> Option<Proof> {
        if k > LAST {
            return None;
        }
        let [a, b] = self.counts(k);
        if a == HALF && b == HALF {
            Some(Proof::Together)
        } else if a.min(b) < HALF && a.max(b) > HALF {
            Some(Proof::Apart)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;
