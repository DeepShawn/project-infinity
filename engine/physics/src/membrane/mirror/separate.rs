//! Suppressing one location on a time-reversal mirror.
//!
//! The receiver keeps the calibrated Green responses at a few marked cells.
//! Everything below uses those responses and the two sampled channels.
//! No access to the emitter, its level, its cell numbers or its schedule.
use super::{Mirror, SAMPLES, Sounding, Tape};
use inf_core::m;

const LIMIT: usize = 64;
const FLOOR: f64 = 1e-16;

fn dot(a: &Tape, b: &Tape) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| x[0] * y[0] + x[1] * y[1])
        .sum()
}

#[derive(Clone, Copy, Debug)]
pub struct Fit {
    /// Correlation after projecting both the observations and the candidate
    /// off the suppressed column. A reliable pair also needs positive gains.
    pub score: f64,
    pub first: f64,
    pub second: f64,
}
impl Fit {
    pub fn positive(self) -> bool {
        self.first > 0. && self.second > 0.
    }
}

pub struct Separation {
    /// Residual after the least-squares single-source fit, rescaled to
    /// the same peak as any other tape. Its second clock is aligned.
    pub remainder: Sounding,
    pub removed: usize,
    /// Measured fraction of the original two-channel energy still present.
    pub remaining: f64,
    scores: Vec<(usize, Fit)>,
}
impl Separation {
    pub fn fit(&self, site: usize) -> Option<Fit> {
        self.scores.iter().find(|q| q.0 == site).map(|q| q.1)
    }
}

impl Mirror {
    /// Opt in before the very first step. The ordinary one-source game
    /// keeps no per-cell tape. Reject duplicate, dry or unbounded requests.
    pub fn watch(&mut self, probes: &[usize]) -> bool {
        if self.tick != 0
            || !self.stereo
            || probes.is_empty()
            || probes.len() > LIMIT
            || probes
                .iter()
                .enumerate()
                .any(|(j, i)| !self.shore.water(*i) || probes[..j].contains(i))
        {
            return false;
        }
        self.traces = probes
            .iter()
            .map(|&i| (i, Box::new([[0.; 2]; SAMPLES])))
            .collect();
        true
    }

    pub fn separate(&self, site: usize) -> Option<Separation> {
        if !self.ready() {
            return None;
        }
        let (_, g) = self.traces.iter().find(|p| p.0 == site)?;
        let power = dot(g, g);
        if power < FLOOR {
            return None;
        }
        let slope = dot(&self.measured, g) / power;
        let residual: Tape =
            std::array::from_fn(|t| std::array::from_fn(|k| self.measured[t][k] - slope * g[t][k]));
        let energy = dot(&residual, &residual);
        if energy <= self.norm * 1e-8 {
            return None;
        }
        let mut scores = Vec::with_capacity(self.traces.len());
        for (index, h) in &self.traces {
            if *index == site {
                continue;
            }
            let raw = dot(h, h);
            let projection = dot(h, g) / power;
            let independent = raw - projection * projection * power;
            // Co-located or indistinguishable responses provide no new axis.
            if independent <= FLOOR.max(1e-10 * raw) {
                continue;
            }
            let multiple = dot(&residual, h);
            let second = multiple / independent;
            let first = slope - projection * second;
            let score = (multiple / m::sqrt(energy * independent)).clamp(-1., 1.);
            scores.push((
                *index,
                Fit {
                    score,
                    first,
                    second,
                },
            ));
        }
        Some(Separation {
            remainder: Sounding::encode(residual, 0)?,
            removed: site,
            remaining: (energy / self.norm).clamp(0., 1.),
            scores,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::membrane::Shore;

    fn basin() -> Shore {
        Shore::new(17, 13, &[true; 17 * 13], &[]).unwrap()
    }

    #[test]
    fn cancelling_either_emitter_reveals_the_other_without_a_source_label() {
        let hydrophones = [2, 113];
        let candidates = [12, 91, 110, 76, 178, 197, 203];
        for shift in [-8, 0, 5, 8] {
            let wet = basin();
            let packet = Sounding::duet(&wet, [12, 178], 0.25, hydrophones, shift)
                .unwrap()
                .bytes();
            let sound = Sounding::read(&packet).unwrap();
            let mut scope = Mirror::new(wet, hydrophones, &sound, true, shift).unwrap();
            assert!(scope.watch(&candidates));
            assert!(!scope.watch(&[12, 12]));
            scope.advance(SAMPLES - 1);
            assert!(scope.separate(12).is_none());
            assert!(!scope.watch(&[12, 178]));
            scope.advance(1);
            assert!(scope.separate(101).is_none());
            for (here, next, ratio) in [(12, 178, 0.25), (178, 12, 4.)] {
                let result = scope.separate(here).unwrap();
                let f = result.fit(next).unwrap();
                assert!(f.positive() && f.score > 0.99999);
                assert!((f.second / f.first - ratio).abs() < 1e-4);
                assert!(result.fit(here).is_none());
                assert!((0.0..1.0).contains(&result.remaining));
                assert!(Sounding::read(&result.remainder.bytes()).is_some());
                let rho = scope.similarity(here).unwrap();
                assert!((1. - rho * rho - result.remaining).abs() < 1e-9);
                let n = candidates
                    .iter()
                    .filter(|&&cell| {
                        result
                            .fit(cell)
                            .is_some_and(|fit| fit.positive() && fit.score > 0.9999)
                    })
                    .count();
                assert_eq!(n, 1);
            }
        }
    }

    #[test]
    fn no_pair_can_be_fitted_through_a_singular_or_incomplete_tape() {
        let wet = basin();
        let ears = [0, 22];
        for level in [0., -0.01, 1.01, f64::INFINITY, f64::NAN] {
            assert!(Sounding::duet(&wet, [20, 30], level, ears, 0).is_none());
        }
        for sources in [[20, 20], [20, usize::MAX], [usize::MAX, 21]] {
            assert!(Sounding::duet(&wet, sources, 0.25, ears, 0).is_none());
        }
        assert!(Sounding::duet(&wet, [20, 30], 0.25, ears, -9).is_none());
        let sound = Sounding::record(&wet, 20, ears, 0).unwrap();
        let mut mono = Mirror::new(basin(), ears, &sound, false, 0).unwrap();
        assert!(!mono.watch(&[20, 30]));
        let mut scope = Mirror::new(wet, ears, &sound, true, 0).unwrap();
        assert!(!scope.watch(&[]));
        assert!(!scope.watch(&[0, usize::MAX]));
        assert!(!scope.watch(&(0..65).collect::<Vec<_>>()));
        assert!(scope.watch(&[20, 30]));
        scope.advance(SAMPLES);
        assert!(scope.separate(20).is_none());
    }
}
