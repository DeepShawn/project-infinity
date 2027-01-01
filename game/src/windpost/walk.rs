//! The two nib masks create the rooms and the seams. Walking still uses
//! the ordinary fixed-step chamber. This code never sets a player's pose.
mod pilot;
pub mod shadow;
#[cfg(test)]
mod tests;
use super::airmail::Postcard;
use crate::{
    level::{Level, Mood, Stuff},
    levels,
};
use inf_core::{V4, v4};
use inf_dimension::maze::{
    Cell,
    weave::{SIDE, TILES, Tile, Weave},
};
use inf_physics::ink::{PAGE, ROWS, WIDTH};
pub use pilot::{Move, Walker};

pub const COLS: usize = WIDTH / SIDE;
pub const LINES: usize = ROWS / SIDE;
const _: () = assert!(COLS * SIDE == WIDTH && LINES * SIDE == ROWS);

/// Map the bottom-left of the paper to the starting tile in the chamber.
fn index(x: usize, y: usize) -> usize {
    x / COLS + (SIDE - 1 - y / LINES) * SIDE
}

pub struct Map {
    pub tiles: [Tile; TILES],
    pub weave: Weave,
    pub picture: Box<[u8]>,
}
impl Map {
    pub fn from_letter(c: &Postcard) -> Option<Self> {
        let v: Vec<u8> = (0..PAGE).map(|i| c.at(i)).collect();
        Self::new(v.into_boxed_slice())
    }
    pub fn new(v: Box<[u8]>) -> Option<Self> {
        if v.len() != PAGE || v.iter().any(|b| *b > 3) || v.iter().fold(0, |a, b| a | *b) != 3 {
            return None;
        }
        let mut tiles = [Tile::default(); TILES];
        for (i, &b) in v.iter().enumerate() {
            if b == 0 {
                continue;
            }
            let (x, y) = (i % WIDTH, i / WIDTH);
            let t = &mut tiles[index(x, y)];
            t.overlap += u16::from(b == 3);
            for c in 0..2 {
                if b & (1 << c) == 0 {
                    continue;
                }
                t.pigment[c] += 1;
                if x + 1 < WIDTH && (x + 1) % COLS == 0 && v[i + 1] & (1 << c) != 0 {
                    t.right[c] += 1;
                }
                if y > 0 && y % LINES == 0 && v[i - WIDTH] & (1 << c) != 0 {
                    t.down[c] += 1;
                }
            }
        }
        let weave = Weave::new(&tiles);
        Some(Self {
            weave,
            tiles,
            picture: v,
        })
    }
    pub fn centre(&self, c: Cell) -> V4 {
        levels::cell_at(&self.weave.maze, c)
    }
    pub fn level(&self) -> Level {
        let m = &self.weave.maze;
        let mut level = levels::maze_walls(m, Mood::Dusk);
        // A restart can render before the first tick. Spawn on the brass
        // plate, so the body needn't be pushed up out of it on idle frames.
        level.start.pos.y += levels::MAZE_PLATE;
        level.name = "画中迷城".into();
        level.intro = "金笔修两岸，青笔画一座桥。".into();
        // Inlay the thresholds on both floors. They do not obstruct the
        // central line. The same geometry participates in collision tests.
        for &tile in &self.weave.shafts {
            for b in 0..2 {
                let pos = self.centre([tile as i32 % 4, tile as i32 / 4, b]);
                for k in [-1., 1.] {
                    let p = pos + V4::X * (k * 0.65);
                    let h = v4(0.076, 0., 0.75, 0.86);
                    level.block4(
                        0,
                        p - h,
                        p + h + V4::Y * 0.018,
                        if b == 0 { Stuff::Brass } else { Stuff::Light },
                    );
                }
            }
        }
        level
    }
    pub fn next(&self, c: Cell, mv: Move) -> Option<Cell> {
        let m = &self.weave.maze;
        let (axis, d) = mv.axis(c);
        if !(0..3).all(|j| c[j] >= 0 && c[j] < m.size[j]) || !m.passage(c, axis, d) {
            return None;
        }
        let mut next = c;
        next[axis] += d;
        Some(next)
    }
    pub fn hint(&self, c: Cell) -> Option<Move> {
        let m = &self.weave.maze;
        if !(0..3).all(|j| c[j] >= 0 && c[j] < m.size[j]) {
            return None;
        }
        let path = m.solve(c, m.goal, false)?;
        let next = *path.get(1)?;
        Move::ALL
            .into_iter()
            .find(|&mv| self.next(c, mv) == Some(next))
    }
}
