//! Top view of the free rotor. All moving parts use a single physical
//! sample, including when the player scrubs backwards or previews a move.
use crate::app::pen::*;
use inf_physics::righting::Pose;
use inf_renderer::Align::{Left, Right};
use std::f32::consts::{FRAC_PI_2, TAU};

pub(super) const ICE: [f32; 3] = [0.42, 0.85, 0.95];
pub(super) const GOLD: [f32; 3] = [1., 0.76, 0.38];
pub(super) const OK: [f32; 3] = [0.41, 0.93, 0.74];

pub(super) struct Dial {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}
impl Dial {
    fn point(&self, a: f32, d: f32) -> [f32; 2] {
        let (s, c) = a.sin_cos();
        [self.x + self.r * d * s, self.y - self.r * d * c]
    }
    // Coordinates in the rotating frame. The second component is forward.
    fn ship(&self, a: f32, [right, forward]: [f32; 2]) -> [f32; 2] {
        let (s, c) = a.sin_cos();
        [
            self.x + self.r * (right * c + forward * s),
            self.y + self.r * (right * s - forward * c),
        ]
    }
    pub fn paint(&self, p: &mut Pen, s: Pose, target: Option<f64>, done: bool) {
        let Self { x, y, r } = *self;
        let u = r / 94.;
        let heading = s.hull as f32;
        let final_color = if done { OK } else { GOLD };
        p.ui.glow(x, y, 1.8 * r, of([0.075, 0.26, 0.43], 0.44));
        p.ui.disc(x, y, r * 0.95, of([0.017, 0.035, 0.065], 0.78));
        // Fixed faint stars give the instrument an inertial reference.
        // They stay put while the hull and the weights rotate separately.
        for i in 1..=79 {
            let f = i as f32;
            let d = ((i * 79 + 17) % 83) as f32 / 105. + 0.14;
            let [bx, by] = self.point(f * 2.399_963, d);
            let major = i % 9 == 1;
            let tint = if i % 3 == 1 { IVORY } else { ICE };
            if major {
                p.ui.glow(bx, by, 5.5 * u, of(tint, 0.33));
            }
            p.ui.disc(
                bx,
                by,
                if major { 0.98 * u } else { 0.58 * u },
                of(tint, if major { 0.84 } else { 0.46 }),
            );
        }
        for (size, alpha) in [
            (0.22, 0.16),
            (0.46, 0.22),
            (0.70, 0.13),
            (0.81, 0.21),
            (1., 0.36),
        ] {
            p.ui.ring(x, y, r * size, 0.8 * u, of(ICE, alpha));
        }
        for i in 0..72 {
            let a = TAU * i as f32 / 72.;
            let main = i % 6 == 0;
            let [ax, ay] = self.point(a, if main { 0.84 } else { 0.9 });
            let [bx, by] = self.point(a, 0.96);
            p.ui.line(
                ax,
                ay,
                bx,
                by,
                if main { 1.3 * u } else { 0.75 * u },
                of(
                    if main { IVORY } else { ICE },
                    if main { 0.74 } else { 0.38 },
                ),
            );
        }
        p.ui.line(x, y - r * 0.96, x, y + r * 0.79, 0.8 * u, of(IVORY, 0.25));
        if heading.abs() > 0.002 {
            p.ui.arc(
                x,
                y,
                r * 0.985,
                2.6 * u,
                heading.min(0.) - FRAC_PI_2,
                heading.max(0.) - FRAC_PI_2,
                of(IVORY, 0.81),
            );
        }
        if let Some(goal) = target {
            let a = goal.to_radians() as f32;
            let [tx, ty] = self.point(a, 1.04);
            let [fx, fy] = self.point(a, 0.42);
            p.ui.line2(
                fx,
                fy,
                tx,
                ty,
                1.3 * u,
                of(final_color, 0.06),
                of(final_color, 0.95),
            );
            p.ui.glow(tx, ty, 17. * u, of(final_color, 0.66));
            for sign in [-1., 1.] {
                let [dx, dy] = self.ship(a, [sign * 0.054, 1.11]);
                p.ui.line(tx, ty, dx, dy, 2. * u, of(final_color, 1.));
            }
        }
        // A pair of folded foil panels. The gold target belongs to space,
        // whereas the little white sight is welded to the hull.
        for sign in [-1., 1.] {
            let point = |a, b| self.ship(heading, [sign * a, b]);
            for (ax, ay, bx, by) in [
                (0., 0.48, 0.185, -0.24),
                (0.185, -0.24, 0.085, -0.19),
                (0.085, -0.19, 0.051, -0.345),
                (0.051, -0.345, 0., -0.26),
                (0.085, -0.19, 0., 0.29),
            ] {
                let [a, b] = point(ax, ay);
                let [c, d] = point(bx, by);
                p.ui.line(a, b, c, d, 1.5 * u, of(IVORY, 0.94));
            }
            for i in 0..13 {
                let t = i as f32 / 12.;
                let [a, b] = point(0.031 + 0.041 * t, 0.25 - 0.436 * t);
                let [c, d] = point(0.051 + 0.123 * t, 0.24 - 0.456 * t);
                p.ui.line(a, b, c, d, 2.3 * u, of(ICE, 0.32 + 0.15 * t));
            }
            let [sx, sy] = point(0.033, 0.86);
            let [dx, dy] = point(0., 0.96);
            p.ui.line(sx, sy, dx, dy, 1.75 * u, of(IVORY, 1.));
        }
        let [bow_x, bow_y] = self.point(heading, 0.95);
        p.ui.line(x, y, bow_x, bow_y, 1.6 * u, of(IVORY, 0.9));
        p.ui.glow(bow_x, bow_y, 9. * u, of(IVORY, 0.82));
        // Both disks have unit combined mass. The arm has no assigned
        // mass and is in a parallel plane, so it can pass over the hull.
        let [wx, wy] = s.weight().map(|q| q as f32 * r * 0.35);
        for k in [-1., 1.] {
            let (cx, cy) = (x + k * wx, y + k * wy);
            p.ui.line(x, y, cx, cy, 5.6 * u, of(INK, 1.));
            p.ui.line(x, y, cx, cy, 2.6 * u, of(ICE, 0.87));
            p.ui.glow(cx, cy, 20. * u, of(ICE, 0.66));
            p.ui.disc(cx, cy, 7.5 * u, of(INK, 1.));
            p.ui.ring(cx, cy, 6.8 * u, 1.25 * u, of(ICE, 1.));
            p.ui.disc(cx, cy, 4.8 * u, of(ICE, 0.9));
            p.ui.disc(cx - 1.5 * u, cy - 1.5 * u, 2.2 * u, of(IVORY, 1.));
        }
        p.ui.disc(x, y, 7.6 * u, of(INK, 1.));
        p.ui.ring(x, y, 6.1 * u, 1.65 * u, of(BRASS, 1.));
        p.ui.disc(x, y, 2.5 * u, of(IVORY, 1.));
    }
    pub fn momentum(&self, p: &mut Pen, s: Pose, u: f32) {
        let [hull, arms] = s.angular_momentum();
        for (i, m, name, ink) in [(0, hull, "船身", IVORY), (1, arms, "配重", ICE)] {
            let x = self.x
                + if i == 0 {
                    -self.r - 32. * u
                } else {
                    self.r + 32. * u
                };
            let v = (m as f32) * 0.74 * self.r;
            let a = if i == 0 { Left } else { Right };
            let text = x + if i == 0 { -13. * u } else { 13. * u };
            p.ui.line(
                x,
                self.y - self.r * 0.54,
                x,
                self.y + self.r * 0.54,
                u,
                of(ink, 0.24),
            );
            for j in [-2, -1, 1, 2] {
                let at = self.y + j as f32 * self.r * 0.24;
                p.ui.line(x - 3. * u, at, x + 3. * u, at, u, of(ink, 0.28));
            }
            p.ui.line(x - 6. * u, self.y, x + 6. * u, self.y, u, of(ink, 0.6));
            p.ui.line(x, self.y, x, self.y - v, 3. * u, of(ink, 0.85));
            p.ui.disc(x, self.y - v, 2.4 * u, of(ink, 1.));
            p.text(
                text,
                self.y - 0.68 * self.r,
                12. * u,
                name,
                a,
                of(ink, 0.85),
            );
            let n = if m.abs() < 0.0001 { 0. } else { m };
            p.text(
                text,
                self.y + 0.78 * self.r,
                11.4 * u,
                &format!("{n:+.2}"),
                a,
                of(ink, 0.92),
            );
        }
    }
}
