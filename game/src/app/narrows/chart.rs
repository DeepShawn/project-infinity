//! Positions of targets follow the binary even when display axes do
//! not. Inertial trajectories, in contrast, rotate sample by sample.
use super::{
    Act, Mission, Port,
    draw::{AQUA, Area, GOLD, PALE, ROSE, SHADE, label},
};
use crate::app::{pen::*, touch::id};
use inf_core::m;
use inf_physics::jacobi::{
    Flight, INNER_WIDTH, L4, LAGOON, LAUNCH, LEFT_WIDTH, MOON, MOON_RADIUS, MU, Probe, RENDEZVOUS,
    RIGHT_WIDTH, RIM, SUN_RADIUS, necks,
};
use std::f32::consts::TAU;

struct Map {
    x: f32,
    y: f32,
    scale: f32,
    cs: f32,
    sn: f32,
    t: f64,
    inertial: bool,
}
impl Map {
    fn point(&self, x: f32, y: f32) -> [f32; 2] {
        [self.x + x * self.scale, self.y - y * self.scale]
    }
    fn event(&self, x: f64, y: f64) -> [f32; 2] {
        self.point(
            self.cs * x as f32 - self.sn * y as f32,
            self.sn * x as f32 + self.cs * y as f32,
        )
    }
    fn at(&self, p: Probe, t: f64) -> [f32; 2] {
        let pos = if self.inertial { p.inertial(t) } else { p };
        self.point(pos.x as f32, pos.y as f32)
    }
    fn route(&self, p: &mut Pen, f: &Flight, u: f32, other: bool) {
        let mut from = self.at(f.points[0], 0.);
        let len = f.points.len();
        let step = if self.scale > 185. { 1 } else { 2 };
        let mut i = 0;
        while i + 1 < len {
            i = (i + step).min(len - 1);
            let t = f.sample_time(i);
            let to = self.at(f.points[i], t);
            let ahead = t > self.t;
            if !other || i % (step * 6) < step * 4 {
                let width = if other {
                    1.2
                } else if ahead {
                    1.15
                } else {
                    1.78
                };
                let col = if other {
                    GOLD
                } else if ahead {
                    AQUA
                } else {
                    [0.86, 1., 0.98]
                };
                let alpha = if other {
                    0.84
                } else if ahead {
                    0.61
                } else {
                    0.98
                };
                p.ui.line(from[0], from[1], to[0], to[1], width * u, of(col, alpha));
            }
            from = to;
        }
        if !other {
            for j in 1..=(f.duration * 4.) as usize {
                let t = j as f64 * 0.25;
                let [x, y] = self.at(f.at(t), t);
                let r = if j % 4 == 0 { 2.07 } else { 1.04 };
                p.ui.disc(x, y, r * u, of(if t > self.t { AQUA } else { PALE }, 0.83));
            }
        }
        let col = if other { GOLD } else { AQUA };
        let [x, y] = from;
        p.ui.ring(x, y, 3.77 * u, 1.06 * u, of(col, 0.77));
        if self.t <= f.duration {
            let [x, y] = self.at(f.at(self.t), self.t);
            p.ui.glow(x, y, 17. * u, of(col, 0.89));
            p.ui.disc(x, y, 4.42 * u, of(SHADE, 0.98));
            if other {
                p.ui.ring(x, y, 5.09 * u, 1.49 * u, of(GOLD, 1.));
            } else {
                p.ui.disc(x, y, 3.16 * u, of(PALE, 1.));
                p.ui.ring(x, y, 6.52 * u, 0.93 * u, of(AQUA, 0.94));
            }
        }
    }
    fn targets(&self, p: &mut Pen, u: f32, port: &Port) {
        let d = &port.desk;
        let k = d.mission();
        let l = d.arc().log;
        let free = k == Mission::Free;
        let near = matches!(k, Mission::Gate | Mission::Flung | Mission::Return);
        let wanted = [near, k == Mission::Flung, k == Mission::Long];
        for (i, o) in necks().into_iter().enumerate() {
            let w = [INNER_WIDTH, RIGHT_WIDTH, LEFT_WIDTH][i];
            let [x, y] = self.event(o.x, 0.);
            let open = o.level > d.arc().level;
            let col = if open { AQUA } else { ROSE };
            let lit = wanted[i] || free;
            let alpha = if lit { 0.99 } else { 0.82 };
            let hy = if lit { w } else { 0.052 };
            for j in [-1., 1.] {
                let [bx, by] = self.event(o.x, j * hy);
                if lit {
                    p.ui.line(x, y, bx, by, u, of(col, 0.52));
                    p.ui.glow(bx, by, 7. * u, of(col, 0.66));
                }
                p.ui.line(
                    bx - 2.5 * u * self.cs,
                    by + 2.5 * u * self.sn,
                    bx + 2.5 * u * self.cs,
                    by - 2.5 * u * self.sn,
                    1.7 * u,
                    of(col, alpha),
                );
            }
            if !open {
                p.ui.line(
                    x - self.cs * 2. * u,
                    y + self.sn * 2. * u,
                    x + self.cs * 2. * u,
                    y - self.sn * 2. * u,
                    2. * u,
                    of(ROSE, alpha),
                );
            }
            let [bx, by] = self.event(o.x, hy + 0.116);
            label(
                p,
                bx,
                by,
                11.7 * u,
                ["L1", "L2", "L3"][i],
                if lit {
                    PALE
                } else if open {
                    AQUA
                } else {
                    [1., 0.76, 0.63]
                },
                alpha,
            );
        }
        for (j, (pt, rr, at, name)) in [
            ([MOON, 0.], RENDEZVOUS, l.near, ""),
            (L4, LAGOON, l.lagoon, "L4"),
        ]
        .into_iter()
        .enumerate()
        {
            let show = if j == 0 { near } else { !near };
            if !show && !free {
                continue;
            }
            let [x, y] = self.event(pt[0], pt[1]);
            let r = self.scale * rr as f32;
            let achieved = at > 0. && self.t >= at;
            let col = if achieved { AQUA } else { GOLD };
            p.ui.disc(x, y, r, of(col, 0.075));
            p.ui.ring(x, y, r, 1.2 * u, of(col, 0.8));
            for i in 0..4 {
                let a = TAU * (i as f32 + 0.5) * 0.25;
                p.ui.arc(
                    x,
                    y,
                    r + 2.2 * u,
                    1.77 * u,
                    a - 0.16,
                    a + 0.16,
                    of(col, 0.99),
                );
            }
            if !name.is_empty() {
                label(p, x, y, 10.5 * u, name, col, 1.);
            }
        }
    }
}
impl Port {
    pub(super) fn chart(&self, p: &mut Pen, area: Area, u: f32, calm: bool, act: &mut Act) {
        let d = &self.desk;
        let f = d.arc();
        let [x, y] = area.center();
        let r = 0.5 * area.h.min(area.w) - 10. * u;
        let scale = r / RIM as f32;
        let t = d.time();
        let (sn, cs) = m::sincos(if d.inertial() { t } else { 0. });
        let map = Map {
            x,
            y,
            scale,
            cs: cs as f32,
            sn: sn as f32,
            t,
            inertial: d.inertial(),
        };
        let dial = p.press(id("burn-dial"), x - r, y - r, 2. * r, 2. * r);
        let [lx, ly] = map.point(LAUNCH[0] as f32, LAUNCH[1] as f32);
        if dial.down || dial.clicked || dial.by != [0., 0.] {
            let a = dial.at[0] - lx;
            let b = ly - dial.at[1];
            if a * a + b * b > 196. * u * u {
                let turn = (m::atan2(b as f64, a as f64) / m::TAU * 72.).round() as i16;
                *act = Act::Turn(turn.rem_euclid(72) as u8);
            }
        }

        p.ui.glow(x, y, r * 1.47, of([0.06, 0.36, 0.5], 0.63));
        p.ui.jacobi(
            [x, y],
            r,
            RIM as f32,
            f.level as f32,
            MU as f32,
            [map.cs, map.sn],
            [SUN_RADIUS as f32, MOON_RADIUS as f32],
        );
        p.ui.ring(x, y, r, 1.5 * u, of(AQUA, 0.38));
        p.ui.ring(x, y, r + 7.4 * u, 0.64 * u, of(GOLD, 0.33));
        for i in 0..72 {
            let a = i as f32 * TAU / 72.;
            let (s, c) = a.sin_cos();
            let big = i % 6 == 0;
            let v = r + u;
            let dist = v + if big { 5.5 } else { 2.3 } * u;
            p.ui.line(
                x + c * v,
                y - s * v,
                x + c * dist,
                y - s * dist,
                if big { 1.24 } else { 0.75 } * u,
                of(PALE, if big { 0.78 } else { 0.41 }),
            );
        }
        let [ax, ay] = map.event(-RIM, 0.);
        let [bx, by] = map.event(RIM, 0.);
        p.ui.line(ax, ay, bx, by, 0.74 * u, of(PALE, 0.21));
        for radius in [MU, MOON] {
            p.ui.ring(
                x,
                y,
                scale * radius as f32,
                0.77 * u,
                of(PALE, if d.inertial() { 0.29 } else { 0.1 }),
            );
        }
        map.targets(p, u, self);
        if let Some(q) = d.twin() {
            map.route(p, q, u, true)
        }
        map.route(p, f, u, false);
        // The direction dial measures the launch velocity in rotating
        // coordinates at t=0 even when the trajectory is displayed inertially.
        if t < 0.06 || dial.down {
            let a = f.burn.angle() as f32;
            let (s, c) = a.sin_cos();
            let length = (scale * 0.52).min(64. * u);
            let (hx, hy) = (lx + c * length, ly - s * length);
            for f in [-1., 1.] {
                p.ui.line(
                    hx,
                    hy,
                    hx - 6. * u * c + 3. * u * s * f,
                    hy + 6. * u * s + 3. * u * c * f,
                    1.8 * u,
                    of(GOLD, 1.),
                );
            }
            p.ui.line(
                lx + c * 8. * u,
                ly - s * 8. * u,
                hx,
                hy,
                1.48 * u,
                of(GOLD, 1.),
            );
        } else {
            p.ui.ring(lx, ly, 3.3 * u, 1.4 * u, of(GOLD, 1.));
        }
        if !calm && self.flare > 0. {
            let [a, b] = map.at(f.at(t), t);
            p.ui.ring(
                a,
                b,
                (8. + (1. - self.flare) * 29.) * u,
                1.55 * u,
                of(PALE, self.flare),
            );
        }
        // Corner labels live outside the mathematical disc.
        let margin = 7. * u;
        let width = (area.w * 0.24).min(91. * u);
        let left = area.x + margin + width * 0.5;
        let right = area.x + area.w - margin - width * 0.5;
        let top = area.y + 11. * u;
        let base = area.y + area.h - 12. * u;
        for (a, b, name, ink) in [
            (left, top, format!("C {:.3}", f.level), PALE),
            (
                right,
                top,
                if d.inertial() {
                    "惯性系".into()
                } else {
                    "共转系".into()
                },
                AQUA,
            ),
            (left, base, format!("t {:.3}", t), PALE),
            (right, base, format!("{:.2} 终点", f.duration), GOLD),
        ] {
            let size = 11.9 * u;
            let size = size * (width / p.width(&name, size).max(1.)).min(1.);
            label(p, a, b, size, &name, ink, 0.97);
        }
    }
}
