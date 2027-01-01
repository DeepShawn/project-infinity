//! A two-sheet ink maze. Three independently weighted trees plus two
//! shaft edges give one route out. Both ends lie on the same sheet.
use super::{Cell, Maze};

pub const SIDE: usize = 4;
pub const TILES: usize = SIDE * SIDE;
pub const SIZE: Cell = [SIDE as i32, SIDE as i32, 2];

/// Count samples covered by each pen and samples common to both. Right
/// and down count strokes crossing the respective boundary of this tile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub pigment: [u16; 2],
    pub overlap: u16,
    pub right: [u16; 2],
    pub down: [u16; 2],
}

#[derive(Debug, Clone)]
pub struct Weave {
    pub maze: Maze,
    /// Tile numbers ordered by bank, independent of the direction of travel.
    pub shafts: [usize; 2],
}
pub fn tile_cell(at: usize) -> Cell {
    [
        (at % SIDE) as i32,
        (at / SIDE % SIDE) as i32,
        (at / TILES) as i32,
    ]
}

fn bank(i: usize) -> usize {
    i % SIDE / (SIDE / 2)
}
fn distance(i: usize, j: usize) -> usize {
    (i % SIDE).abs_diff(j % SIDE) + (i / SIDE).abs_diff(j / SIDE)
}
fn shafts(tiles: &[Tile; TILES]) -> [usize; 2] {
    let value = |i: usize| {
        let q = tiles[i];
        // Prefer a pair of intersections, then the number of shared
        // samples, then the ink that would find a way across.
        [
            u32::from(q.overlap != 0),
            q.overlap as u32,
            u32::from(q.pigment[0]) + u32::from(q.pigment[1]),
        ]
    };
    let mut best = None;
    for i in 0..TILES {
        if bank(i) != 0 || distance(i, 0) < 2 {
            continue;
        }
        for j in 0..TILES {
            if bank(j) != 1 || distance(j, TILES - 1) < 2 || distance(i, j) < 3 {
                continue;
            }
            let a = value(i);
            let b = value(j);
            let score = [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, [i, j]))
            }
        }
    }
    // Tiles 8 and 3 fulfil all three constraints, even on empty paper.
    best.unwrap().1
}

impl Weave {
    /// Number of mandatory crossings from this location, independent of
    /// how many times a player has walked back through a shaft.
    pub fn crossings_left(&self, at: Cell) -> u8 {
        if at[2] != 0 {
            1
        } else if bank(at[0] as usize) == bank(self.shafts[0]) {
            2
        } else {
            0
        }
    }

    /// A shaft can also lead back to a component we just left.
    pub fn forward_shaft(&self, at: Cell) -> bool {
        let [x, y, z] = at;
        matches!(z, 0 | 1) && tile_cell(self.shafts[z as usize]) == [x, y, 0]
    }

    pub fn new(tiles: &[Tile; TILES]) -> Self {
        let mut m = Maze {
            size: SIZE,
            open: vec![[false; 3]; TILES * 2],
            start: tile_cell(0),
            goal: tile_cell(TILES - 1),
            path: vec![],
            w_steps: 0,
        };
        let mut components: [usize; 2 * TILES] = std::array::from_fn(|i| i);
        for colour in 0..2 {
            let mut edges = vec![];
            for (i, t) in tiles.iter().enumerate() {
                for (axis, (j, flux)) in [(i + 1, t.right), (i + SIDE, t.down)]
                    .into_iter()
                    .enumerate()
                {
                    if j >= TILES
                        || (axis == 0 && j % SIDE == 0)
                        || (colour == 0 && bank(i) != bank(j))
                    {
                        continue;
                    }
                    let mass = u32::from(t.pigment[colour]) + u32::from(tiles[j].pigment[colour]);
                    edges.push((std::cmp::Reverse((flux[colour], mass)), i, axis, j));
                }
            }
            // Total ordering includes tile number and axis; no dependence
            // on the stability of sort or on any particular hash function.
            edges.sort_unstable();
            for (_, i, axis, j) in edges {
                let a = colour * TILES + i;
                let b = colour * TILES + j;
                let (left, right) = (components[a], components[b]);
                if left == right {
                    continue;
                }
                m.open[a][axis] = true;
                for v in &mut components {
                    if *v == right {
                        *v = left
                    }
                }
            }
        }
        let shafts = shafts(tiles);
        for i in shafts {
            m.open[i][2] = true;
        }
        m.path = m
            .solve(m.start, m.goal, false)
            .expect("two distinct banks linked by a connected sheet");
        m.w_steps = m.path.windows(2).filter(|w| w[0][2] != w[1][2]).count() as u32;
        Self { maze: m, shafts }
    }
}

#[cfg(test)]
mod tests;
