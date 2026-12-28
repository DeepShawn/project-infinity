//! One finger is a ray in the camera plane. A second finger always
//! hands the view back to the camera, even if it goes up first.
use super::*;
use crate::sandbox::scope::{self, Reading};
use inf_physics::photon::End;

#[derive(Default)]
pub(super) struct Needle {
    id: Option<i64>,
    at: [f32; 2],
    ray: Option<Reading>,
}
impl Sandbox {
    pub(super) fn gauge(&mut self, q: Option<&Pointer>, at: impl Fn([f32; 2]) -> [f64; 2]) -> bool {
        let Some(q) = q.filter(|_| {
            self.tool.is_none()
                && self.pick.is_none()
                && self.drag.is_none()
                && !self.lean
                && !self.listens()
                && self.desk.is_none()
                && self.open == 0.
        }) else {
            self.needle = Needle::default();
            return false;
        };
        let n = &mut self.needle;
        if q.fresh {
            *n = Needle {
                id: Some(q.id),
                ..Needle::default()
            };
        }
        if n.id != Some(q.id) {
            return false;
        }
        if q.up || q.lost || (q.moved && !n.active()) {
            let taken = n.active();
            *n = Needle::default();
            return taken;
        }
        if q.age < 0.45 {
            return false;
        }
        let c = self.w.now();
        let eye = self.eye.eye(c);
        let ray = view::lens(c, eye)
            .and_then(|(h, b)| scope::inspect(b.pos.xyz() - eye, h, self.eye.axes(), at(q.pos)));
        let taken = n.active() || ray.is_some();
        if ray.is_none() {
            n.id = None
        }
        n.at = q.pos;
        n.ray = ray;
        if taken {
            self.spin = [0.; 2]
        }
        taken
    }
}
impl Needle {
    pub(super) fn active(&self) -> bool {
        self.ray.is_some()
    }
    pub(super) fn peek(&self) -> String {
        let Some(q) = &self.ray else {
            return "null".into();
        };
        let [x, y] = self.at;
        format!(
            r#"{{"state":"{}","at":[{x},{y}],"angle":{},"shadow":{},"observer":{},"impact":{},"phi":{},"inverse":{},"points":{}}}"#,
            q.state(),
            q.angle,
            q.shadow,
            q.observer,
            q.flight.impact,
            q.flight.last.phi,
            q.flight.last.inverse,
            q.trace.len()
        )
    }
    pub(super) fn draw(&self, p: &mut Pen, [l, t, r, b]: [f32; 4]) {
        let Some(q) = &self.ray else { return };
        let (label, tint) = match q.flight.end {
            End::Horizon => ("落入视界", [1., 0.65, 0.34]),
            End::Infinity => ("逃向远方", [0.44, 0.88, 0.96]),
            End::Unresolved => ("尚未定向", IVORY),
        };
        let [px, py] = self.at;
        let tall = p.portrait();
        let u = p.u.min((r - l) / 334.).min((b - t) / 297.);
        let (w, h) = (242. * u, 100. * u);
        // Park away from the hand and the time lever. Reserve the
        // instrument strip at the top and the matter tray at the bottom.
        let mut x = (l + r - w) * 0.5;
        let mut y = t + 61. * u;
        if tall {
            if py < y + h + 30. * u {
                y = b - h - 105. * u
            }
        } else {
            x = if px > (l + r) * 0.5 {
                l + 54. * u
            } else {
                r - 56. * u - w
            };
        }
        let cx = x + 52. * u;
        let cy = y + 0.5 * h;
        let radius = 39. * u;
        p.ui.shade(x, y, w, h, 17. * u, 24. * u, of(INK, 0.8));
        p.ui.grad(
            x,
            y,
            w,
            h,
            17. * u,
            of([0.056, 0.088, 0.127], 0.968),
            of(INK, 0.965),
        );
        p.ui.stroke(x, y, w, h, 17. * u, u, of(BRASS, 0.48));
        p.ui.ring(cx, cy, radius, u, of(IVORY, 0.32));
        for i in 0..24 {
            let (s, c) = m::sincos(m::TAU * (i as f64) / 24.);
            let v = (s as f32, c as f32);
            let d = radius + u * if i % 6 == 0 { 5. } else { 2. };
            p.ui.line(
                cx + radius * v.0,
                cy + radius * v.1,
                cx + d * v.0,
                cy + d * v.1,
                u,
                of(BRASS, 0.76),
            );
        }
        p.ui.glow(cx, cy, radius * 0.62, of(BRASS, 0.16));
        p.ui.disc(cx, cy, radius / 4., of([0.003, 0.006, 0.010], 1.));
        p.ui.ring(cx, cy, radius / 4., u, of(BRASS, 0.6));
        p.ui.ring(cx, cy, radius / 3., u, of(IVORY, 0.31));
        let pos = |v: [f32; 2]| (cx + radius * v[0], cy + radius * v[1]);
        let (x0, y0) = pos(q.trace[0]);
        p.ui.disc(x0, y0, 2.55 * u, of(IVORY, 1.));
        for pair in q.trace.windows(2) {
            let (a, b) = pos(pair[0]);
            let (c, d) = pos(pair[1]);
            p.ui.line(a, b, c, d, 1.45 * u, of(tint, 0.98));
        }
        let (a, b) = pos(*q.trace.last().unwrap());
        p.ui.glow(a, b, u * 8., of(tint, 0.62));
        p.ui.disc(a, b, u * 2.3, of(tint, 1.));
        let left = x + 106. * u;
        let right = x + w - 14. * u;
        let word = |p: &mut Pen, dy: f32, s: &str, value: &str, c: [f32; 3]| {
            p.text(left, y + dy * u, 12. * u, s, Align::Left, of(IVORY, 0.75));
            p.text(right, y + dy * u, 13. * u, value, Align::Right, of(c, 1.));
        };
        word(p, 22., "指尖测光", label, tint);
        p.ui.line(left, y + 31. * u, right, y + 31. * u, u, of(tint, 0.36));
        word(
            p,
            49.,
            "视线夹角",
            &format!("{:.3}°", q.angle.to_degrees()),
            IVORY,
        );
        word(
            p,
            68.,
            "暗环半角",
            &format!("{:.3}°", q.shadow.to_degrees()),
            BRASS,
        );
        word(
            p,
            87.,
            "绕转",
            &format!("{:.3} 圈", q.flight.last.phi / m::TAU),
            tint,
        );
        // This marker is the exact input location; no snapping to the
        // shadow or sampling colours from the compositor.
        p.ui.ring(px, py, 15. * u, 3.4 * u, of(INK, 0.9));
        p.ui.ring(px, py, 15. * u, 1.35 * u, of(tint, 0.98));
        p.ui.disc(px, py, 1.6 * u, of(IVORY, 1.));
        for [a, b] in [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]] {
            p.ui.line(
                px + 10. * u * a,
                py + 10. * u * b,
                px + 21. * u * a,
                py + 21. * u * b,
                1.4 * u,
                of(tint, 0.98),
            )
        }
    }
}
