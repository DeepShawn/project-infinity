//! Orthographic XZ view of actual sampled positions. Body IDs, not vector
//! indices, connect consecutive samples when a collision deletes a star.
use super::{
    Act, Desk, Measure, Point, TICKS,
    draw::{Band, GREEN, label},
};
use crate::app::{pen::*, touch::id};
use inf_core::V4;
use inf_renderer::Align::{Left, Right};
use std::f32::consts::TAU;

const LIGHTS: [[f32; 3]; 3] = [[1., 0.55, 0.32], [1., 0.90, 0.65], [0.38, 0.79, 1.]];
impl Desk {
    pub(super) fn field(&self, p: &mut Pen, pad: Band, u: f32, action: &mut Act) {
        if self.map {
            self.cells(p, pad, u, action);
            return;
        }
        let Band { x, y, w, h } = pad;
        let track = &self.board.flight;
        let end = track.tick();
        let t = self.at();
        let s = &track.samples[t];
        let a = x + w * 0.5;
        let b = y + h * 0.5 - 7. * u;
        let r = (w * 0.475).min(h * 0.5 - 16. * u).max(6.);
        let scale = r / 1.82;
        let transform = |v: V4| (a + scale * v.x as f32, b + scale * v.z as f32);
        let c = of(BLUE, 0.12);
        for k in 1..=3 {
            p.ui.ring(a, b, scale * k as f32 * 0.5, 0.75, c);
        }
        for (i, d) in [(0., r), (r, 0.)] {
            p.ui.line(a - i, b - d, a + i, b + d, 0.75, c);
        }
        for i in 0..72 {
            let (sin, cos) = (TAU * (i as f32) / 72.).sin_cos();
            let j = if i % 6 == 0 { 5. } else { 2. } * u;
            p.ui.line(
                a + (r - j) * cos,
                b + (r - j) * sin,
                a + r * cos,
                b + r * sin,
                0.85,
                of(BLUE, if i % 6 == 0 { 0.38 } else { 0.15 }),
            );
        }
        let terms = self.board.claim();
        for clause in [Some(terms.a), terms.b.map(|(_, b)| b)]
            .into_iter()
            .flatten()
        {
            if !matches!(clause.measure, Measure::Peak | Measure::Outer) {
                continue;
            }
            let rr = clause.value() as f32 / 1000. * scale;
            if rr > r {
                continue;
            }
            let col = if clause.measure == Measure::Peak {
                BRASS
            } else {
                GREEN
            };
            for j in 0..48 {
                let start = j as f32 * TAU / 48.;
                p.ui.arc(a, b, rr, 1., start, start + TAU / 88., of(col, 0.54))
            }
        }
        for (i, pair) in track.samples.windows(2).enumerate() {
            for (id, v) in pair[1].points() {
                let Some(prev) = pair[0].at(id) else { continue };
                let col = LIGHTS[id as usize % 3];
                let (alpha, width) = if i < t {
                    let bright = (1. - (t - i) as f32 / 55.).max(0.);
                    (0.42 + 0.53 * bright, 1. + 1.25 * bright)
                } else {
                    (0.14, 0.9)
                };
                let (x0, y0) = transform(prev);
                let (x1, y1) = transform(v);
                p.ui.line(x0, y0, x1, y1, width * u, of(col, alpha));
            }
        }
        for (k, v) in s.points() {
            let (x, y) = transform(v);
            let col = LIGHTS[k as usize % 3];
            for j in 1..=6 {
                let j = j as f32;
                p.ui.disc(x, y, (4. + j * 2.) * u, of(col, 0.24 / j));
            }
            p.ui.disc(x, y, 4.2 * u, of(col, 1.));
            p.ui.disc(x, y, 2.6 * u, of(IVORY, 1.));
        }
        p.text(
            x,
            y + 12. * u,
            12. * u,
            &format!("第 {t} 步"),
            Left,
            of(IVORY, 0.82),
        );
        p.text(
            x + w,
            y + 12. * u,
            12. * u,
            &format!("{} 颗", s.count),
            Right,
            of(BRASS, 0.94),
        );
        let strip = y + h - 9. * u;
        let d = x + 8. * u;
        let l = w - 16. * u;
        p.ui.line(d, strip, d + l, strip, 1., of(IVORY, 0.2));
        let mark = d + l * t as f32 / TICKS as f32;
        p.ui.line(d, strip, mark, strip, 1.7, of(BRASS, 0.92));
        for i in 0..=12 {
            let k = d + l * i as f32 / 12.;
            p.ui.line(k, strip - 3. * u, k, strip + 3. * u, 1., of(IVORY, 0.61));
        }
        p.ui.disc(mark, strip, 4.8 * u, of(IVORY, 0.98));
        let q = p.press(id("proof-trace"), x, y, w, h);
        if (q.down || q.clicked) && end == TICKS {
            let at = (((q.at[0] - d) / l).clamp(0., 1.) * TICKS as f32).round();
            *action = Act::Scrub(at as usize);
        }
    }
    fn cells(&self, p: &mut Pen, pad: Band, u: f32, action: &mut Act) {
        let Band { x, y, w, h } = pad;
        let side = (w - 34. * u).min(h - 32. * u).min(385. * u).max(14.);
        let pitch = side / 7.;
        let x = x + (w - side) * 0.5;
        let y = y + (h - side) * 0.5;
        let q = p.press(id("proof-grid"), x, y, side, side);
        if q.down || q.clicked {
            let i = |v: f32| (v / pitch).floor().clamp(0., 6.) as usize;
            let k = i(q.at[0] - x) + (6 - i(q.at[1] - y)) * 7;
            if let Some(point) = Point::new(k) {
                *action = Act::Pick(point)
            }
        }
        for i in 0..49 {
            let point = Point::new(i).unwrap();
            let value = self.board.verdict(point);
            let col = match value {
                None => BLUE,
                Some(true) => GREEN,
                Some(false) => RED,
            };
            let cx = x + ((i % 7) as f32 + 0.5) * pitch;
            let cy = y + (6.5 - (i / 7) as f32) * pitch;
            let r = pitch * 0.43;
            p.ui.rect(
                cx - r,
                cy - r,
                2. * r,
                2. * r,
                0.23 * r,
                of(col, if value.is_some() { 0.24 } else { 0.092 }),
            );
            if value == Some(false) {
                for sign in [-1., 1.] {
                    let d = r * 0.39;
                    p.ui.line(
                        cx - d,
                        cy + sign * d,
                        cx + d,
                        cy - sign * d,
                        1.5 * u,
                        of(col, 0.96),
                    );
                }
            } else if value == Some(true) {
                p.ui.ring(cx, cy, r * 0.36, 1.4 * u, of(col, 0.95));
            } else {
                p.ui.disc(cx, cy, (r * 0.1).min(1.4 * u), of(col, 0.7));
            }
            if point == self.board.point() {
                p.ui.ring(cx, cy, r, 1.45 * u, of(BRASS, 1.));
            }
        }
        label(
            p,
            x + side * 0.5,
            y - 7. * u,
            w,
            11. * u,
            "初速 ↑    94 到 106%",
            IVORY,
        );
        label(
            p,
            x + side * 0.5,
            y + side + 9. * u,
            w,
            11. * u,
            "引力 →    88 到 112%",
            IVORY,
        );
    }
}
