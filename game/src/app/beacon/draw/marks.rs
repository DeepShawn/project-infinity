use super::*;
use crate::tide::voyage::Check;

impl Beacon {
    /// Project every mark again from the actual elevation. The camera can
    /// follow a single station without changing which samples are tested.
    pub(super) fn mark(&self, p: &mut Pen, view: View) {
        let [x, y, w, h] = view.rect;
        let u = p.u;
        let old = p.ui.clip;
        p.ui.clip = [x, y, x + w, y + h];
        let c = &self.coast;
        let watch = self.watch;
        let sky = c.at(watch.now());
        let active = watch.trip().leg;
        let point = |i, outer| view.point(c, watch, i, outer);
        let mark = |v: Check| point(v.point.index, active == Leg::Return);
        let large = h >= 186. * u;
        let ready = self.survey.visible.len() == scene::COUNT;
        if !ready {
            p.ui.rect(x, y, w, h, 0., of(PAPER, 0.60))
        }
        let fade = (0.32 * h).min(78. * u);
        p.ui.grad(x, y, w, fade, 0., of(INK, 0.78), of(INK, 0.));
        p.ui.grad(x, y + h - fade, w, fade, 0., of(INK, 0.), of(INK, 0.84));
        let mut glyph = WATER;
        for leg in Leg::ALL {
            let now = leg == active;
            let tint = if leg == Leg::Walk { BRASS } else { WATER };
            if now {
                glyph = tint
            }
            let past = (leg as usize) < watch.log().count();
            for k in 1..=leg.steps() {
                let sailed = past || (now && k <= watch.step());
                if !sailed && (k - 1) % 4 >= 2 {
                    continue;
                }
                let [a, b] = point(leg.index(k - 1), leg == Leg::Return);
                let [d, e] = point(leg.index(k), leg == Leg::Return);
                if now {
                    p.ui.line(a, b, d, e, 3.8 * u, of(INK, 0.56));
                }
                p.ui.line(
                    a,
                    b,
                    d,
                    e,
                    if now { 2.0 * u } else { 1.35 * u },
                    of(
                        if sailed { IVORY } else { tint },
                        if now {
                            1.
                        } else if sailed {
                            0.62
                        } else {
                            0.36
                        },
                    ),
                );
            }
        }
        for (i, title, sign) in [
            (0, "灯塔", -1.),
            (LENS, "镜滩", -1.),
            (PIER, "东港", -1.),
            (ARCH, "桥", 1.),
        ] {
            let [a, b] = point(i, false);
            let q = if i == ARCH { 3.5 } else { 4.7 } * u;
            let col = if i == 0 && watch.finished() {
                BRASS
            } else {
                IVORY
            };
            p.ui.disc(a, b, q + 1.1, of(INK, 0.86));
            p.ui.ring(a, b, q, 1.1, of(col, 0.94));
            if !large || (self.close > 0.5 && (a < x + 6. * u || a > x + w - 6. * u)) {
                continue;
            }
            let mut length = if i == 0 {
                52.
            } else if i == ARCH {
                29.
            } else {
                39.
            } * u;
            if self.close > 0.5 {
                length += 14. * u;
            }
            let top = b + sign * length;
            let wid = if i == ARCH { 26. } else { 44. } * u;
            let px = a.clamp(
                x + wid * 0.5 + 3. * u,
                (x + w - wid * 0.5 - 3. * u).max(x + wid * 0.5 + 3. * u),
            );
            p.ui.line(a, b + q * sign, px, top, 1., of(col, 0.65));
            p.ui.rect(
                px - wid * 0.5,
                top - 11. * u,
                wid,
                22. * u,
                5. * u,
                of(INK, 0.80),
            );
            p.text(
                px,
                top + 4.2 * u,
                12.6 * u,
                title,
                Align::Center,
                of(col, 1.),
            );
        }
        if watch.finished() {
            let lamp = view.project(c.normals[0] * (c.land.radius + c.heights[0] + 39.5));
            let [a, b] = lamp;
            let arc = 0.18 * (p.time as f32 * 1.7).sin();
            for i in -12..=12 {
                let phi = arc + i as f32 * 0.0022;
                p.ui.line2(
                    a,
                    b,
                    a + w * phi.cos(),
                    b - w * phi.sin(),
                    2.6 * u,
                    of(BRASS, 0.14),
                    of(BRASS, 0.),
                );
            }
            p.ui.glow(a, b, 48. * u, of(BRASS, 0.95));
            p.ui.disc(a, b, 3. * u, of(IVORY, 1.));
        } else {
            let report = watch.report(c);
            if report.obstacle.is_some() {
                let [a, b] = mark(report);
                p.ui.glow(a, b, 19. * u, of(RED, 0.43));
                for t in [-1., 1.] {
                    p.ui.line(
                        a - 5. * u,
                        b - 5. * t * u,
                        a + 5. * u,
                        b + 5. * t * u,
                        2.4 * u,
                        of(RED, 0.96),
                    );
                }
            }
            let [a, b] = mark(watch.position(c));
            let throb = 0.5 + 0.5 * (p.time as f32 * 3.).sin();
            p.ui.ring(
                a,
                b,
                (9. + throb * 4.) * u,
                1.2,
                of(glyph, 0.86 - 0.55 * throb),
            );
            p.ui.glow(a, b, 20. * u, of(glyph, 0.66));
            p.ui.disc(a, b, 4.5 * u, of(INK, 0.92));
            p.ui.disc(a, b, 3.1 * u, of(IVORY, 1.));
        }
        if large {
            let day = sky.sun.dot(c.shore.up);
            let height = sky.moon.dot(c.shore.up);
            let text = format!("日 {:+.1}°     月 {:+.1}°", angle(day), angle(height));
            p.text(
                x + 14. * u,
                y + 23. * u,
                11.8 * u,
                &text,
                Align::Left,
                of(IVORY, 0.93),
            );
            let right = if ready {
                clock(watch.now())
            } else {
                format!("测绘 {}/{}", self.survey.visible.len(), scene::COUNT)
            };
            p.text(
                x + w - 14. * u,
                y + 23. * u,
                12. * u,
                &right,
                Align::Right,
                of(IVORY, 0.93),
            );
        }
        let d = if self.close > 0.5 { 20. } else { 100. };
        let span = w * (d / (2. * (241. - 182. * self.close)));
        let a = x + 15. * u;
        let b = y + h - 16. * u;
        p.ui.line(a, b, a + span, b, 1.2, of(IVORY, 0.86));
        for k in [0., 0.5, 1.] {
            let r = a + span * k;
            p.ui.line(r, b, r, b - 5. * u, 1., of(IVORY, 0.89));
        }
        p.text(
            a,
            b - 9. * u,
            10.8 * u,
            &format!("{d:.0} 米"),
            Align::Left,
            of(IVORY, 0.98),
        );
        p.ui.clip = old;
    }
}
