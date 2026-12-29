//! Same source, two maps: looking through the lens and steering behind it.
use super::{Act, Camera, Source, X_MAX, Y_MAX, draw::*};
use crate::app::{
    panel::{Area, label},
    pen::*,
    touch::id,
};
use inf_physics::jacobi::MU;
use std::f32::consts::{PI, TAU};

const EXTENT: f32 = 2.28;
impl Camera {
    pub(super) fn telescope(&self, p: &mut Pen, b: Area, u: f32, calm: bool, a: &mut Act) {
        let [x, y] = b.center();
        let r = b.w.min(b.h) * 0.5 - 7. * u;
        let scale = r / EXTENT;
        let at = |v: [f64; 2]| [x + scale * v[0] as f32, y - scale * v[1] as f32];
        let s = self.d.source();
        let d = &self.d;
        let plate = d.plate();
        let lit = plate.closed(d.task(), d.time());
        let size = 2. * r;
        let glass = p.press(id("lens-sky"), x - r, y - r, size, size);
        if glass.down || glass.clicked {
            let dx = (glass.at[0] - x) / scale;
            let dy = (y - glass.at[1]) / scale;
            if dx * dx + dy * dy <= EXTENT * EXTENT
                && let Some(next) = s.aim([f64::from(dx), f64::from(dy)])
            {
                *a = Act::Aim(next);
            }
        }
        p.ui.lens(
            [x, y],
            r,
            EXTENT,
            s.point().map(|q| q as f32),
            s.lenses().map(|q| q as f32),
            MU as f32,
        );
        p.ui.ring(x, y, r, 1. * u, of(SILVER, 0.42));
        for i in 0..72 {
            let phi = (i as f32) * TAU / 72.;
            let (h, k) = phi.sin_cos();
            let hi = if i % 6 == 0 { 6. } else { 2.5 };
            p.ui.line(
                x + (r + u) * k,
                y + (r + u) * h,
                x + (r + u * hi) * k,
                y + (r + u * hi) * h,
                0.9 * u,
                of(SILVER, 0.37),
            );
        }
        if !self.glass {
            for pair in &self.folds {
                let [[x0, y0], [x1, y1]] = pair.map(|f| at(f.sky));
                p.ui.line(x0, y0, x1, y1, 0.9 * u, of(SILVER, 0.33));
            }
            // The missing source would lie here in an empty sky.
            let [cx, cy] = at(s.point());
            for dir in [-1., 1.] {
                p.ui.line(
                    cx + dir * 2. * u,
                    cy,
                    cx + dir * 7. * u,
                    cy,
                    u,
                    of(CORAL, 0.85),
                );
                p.ui.line(
                    cx,
                    cy + dir * 2. * u,
                    cx,
                    cy + dir * 7. * u,
                    u,
                    of(CORAL, 0.85),
                );
            }
            for (i, v) in s.lenses().into_iter().enumerate() {
                let [zx, zy] = at([v, 0.]);
                let h = if i == 0 { 5.3 * u } else { 3.6 * u };
                p.ui.disc(zx, zy, h, of(NIGHT, 1.));
                p.ui.ring(zx, zy, h, u, of(GOLD, 0.82));
                p.ui.ring(zx, zy, h + 2.8 * u, 0.75 * u, of(GOLD, 0.28));
            }
            for (i, img) in plate.sky.images().iter().enumerate() {
                let [ix, iy] = at(img.point);
                let arrival = lit.iter().rev().find(|e| e.path == i);
                let ink = colour(img.gain);
                let spoke = if img.gain > 0. { -1. } else { 1. };
                if let Some(e) = arrival {
                    let decay = if calm {
                        0.
                    } else {
                        (1. - (d.time() - e.arrival) as f32 * 3.).clamp(0., 1.)
                    };
                    p.ui.glow(ix, iy, (19. + decay * 15.) * u, of(ink, 0.68));
                    p.ui.ring(ix, iy, 9. * u, u * 1.45, of(ink, 1.));
                    if decay > 0. {
                        p.ui.ring(ix, iy, (21. - decay * 10.) * u, u, of(ink, decay * 0.65))
                    }
                    p.ui.disc(ix, iy, u * 2.8, of(IVORY, 1.));
                } else {
                    p.ui.ring(ix, iy, u * 5.8, u, of(ink, 0.8));
                }
                // The open side points up for an upright image, down for a mirror.
                let angle = spoke * PI * 0.5;
                let r = if i == self.focus { 13. } else { 10. };
                p.ui.arc(
                    ix,
                    iy,
                    r * u,
                    u * 1.4,
                    angle + 0.56,
                    angle + TAU - 0.56,
                    of(ink, if i == self.focus { 0.96 } else { 0.55 }),
                );
                if i == self.focus {
                    p.ui.line(
                        ix - 3. * u,
                        iy + spoke * 17. * u,
                        ix,
                        iy + spoke * 14. * u,
                        1.55 * u,
                        of(ink, 1.),
                    );
                    p.ui.line(
                        ix + 3. * u,
                        iy + spoke * 17. * u,
                        ix,
                        iy + spoke * 14. * u,
                        1.55 * u,
                        of(ink, 1.),
                    );
                }
            }
        }
        let images = plate.sky.images();
        let frame = images[self.focus];
        let ink = colour(frame.gain);
        let v = b.slice(0., (b.w * 0.235).min(84. * u));
        let right = b.slice(b.w - v.w, v.w);
        let n = images.len();
        let label_id = format!("像 {} / {n}", self.focus + 1);
        if v.row(0., 39. * u)
            .button(p, id("lens-inspect"), &label_id, ink, false, u)
        {
            *a = Act::Inspect((self.focus + 1) % n);
        }
        if right.row(0., 39. * u).button(
            p,
            id("lens-glass"),
            if self.glass { "标线" } else { "净空" },
            SILVER,
            self.glass,
            u,
        ) {
            *a = Act::Glass;
        }
        let line = |a: Area, offset: f32| a.row(a.h - offset * u, 18. * u);
        line(v, 39.).say(
            p,
            if frame.gain > 0. { "正像" } else { "反像" },
            13. * u,
            ink,
        );
        line(v, 20.).say(p, &format!("×{:.2}", frame.gain.abs()), 15. * u, PEARL);
        line(right, 39.).say(p, "光程延迟", 12. * u, SILVER);
        line(right, 20.).say(
            p,
            &format!("{:.3} 秒", frame.delay * crate::caustic::SECONDS),
            14. * u,
            PEARL,
        );
    }
    pub(super) fn chart(&self, p: &mut Pen, b: Area, u: f32, a: &mut Act) {
        let [x, y] = b.center();
        let k = ((b.w - 16. * u) / 64.).min((b.h - 16. * u) / 48.);
        let w = k * 64.;
        let h = k * 48.;
        let at = |s: [f64; 2]| [x + 32. * k * s[0] as f32, y - 32. * k * s[1] as f32];
        p.ui.rect(
            b.x + 2. * u,
            b.y + 2. * u,
            b.w - 4. * u,
            b.h - 4. * u,
            9. * u,
            of([0.047, 0.11, 0.153], 0.81),
        );
        let old = p.ui.clip;
        p.ui.clip = [x - w * 0.5, y - h * 0.5, x + w * 0.5, y + h * 0.5];
        for i in -4..=4 {
            let d = i as f32 * 8. * k;
            let c = of(SILVER, if i == 0 { 0.29 } else { 0.097 });
            p.ui.line(x + d, y - h * 0.5, x + d, y + h * 0.5, 0.8 * u, c);
            p.ui.line(x - w * 0.5, y + d, x + w * 0.5, y + d, 0.8 * u, c);
        }
        for edge in &self.folds {
            let [[x0, y0], [x1, y1]] = edge.map(|f| at(f.source));
            p.ui.line(x0, y0, x1, y1, 1.2 * u, of(GOLD, 0.85));
        }
        p.ui.clip = old;
        if self.hint
            && let Some(s) = self.d.task().example()
            && s.span() == self.d.source().span()
        {
            let [hx, hy] = at(s.point());
            p.ui.ring(hx, hy, 7.3 * u, 1.15 * u, of(JADE, 0.98))
        }
        let [x0, y0] = at(self.d.source().point());
        p.ui.glow(x0, y0, 16. * u, of(CORAL, 0.95));
        p.ui.ring(x0, y0, 5.3 * u, 1.2 * u, of(PEARL, 0.98));
        p.ui.disc(x0, y0, 2.7 * u, of(CORAL, 1.));
        let ptr = p.press(id("lens-chart"), x - w * 0.5, y - h * 0.5, w, h);
        if ptr.down || ptr.clicked {
            let dx = ((ptr.at[0] - x) / k).round() as i8;
            let dy = ((y - ptr.at[1]) / k).round() as i8;
            let s = Source::new(
                self.d.source().span(),
                dx.clamp(-X_MAX, X_MAX),
                dy.clamp(-Y_MAX, Y_MAX),
            )
            .unwrap();
            *a = Act::Aim(s)
        }
        if self.d.task() == super::Task::Five && self.d.page().count() == 0 {
            label(
                p,
                b.x + 25. * u,
                b.y + 14. * u,
                11.5 * u,
                "光源",
                SILVER,
                0.78,
            )
        }
    }
}
