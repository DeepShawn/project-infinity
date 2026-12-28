//! Micro-dithered guide camera. Each exposure records unordered integer
//! pixel bins. The solver only sees rectangles, not the original rays.
use super::sky::{EYES, LAST, Plate, Pos, STARS, Sky, TIMES, TOLERANCE};
const _: () = assert!(STARS <= 64);

pub const TAPS: usize = 16;
const SHIFT: [i16; 4] = [-3, -1, 1, 3]; // eighths of a pixel

#[derive(Clone, Copy, Debug)]
pub struct Cell {
    /// Edges on the detector, in eighths of a pixel. Half-open.
    pub left: [i16; 2],
    pub right: [i16; 2],
}
impl Cell {
    fn at(dot: Pos, shift: [i16; 2]) -> Self {
        let left = std::array::from_fn(|i| {
            let s = shift[i];
            let pixel = (dot[i] + 0.125 * f64::from(s) + 0.5).floor() as i16;
            8 * pixel - 4 - s
        });
        Self {
            left,
            right: left.map(|v| v + 8),
        }
    }
    fn intersect(self, other: Self) -> Option<Self> {
        let left: [i16; 2] = std::array::from_fn(|i| self.left[i].max(other.left[i]));
        let right: [i16; 2] = std::array::from_fn(|i| self.right[i].min(other.right[i]));
        (left[0] < right[0] && left[1] < right[1]).then_some(Self { left, right })
    }
    pub fn centre(self) -> Pos {
        std::array::from_fn(|i| f64::from(self.left[i] + self.right[i]) / 16.)
    }
    pub fn span(self) -> [u8; 2] {
        std::array::from_fn(|i| (self.right[i] - self.left[i]) as u8)
    }
    /// Recreate the one-pixel footprint containing the measured centre.
    /// For a selected exposure its whole intersection lies in this bin.
    pub fn footprint(self, index: usize) -> Option<Self> {
        if index >= TAPS {
            return None;
        }
        Some(Self::at(
            self.centre(),
            [SHIFT[index % 4], SHIFT[index / 4]],
        ))
    }
    fn diameter_squared(self) -> u16 {
        let [dx, dy] = self.span().map(u16::from);
        dx * dx + dy * dy
    }
}

struct Exposure([Cell; STARS]);

/// An intensity peak lands on one finite detector element. Reorder every
/// exposure so data association cannot depend on catalogue indices.
impl Exposure {
    fn sample(plate: &Plate, position: usize) -> Self {
        let offset = [SHIFT[position % 4], SHIFT[position / 4]];
        let mut bins = plate.dots.map(|p| Cell::at(p, offset));
        bins.sort_unstable_by_key(|r| r.left);
        bins.rotate_left((7 * position + 1) % STARS);
        Self(bins)
    }
    fn fuse(&mut self, incoming: Self) -> Option<()> {
        let mut used = 0u64;
        // An observation can contribute to only one track. Reject gaps or
        // a possible second match, even if the nearest peak looks convincing.
        for cell in &mut self.0 {
            let mut unique = None;
            for (j, &o) in incoming.0.iter().enumerate() {
                if let Some(overlap) = cell.intersect(o) {
                    let bit = 1u64 << j;
                    if unique.is_some() || used & bit != 0 {
                        return None;
                    }
                    unique = Some(overlap);
                    used |= bit;
                }
            }
            *cell = unique?;
        }
        Some(())
    }
}
#[derive(Clone)]
pub struct Stack {
    pub plate: Plate,
    pub error: f64,
    pub widest: Cell,
}
pub fn combine(plate: &Plate, positions: u16) -> Option<Stack> {
    if positions.count_ones() > 4 {
        return None;
    }
    let mut choices = (0..TAPS).filter(|i| positions & (1 << i) != 0);
    let mut stack = Exposure::sample(plate, choices.next()?);
    for i in choices {
        stack.fuse(Exposure::sample(plate, i))?;
    }
    let widest = *stack.0.iter().max_by_key(|p| p.diameter_squared())?;
    Some(Stack {
        plate: Plate {
            b: plate.b,
            dots: stack.0.map(Cell::centre),
        },
        error: f64::from(widest.diameter_squared()).sqrt() / 16.,
        widest,
    })
}

pub const TAKE: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Proof {
    pub taps: u16,
    pub focus: u8,
}

pub struct Reduction {
    pub plates: [Stack; 3],
    pub masks: [u128; 3],
    pub uncertainty: f64,
}
impl Reduction {
    pub fn widest(&self) -> Cell {
        self.plates
            .iter()
            .max_by_key(|s| s.widest.diameter_squared())
            .unwrap()
            .widest
    }
    pub fn ready(&self) -> bool {
        self.uncertainty < TOLERANCE && self.shared().count_ones() == 1
    }
    pub fn shared(&self) -> u128 {
        self.masks.iter().fold(u128::MAX, |a, &m| a & m)
    }
    pub fn aligned(&self, k: u8) -> usize {
        if k > LAST {
            return 0;
        }
        self.masks.iter().filter(|&&m| m & (1 << k) != 0).count()
    }
    pub fn choices(&self) -> impl Iterator<Item = u8> + '_ {
        (0..=LAST).filter(|&k| self.masks[0] & (1 << k) != 0)
    }
}

/// Same observers, a neighbouring sky. No access to source identity or
/// ground truth once the exposures have been taken.
pub struct Camera {
    raw: [Plate; 3],
}
impl Camera {
    pub fn new(seed: u64, pair: [usize; 2]) -> Option<Self> {
        let [a, b] = pair;
        if a == 0 || b >= EYES || a >= b || (a - 1) / TIMES == (b - 1) / TIMES {
            return None;
        }
        let sky = Sky::build(seed.wrapping_add(1));
        Some(Self {
            raw: [0, a, b].map(|i| sky.expose(i)),
        })
    }
    pub fn stack(&self, taps: u16) -> Option<Reduction> {
        if taps.count_ones() > TAKE {
            return None;
        }
        let [a, b, c] = self.raw.each_ref().map(|p| combine(p, taps));
        let plates = [a?, b?, c?];
        let uncertainty = plates.iter().map(|s| s.error).fold(0., f64::max);
        let masks = plates.each_ref().map(|s| s.plate.mask());
        Some(Reduction {
            plates,
            masks,
            uncertainty,
        })
    }
    pub fn check(&self, proof: Proof) -> bool {
        if proof.taps.count_ones() != TAKE || proof.focus > LAST {
            return false;
        }
        self.stack(proof.taps)
            .is_some_and(|r| r.uncertainty < TOLERANCE && r.shared() == 1 << proof.focus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scans() -> Vec<u16> {
        let p = Sky::build(7).expose(0);
        (0..=u16::MAX)
            .filter(|&taps| {
                taps.count_ones() == 4 && combine(&p, taps).is_some_and(|r| r.error < TOLERANCE)
            })
            .collect()
    }
    #[test]
    fn fractional_pixels_recover_the_exact_rays_on_every_plate() {
        let patterns = scans();
        assert_eq!(patterns.len(), 24);
        let mut missed = 0;
        for seed in 0..156 {
            let sky = Sky::build(seed);
            for eye in 0..EYES {
                let plate = sky.expose(eye);
                let intended = plate.mask();
                let board =
                    combine(&plate, patterns[(eye + seed as usize) % patterns.len()]).unwrap();
                assert!(board.error < TOLERANCE);
                assert_eq!(board.widest.span(), [2, 2]);
                assert_eq!(board.plate.mask(), intended);
                missed += (intended ^ combine(&plate, 1).unwrap().plate.mask()).count_ones();
            }
        }
        assert_eq!(missed, 11064);
    }
    #[test]
    fn four_exposures_must_bound_the_error_not_just_guess_a_distance() {
        let camera = Camera::new(7, [1, 17]).unwrap();
        let plan = 0x8421;
        let r = camera.stack(plan).unwrap();
        let focus = r.shared().trailing_zeros() as u8;
        assert_eq!(r.choices().count(), 7);
        assert_eq!(r.aligned(focus), 3);
        assert_eq!(r.plates.len(), 3);
        assert!(camera.check(Proof { taps: plan, focus }));
        assert!(!camera.check(Proof {
            taps: plan,
            focus: focus + 1
        }));
        assert!(!camera.check(Proof {
            taps: 0x000f,
            focus
        }));
        assert!(!camera.check(Proof {
            taps: plan - 1,
            focus
        }));
        assert!(!camera.check(Proof {
            taps: plan + 2,
            focus
        }));
        assert!(!camera.check(Proof {
            taps: plan,
            focus: 200
        }));
        assert!(camera.stack(0).is_none());
        for pair in [[0, 3], [1, 4], [3, 3], [19, 1], [1, 25], [usize::MAX, 0]] {
            assert!(Camera::new(3, pair).is_none());
        }
    }
    #[test]
    fn two_peaks_in_the_same_pixel_cannot_be_counted_twice() {
        let mut duplicate = Sky::build(1).expose(0);
        duplicate.dots[1] = duplicate.dots[0];
        assert!(combine(&duplicate, 0x8421).is_none());
        let mut shifted = Sky::build(1).expose(0);
        shifted.dots.reverse();
        assert_eq!(
            combine(&shifted, 0x1248).unwrap().plate.mask(),
            shifted.mask()
        );
    }
}
