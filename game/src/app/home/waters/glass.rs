//! The great circles are sampled on the actual 3D sphere; only its
//! silhouette is a screen-space circle. Stars, ticks and tails all pass
//! through the same perspective transform as the underlying web.
use super::{Aim, Camera, IN, OUT, Waters};
use crate::app::pen::{INK, IVORY, Pen, of};
use inf_core::{V3, m};
use inf_universe::web::infall::LAST;

impl Waters {
    pub(super) fn paint(&self, p: &mut Pen) -> Camera {
        let [l, top, r, b] = p.safe;
        let (w, h, u) = (p.w, p.h, p.u);
        let compact = h - top - b < 480. * u;
        let uncrowded = (h * 0.5 - (b + if compact { 130. } else { 168. } * u)).max(36. * u);
        let rim = ((w - l - r) * 0.26).min(0.175 * h).min(uncrowded) * self.zoom as f32;
        let radius = self.sky.radius;
        let centre = self.sky.centre;
        let axes = self.axes;
        // The projection of a centred sphere has radius f*r/sqrt(z²-r²).
        let f = f64::from(w.min(h)) * 0.98;
        let z = radius * (1. + (f / f64::from(rim.max(1.))).powi(2)).sqrt();
        let eye = centre + axes[2] * z;
        let tan = [f64::from(w) / (2. * f), f64::from(h) / (2. * f)];
        let aim = Aim {
            eye,
            axes,
            tan,
            size: [w, h],
        };
        let camera = Camera {
            eye,
            axes,
            tan,
            time: p.time as f32,
        };
        let (x, y) = (0.5 * w, 0.5 * h);
        let low = top + if compact { 85. } else { 131. } * u;
        let high = h - b - if compact { 132. } else { 166. } * u;
        let project = |q: V3| {
            aim.project(q)
                .filter(|a| a[1] >= low && a[1] <= high && a[0] > l && a[0] < w - r)
        };
        let mut rays = Vec::with_capacity(24);
        let d = f64::from(self.tick) / f64::from(LAST);
        for (side, current) in self.sky.currents.iter().enumerate() {
            for (i, g) in current.grains.iter().enumerate() {
                let now = g.at(d);
                let crossed = current.events[i] <= self.tick;
                let color = [IN, OUT][side];
                let past = g.at((d - 0.22).max(0.));
                let then = g.at((d + 0.22).min(1.));
                let proj = project(now);
                if let Some([px, py]) = proj {
                    if let Some([a, b]) = project(past) {
                        p.ui.line2(a, b, px, py, 1.45 * u, of(color, 0.), of(color, 0.78));
                    }
                    if let Some([a, b]) = project(then) {
                        p.ui.line2(px, py, a, b, 0.8 * u, of(color, 0.26), of(color, 0.));
                    }
                    let z = (eye - now).dot(axes[2]);
                    rays.push((
                        z,
                        px,
                        py,
                        color,
                        crossed,
                        current.events[i].abs_diff(self.tick),
                    ));
                }
            }
        }
        let fog = [0.54, 0.76, 0.92];
        let line = 0.72 * u;
        for (a, b) in [(V3::X, V3::Y), (V3::Y, V3::Z), (V3::Z, V3::X)] {
            let mut old: Option<[f32; 2]> = None;
            for j in 0..=56 {
                let (s, c) = m::sincos(f64::from(j) * m::TAU / 56.);
                let normal = a * c + b * s;
                let here = project(centre + normal * radius);
                if let (Some([ax, ay]), Some([bx, by])) = (old, here) {
                    let front = normal.dot(eye - centre) > radius;
                    p.ui.line(
                        ax,
                        ay,
                        bx,
                        by,
                        line,
                        of(fog, if front { 0.38 } else { 0.11 }),
                    );
                }
                old = here;
            }
        }
        p.ui.ring(x, y, rim, 4. * u, of(INK, 0.45));
        p.ui.ring(x, y, rim, u, of(fog, 0.82));
        p.ui.ring(x, y, rim + 3. * u, 0.8 * u, of(fog, 0.25));
        for i in 0..48 {
            let a = (i as f32) * std::f32::consts::TAU / 48.;
            let (s, c) = a.sin_cos();
            let t = if i % 6 == 0 { 6. } else { 2. } * u;
            p.ui.line(
                x + c * rim,
                y + s * rim,
                x + c * (rim + t),
                y + s * (rim + t),
                line,
                of(IVORY, 0.55),
            );
        }
        p.ui.glow(x, y, 0.86 * rim, of([0.13, 0.35, 0.63], 0.30));
        p.ui.glow(x, y, 18. * u, of(IVORY, 0.56));
        p.ui.disc(x, y, 1.7 * u, of(IVORY, 1.));
        rays.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for (depth, x, y, col, crossed, difference) in rays {
            let r = u * (z / depth).clamp(0.7, 1.7) as f32;
            let strength = if crossed { 1. } else { 0.61 };
            p.ui.glow(x, y, 15. * r, of(col, strength * 0.86));
            p.ui.disc(x, y, 3.2 * r, of(INK, 0.76));
            p.ui.ring(x, y, 3. * r, 1.08 * u, of(col, 0.93));
            if crossed {
                p.ui.disc(x, y, 2.3 * r, of(col, 1.))
            }
            if difference < 9 {
                p.ui.ring(
                    x,
                    y,
                    7. * r,
                    1.2 * u,
                    of(IVORY, 1. - f32::from(difference) / 9.),
                );
            }
        }
        camera
    }
}
