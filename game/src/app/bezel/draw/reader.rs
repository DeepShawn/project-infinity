//! A movable circle of static clocks. Only a held pointer sets its radius.
//! None of these projections participates in calibration or persistence.
use super::*;
use crate::bezel::Ring;

impl Watch {
    pub(in crate::app::bezel) fn reading_json(&self) -> String {
        let Some(ring) = self.probe else {
            return "null".into();
        };
        let rate = ring
            .rate
            .map_or_else(|| "null".to_string(), |q| q.to_string());
        let arrivals = ring.crossings.map(|pair| {
            pair.map_or_else(
                || "null".to_string(),
                |[a, b]| format!("[[{},{}],[{},{}]]", a.phi, a.t, b.phi, b.t),
            )
        });
        format!(
            r#"{{"r":{},"rate":{},"passages":[{},{}]}}"#,
            ring.radius, rate, arrivals[0], arrivals[1]
        )
    }

    pub(super) fn reader(&mut self, p: &mut Pen, plate: Area, f: Area, u: f32) -> bool {
        let (x, y, size) = Self::dial_area(plate, u);
        let q = p.press(id("echo-probe"), x - size, y - size, 2. * size, 2. * size);
        if !q.down || p.touch.list.iter().filter(|v| !v.up).count() != 1 {
            return false;
        }
        let (dx, dy) = (q.at[0] - x, q.at[1] - y);
        let fraction =
            inf_core::m::sqrt(f64::from(dx) * f64::from(dx) + f64::from(dy) * f64::from(dy))
                / f64::from(size);
        let Some(ring) = self.course.ring(RAD * fraction.min(1.)) else {
            return false;
        };
        self.probe = Some(ring);
        let radius = size * (ring.radius / RAD) as f32;
        let tint = if ring.rate.is_some() { IVORY } else { FIRE };
        if radius > u {
            p.ui.ring(x, y, radius, 3.6 * u, of(NIGHT, 0.74));
            p.ui.ring(x, y, radius, 1.2 * u, of(tint, 0.94));
            for i in 0..24 {
                let (s, c) = (i as f32 * TAU / 24.).sin_cos();
                p.ui.disc(x + s * radius, y - c * radius, 1.2 * u, of(tint, 0.82));
            }
        }
        for (j, pair) in ring.crossings.iter().enumerate() {
            let Some(events) = pair else { continue };
            for (k, beam) in events.iter().enumerate() {
                let [a, b] = beam.xy(if j == 0 { 1. } else { -1. });
                let (xx, yy) = (x + size * (a / RAD) as f32, y + size * (b / RAD) as f32);
                let tint = BEAM[j];
                p.ui.glow(xx, yy, 17. * u, of(tint, 0.87));
                p.ui.disc(xx, yy, 5. * u, of(NIGHT, 0.97));
                p.ui.ring(xx, yy, 4.6 * u, 1.5 * u, of(tint, 1.));
                if k == 0 {
                    p.ui.disc(xx, yy, 2.3 * u, of(tint, 1.))
                }
            }
        }
        p.ui.ring(q.at[0], q.at[1], 11. * u, 1.4 * u, of(tint, 0.9));
        self.clocks(p, f, u, ring);
        true
    }

    fn clocks(&self, p: &mut Pen, f: Area, u: f32, ring: Ring) {
        let y = |v: f32| f.y + v * f.h;
        let x = |v: f32| f.x + v * f.w;
        f.line(
            p,
            0.062 * f.h,
            &format!("悬钟  ·  距中心 {:.3} 倍视界半径", ring.radius),
            14. * u,
            IVORY,
        );
        let Some(rate) = ring.rate else {
            p.ui.glow(f.mid(), y(0.37), 99. * u, of(FIRE, 0.3));
            p.ui.disc(f.mid(), y(0.37), 30. * u, of([0., 0., 0.], 1.));
            p.ui.ring(f.mid(), y(0.37), 30. * u, 1.5 * u, of(FIRE, 0.88));
            f.line(p, 0.62 * f.h, "这里的钟无法悬停", 16. * u, FIRE);
            f.line(p, 0.73 * f.h, "把手指移到视界以外", 13. * u, IVORY);
            f.line(p, 0.92 * f.h, "松手回到刻度", 12. * u, BRASS);
            return;
        };
        for (at, name, elapsed, tint) in [(0.26, "发射台", 1., BRASS), (0.74, "悬钟", rate, MINT)]
        {
            let (xx, yy, r) = (x(at), y(0.245), 30. * u);
            p.ui.glow(xx, yy, 55. * u, of(tint, 0.22));
            p.ui.ring(xx, yy, r, 1.2 * u, of(tint, 0.32));
            let turn = TAU * elapsed as f32;
            p.ui.arc(
                xx,
                yy,
                r,
                2.6 * u,
                -FRAC_PI_2,
                turn - FRAC_PI_2,
                of(tint, 0.97),
            );
            for j in 0..12 {
                let (s, c) = (TAU * j as f32 / 12.).sin_cos();
                let inner = r - if j % 3 == 0 { 8. * u } else { 6. * u };
                p.ui.line(
                    xx + s * inner,
                    yy - c * inner,
                    xx + s * (r - 4. * u),
                    yy - c * (r - 4. * u),
                    u,
                    of(tint, 0.75),
                );
            }
            let (s, c) = turn.sin_cos();
            p.ui.line(
                xx,
                yy,
                xx + s * (r - 7. * u),
                yy - c * (r - 7. * u),
                1.7 * u,
                of(IVORY, 0.96),
            );
            p.ui.disc(xx, yy, 2. * u, of(tint, 1.));
            p.text(
                xx,
                y(0.415),
                12.5 * u,
                &format!("{name}  {elapsed:.4} 刻"),
                Center,
                of(tint, 1.),
            );
        }
        let line = |p: &mut Pen, v: f32| {
            p.ui.line(x(0.045), y(v), x(0.955), y(v), u, of(IVORY, 0.17))
        };
        line(p, 0.464);
        for (at, title) in [(0.17, "悬钟读数"), (0.49, "入环 · 刻"), (0.82, "出环 · 刻")]
        {
            p.text(x(at), y(0.545), 12. * u, title, Center, of(IVORY, 0.77));
        }
        for (j, pair) in ring.crossings.iter().take(self.course.count()).enumerate() {
            let yy = y(0.65 + 0.098 * j as f32);
            let tint = BEAM[j];
            p.text(
                x(0.17),
                yy,
                14. * u,
                if j == 0 { "蓝光" } else { "橙光" },
                Center,
                of(tint, 1.),
            );
            if let Some(events) = pair {
                for (i, event) in events.iter().enumerate() {
                    p.text(
                        x(0.49 + 0.33 * i as f32),
                        yy,
                        14. * u,
                        &format!("{:.4}", event.t),
                        Center,
                        of(tint, 1.),
                    );
                }
            } else {
                p.text(x(0.65), yy, 13. * u, "未穿过此环", Center, of(tint, 0.78));
            }
        }
        line(p, 0.798);
        f.line(
            p,
            0.874 * f.h,
            "蓝光发出时各钟归零 · 实心入环，空心出环",
            12. * u,
            IVORY,
        );
        f.line(
            p,
            0.951 * f.h,
            "向内拖动，比较两钟走时 · 松手返回",
            11.5 * u,
            BRASS,
        );
    }
}
