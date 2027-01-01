//! Reversible six-channel lattice gas. An ink chamber and a walled street
//! have a common seam with a cyclic shift. No random stream or per-tick
//! snapshots are needed to undo a stroke.
pub const WIDTH: usize = 48;
pub const ROWS: usize = 44;
pub const PAGE: usize = WIDTH * ROWS;
pub const MARKS: usize = 8;
const STEP: usize = WIDTH / MARKS;
const SIZE: usize = 2 * PAGE;
const BITS: u8 = 0x3f;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Passing {
    /// Downward flux at the seam before and after the sideways shift.
    pub paper: [u32; MARKS],
    pub street: [u32; MARKS],
}

#[derive(Clone)]
pub struct Gas {
    lattice: Box<[u8]>,
    other: Box<[u8]>,
    wall: Box<[bool]>,
    paint: Option<Paint>,
    tick: u32,
}

#[derive(Clone)]
struct Paint {
    labels: Box<[u8]>,
    other: Box<[u8]>,
}

/// A dye bit belongs to a moving particle. It follows the permutation of
/// the whole site, even if its own subset would not collide on its own.
/// An alternating triple must turn in the same sense as the opposing pairs.
#[inline]
fn carry(occupied: u8, subset: u8, right: bool) -> u8 {
    match occupied {
        21 | 42 | 9 | 18 | 36 | 54 | 45 | 27 => {
            if right {
                (subset << 1 | subset >> 5) & BITS
            } else {
                (subset << 5 | subset >> 1) & BITS
            }
        }
        _ => subset,
    }
}
#[inline]
fn collision(b: u8, right: bool) -> u8 {
    carry(b, b, right)
}

// Odd rows start half a column to the right. Row zero is at the top.
// Return the destination and the column reached before rotating the seam.
#[inline]
fn edge(i: usize, d: usize, shift: usize) -> (usize, usize) {
    let (x, y) = (i % WIDTH, i / WIDTH);
    let odd = y & 1;
    let (xx, yy) = match d {
        0 => (x + 1, y),
        1 => (x + odd, y + 1),
        2 => (x + odd + WIDTH - 1, y + 1),
        3 => (x + WIDTH - 1, y),
        4 => (x + odd + WIDTH - 1, y.wrapping_sub(1)),
        _ => (x + odd, y.wrapping_sub(1)),
    };
    if yy >= 2 * ROWS {
        return (SIZE, 0);
    }
    let offset = if y == ROWS - 1 && yy == ROWS {
        shift
    } else if y == ROWS && yy == ROWS - 1 {
        WIDTH - shift
    } else {
        0
    };
    ((xx + offset) % WIDTH + WIDTH * yy, xx % WIDTH)
}

impl Gas {
    /// The first page is clear. Street cells use the corresponding
    /// bit of the solid mask and begin empty.
    pub fn new(ink: &[u8], walls: &[bool]) -> Option<Self> {
        if ink.len() != PAGE || walls.len() != PAGE || ink.iter().any(|&v| v > BITS) {
            return None;
        }
        let mut lattice = vec![0; SIZE].into_boxed_slice();
        lattice[..PAGE].copy_from_slice(ink);
        let mut wall = vec![false; SIZE].into_boxed_slice();
        wall[PAGE..].copy_from_slice(walls);
        Some(Self {
            lattice,
            other: vec![0; SIZE].into_boxed_slice(),
            wall,
            paint: None,
            tick: 0,
        })
    }
    /// The second ink is a subset of occupied directions, never an extra
    /// velocity field. It cannot affect flux or collision decisions.
    pub fn tinted(ink: &[u8], second: &[u8], walls: &[bool]) -> Option<Self> {
        if second.len() != PAGE || ink.iter().zip(second).any(|(&a, &b)| b & !a != 0) {
            return None;
        }
        let mut g = Self::new(ink, walls)?;
        let mut labels = vec![0; SIZE].into_boxed_slice();
        labels[..PAGE].copy_from_slice(second);
        g.paint = Some(Paint {
            labels,
            other: vec![0; SIZE].into_boxed_slice(),
        });
        Some(g)
    }
    pub fn labels(&self) -> Option<&[u8]> {
        self.paint.as_ref().map(|p| p.labels.as_ref())
    }
    /// Occupied slots that have retained their original owner.
    pub fn returned(&self, ink: &[u8], second: &[u8]) -> Option<u32> {
        let labels = self.labels()?;
        if ink.len() != PAGE
            || second.len() != PAGE
            || ink
                .iter()
                .zip(second)
                .any(|(&b, &v)| b > BITS || v & !b != 0)
        {
            return None;
        }
        Some(
            (0..PAGE)
                .map(|i| (self.lattice[i] & ink[i] & !(second[i] ^ labels[i])).count_ones())
                .sum(),
        )
    }
    pub fn cells(&self) -> &[u8] {
        &self.lattice
    }
    pub fn time(&self) -> u32 {
        self.tick
    }
    /// Lost particles are not counted as recovered even when the cell
    /// has the same density. Every comparison includes direction.
    pub fn overlap(&self, ink: &[u8]) -> Option<u32> {
        if ink.len() != PAGE || ink.iter().any(|&v| v > BITS) {
            return None;
        }
        Some(
            self.lattice
                .iter()
                .zip(ink)
                .map(|(a, b)| (a & b).count_ones())
                .sum(),
        )
    }
    pub fn advance(&mut self, mark: usize) -> Option<Passing> {
        if mark >= MARKS || self.tick == u32::MAX {
            return None;
        }
        let mut record = Passing::default();
        self.propagate::<false>(mark, &mut record);
        self.tick += 1;
        Some(record)
    }
    pub fn back(&mut self, mark: usize) -> bool {
        if mark >= MARKS || self.tick == 0 {
            return false;
        }
        self.tick -= 1;
        self.propagate::<true>(mark, &mut Passing::default());
        true
    }
    fn propagate<const UNDO: bool>(&mut self, mark: usize, record: &mut Passing) {
        self.other.fill(0);
        if let Some(p) = &mut self.paint {
            p.other.fill(0);
        }
        let shift = mark * STEP;
        let time = self.tick as usize;
        for (i, &b) in self.lattice.iter().enumerate() {
            if b == 0 {
                continue;
            }
            let colour = self.paint.as_ref().map_or(0, |p| {
                if UNDO {
                    p.labels[i]
                } else {
                    carry(b, p.labels[i], (i ^ time) & 1 == 0)
                }
            });
            let mut bits = if UNDO {
                b
            } else {
                collision(b, (i ^ time) & 1 == 0)
            };
            while bits != 0 {
                let k = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let d = if UNDO { (k + 3) % 6 } else { k };
                let (j, x) = edge(i, d, shift);
                let (site, slot) = if j == SIZE || self.wall[j] {
                    (i, (k + 3) % 6)
                } else {
                    if !UNDO && i < PAGE && j >= PAGE {
                        record.paper[x / STEP] += 1;
                        record.street[j % WIDTH / STEP] += 1;
                    }
                    (j, k)
                };
                self.other[site] |= 1 << slot;
                if colour & (1 << k) != 0
                    && let Some(p) = &mut self.paint
                {
                    p.other[site] |= 1 << slot
                }
            }
        }
        if UNDO {
            for (i, b) in self.other.iter_mut().enumerate() {
                if *b != 0 {
                    let right = (i ^ time) & 1 != 0;
                    if let Some(p) = &mut self.paint {
                        p.other[i] = carry(*b, p.other[i], right);
                    }
                    *b = collision(*b, right);
                }
            }
        }
        std::mem::swap(&mut self.lattice, &mut self.other);
        if let Some(p) = &mut self.paint {
            std::mem::swap(&mut p.labels, &mut p.other);
        }
    }
}

#[cfg(test)]
mod tests;
