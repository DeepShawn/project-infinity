//! Each occupied lattice cell is drawn from its actual six velocity bits.
//! The ticks on either page span six columns each, just like the flux meter.
use super::{Letter, MARKS, Phase, panel::Area};
use crate::app::{pen::*, touch::id};
use inf_physics::ink::{PAGE, ROWS, WIDTH};
use inf_renderer::Align;

const WATER: [f32; 3] = [0.37, 0.82, 0.92];
const HONEY: [f32; 3] = [1., 0.78, 0.43];
const DH: f32 = 0.8660254;
const INSET: f32 = 0.45;

pub(super) fn night(p: &mut Pen) {
    let (w, h) = (p.w, p.h);
    p.ui.grad(
        -2.,
        -2.,
        w + 4.,
        h + 4.,
        0.,
        of([0.054, 0.047, 0.071], 1.),
        of([0.014, 0.047, 0.071], 1.),
    );
    let scale = w.max(h);
    p.ui.glow(0., 0., 0.77 * scale, of(BRASS, 0.08));
    p.ui.glow(w, h, 0.73 * scale, of(BLUE, 0.09));
}

#[derive(Clone, Copy)]
struct Sheet {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    dx: f32,
    dy: f32,
}
impl Sheet {
    fn fit(a: Area) -> Self {
        let dx = ((a.w - 12. * a.u) / (WIDTH as f32 + 2. * INSET))
            .min((a.h - 23. * a.u) / (ROWS as f32 * DH + 2. * INSET));
        let (dy, w, h) = (dx * DH, dx * WIDTH as f32, dx * DH * ROWS as f32);
        let x = a.x + (a.w - w) * 0.5;
        let y = a.y + (a.h - h + 16. * a.u) * 0.5;
        Self { x, y, w, h, dx, dy }
    }
    fn cell(self, [sx, sy]: [f32; 2]) -> Option<[usize; 2]> {
        let x = sx - self.x;
        let y = sy - self.y;
        if !(0. ..self.w).contains(&x) || !(0. ..self.h).contains(&y) {
            return None;
        }
        let row = ((y / self.dy) as usize).min(ROWS - 1);
        let col = (x / self.dx + 0.25 - (row % 2) as f32 * 0.5) as usize;
        Some([col.min(WIDTH - 1), row])
    }
    fn xy(self, i: usize) -> [f32; 2] {
        let (x, y) = (i % WIDTH, i / WIDTH);
        [
            self.x + (0.25 + x as f32 + (y % 2) as f32 * 0.5) * self.dx,
            self.y + (y as f32 + 0.5) * self.dy,
        ]
    }
    fn pen(self, s: &mut Letter, p: &mut Pen) {
        let k = id("wind-paper");
        p.touch.area(k, self.x, self.y, self.w, self.h);
        for f in &p.touch.list {
            if f.owner != k || f.lost {
                continue;
            }
            if let Some(b) = self.cell(f.pos) {
                let start = if f.fresh { f.start } else { f.old };
                s.wind.stroke(self.cell(start).unwrap_or(b), b);
            }
        }
    }
    fn ground(self, p: &mut Pen, u: f32, colour: [f32; 3]) {
        let g = self.dx * INSET;
        let (x, y, w, h) = (self.x - g, self.y - g, self.w + 2. * g, self.h + 2. * g);
        p.ui.grad(
            x,
            y,
            w,
            h,
            g,
            of(mix(INK, colour, 0.082), 1.),
            of(mix(INK, colour, 0.020), 1.),
        );
        p.ui.stroke(x, y, w, h, g, 0.9 * u, of(colour, 0.36));
        for j in 1..MARKS {
            let x = self.x + self.w * j as f32 / MARKS as f32;
            p.ui.line(x, y, x, y + h, 0.8 * u, of(colour, 0.067));
            for (at, d) in [(y, 1.), (y + h, -1.)] {
                p.ui.line(x, at, x, at + d * 3. * u, u, of(colour, 0.6));
            }
        }
        for j in 1..6 {
            let at = self.y + self.h * j as f32 / 6.;
            p.ui.line(x, at, x + w, at, u, of(colour, 0.051));
        }
    }
    fn buildings(self, p: &mut Pen, walls: &[bool]) {
        // Adjacent sites within a row share a roof. This also bounds
        // primitive count on a dense street.
        for (y, row) in walls.chunks_exact(WIDTH).enumerate() {
            let mut x = 0;
            while x < WIDTH {
                if !row[x] {
                    x += 1;
                    continue;
                }
                let i = x;
                while x < WIDTH && row[x] {
                    x += 1
                }
                let [left, top] = self.xy(i + y * WIDTH);
                let w = self.dx * ((x - i) as f32 - 0.075);
                let sun = if y > 0 && walls[i + (y - 1) * WIDTH] {
                    0.21
                } else {
                    0.55
                };
                p.ui.grad(
                    left - self.dx * 0.46,
                    top - self.dy * 0.47,
                    w,
                    0.94 * self.dy,
                    0.10 * self.dy,
                    of(mix(INK, WATER, sun), 0.95),
                    of(mix(INK, BLUE, 0.16), 0.98),
                );
            }
        }
    }
    fn ink(self, p: &mut Pen, paper: [f32; 3], cells: &[u8], dye: Option<&[u8]>, view: u8) {
        const AXES: [[f32; 2]; 6] = [
            [1., 0.],
            [0.5, DH],
            [-0.5, DH],
            [-1., 0.],
            [-0.5, -DH],
            [0.5, -DH],
        ];
        for (i, &both) in cells.iter().enumerate() {
            let blue = dye.map_or(0, |m| m[i]);
            let b = match view {
                1 => both & !blue,
                2 => blue,
                _ => both,
            };
            if b == 0 {
                continue;
            }
            let [x, y] = self.xy(i);
            let n = b.count_ones() as f32;
            let key = blue & b;
            let pigment = if dye.is_none() {
                paper
            } else if key == b {
                WATER
            } else {
                HONEY
            };
            let h = self.dx;
            let r = (h * (0.15 + 0.073 * n)).max(0.64);
            if n > 1. {
                p.ui.glow(x, y, h * (1.8 + 0.13 * n), of(pigment, 0.14 + 0.024 * n));
            }
            if n == 1. && h >= 3.3 {
                let [a, c] = AXES[b.trailing_zeros() as usize];
                p.ui.line(
                    x - a * h * 0.59,
                    y - c * h * 0.59,
                    x,
                    y,
                    r,
                    of(pigment, 0.48),
                );
            }
            if key != 0 && key != b {
                // Where both inks are present the dot has a gold rim and a
                // blue core, with area proportional to the number of slots.
                p.ui.disc(x, y, r, of(HONEY, 1.));
                p.ui.disc(
                    x,
                    y,
                    r * (key.count_ones() as f32 / n).sqrt(),
                    of(WATER, 1.),
                );
            } else {
                p.ui.disc(x, y, r, of(mix(pigment, IVORY, 0.09 * n), 0.98));
            }
        }
    }
}

pub(super) fn pages(s: &mut Letter, p: &mut Pen, areas: [Area; 2]) {
    let pair = areas.map(Sheet::fit);
    if s.wind.phase() == Phase::Draw {
        pair[0].pen(s, p)
    }
    let w = &s.wind;
    let town = s.in_town();
    let cells = w.slots();
    for (i, m) in pair.into_iter().enumerate() {
        let a = areas[i];
        let c = if i == 0 { HONEY } else { WATER };
        let label = if i == 0 && s.view == 1 {
            format!("金笔   ·   {} 颗", w.mass() - w.blue())
        } else if i == 0 && s.view == 2 {
            format!("青笔   ·   {} 颗", w.blue())
        } else if i == 0
            && (w.blue() != 0 || w.adding())
            && matches!(w.phase(), Phase::Draw | Phase::Result)
            && town == 0
        {
            format!("金笔 {} 颗   ·   青笔 {} 颗", w.mass() - w.blue(), w.blue())
        } else if i == 0 {
            format!("信纸   ·   {} 颗", w.mass() - town)
        } else {
            format!("{}   ·   {town} 颗", w.street().name)
        };
        a.line(p, 12., 12., &label, c);
        m.ground(p, a.u, c);
        if i == 1 {
            m.buildings(p, &w.street().solid)
        }
        if let Some(b) = cells.get(i * PAGE..(i + 1) * PAGE) {
            let dye = w
                .dye()
                .and_then(|d| d.get(i * PAGE..(i + 1) * PAGE))
                .filter(|_| w.blue() != 0 || w.adding());
            m.ink(p, c, b, dye, s.view)
        }
    }
}
pub(super) fn scale(s: &Letter, p: &mut Pen, a: Area) {
    let w = &s.wind;
    let paper = w.read().paper;
    let street = w.aligned();
    let top = paper.iter().copied().max().unwrap_or(0).max(1) as f32;
    let u = a.u;
    let dx = a.w / MARKS as f32;
    let centre = a.y + 0.5 * a.h;
    let show = matches!(w.phase(), Phase::Lock | Phase::Result | Phase::Return);
    for (i, (&up, &down)) in paper.iter().zip(&street).enumerate() {
        let x = a.x + (i as f32 + 0.5) * dx;
        let same = show && up == down;
        if same {
            p.ui.rect(
                x - dx * 0.46,
                centre - 25. * u,
                dx * 0.92,
                50. * u,
                4. * u,
                of(HONEY, 0.085),
            );
            p.ui.disc(x, centre, 1.72 * u, of(IVORY, 0.96));
        } else {
            p.ui.line(
                x - dx * 0.34,
                centre,
                x + dx * 0.34,
                centre,
                0.8 * u,
                of(IVORY, 0.36),
            );
        }
        for (v, sign, c) in [(up, -1., HONEY), (down, 1., WATER)] {
            let word = if w.phase() == Phase::Draw {
                if sign < 0. {
                    (i + 1).to_string()
                } else {
                    "·".to_string()
                }
            } else {
                v.to_string()
            };
            let size = (13. * u).min(1.55 * dx / word.len() as f32);
            p.text(
                x,
                centre + sign * 17. * u + size * 0.36,
                size,
                &word,
                Align::Center,
                of(c, 0.97),
            );
            let d = dx * 0.41 * (v as f32 / top);
            if d > 0. {
                p.ui.rect(
                    x - d,
                    centre + sign * 6. * u - 1.6 * u,
                    2. * d,
                    3.2 * u,
                    u,
                    of(c, 0.83),
                );
            }
        }
    }
}
