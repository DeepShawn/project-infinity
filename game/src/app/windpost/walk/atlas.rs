//! Every fleck on the floor comes from one occupied cell of the picture.
//! W carries the two sets apart. The renderer slices and clips both sets
//! in the same coordinate system as the walls.
use super::{Gallery, number};
use crate::{
    app::pen::*,
    levels::CELL,
    windpost::walk::{COLS, LINES},
};
use inf_core::{V4, v4};
use inf_dimension::maze::weave::{TILES, tile_cell};
use inf_physics::ink::{ROWS, WIDTH};
use inf_renderer::{
    Align,
    chamber::{Beam, Lamp, Mote},
};

pub(super) const COLOURS: [[f32; 3]; 2] = [BRASS, [0.38, 0.88, 0.94]];
impl Gallery {
    pub(super) fn illuminate(&mut self) {
        let eye = self.feet();
        for (n, tint) in COLOURS.into_iter().enumerate() {
            let start = self.map.centre([0, 0, n as i32]);
            for (i, mask) in self.map.picture.iter().enumerate() {
                if mask & (1 << n) == 0 {
                    continue;
                }
                let x = (i % WIDTH) as f64;
                let y = (ROWS - 1 - i / WIDTH) as f64;
                let pos = start
                    + v4(
                        ((x + 0.5) / COLS as f64 - 0.5) * CELL,
                        0.047,
                        -((y + 0.5) / LINES as f64 - 0.5) * CELL,
                        0.,
                    );
                // The drawing can be completely filled in. Bound work by
                // distance in 4-space even then, including mid-crossing.
                if (pos - eye).dot(pos - eye) > 11.0 {
                    continue;
                }
                self.scene.motes.push(Mote {
                    space: 0,
                    pos,
                    size: 0.029,
                    color: of(tint, 0.91),
                });
            }
            for &shaft in &self.map.weave.shafts {
                let p = self.map.centre(tile_cell(shaft + n * TILES));
                self.scene.lamps.push(Lamp {
                    space: 0,
                    pos: p + V4::Y * 1.75,
                    color: tint.map(|v| v * 0.95),
                    reach: 2.95,
                });
                for k in [-1., 1.] {
                    let foot = p + V4::X * (0.65 * k);
                    self.scene.beams.push(Beam {
                        space: 0,
                        a: foot,
                        b: foot + V4::Y * 2.04,
                        width: 0.016,
                        color: of(tint, 0.95),
                    });
                }
            }
        }
        // These rails are real 4D line segments. They become visible as
        // the perpendicular slice comes level with the two ink wells.
        for &shaft in &self.map.weave.shafts {
            let p = self.map.centre(tile_cell(shaft));
            for k in [-1., 1.] {
                let a = p + v4(0., 0.06, 0.60 * k, 0.);
                self.scene.beams.push(Beam {
                    space: 0,
                    a,
                    b: a + V4::W * CELL,
                    width: 0.025,
                    color: of(IVORY, 0.8),
                });
            }
        }
    }
    /// World north is -Z. Fractions of the W separation fade the marker
    /// between the sheets. There is no UI clock advancing a fake marker.
    pub(super) fn sheet(&self, p: &mut Pen, n: usize, x: f32, y: f32, side: f32) {
        let step = side * 0.25;
        let u = side / 108.;
        let tint = COLOURS[n];
        let lower = self.map.centre([0, 0, n as i32]);
        let delta = (self.feet() - lower) / CELL;
        let weight = (1. - delta.w.abs() as f32).max(0.);
        let ink = of(tint, 0.54 + weight * 0.36);
        let outline = of(IVORY, 0.48 + weight * 0.41);
        let m = &self.map.weave.maze;
        p.ui.rect(
            x - 5. * u,
            y - 5. * u,
            side + 10. * u,
            side + 10. * u,
            7. * u,
            of(INK, 0.88),
        );
        let name = if n == 0 { "金笔" } else { "青笔" };
        p.ui.rect(
            x + side * 0.5 - 23. * u,
            y - 20. * u,
            46. * u,
            15. * u,
            6. * u,
            of(INK, 0.86),
        );
        p.text(
            x + side * 0.5,
            y - 8. * u,
            12. * u,
            name,
            Align::Center,
            of(tint, 1.),
        );
        for i in 0..TILES {
            let c = tile_cell(i + TILES * n);
            let (l, b) = (x + c[0] as f32 * step, y + side - c[1] as f32 * step);
            let (r, t) = (l + step, b - step);
            let (cx, cy) = ((l + r) * 0.5, (b + t) * 0.5);
            let visit = self.seen & (1u32 << number(c)) != 0;
            let density = self.map.tiles[i].pigment[n] as f32 / (COLS * LINES) as f32;
            p.ui.rect(
                l,
                t,
                step,
                step,
                0.,
                of(tint, 0.16 * density + if visit { 0.16 } else { 0. }),
            );
            // Two by two footprint, making even a single pen point visible.
            for sy in (0..LINES).step_by(2) {
                let yy = (3 - c[1] as usize) * LINES + sy;
                for sx in (0..COLS).step_by(2) {
                    let xx = c[0] as usize * COLS + sx;
                    let ix = yy * WIDTH + xx;
                    let bit = self.map.picture[ix]
                        | self.map.picture[ix + 1]
                        | if sy + 1 < LINES {
                            self.map.picture[ix + WIDTH] | self.map.picture[ix + WIDTH + 1]
                        } else {
                            0
                        };
                    if bit & (1 << n) != 0 {
                        let dx = step / COLS as f32;
                        let dy = step / LINES as f32;
                        p.ui.rect(
                            l + sx as f32 * dx,
                            t + sy as f32 * dy,
                            2. * dx,
                            dy * (LINES - sy).min(2) as f32,
                            0.,
                            of(tint, 0.29),
                        );
                    }
                }
            }
            if !m.passage(c, 0, 1) {
                p.ui.line(r, t, r, b, 1.52 * u, outline);
            }
            if !m.passage(c, 1, 1) {
                p.ui.line(l, t, r, t, 1.52 * u, outline);
            }
            if c[0] == 0 {
                p.ui.line(l, t, l, b, 1.52 * u, outline);
            }
            if c[1] == 0 {
                p.ui.line(l, b, r, b, 1.52 * u, outline);
            }
            if self.map.weave.shafts.contains(&i) {
                p.ui.ring(cx, cy, step * 0.32, 1.6 * u, ink);
                p.ui.ring(cx, cy, step * 0.20, 0.8 * u, ink);
            } else if c == m.goal {
                let s = step * 0.3;
                for a in [-1., 1.] {
                    for b in [-1., 1.] {
                        p.ui.line(cx + a * s, cy, cx, cy + b * s, 2. * u, of(BRASS, 1.));
                    }
                }
            } else if visit {
                p.ui.disc(cx, cy, 1.55 * u, ink)
            }
        }
        let pos = [
            x + (delta.x as f32 + 0.5) * step,
            y + side + (delta.z as f32 - 0.5) * step,
        ];
        if weight > 0.001 {
            let [cx, cy] = pos;
            if let Some(a) = self.session.me() {
                let dir = a.frame.c[2] * -1.;
                p.ui.line(
                    cx,
                    cy,
                    cx + dir.x as f32 * 0.4 * step,
                    cy + dir.z as f32 * 0.4 * step,
                    1.7 * u,
                    of(IVORY, weight),
                );
            }
            p.ui.disc(cx, cy, 4.9 * u, of(INK, weight));
            p.ui.disc(cx, cy, 3.4 * u, of(IVORY, weight));
        }
    }
}
