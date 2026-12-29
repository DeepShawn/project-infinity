//! Critical curves on the sky and their image in the source plane.
//! These are used on the viewfinder only. Scoring retraces the source.
use super::{C, MAIN, MU, Source, m, product, roots};

/// Matched samples in the image plane and behind the lens.
#[derive(Debug, Clone, Copy)]
pub struct Fold {
    pub sky: [f64; 2],
    pub source: [f64; 2],
}

const N: usize = 96;
impl Source {
    fn critical(self, unit: C) -> Option<[C; 4]> {
        // M/(z-a)^2 + m/(z-b)^2 lies on the unit circle.
        let [a, b] = self.lenses();
        let p = [C(a * b, 0.), C(-a - b, 0.), C::ONE];
        let mut coeffs = [C::ZERO; 5];
        product(&mut coeffs, &p, &p, unit);
        for (x, weight) in [(b, MAIN), (a, MU)] {
            let k = [C(-x, 0.), C::ONE];
            product(&mut coeffs, &k, &k, C(-weight, 0.));
        }
        roots(&coeffs)
    }
    /// Sample four roots per polar angle. A path can rejoin a *different*
    /// root at 2π, so never close four independently indexed curves.
    pub fn folds(self) -> Option<Vec<[Fold; 2]>> {
        let mut edges = Vec::with_capacity(N * 4);
        let start = self.critical(C::ONE)?;
        let mut prev = start;
        let from = |z: C| {
            let sky = [z.0, z.1];
            self.trace(sky).map(|source| Fold { sky, source })
        };
        for i in 1..=N {
            let next = if i == N {
                start
            } else {
                self.critical(C::polar(m::TAU * i as f64 / N as f64))?
            };
            let mut chosen = 0;
            for a in prev {
                let (index, &b) = next
                    .iter()
                    .enumerate()
                    .min_by(|(_, x), (_, y)| (**x - a).norm2().total_cmp(&(**y - a).norm2()))?;
                if chosen & (1 << index) != 0 {
                    return None;
                }
                chosen |= 1 << index;
                edges.push([from(a)?, from(b)?]);
            }
            prev = next;
        }
        Some(edges)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_caustic_is_closed_and_lies_on_the_singular_locus() {
        for (span, loops) in [3, 1, 1, 2].into_iter().enumerate() {
            let s = Source::new(span as u8, 0, 0).unwrap();
            let edges = s.folds().unwrap();
            assert_eq!(edges.len(), N * 4);
            let mut points = vec![];
            for [v, w] in &edges {
                let [x, y] = v.sky;
                assert!((s.map(C(x, y)).1.norm2() - 1.).abs() < 2e-12);
                assert_eq!(s.trace(v.sky), Some(v.source));
                assert!((x - w.sky[0]).abs().max((y - w.sky[1]).abs()) < 0.15);
                points.push((v.sky, w.sky));
            }
            let mut found = 0;
            while let Some((start, mut end)) = points.pop() {
                found += 1;
                while end != start {
                    let k = points.iter().position(|q| q.0 == end).unwrap();
                    end = points.swap_remove(k).1;
                }
            }
            assert_eq!(found, loops);
        }
    }
}
