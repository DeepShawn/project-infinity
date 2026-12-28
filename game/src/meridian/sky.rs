//! Triangulation along the optical axis of a reference telescope.
//!
//! In AU, a unit baseline is b=(x,y,0). A rectified pinhole camera at b
//! measures (X.xy-b)/X.z. A point on the reference ray at D has bearing
//! -b/D. At 1024 detector units per unit tangent, a whole focus tick moves
//! this prediction by one. No star identities travel with the images.

pub const LAST: u8 = 84;
pub const POSTS: usize = 6;
pub const TIMES: usize = 4;
pub const EYES: usize = POSTS * TIMES + 1;
pub const STARS: usize = 1 + POSTS + (EYES - 1) * 2;
const FOCAL: f64 = 1024.;
pub(super) const TOLERANCE: f64 = 0.18;
pub type Pos = [f64; 2];
pub type Star = [f64; 3];

pub fn au(k: u8) -> f64 {
    FOCAL / f64::from(16 + k.min(LAST))
}
/// Rational points on the upper half of a circle, rotated 90 degrees.
pub fn camera(eye: usize) -> Pos {
    let t = eye as f64 - 12.;
    let den = 169. + t * t;
    [(169. - t * t) / den, 26. * t / den]
}

#[derive(Clone)]
pub struct Sky {
    pub sources: [Star; STARS],
}
impl Sky {
    /// A cloud already exists before the player visits any station.
    /// No re-rolling or moving a star on obtaining new measurements.
    pub fn build(seed: u64) -> Self {
        let a = 1 + ((seed / 13) % 12) as usize;
        let c = (seed % 13) as usize;
        let dist = |i| au(6 + 6 * ((a * i + c) % 13) as u8);
        let mut sources = [[0.; 3]; STARS];
        sources[0][2] = dist(0);
        let mut i = 1;
        // Put a real foreground emitter on the sightline to each intended
        // alias. The line is extended by the player beyond that emitter.
        let mut emit = |eye, slot| {
            let [x, y] = camera(eye);
            let scale = 1. - 4. / dist(slot);
            sources[i] = [x * scale, y * scale, 4.];
            i += 1;
        };
        for k in 0..POSTS {
            emit(0, k + 1);
            for t in 0..TIMES {
                let eye = 1 + TIMES * k + t;
                emit(eye, k + 1);
                emit(eye, 1 + POSTS + (k + t) % POSTS);
            }
        }
        // Remove the ordering of the construction even for presentation.
        sources.rotate_left((seed % STARS as u64) as usize);
        Self { sources }
    }
    pub fn expose(&self, eye: usize) -> Plate {
        let b = camera(eye);
        let dots = self
            .sources
            .map(|s| [(s[0] - b[0]) * FOCAL / s[2], (s[1] - b[1]) * FOCAL / s[2]]);
        Plate { b, dots }
    }
}

#[derive(Clone, Debug)]
pub struct Plate {
    pub b: Pos,
    pub dots: [Pos; STARS],
}
impl Plate {
    /// Signed along and across the line traced by moving the trial plane.
    /// Even confusing alignments inside the image are only measured here.
    pub fn residual(&self, k: u8, [x, y]: Pos) -> Pos {
        let [u, v] = self.b;
        let d = FOCAL / au(k);
        [x * u + y * v + d, y * u - x * v]
    }
    pub fn candidate(&self, k: u8) -> bool {
        k <= LAST
            && self.dots.iter().any(|&dot| {
                let [x, y] = self.residual(k, dot);
                x * x + y * y < TOLERANCE * TOLERANCE
            })
    }
    pub fn mask(&self) -> u128 {
        (0..=LAST).fold(0, |m, k| m | (u128::from(self.candidate(k)) << k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stereo_can_lie_but_two_other_stations_always_disambiguate() {
        let mut trials = 0;
        for seed in 0..156 {
            let sky = Sky::build(seed);
            let visible: [_; EYES] = std::array::from_fn(|i| sky.expose(i).mask());
            let primary = visible[0];
            assert_eq!(primary.count_ones(), 7);
            for i in 0..POSTS {
                for t in 0..TIMES {
                    let site = visible[1 + TIMES * i + t];
                    assert_eq!(site.count_ones(), 3);
                    assert_eq!((primary & site).count_ones(), 2);
                    for j in 0..i {
                        for u in 0..TIMES {
                            let m = primary & site & visible[1 + TIMES * j + u];
                            assert_eq!(m.count_ones(), 1);
                            let d = au(m.trailing_zeros() as u8);
                            assert!(sky.sources.contains(&[0., 0., d]));
                            trials += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(trials, 37440);
    }
    #[test]
    fn data_can_be_remeasured_with_no_access_to_the_scene() {
        for seed in [0, 7, 26, 153, u64::MAX] {
            let mut plate = Sky::build(seed).expose(0);
            let original = plate.mask();
            plate.dots.reverse();
            assert_eq!(plate.mask(), original);
            for p in &mut plate.dots {
                // Perturb each observation in the direction of the
                // epipolar line. No other star can make up for its loss.
                p[0] += 0.5 * plate.b[0];
                p[1] += 0.5 * plate.b[1];
            }
            assert_eq!(plate.mask(), 0);
        }
    }
}
