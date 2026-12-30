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
    tick: u32,
}

#[inline]
fn collision(b: u8, right: bool) -> u8 {
    match b {
        0b010101 | 0b101010 => b ^ BITS,
        // Opposing particles, or opposing holes.
        9 | 18 | 36 | 54 | 45 | 27 => {
            if right {
                (b << 1 | b >> 5) & BITS
            } else {
                (b << 5 | b >> 1) & BITS
            }
        }
        _ => b,
    }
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
            tick: 0,
        })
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
        let shift = mark * STEP;
        let time = self.tick as usize;
        for (i, &b) in self.lattice.iter().enumerate() {
            if b == 0 {
                continue;
            }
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
                if j == SIZE || self.wall[j] {
                    self.other[i] |= 1 << ((k + 3) % 6);
                } else {
                    self.other[j] |= 1 << k;
                    if !UNDO && i < PAGE && j >= PAGE {
                        record.paper[x / STEP] += 1;
                        record.street[j % WIDTH / STEP] += 1;
                    }
                }
            }
        }
        if UNDO {
            for (i, b) in self.other.iter_mut().enumerate() {
                if *b != 0 {
                    *b = collision(*b, (i ^ time) & 1 != 0);
                }
            }
        }
        std::mem::swap(&mut self.lattice, &mut self.other);
    }
}

#[cfg(test)]
mod tests;
