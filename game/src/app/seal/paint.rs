use super::{BEADS, Workshop, panel::Rect};
use crate::app::{pen::*, touch::id};
use crate::seal::RADIUS;
use inf_core::{V4, m, v4};
use inf_renderer::Align;

type Ink = [f32; 3];
const GOLD: Ink = [1., 0.78, 0.34];
const LAPIS: Ink = [0.31, 0.82, 1.];
const CORAL: Ink = [1., 0.38, 0.33];
const INKS: [Ink; 3] = [GOLD, LAPIS, CORAL];
const BLUE_HAZE: Ink = [0.095, 0.28, 0.44];
const AUBERGINE: Ink = [0.155, 0.061, 0.145];

pub(super) fn ground(p: &mut Pen) {
    let w = p.w;
    let h = p.h;
    p.ui.grad(0., 0., w, h, 0., of([0.018, 0.042, 0.08], 1.), of(INK, 1.));
    p.ui.glow(0.91 * w, 0.36 * h, h * 0.79, of(AUBERGINE, 0.57));
    p.ui.glow(0.08 * w, 0.32 * h, w.min(h) * 0.97, of(BLUE_HAZE, 0.35));
    // Deterministic stars are stationery. All moving points below come from the frame.
    for i in 0..92u32 {
        let a = i.wrapping_add(73).wrapping_mul(2643809897);
        let x = a as u16 as f32 * w / 65536.;
        let y = a.wrapping_mul(a).rotate_left(15) as u16 as f32 * h / 65536.;
        p.ui.disc(
            x,
            y,
            (0.35 + ((a >> 20) & 7) as f32 * 0.068) * p.u,
            of(IVORY, 0.13 + ((a >> 8) & 7) as f32 * 0.038),
        );
    }
}
#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
    z: f64,
    r: f32,
}
struct Lens {
    c: [f32; 2],
    size: f32,
    yaw: (f64, f64),
    pitch: (f64, f64),
}
impl Lens {
    /// W perspective followed by a rotatable orthographic camera. XYZ
    /// depth orders the beads. The separate ruler measures W without perspective.
    fn show(&self, v: V4) -> Point {
        let (a, b) = self.yaw;
        let (s, t) = self.pitch;
        let x = v.x * b + v.z * a;
        let z = v.z * b - v.x * a;
        let y = t * v.y - s * z;
        let depth = t * z + s * v.y;
        let k = self.size * 16. / (16. - v.w as f32);
        Point {
            x: self.c[0] + k * x as f32,
            y: self.c[1] - k * y as f32,
            z: depth * k as f64,
            r: RADIUS as f32 * k,
        }
    }
    fn scale(&self, p: &mut Pen, u: f32) {
        let [cx, cy] = self.c;
        let radius = self.size * 6.46;
        p.ui.glow(cx, cy, radius * 1.32, of(BLUE_HAZE, 0.40));
        p.ui.ring(cx, cy, radius, 0.8 * u, of(BLUE, 0.20));
        p.ui.ring(cx, cy, radius * 0.96, 0.7 * u, of(BLUE, 0.10));
        for i in 0..72 {
            let (s, c) = m::sincos(i as f64 * m::TAU / 72.);
            let (x, y) = (s as f32 * radius, c as f32 * radius);
            let on = i % 6 == 0;
            let k = if on { 0.944 } else { 0.982 };
            p.ui.line(
                cx + x,
                cy + y,
                cx + x * k,
                cy + y * k,
                if on { 1.1 } else { 0.66 } * u,
                of(BLUE, if on { 0.51 } else { 0.20 }),
            );
        }
        for (i, axis) in [V4::X, V4::Y, V4::Z].into_iter().enumerate() {
            let pos = self.show(axis * 5.53);
            let neg = self.show(axis * -5.75);
            let label = self.show(axis * 5.91);
            p.ui.line2(
                neg.x,
                neg.y,
                pos.x,
                pos.y,
                0.8 * u,
                of(IVORY, 0.03),
                of(IVORY, 0.31),
            );
            p.text(
                label.x,
                label.y + 3. * u,
                11. * u,
                ["X", "Y", "Z"][i],
                Align::Center,
                of(IVORY, 0.73),
            );
        }
    }
}

fn jewel(p: &mut Pen, q: Point, ink: Ink, n: usize, lit: bool) {
    let Point { x, y, r, .. } = q;
    p.ui.glow(x, y, 3.3 * r, of(ink, if lit { 0.62 } else { 0.30 }));
    p.ui.grad(
        x - r,
        y - r,
        2. * r,
        2. * r,
        r,
        of(mix(ink, IVORY, 0.42), 1.),
        of(mix(ink, INK, 0.83), 1.),
    );
    p.ui.ring(x, y, r, r * 0.06, of(ink, 0.74));
    p.ui.glow(x + 0.06 * r, y + 0.33 * r, r * 1.12, of(ink, 0.74));
    p.ui.glow(x - 0.3 * r, y - 0.4 * r, 0.65 * r, of(IVORY, 0.80));
    p.ui.disc(x - 0.32 * r, y - 0.47 * r, 0.115 * r, of(IVORY, 1.));
    p.ui.arc(x, y, 0.79 * r, 0.055 * r, 0.43, 1.47, of(IVORY, 0.70));
    for k in 0..=n {
        p.ui.disc(
            x + (k as f32 - n as f32 * 0.5) * r * 0.36,
            y + 0.16 * r,
            0.087 * r,
            of(INK, 0.94),
        );
    }
}
fn wedge(p: &mut Pen, q: Point, hit: bool, u: f32) {
    let Point { x, y, r, .. } = q;
    let ink = if hit { RED } else { IVORY };
    p.ui.glow(x, y, 2.2 * r, of(ink, if hit { 0.72 } else { 0.11 }));
    p.ui.disc(x, y, r, of(INK, 0.79));
    p.ui.ring(x, y, r, 1.25 * u, of(ink, 0.79));
    let k = r * 0.54;
    for i in [-1., 1.] {
        p.ui.line(x - i * k, y + k, x + i * k, y - k, 1.7 * u, of(ink, 0.89));
    }
    if hit {
        p.ui.ring(x, y, r + 4. * u, 1.6 * u, of(ink, 0.81));
    }
}
fn socket(p: &mut Pen, q: Point, i: usize, matched: bool) {
    let Point { x, y, r, .. } = q;
    let ink = INKS[i];
    let w = (r * 0.095).max(1.3);
    p.ui.glow(x, y, 1.9 * r, of(ink, 0.18));
    p.ui.ring(x, y, r * 1.22, w, of(ink, 1.));
    if matched {
        p.ui.ring(x, y, r * 1.44, w * 0.7, of(IVORY, 0.77));
    } else {
        for k in 0..=i {
            p.ui.disc(
                x + (k as f32 - i as f32 * 0.5) * r * 0.38,
                y,
                r * 0.10,
                of(ink, 0.86),
            );
        }
    }
}
impl Workshop {
    pub(super) fn stage(&mut self, p: &mut Pen, r: Rect) {
        let Rect { x, y, w, h, u } = r;
        let prior = p.ui.clip;
        p.ui.clip = [x, y, x + w, y + h];
        let drag = p.press(id("hand-view"), x, y, w, h);
        if drag.down {
            self.camera[0] = (self.camera[0] + drag.by[0] as f64 * 0.011 / u as f64) % m::TAU;
            self.camera[1] =
                (self.camera[1] + drag.by[1] as f64 * 0.011 / u as f64).clamp(-1.47, 1.47);
        }
        let dial = (h - 22. * u).min(w - 65. * u);
        let cx = x + w * 0.5 - 18. * u;
        let cy = y + 0.5 * h - 8. * u;
        let lens = Lens {
            c: [cx, cy],
            size: dial / 14.,
            yaw: m::sincos(self.camera[0]),
            pitch: m::sincos(self.camera[1]),
        };
        lens.scale(p, u);
        let here = BEADS.map(|v| self.view(v));
        let goal = BEADS.map(|v| self.puzzle().target().apply(v));
        let spots = here.map(|v| lens.show(v));
        for (i, q) in goal.iter().enumerate() {
            let t = lens.show(*q);
            p.ui.line2(
                cx,
                cy,
                t.x,
                t.y,
                0.85 * u,
                of(INKS[i], 0.04),
                of(INKS[i], 0.35),
            );
            socket(p, t, i, *q == here[i]);
        }
        for (i, q) in spots.iter().enumerate() {
            p.ui.line2(
                cx,
                cy,
                q.x,
                q.y,
                2.25 * u,
                of(IVORY, 0.67),
                of(INKS[i], 0.84),
            );
        }
        p.ui.disc(cx, cy, lens.size * 0.26, of(IVORY, 0.96));
        p.ui.ring(cx, cy, lens.size * 0.48, 1. * u, of(IVORY, 0.45));
        let pegs = self.puzzle().stops();
        // At most seven spheres. Do not allocate one vector per rendered frame.
        let mut layers = [(lens.show(v4(0., 0., 0., 0.)), 0); 7];
        for (i, &q) in spots.iter().enumerate() {
            layers[i] = (q, i)
        }
        for (i, v) in pegs.iter().enumerate() {
            layers[3 + i] = (lens.show(*v), i + 3)
        }
        let layers = &mut layers[0..3 + pegs.len()];
        layers.sort_unstable_by(|a, b| a.0.z.total_cmp(&b.0.z).then(a.1.cmp(&b.1)));
        for &(q, i) in layers.iter() {
            if i < 3 {
                jewel(p, q, INKS[i], i, goal[i] == here[i])
            } else {
                wedge(
                    p,
                    q,
                    self.edit.is_none() && self.collision.is_some_and(|c| c.obstacle == i - 3),
                    u,
                )
            }
        }
        let tx = cx + dial * 0.5 + 17. * u;
        let dy = dial * 0.071;
        let wh = dy * 5.;
        p.text(
            tx,
            cy - wh - 7. * u,
            13. * u,
            "W",
            Align::Center,
            of(IVORY, 0.92),
        );
        p.ui.line(tx, cy - wh, tx, cy + wh, u, of(BLUE, 0.33));
        for i in -5..=5 {
            let k = if i == 0 { 15. } else { 4. } * u;
            let at = cy - i as f32 * dy;
            p.ui.line(tx - k, at, tx + k, at, 0.96 * u, of(IVORY, 0.40));
        }
        for v in pegs {
            p.ui.ring(tx, cy - v.w as f32 * dy, 5.3 * u, 1. * u, of(IVORY, 0.87));
        }
        for (i, v) in here.into_iter().enumerate() {
            let y = cy - v.w as f32 * dy;
            let x = tx + (i as f32 - 1.) * 9. * u;
            let c = INKS[i];
            p.ui.line(x, cy, x, y, 1.3 * u, of(c, 0.54));
            p.ui.glow(x, y, 8. * u, of(c, 0.52));
            p.ui.disc(x, y, 3.15 * u, of(c, 1.));
        }
        p.text(
            cx,
            y + h - 3. * u,
            12. * u,
            "拖动看侧面   ·   右侧看 W",
            Align::Center,
            of(IVORY, 0.58),
        );
        p.ui.clip = prior;
    }
}
