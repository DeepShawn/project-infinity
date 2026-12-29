//! Orthographic projection of the eight tangent directions. Every opposite
//! pair lies on a straight line through home, even with the camera tilt.
//! Keep the same transform for preview, committed edges and touch picking.
use super::{Act, Ports};
use crate::{
    app::{
        pen::*,
        touch::{id, nth},
    },
    armillary::{chart, ports, twins::Course},
};
use inf_renderer::Align::Center;
use std::f32::consts::TAU;

pub(super) const MINT: [f32; 3] = [0.37, 0.95, 0.84];
pub(super) const GOLD: [f32; 3] = [1., 0.78, 0.42];
const NIGHT: [f32; 3] = [0.025, 0.060, 0.132];

#[derive(Copy, Clone)]
pub(super) struct Sky {
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

impl Sky {
    fn point(self, c: Course, i: usize) -> [f32; 3] {
        let [a, b, d] = c.corner(i).unwrap_or_default().map(|k| k as f32);
        let x = (2. * a + d) / 5_f32.sqrt();
        let z = (2. * d - a) / 5_f32.sqrt();
        let y = (15_f32.sqrt() * b + z) * 0.25;
        let depth = (15_f32.sqrt() * z - b) * 0.25;
        let (s, t) = (-0.119_f32).sin_cos();
        [
            self.x + self.size * 0.276 * (x * t - y * s),
            self.y + self.size * 0.276 * (x * s + y * t),
            depth,
        ]
    }
    fn ground(self, p: &mut Pen, t: f32) {
        let Self { x, y, size: w } = self;
        let u = p.u;
        p.ui.glow(
            x - w * 0.18,
            y - w * 0.12,
            w * 0.73,
            of([0.085, 0.32, 0.62], 0.59),
        );
        p.ui.glow(
            x + w * 0.27,
            y + w * 0.13,
            w * 0.49,
            of([0.04, 0.38, 0.48], 0.4),
        );
        for i in 0..190 {
            let noise = inf_core::mix64(7_000 + i);
            let [a, b, k] = [0, 16, 32].map(|q| ((noise >> q) & 65535_u64) as f32 / 65536.);
            p.ui.disc(
                x + w * (a - 0.5) * 1.3,
                y + w * (b - 0.5) * 1.07,
                u * (0.38 + k * 0.69),
                of(
                    if i % 6 == 0 { GOLD } else { IVORY },
                    0.14 + k * 0.36 + 0.06 * (t + b * TAU).sin(),
                ),
            );
        }
        p.ui.ring(x, y, 0.459 * w, u, of(BLUE, 0.17));
        p.ui.ring(x, y, 0.303 * w, u, of(BLUE, 0.12));
        p.ui.ring(x, y, 0.131 * w, u, of(BLUE, 0.19));
        for i in 0..80 {
            let a = TAU * i as f32 / 80.;
            let (s, c) = a.sin_cos();
            let r = 0.459 * w;
            let d = if i % 5 == 0 { 5. * u } else { 1.7 * u };
            p.ui.line(
                x + r * c,
                y + r * s,
                x + (r + d) * c,
                y + (r + d) * s,
                u,
                of(BLUE, if i % 5 == 0 { 0.44 } else { 0.2 }),
            );
        }
    }
    fn at(self, p: &mut Pen, c: Course) -> (Act, Option<usize>) {
        let nodes = c.neighbours() | (1 << c.home());
        let r = (0.086 * self.size).min(31. * p.u);
        for q in ports(nodes) {
            let [x, y, _] = self.point(c, q);
            p.touch
                .area(nth(id("twin-port"), q), x - r, y - r, r * 2., r * 2.);
        }
        for q in ports(nodes) {
            let Some(f) = p.touch.on(nth(id("twin-port"), q)) else {
                continue;
            };
            if f.lost {
                continue;
            }
            let hit = ports(nodes).find(|&i| {
                let [x, y, _] = self.point(c, i);
                (x - f.pos[0]).abs() <= r && (y - f.pos[1]).abs() <= r
            });
            if f.up {
                if f.tapped() && hit == Some(q) {
                    return (Act::Hop(q), None);
                }
            } else if f.moved || f.age >= 0.45 {
                return (Act::None, hit);
            }
        }
        (Act::None, None)
    }
    fn segment(
        self,
        p: &mut Pen,
        c: Course,
        edge: [usize; 2],
        part: f32,
        color: [f32; 3],
        hot: bool,
    ) {
        let [x, y, _] = self.point(c, edge[0]);
        let [v, w, _] = self.point(c, edge[1]);
        let mut last = [x, y];
        // The endpoints are unit vectors at pi/3. Linear projection commutes
        // with the two coefficients of great-circle interpolation.
        for j in 1..=16 {
            let t = part * (j as f32 / 16.);
            let [k, h] = [1. - t, t].map(|a| (a * TAU / 6.).sin() * 2. / 3_f32.sqrt());
            let ax = self.x + (x - self.x) * k + (v - self.x) * h;
            let ay = self.y + (y - self.y) * k + (w - self.y) * h;
            let alpha = if hot { 1. } else { 0.55 };
            p.ui.line(last[0], last[1], ax, ay, 6. * p.u, of(color, 0.14 * alpha));
            p.ui.line(
                last[0],
                last[1],
                ax,
                ay,
                1.95 * p.u,
                of(color, 0.96 * alpha),
            );
            if j == 8 && part >= 1. {
                let u = p.u;
                let a = (ay - last[1]).atan2(ax - last[0]);
                for skew in [-0.56, 0.56] {
                    let (s, r) = (a + skew).sin_cos();
                    p.ui.line(
                        ax,
                        ay,
                        ax - r * 7.5 * u,
                        ay - s * 7.5 * u,
                        1.6 * u,
                        of(color, alpha),
                    );
                }
            }
            last = [ax, ay];
        }
        if part < 1. {
            p.ui.glow(last[0], last[1], 19. * p.u, of(color, 0.9));
            p.ui.disc(last[0], last[1], 3.4 * p.u, of(IVORY, 1.));
        }
    }

    fn mesh(self, p: &mut Pen, c: Course, trial: Option<usize>) {
        for i in ports(c.neighbours()) {
            let [x, y, z] = self.point(c, i);
            for j in ports(c.neighbours() & chart().neighbours(i)).filter(|&j| j > i) {
                let [a, b, d] = self.point(c, j);
                let bright = if i == c.here() {
                    Some(j)
                } else if j == c.here() {
                    Some(i)
                } else {
                    None
                };
                let live = bright.is_some_and(|q| c.choices() & (1 << q) != 0);
                let alpha = if live { 0.73 } else { 0.28 + (z + d) * 0.06 };
                p.ui.line(
                    x,
                    y,
                    a,
                    b,
                    if live { 1.7 * p.u } else { p.u },
                    of(BLUE, alpha),
                );
            }
        }
        if let Some(q) = trial {
            self.segment(p, c, [c.here(), q], 1., IVORY, false);
        }
    }
    fn mirror(self, p: &mut Pen, c: Course, t: f32, clue: Option<usize>) {
        if let Some(q) = clue
            && q != c.home()
        {
            let [x, y, _] = self.point(c, q);
            let dx = x - self.x;
            let dy = y - self.y;
            for j in -13..=13 {
                let k = (j as f32 + (t * 0.9).fract()) / 14.;
                let (x, y) = (self.x + k * dx, self.y + k * dy);
                if k < 0. {
                    p.ui.disc(x, y, 2.9 * p.u, of([0.01, 0.04, 0.09], 0.97));
                }
                p.ui.disc(x, y, 1.65 * p.u, of(MINT, 0.92));
            }
        }
    }
    fn stars(self, p: &mut Pen, c: Course, t: f32, trial: Option<usize>, clue: Option<usize>) {
        for i in ports(c.neighbours() | (1 << c.home())) {
            let [x, y, z] = self.point(c, i);
            let here = c.here() == i;
            let open = c.choices() & (1 << i) != 0;
            let lost = c.blocked() & (1 << i) != 0;
            let highlight = trial == Some(i) || clue == Some(i);
            let arrived = c.count() == 6 && here;
            let tint = if highlight || arrived && c.solved() {
                MINT
            } else if open {
                BLUE
            } else if here || lost {
                GOLD
            } else {
                [0.49, 0.62, 0.73]
            };
            let k = (self.size / 308.).min(1.08 * p.u);
            let r = if i == c.home() {
                21. * k
            } else {
                (16.6 + z * 0.72) * k
            };
            if here || open {
                let intensity = if here || highlight { 0.9 } else { 0.34 };
                p.ui.glow(x, y, r * 2.35, of(tint, intensity));
                p.ui.ring(x, y, r + 4. * k, k, of(tint, 0.66 * intensity));
            }
            p.ui.disc(x, y, r, of(NIGHT, 1.));
            p.ui.ring(
                x,
                y,
                r,
                if here || open { 1.6 * k } else { k },
                of(tint, if lost { 0.55 } else { 0.93 }),
            );
            if highlight || here {
                let w = if highlight {
                    r + 7. * k + (3. + 2. * t.sin()) * k
                } else {
                    r + 6. * k
                };
                for j in 0..4 {
                    let a = TAU * j as f32 / 4. + t * 0.19;
                    let (s, r) = a.sin_cos();
                    p.ui.line(
                        x + w * r,
                        y + w * s,
                        x + (w + 4. * k) * r,
                        y + (w + 4. * k) * s,
                        1.9 * k,
                        of(tint, 0.87),
                    );
                }
            }
            if lost {
                // The slot is locked but the original number remains legible.
                let y1 = y - r - 3. * k;
                p.ui.line(
                    x - 4. * k,
                    y1 - 4. * k,
                    x + 4. * k,
                    y1 + 4. * k,
                    k * 1.6,
                    of(GOLD, 0.98),
                );
                p.ui.line(
                    x + 4. * k,
                    y1 - 4. * k,
                    x - 4. * k,
                    y1 + 4. * k,
                    k * 1.6,
                    of(GOLD, 0.98),
                );
            }
            let px = if i == c.home() { 18. * k } else { 14.8 * k };
            p.text(
                x,
                y + 0.34 * px,
                px,
                &format!("{:02}", i + 1),
                Center,
                of(if open { IVORY } else { tint }, 1.),
            );
        }
    }
}

impl Ports {
    pub(super) fn sky(&mut self, p: &mut Pen, frame: Sky, t: f32) -> Act {
        let c = self.c;
        frame.ground(p, t);
        let (act, hover) = frame.at(p, c);
        self.trial = hover.or(self.cursor).filter(|&i| c.step(i).is_some());
        let clue = if self.hint { c.clue() } else { None };
        frame.mesh(p, c, self.trial);
        for i in 1..=c.count() {
            let part = if i == c.count() {
                smooth(self.flight)
            } else {
                1.
            };
            frame.segment(
                p,
                c,
                [c.stop(i - 1).unwrap(), c.stop(i).unwrap()],
                part,
                if i > 3 { MINT } else { GOLD },
                i > 3 || c.count() <= 3,
            );
        }
        frame.mirror(p, c, t, clue);
        frame.stars(p, c, t, self.trial, clue);
        act
    }
}
