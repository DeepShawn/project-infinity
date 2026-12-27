//! A wire plot, scaled to keep a whole year visible at any viewing angle.
//! A sample is projected only after subtracting its true signed distance
//! from the instrument plane. Moving the camera never changes a reading.
use super::{Scope, draw::Field};
use crate::{
    app::pen::*,
    axiom::TICKS,
    braid::{self, Cut},
};
use inf_core::V3;
use inf_renderer::Align;
use std::f32::consts::{PI, TAU};
pub(super) const SEA: [f32; 3] = [0.35, 0.9, 0.82];
pub(super) const THREADS: [[f32; 3]; 3] = [[1., 0.57, 0.29], [0.46, 0.8, 1.], [0.86, 0.68, 1.]];

pub(super) fn firmament(p: &mut Pen, area: Field, fade: f32) {
    let [mx, my] = area.center();
    let r = area.w.min(area.h) * 0.47;
    p.ui.glow(mx, my, r * 1.13, [0.07, 0.24, 0.36, 0.62 * fade]);
    // Decorative rank-one lattice. The dots carry no simulation data.
    for i in 1..=85 {
        let a = (i as f32 * 0.618_034).fract();
        let b = (i as f32 * 0.414_213_57).fract();
        p.ui.disc(
            area.x + a * area.w,
            area.y + b * area.h,
            if i % 7 == 0 { 1.08 } else { 0.66 },
            of(BLUE, (0.14 + 0.18 * (i % 3) as f32) * fade),
        );
    }
    for i in 0..72 {
        let a = i as f32 * TAU / 72.;
        let (s, c) = a.sin_cos();
        let d = r - if i % 6 == 0 { 6. } else { 2.5 };
        p.ui.line(
            mx + c * d,
            my + s * d,
            mx + c * r,
            my + s * r,
            0.9,
            of(BRASS, if i % 6 == 0 { 0.54 } else { 0.24 }),
        );
    }
}
pub(super) fn compass(p: &mut Pen, area: Field, known: [bool; 3], time: f32, u: f32) {
    firmament(p, area, 1.);
    let [mx, my] = area.center();
    let r = area.w.min(area.h) * 0.4;
    for (i, color) in THREADS.into_iter().enumerate() {
        let angle = i as f32 * TAU / 3. - PI * 0.5;
        let (s, c) = angle.sin_cos();
        let shift = time * 0.16 + (2. * i as f32);
        let strength = if known[i] { 0.98 } else { 0.52 };
        let tilt = 0.34 + 0.045 * shift.cos();
        let (x, y) = (mx + 0.22 * r * c, my + 0.22 * r * s);
        p.ui.arc_tilt(
            x,
            y,
            r * 0.72,
            u,
            0.,
            TAU - 0.005,
            tilt,
            angle,
            of(color, strength * 0.58),
        );
        p.ui.arc_tilt(
            x,
            y,
            r * 0.63,
            0.85 * u,
            0.1,
            PI,
            tilt,
            angle,
            of(color, strength * 0.34),
        );
        let t = shift * 1.6;
        let vx = x + r * 0.72 * (c * t.cos() - s * tilt * t.sin());
        let vy = y + r * 0.72 * (s * t.cos() + c * tilt * t.sin());
        p.ui.disc(vx, vy, 1.8 * u, of(color, strength));
        p.ui.glow(vx, vy, 10. * u, of(color, strength));
        let (x, y) = (mx + 0.8 * r * c, my + 0.8 * r * s);
        p.ui.glow(x, y, 23. * u, of(color, strength * 0.65));
        p.ui.disc(x, y, 10. * u, of(INK, 0.85));
        p.ui.ring(x, y, 10. * u, u, of(color, strength));
        if known[i] {
            p.icon(Icon::Check, x, y, 5.5 * u, of(color, 1.));
        } else {
            p.text(
                x,
                y + 3.8 * u,
                11. * u,
                &format!("{}", i + 1),
                Align::Center,
                of(IVORY, 0.86),
            );
        }
    }
    let f = known.iter().filter(|a| **a).count() as f32 / 3.;
    p.ui.glow(mx, my, (28. + f * 34.) * u, of(BRASS, 0.28 + 0.46 * f));
    p.ui.disc(mx, my, (2. + f * 2.) * u, of(IVORY, 0.8 + 0.2 * f));
}
struct Eye {
    cx: f32,
    cy: f32,
    right: V3,
    top: V3,
    front: V3,
    radius: f64,
    px: f32,
}
impl Eye {
    fn new(area: Field, scope: &Scope) -> Self {
        let radius = scope
            .record
            .stars
            .iter()
            .flatten()
            .map(|p| p.len())
            .fold(1.8, f64::max)
            * 1.06;
        let (s, c) = (scope.yaw as f64).sin_cos();
        let (sp, cp) = (scope.pitch as f64).sin_cos();
        let right = inf_core::v3(c, -s, 0.);
        let top = inf_core::v3(-s * sp, -c * sp, cp);
        let [cx, cy] = area.center();
        Self {
            cx,
            cy,
            right,
            top,
            front: right.cross(top),
            radius,
            px: area.w.min(area.h) * 0.445 / radius as f32,
        }
    }
    fn at(&self, v: V3) -> [f32; 2] {
        [
            self.cx + self.px * v.dot(self.right) as f32,
            self.cy - self.px * v.dot(self.top) as f32,
        ]
    }
    fn line(&self, p: &mut Pen, a: V3, b: V3, width: f32, col: [f32; 3], opacity: f32) {
        let [x, y] = self.at(a);
        let [tx, ty] = self.at(b);
        p.ui.line(x, y, tx, ty, width, of(col, opacity));
    }
    fn plane(&self, p: &mut Pen, cut: Cut, u: f32, opacity: f32) {
        let k = cut.n * cut.height;
        let r = (self.radius * self.radius - cut.height * cut.height)
            .max(0.)
            .sqrt();
        let a = cut.n.any_perp() * r;
        let b = cut.n.cross(a);
        let facing = cut.n.dot(self.front).abs() as f32;
        for j in -7..=7 {
            let t = j as f64 / 8.;
            let d = (1. - t * t).sqrt();
            let strength = if j == 0 { 0.39 } else { 0.065 + facing * 0.12 };
            self.line(
                p,
                k + a * t - b * d,
                k + a * t + b * d,
                0.95 * u,
                SEA,
                strength * opacity,
            );
            self.line(
                p,
                k + b * t - a * d,
                k + b * t + a * d,
                0.95 * u,
                SEA,
                strength * opacity,
            );
        }
        let mut prev = k + a;
        for j in 1..=72 {
            let (s, c) = (std::f64::consts::TAU * j as f64 / 72.).sin_cos();
            let q = k + a * c + b * s;
            self.line(p, prev, q, 1.1 * u, SEA, (0.5 + 0.2 * facing) * opacity);
            prev = q;
        }
    }
}
impl Scope {
    pub(super) fn plot(&self, p: &mut Pen, area: Field, u: f32, time: f32, flash: f32) {
        firmament(p, area, 0.62);
        let eye = Eye::new(area, self);
        let q = &self.exposure;
        let cut = q.cut(&self.record);
        let complete = q.pins() == 3;
        let focus = q.pins().min(2);
        eye.plane(p, cut, u, if complete { 0.93 } else { 0.77 });
        for (i, line) in self.record.stars.iter().enumerate() {
            let col = THREADS[i];
            let mut prev = line[0];
            for j in (2..=TICKS).step_by(2) {
                let q = line[j];
                let strength = (1. - (cut.distance(q).abs() as f32 * 2.).min(1.)) * 0.38;
                let depth = (q.dot(eye.front) / eye.radius) as f32;
                eye.line(
                    p,
                    prev,
                    q,
                    (1.2 + strength) * u,
                    col,
                    0.39 + 0.12 * depth + strength,
                );
                prev = q;
            }
            let f = (time * 17.) % (TICKS as f32);
            let k = (f as usize).min(TICKS - 1);
            let [x, y] = eye.at(line[k].lerp(line[k + 1], f.fract() as f64));
            p.ui.glow(x, y, 11. * u, of(col, 0.52));
            p.ui.disc(x, y, 1.6 * u, of(col, 0.82));
            braid::crossings(line, cut, |hit| {
                let [x, y] = eye.at(hit.pos);
                p.ui.disc(x, y, 3.2 * u, of(INK, 0.7));
                p.ui.ring(x, y, 2.8 * u, u, of(SEA, 0.9));
                if hit.span() {
                    eye.line(p, hit.pos, line[hit.until as usize], 2.4 * u, SEA, 0.95);
                }
            });
        }
        let pulses = self.record.pulses;
        if q.pins() >= 2 {
            eye.line(p, pulses[0], pulses[1], 1.6 * u, IVORY, 0.66);
        }
        if complete {
            eye.line(p, pulses[0], pulses[2], 1.3 * u, IVORY, 0.6);
            eye.line(p, pulses[1], pulses[2], 1.3 * u, IVORY, 0.6);
        } else {
            let v = pulses[focus];
            let aim = cut.project(v);
            let count = (((aim - v).len() as f32 * eye.px / (6. * u)) as usize).clamp(1, 64);
            for j in 0..count {
                let t = j as f64 / count as f64;
                let end = t + 0.5 / count as f64;
                let a = v.lerp(aim, t);
                let b = v.lerp(aim, end);
                if a.len() <= eye.radius && b.len() <= eye.radius {
                    eye.line(p, a, b, 1.25 * u, IVORY, 0.62);
                }
            }
            if aim.len() <= eye.radius {
                let [x, y] = eye.at(aim);
                p.ui.ring(x, y, 5.5 * u, u, of(SEA, 0.94));
            }
        }
        if complete && let Some(&(i, event)) = self.sightings().get(self.chosen) {
            let [x, y] = eye.at(event.pos);
            let r = (12. + (time * 3.).sin()) * u;
            p.ui.ring(x, y, r, u * 1.15, of(THREADS[i], 1.));
            p.ui.glow(x, y, r * 2.7, of(THREADS[i], 0.44));
            p.ui.disc(x, y, u * 2.2, of(IVORY, 0.99));
        }
        for (i, v) in pulses.into_iter().enumerate() {
            let [x, y] = eye.at(v);
            let locked = i < q.pins();
            let hot = i == focus || locked;
            let c = if locked { SEA } else { THREADS[i] };
            let a = if hot { 1. } else { 0.46 };
            let beat = if hot && !locked {
                (time * 3.2).sin()
            } else {
                0.
            };
            let r = if locked {
                6.6
            } else if hot {
                9. + beat
            } else {
                5.
            };
            p.ui.glow(x, y, (22. + flash * 10.) * u, of(c, a * 0.65));
            p.ui.disc(x, y, 4.5 * u, of(INK, 0.95));
            p.ui.ring(x, y, r * u, 1.2 * u, of(c, a));
            p.ui.disc(x, y, (2.1 + a) * u, of(c, a));
            if hot && (locked || q.gap(&self.record).abs() <= braid::CAPTURE) {
                p.ui.disc(x, y, 1.6 * u, of(IVORY, 1.));
            }
        }
    }
}
