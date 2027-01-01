//! The 16 possible sets of four quarters share one immutable index buffer.
//! Within each set we retain the original triangle order (including the
//! perimeter skirts). Switching sets changes the draw range, not the mesh.
use super::visibility::{Bounds, Frustum};
use inf_universe::planet::{self, GRID, Tile, VERTS};
use std::ops::Range;

pub(crate) const FULL: u8 = 15;
const K: usize = GRID / 2;
const N: usize = GRID + 1;
const COUNT: u32 = ((K * K + 2 * K) * 6) as u32;
const _: () = assert!(GRID.is_multiple_of(2) && K.is_multiple_of(8));

const fn offsets() -> [u32; 17] {
    let mut table = [0; 17];
    let mut m = 0;
    while m < 16 {
        table[m + 1] = table[m] + COUNT * m.count_ones();
        m += 1;
    }
    table
}
const FIRST: [u32; 17] = offsets();

#[inline]
pub(super) fn range(mask: u8) -> Range<u32> {
    FIRST[mask as usize]..FIRST[mask as usize + 1]
}

// Interior quads in row-major order, followed by the four outer strips
// in precisely the same order as planet::indices.
#[inline]
pub(crate) fn bit(x: usize, y: usize) -> u8 {
    1 << (usize::from(x >= K) + 2 * usize::from(y >= K))
}
#[inline]
pub(crate) fn edge_bit(side: usize, k: usize) -> u8 {
    match side {
        0 => bit(k, 0),
        1 => bit(k, GRID),
        2 => bit(0, k),
        _ => bit(GRID, k),
    }
}
/// A sample lying on an internal boundary can be needed by either
/// adjacent quarter. Only the interior grid uses this mask.
#[inline]
pub(crate) fn touching(x: usize, y: usize) -> u8 {
    let cols = match x.cmp(&K) {
        std::cmp::Ordering::Less => 5,
        std::cmp::Ordering::Greater => 10,
        _ => FULL,
    };
    let rows = match y.cmp(&K) {
        std::cmp::Ordering::Less => 3,
        std::cmp::Ordering::Greater => 12,
        _ => FULL,
    };
    cols & rows
}
fn owner(i: usize) -> u8 {
    if i < GRID * GRID {
        bit(i % GRID, i / GRID)
    } else {
        let edge = i - GRID * GRID;
        edge_bit(edge / GRID, edge % GRID)
    }
}

pub(super) fn indices() -> Vec<u16> {
    let all = planet::indices();
    let mut v = Vec::with_capacity(FIRST[16] as usize);
    for m in 1..=FULL {
        for (i, quad) in all.chunks_exact(6).enumerate() {
            if m & owner(i) != 0 {
                v.extend_from_slice(quad);
            }
        }
        debug_assert_eq!(v.len(), range(m).end as usize);
    }
    v
}

/// Geometry is built once at tile installation. Boundary vertices are
/// included in both adjacent bounds. The shared centre belongs to all four.
pub(super) struct Quarters(pub(super) [Bounds; 4]);
impl Quarters {
    pub(super) fn new(tile: &Tile) -> Self {
        if tile.verts.len() != VERTS {
            // Synthetic test meshes can have a different number of vertices.
            return Self(std::array::from_fn(|_| Bounds::new(tile)));
        }
        Self(std::array::from_fn(|i| {
            let (x, y) = (i % 2 * K, i / 2 * K);
            let rows = (y..=y + K).flat_map(|j| &tile.verts[j * N + x..=j * N + x + K]);
            let a = N * (N + i / 2) + x;
            let b = N * (N + 2 + i % 2) + y;
            let mesh = rows
                .chain(&tile.verts[a..=a + K])
                .chain(&tile.verts[b..=b + K]);
            Bounds::over(tile, mesh)
        }))
    }

    /// Caller has already rejected patches outside the coarse envelope.
    pub(super) fn mask(&self, f: &Frustum, offset: [f32; 4]) -> u8 {
        let mut result = 0;
        for (i, b) in self.0.iter().enumerate() {
            if !f.misses(b, offset) {
                result |= 1 << i;
            }
        }
        result
    }
}

#[cfg(test)]
pub(super) mod tests;
