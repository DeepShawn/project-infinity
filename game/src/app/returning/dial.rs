//! Inset clock face. X points right and +Z points up. The two mouths
//! share an orientation, so their opening coordinates have opposite signs.
use super::{
    Act, Port, Setting,
    draw::{BLUE, GOLD, JADE, PEARL, ROSE, SKY},
};
use crate::app::{
    panel::{Area, label},
    pen::*,
    touch::id,
};
use inf_core::V4;
use inf_physics::returning::{APERTURE, BALL, RADIUS, Run};
use std::f32::consts::{PI, TAU};
struct Dial {
    x: f32,
    y: f32,
    r: f32,
    u: f32,
}
impl Dial {
    fn polar(&self, a: f32, r: f32) -> [f32; 2] {
        let (s, c) = a.sin_cos();
        [self.x + r * c, self.y - r * s]
    }
    fn at(&self, v: V4) -> [f32; 2] {
        let s = self.r / RADIUS as f32;
        [self.x + s * v.x as f32, self.y - s * v.z as f32]
    }
    fn rim(&self, p: &mut Pen, d: &crate::returning::Desk) {
        let (x, y, r, u) = (self.x, self.y, self.r, self.u);
        for i in 0..72 {
            let a = TAU * i as f32 / 72.;
            let major = i % 6 == 0;
            let [ex, ey] = self.polar(a, r + 1.2 * u);
            let [fx, fy] = self.polar(a, r + if major { 8.6 * u } else { 4.5 * u });
            p.ui.line(
                ex,
                ey,
                fx,
                fy,
                if major { 1.2 * u } else { 0.85 * u },
                of(PEARL, if major { 0.80 } else { 0.36 }),
            );
        }
        p.ui.ring(x, y, r, 0.9 * u, of(SKY, 0.52));
        p.ui.ring(x, y, r + 10.4 * u, 0.9 * u, of(PEARL, 0.17));
        for (i, &(a, tol)) in d.task().targets().iter().enumerate() {
            let angle = -(a as f32).to_radians();
            let width = (tol as f32).to_radians();
            let lit = d.seen() & (1 << i) != 0;
            let ink = if lit { JADE } else { ROSE };
            p.ui.arc(
                x,
                y,
                r + 5.5 * u,
                10. * u,
                angle - width,
                angle + width,
                of(ink, 0.29),
            );
            p.ui.arc(
                x,
                y,
                r + 9.7 * u,
                2.8 * u,
                angle - width,
                angle + width,
                of(ink, 0.95),
            );
            let [a, b] = self.polar(-angle, r + 5.0 * u);
            p.ui.disc(a, b, 2.6 * u, of(ink, 0.93));
            if lit {
                p.ui.glow(a, b, 19. * u, of(ink, 0.81))
            }
        }
        for (a, title) in [
            (0., "0°"),
            (PI * 0.5, "90°"),
            (PI, "180°"),
            (-PI * 0.5, "-90°"),
        ] {
            let horizontal = a == PI || a == 0.;
            let inset = if a == PI { 22. } else { 12. };
            let [a, b] = self.polar(a, r - inset * u);
            label(
                p,
                a,
                b + if horizontal { 17. * u } else { 0. },
                10.5 * u,
                title,
                SKY,
                0.85,
            )
        }
    }
    fn gate(&self, p: &mut Pen, v: V4, ink: [f32; 3], title: &str) {
        let [x, y] = self.at(v);
        let u = self.u;
        let half = self.r * (APERTURE / RADIUS) as f32;
        let w = (self.r * 0.027).clamp(2.4 * u, 6. * u);
        p.ui.rect(x - w, y - half, 2. * w, half * 2., w, of(ink, 0.14));
        p.ui.line(x, y - half, x, y + half, 1.74 * u, of(ink, 0.98));
        for side in [-1., 1.] {
            let tip = y + side * half;
            p.ui.glow(x, tip, 13. * u, of(ink, 0.68));
            p.ui.disc(x, tip, 2.9 * u, of(ink, 0.95));
            p.ui.line(
                x - 3.4 * u,
                tip - 4.0 * u * side,
                x,
                tip,
                1.34 * u,
                of(ink, 0.96),
            );
        }
        let label_y = if title == "入" {
            y - half - 10. * u
        } else {
            y + half + 10. * u
        };
        label(p, x, label_y, 12.4 * u, title, ink, 1.);
    }
    fn path(&self, p: &mut Pen, run: Run, t: f64, ink: [f32; 3]) {
        let [x, y] = self.at(run.from);
        let [end_x, end_y] = self.at(run.last());
        let u = self.u;
        let [a, b] = self.at(run.at(t.clamp(run.start, run.stop)));
        let len = (end_x - a).hypot(end_y - b);
        if len > 0.01 {
            let n = (len / (9. * u)).ceil().max(1.) as usize;
            let dx = (end_x - a) / n as f32;
            let dy = (end_y - b) / n as f32;
            for i in 0..n {
                let fx = a + i as f32 * dx;
                let fy = b + i as f32 * dy;
                p.ui.line(
                    fx,
                    fy,
                    fx + 0.55 * dx,
                    fy + 0.55 * dy,
                    1.29 * u,
                    of(ink, 0.48),
                )
            }
        }
        if t > run.start {
            p.ui.line2(x, y, a, b, 1.95 * u, of(ink, 0.41), of(ink, 0.93));
            let [w, z] = self.at(run.at((t - 1.65).clamp(run.start, run.stop)));
            if (a - w).hypot(b - z) > 0.1 {
                p.ui.line2(w, z, a, b, 4.6 * u, of(ink, 0.), of(ink, 0.69))
            }
        }
    }
    fn ball(&self, p: &mut Pen, v: V4, age: f64, ink: [f32; 3]) {
        let [x, y] = self.at(v);
        let r = self.r * (BALL / RADIUS) as f32;
        let u = self.u;
        p.ui.glow(x, y, 3.4 * r, of(ink, 0.86));
        p.ui.disc(x, y, r, of(ink, 1.));
        p.ui.disc(x - r * 0.3, y - r * 0.34, 0.39 * r, of(PEARL, 0.74));
        let hand = TAU * (age as f32 / 4.).fract() - 0.5 * PI;
        p.ui.arc(x, y, r + 2.4 * u, u * 1.6, hand - 1.45, hand, of(ink, 0.95));
    }
}
impl Port {
    pub(super) fn face(&mut self, p: &mut Pen, b: Area, u: f32, calm: bool, a: &mut Act) {
        let [x, y] = b.center();
        let r = b.h.min(b.w) * 0.5 - 14.5 * u;
        let dial = Dial { x, y, r, u };
        let t = self.d.time();
        let h = self.d.selected();
        let k = self.d.setting();
        let [first, second] = k.gates();
        let bodies = h.at(t);
        let ages = [
            bodies[0].map_or(-1., |_| t as f32),
            bodies[1].map_or(-1., |_| (t + k.delay()) as f32),
        ];
        let pos =
            bodies.map(|q| q.map_or([0., 0.], |v| [(v.x / RADIUS) as f32, (v.z / RADIUS) as f32]));
        p.ui.glow(x, y, r * 1.4, of(SKY, 0.24));
        p.ui.clocks([x, y], r, ages, pos);
        dial.rim(p, &self.d);
        // Siblings are solutions, not extra physical bodies on this table.
        for (i, q) in self.d.all().iter().enumerate() {
            if i == self.d.rank() {
                continue;
            }
            for run in q.segments().into_iter().flatten() {
                let [x0, y0] = dial.at(run.from);
                let [x1, y1] = dial.at(run.last());
                p.ui.line(x0, y0, x1, y1, 0.93 * u, of(SKY, 0.26))
            }
            let [mx, my] = dial.at(q.final_run.last());
            p.ui.ring(mx, my, 4.1 * u, 1.45 * u, of(SKY, 0.91));
        }
        let palette = [GOLD, BLUE];
        for (i, run) in h.segments().into_iter().enumerate() {
            if let Some(run) = run {
                dial.path(p, run, t, palette[i / 2])
            }
        }
        dial.gate(p, first.pos, GOLD, "入");
        dial.gate(p, second.pos, BLUE, "出");
        if let Some(trip) = h.trip {
            for (v, col, at) in [
                (trip.entrance, GOLD, trip.entry),
                (trip.returning, BLUE, trip.exit),
            ] {
                let [x, y] = dial.at(v);
                p.ui.ring(
                    x,
                    y,
                    4.55 * u,
                    1.36 * u,
                    of(col, if t >= at { 1. } else { 0.5 }),
                );
                if !calm && (0.0..1.4).contains(&(t - at)) {
                    let w = (t - at) as f32 / 1.4;
                    p.ui.ring(x, y, (6. + 19. * w) * u, 1.33 * u, of(col, 1. - w));
                }
            }
        }
        if let Some(e) = h.event {
            let [a, b] = dial.at((e.old + e.young) * 0.5);
            let [p0, p1] = dial.at(e.old);
            let [q0, q1] = dial.at(e.young);
            let pwr = if t >= e.impact { 0.89 } else { 0.36 };
            p.ui.line(p0, p1, q0, q1, 1.6 * u, of(PEARL, pwr));
            p.ui.disc(a, b, 2.35 * u, of(PEARL, pwr));
            if !calm && (0.0..2.).contains(&(t - e.impact)) {
                let w = (t - e.impact) as f32 * 0.5;
                p.ui.glow(a, b, 24. * u, of(PEARL, 0.85 * (1. - w)));
                p.ui.ring(a, b, (5. + 27. * w) * u, 1.28 * u, of(PEARL, 1. - w));
            }
        }
        let [mx, my] = dial.at(h.final_run.last());
        let landed = t >= h.final_run.stop;
        let color = if self.d.target().is_some() {
            JADE
        } else {
            PEARL
        };
        p.ui.ring(mx, my, 6.7 * u, 1.5 * u, of(color, 0.96));
        if landed {
            p.ui.disc(mx, my, 4.0 * u, of(color, 0.94))
        }
        for (i, q) in bodies.into_iter().enumerate() {
            if let Some(v) = q {
                dial.ball(p, v, f64::from(ages[i]), palette[i])
            }
        }
        let gap = 0.5 * (b.w - 2. * r);
        let width = (gap + 0.41 * r).min(100. * u);
        for i in 0..2 {
            let side = b.slice(if i == 0 { 0. } else { b.w - width }, width);
            let val = if ages[i] < 0. {
                "—".into()
            } else {
                format!("{:.2}", ages[i])
            };
            side.row(0., 16. * u)
                .say(p, ["金球年龄", "蓝球年龄"][i], 11.2 * u, palette[i]);
            side.row(16. * u, 19. * u)
                .say(p, &val, 16.5 * u, palette[i]);
            let text = if i == 0 {
                format!("台时 {:.2}", t)
            } else {
                format!("{:.2}°", h.angle())
            };
            side.row(b.h - 23. * u, 22. * u).say(
                p,
                &text,
                14.5 * u,
                if i == 0 { PEARL } else { color },
            );
        }
        // Grab the paired mouths anywhere in the diagram. A rim tap
        // instead selects the nearest physically admissible landing.
        let id = id("rift-dial");
        p.press(id, b.x, b.y, b.w, b.h);
        if let Some(q) = p.touch.on(id) {
            if q.fresh {
                self.grip = Some((q.start[1], k.level()))
            }
            if !q.lost {
                if q.moved
                    && let Some((base, level)) = self.grip
                {
                    let dz = (base - q.pos[1]) * RADIUS as f32 * 8. / r;
                    let level = (f32::from(level) + dz).round().clamp(-42., 42.) as i8;
                    *a = Act::Shift(Setting::new(level, k.ticks()).unwrap())
                } else if q.up {
                    let mut best = 25. * u;
                    for (i, h) in self.d.all().iter().enumerate() {
                        let [x, y] = dial.at(h.final_run.last());
                        let dist = (x - q.pos[0]).hypot(y - q.pos[1]);
                        if dist < best {
                            *a = Act::Choose(i);
                            best = dist
                        }
                    }
                }
            }
            if q.up {
                self.grip = None
            }
        } else {
            self.grip = None
        }
    }
}
