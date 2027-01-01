//! A print on the inner surface of each closed face. One layer of ink
//! per sheet. The relief is drawn in the same coordinates as the walls,
//! so turning the view changes its perspective and a corner hides it.
use super::{Gallery, Map, Move, atlas::COLOURS};
use crate::{app::pen::of, level::EYE, levels::CELL};
use inf_core::V4;
use inf_dimension::maze::{
    Cell,
    weave::{TILES, tile_cell},
};
use inf_physics::ink::{ROWS, WIDTH};
use inf_renderer::chamber::Beam;

const HALF: f64 = 0.5 * CELL;
// Leave two centimetres between the inside face and the inlay.
const REACH: f64 = HALF - 0.09 - 0.02;
const DOT: f64 = 0.014;

/// Consecutive dots on a row share a single line. A checkerboard takes
/// at most 24 × 44 lines. Form them once, not at every redraw.
pub(super) struct Print {
    pub(super) rows: [Vec<[u8; 3]>; 2],
}
impl Print {
    pub(super) fn new(map: &Map) -> Self {
        let rows = std::array::from_fn(|n| {
            let mut parts = Vec::new();
            for (y, row) in map.picture.chunks_exact(WIDTH).enumerate() {
                let mut x = 0;
                while x < WIDTH {
                    let left = x;
                    while x < WIDTH && row[x] & (1 << n) != 0 {
                        x += 1
                    }
                    if left < x {
                        parts.push([left as u8, x as u8, y as u8])
                    }
                    x += 1;
                }
            }
            parts
        });
        Self { rows }
    }
}
#[derive(Clone, Copy)]
struct Panel {
    at: V4,
    right: V4,
    weight: f32,
    tint: [f32; 3],
}
impl Panel {
    fn line(&self, out: &mut Vec<Beam>, a: [f64; 2], b: [f64; 2], width: f32, k: f32) {
        let point = |[x, y]: [f64; 2]| self.at + self.right * x + V4::Y * y;
        out.push(Beam {
            space: 0,
            a: point(a),
            b: point(b),
            width,
            color: of(self.tint, k * self.weight),
        })
    }
    fn mark(&self, out: &mut Vec<Beam>, pos: [f64; 2], r: f64) {
        let [x, y] = pos;
        for dx in [-r, r] {
            for dy in [-r, r] {
                self.line(out, [x + dx, y], [x, y + dy], 0.006, 0.98);
            }
        }
    }
    fn decorate(&self, out: &mut Vec<Beam>, cell: Cell, rows: &[[u8; 3]]) {
        for s in [-1., 1.] {
            // Vertical ribs connect the carvings to the floor and roof.
            for x in [0.83, 0.88] {
                self.line(out, [s * x, -EYE], [s * x, 2.5 - EYE], 0.007, 0.36)
            }
            self.line(out, [0.83 * s, -1.22], [0.83 * s, -0.52], 0.012, 0.85);
            self.line(out, [0.47 * s, 0.], [0.81 * s, 0.], 0.004, 0.37);
            self.mark(out, [0.465 * s, 0.], 0.018);
            self.line(
                out,
                [-1.05, s * 1.176 - 0.37],
                [1.05, s * 1.176 - 0.37],
                0.011,
                0.65,
            );
            for t in [-1., 1.] {
                self.line(
                    out,
                    [s * 0.355, t * 0.355],
                    [s * 0.285, t * 0.355],
                    0.005,
                    0.61,
                );
                self.line(
                    out,
                    [s * 0.39, t * 0.32],
                    [s * 0.39, t * 0.248],
                    0.005,
                    0.61,
                );
                self.line(
                    out,
                    [s * 0.39, t * 0.32],
                    [s * 0.355, t * 0.355],
                    0.005,
                    0.61,
                );
            }
        }
        // Turn the bottom-left tile into the bottom-left mark, just as
        // on the small map. The diamond marks this room.
        for col in 0..4 {
            for row in 0..4 {
                let pos = [
                    (col as f64 - 1.5) * 0.045,
                    (row as f64 - 1.5) * 0.045 - 0.525,
                ];
                if col == cell[0] && row == cell[1] {
                    self.mark(out, pos, 0.021);
                } else {
                    self.line(
                        out,
                        [pos[0] - 0.005, pos[1]],
                        [pos[0] + 0.005, pos[1]],
                        0.006,
                        0.39,
                    );
                }
            }
        }
        let x = |v: u8| (f64::from(v) - WIDTH as f64 * 0.5) * DOT;
        for &[a, b, j] in rows {
            let y = (ROWS as f64 * 0.5 - f64::from(j) - 0.5) * DOT;
            self.line(out, [x(a), y], [x(b), y], 0.008, 0.80);
        }
    }
}
fn sides(map: &Map, cell: Cell) -> [(V4, V4, bool); 6] {
    let open = |dir| map.next(cell, dir).is_some();
    let rise = cell[2] == 0;
    [
        (-V4::Z, V4::X, open(Move::North)),
        (V4::Z, -V4::X, open(Move::South)),
        (V4::X, V4::Z, open(Move::East)),
        (-V4::X, -V4::Z, open(Move::West)),
        (V4::W, V4::Z, rise && open(Move::Across)),
        (-V4::W, -V4::Z, !rise && open(Move::Across)),
    ]
}
impl Gallery {
    pub(super) fn hang(&mut self, pos: V4, axes: inf_core::M4, mix: f32) {
        if let Some(m) = self.scene.moods.first_mut() {
            // Ink on midnight ceramic. The glaze changes as the camera
            // passes between the two sheets.
            m.tone = [
                0.098 - 0.064 * mix,
                0.072 + 0.042 * mix,
                0.085 + 0.080 * mix,
            ];
            m.bright = 1.07;
            m.sun_color = [1. - 0.41 * mix, 0.78 + 0.17 * mix, 0.56 + 0.44 * mix];
            m.zenith = [0.014, 0.015, 0.049];
            m.horizon = [0.17, 0.14 + 0.13 * mix, 0.24 + 0.09 * mix];
        }
        let hidden = axes.c[3];
        let gaze = -axes.c[2];
        for i in 0..2 * TILES {
            let cell = tile_cell(i);
            let q = self.map.centre(cell) + V4::Y * EYE;
            let to = q - pos;
            if to.dot(to) > 25. {
                continue;
            }
            let n = i / TILES;
            for (normal, right, passage) in sides(&self.map, cell) {
                if passage {
                    continue;
                }
                let at = q + normal * REACH;
                let v = at - pos;
                let range = v.dot(v);
                if v.dot(normal) <= 0. || gaze.dot(v) < -0.48 || range > 16. {
                    continue;
                }
                // Cull a wall print only when its entire supporting plane
                // misses the slice. The renderer clips the remaining runs.
                let outside = hidden.dot(v).abs() - hidden.dot(right).abs() * 1.05;
                if outside > 0.35 {
                    continue;
                }
                let distance = range.sqrt();
                let weight = ((4. - distance) * 0.62).clamp(0., 1.) as f32;
                let panel = Panel {
                    at,
                    right,
                    weight,
                    tint: COLOURS[n],
                };
                let rows = &self.print.rows[n];
                panel.decorate(&mut self.scene.beams, cell, rows)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use inf_physics::ink::PAGE;
    #[test]
    fn both_prints_retain_each_dot_including_isolated_endpoints() {
        for pattern in 0..7 {
            let p: Vec<_> = (0..PAGE)
                .map(|i| match pattern {
                    0 => 3,
                    1 => {
                        if i == 0 || i == PAGE - 1 {
                            3
                        } else {
                            0
                        }
                    }
                    2 => 1 + (i % 2) as u8,
                    k => ((i / 13 + i * k + i / WIDTH) % 4) as u8,
                })
                .collect();
            let m = Map::new(p.clone().into_boxed_slice()).unwrap();
            let print = Print::new(&m);
            let mut merged = vec![0; PAGE];
            for (layer, spans) in print.rows.iter().enumerate() {
                assert!(spans.len() <= ROWS * WIDTH / 2);
                for &[lo, hi, y] in spans {
                    assert!(lo < hi && hi as usize <= WIDTH);
                    for x in lo..hi {
                        let dot = &mut merged[usize::from(x) + WIDTH * usize::from(y)];
                        assert_eq!(*dot & (1 << layer), 0);
                        *dot |= 1 << layer;
                    }
                }
            }
            assert_eq!(p, merged)
        }
    }
    #[test]
    fn a_print_never_closes_a_corridor_or_a_shaft() {
        let map = Map::new(vec![3; PAGE].into_boxed_slice()).unwrap();
        let mut passages = 0;
        for i in 0..2 * TILES {
            let cell = tile_cell(i);
            for (normal, right, open) in sides(&map, cell) {
                let step = [normal.x as i32, -normal.z as i32, normal.w as i32];
                let dim = step.iter().position(|&v| v != 0).unwrap();
                assert_eq!(open, map.weave.maze.passage(cell, dim, step[dim]));
                assert_eq!(normal.dot(right), 0.);
                passages += usize::from(open)
            }
        }
        assert_eq!(passages, 62);
    }
}
