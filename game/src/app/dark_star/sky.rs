//! An X-Z star chart. The only gold positions are exposures on the
//! detector. The teal arc is the orbit a player's proposed mass predicts.
use super::draw::{AMBER, Area, DEEP, ICE, MARKS, MUTED};
use super::{Act, Instrument, Stage, Verdict, Watch};
use crate::app::{pen::*, touch::id};
use crate::dark_star::{GRID, SCALE};
use inf_core::{V4, m, mix64};
use inf_renderer::Align::{Center, Left, Right};

#[derive(Clone, Copy)]
struct Lens {
    cx: f32,
    cy: f32,
    unit: f32,
    u: f32,
}
impl Lens {
    fn point(self, q: V4) -> [f32; 2] {
        [
            self.cx + self.unit * q.x as f32,
            self.cy - self.unit * q.z as f32,
        ]
    }
    fn plate(self, xy: [i16; 2]) -> [f32; 2] {
        [
            self.cx + f32::from(xy[0]) * self.unit / (SCALE as f32),
            self.cy - f32::from(xy[1]) * self.unit / (SCALE as f32),
        ]
    }
    fn backdrop(self, p: &mut Pen, rise: f32, seed: u64) {
        let Self {
            cx: x,
            cy: y,
            unit: s,
            u,
        } = self;
        let r = 2.45 * s;
        p.ui.glow(x, y, 1.5 * r, of(ICE, 0.09));
        p.ui.glow(x + 0.5 * r, y - 0.63 * r, 1.04 * r, of(BLUE, 0.08));
        for i in 0..184 {
            let d = mix64(seed.wrapping_add(i + 341));
            let [gx, gy, b] = [0, 16, 32].map(|shift| (d >> shift & 65535u64) as f32 / 65536.);
            let star = if i % 5 == 1 { AMBER } else { IVORY };
            let (tx, ty) = (x + (gx - 0.5) * r * 3.4, y + (gy - 0.5) * 2.4 * r);
            p.ui.disc(tx, ty, (0.29 + 0.48 * b) * u, of(star, 0.08 + 0.39 * b));
            if i % 13 == 2 {
                p.ui.glow(tx, ty, 4.8 * u, of(star, 0.16 * b))
            }
        }
        for (radius, alpha) in [(1., 0.12), (1.6, 0.07), (2.2, 0.11), (2.45, 0.27)] {
            p.ui.ring(x, y, s * radius, 0.83 * u, of(ICE, alpha));
        }
        for i in 0..72 {
            let (sin, cos) = m::sincos(std::f64::consts::TAU * f64::from(i) / 72.);
            let (c, d) = (cos as f32, sin as f32);
            let tick = if i % 6 == 0 { 6.4 } else { 2.1 };
            let r2 = r + tick * u;
            p.ui.line(
                x + c * r,
                y + d * r,
                x + c * r2,
                y + d * r2,
                0.94 * u,
                of(MUTED, if i % 6 == 0 { 0.74 } else { 0.38 }),
            );
        }
        let gap = s * GRID as f32;
        for i in -4..=4 {
            let delta = gap * i as f32;
            let end = if i == 0 { r * 0.94 } else { gap * 4.1 };
            let c = of(ICE, if i == 0 { 0.24 } else { 0.11 });
            p.ui.line(x - end, y + delta, x + end, y + delta, 0.77 * u, c);
            p.ui.line(x + delta, y - end, x + delta, y + end, 0.77 * u, c);
            for j in -4..=4 {
                p.ui.disc(x + delta, y + gap * j as f32, 1.1 * u, of(ICE, 0.49 * rise))
            }
        }
        p.text(
            x + gap * 6.56,
            y - 3. * u,
            11. * u,
            "+X",
            Left,
            of(MUTED, 0.93),
        );
        p.text(
            x - 4. * u,
            y - gap * 6.27,
            11. * u,
            "+Z",
            Right,
            of(MUTED, 0.93),
        );
    }
}
impl Watch {
    pub(super) fn sky(&self, p: &mut Pen, a: Area, u: f32, calm: bool, act: &mut Act) {
        let clip = p.ui.clip;
        p.ui.clip = [a.x, a.y, a.x + a.w, a.y + a.h];
        if self.inspect {
            self.readings(p, a, u)
        } else {
            let rise = if calm {
                1.
            } else {
                smooth(self.arrival * 1.85)
            };
            let [cx, cy] = a.mid();
            let s = ((a.w - 12. * u) / 5.64).min((a.h - 10. * u) / 5.38);
            let v = Lens { cx, cy, unit: s, u };
            v.backdrop(p, rise, self.desk.log().seed());
            let reach = s * 1.08;
            let drag = p.press(
                id("dark-grid"),
                cx - reach,
                cy - reach,
                2. * reach,
                2. * reach,
            );
            if drag.down || drag.fresh || drag.clicked {
                let grid = |v: f32| (v / (s * GRID as f32)).round().clamp(-4., 4.) as i8;
                *act = Act::Place(grid(drag.at[0] - cx), grid(cy - drag.at[1]));
            }
            self.plot(p, v, rise);
            self.center(p, v, calm);
            self.legend(p, a, u);
        }
        p.ui.clip = clip;
    }
    fn legend(&self, p: &mut Pen, a: Area, u: f32) {
        let b = &self.desk;
        let offset = if a.w > 490. * u {
            (a.w - 470. * u) * 0.5
        } else {
            10. * u
        };
        let x = a.x + offset;
        let right = a.x + a.w - offset;
        let y = a.y + 17. * u;
        let word = match b.evidence().instrument {
            Instrument::Camera => "底片".to_owned(),
            Instrument::Spectrograph => "光谱".to_owned(),
            Instrument::PushY(i) => format!("Y → {}", MARKS[usize::from(i)]),
            Instrument::PushW(i) => format!("W → {}", MARKS[usize::from(i)]),
        };
        p.text(
            x,
            y,
            12.5 * u,
            &format!("第 {} 天", (b.log().epoch() + 1) * 10),
            Left,
            of(IVORY, 0.95),
        );
        p.text(right, y, 12.5 * u, &word, Right, of(ICE, 0.96));
        let floor = a.y + a.h - 13. * u;
        p.ui.disc(x + 5. * u, floor - 4. * u, 2.3 * u, of(AMBER, 1.));
        p.text(x + 14. * u, floor, 12. * u, "观测", Left, of(AMBER, 1.));
        p.ui.line(
            right - 43. * u,
            floor - 4. * u,
            right - 32. * u,
            floor - 4. * u,
            1.6 * u,
            of(ICE, 1.),
        );
        p.text(right, floor, 12. * u, "模型", Right, of(ICE, 1.));
    }
}
impl Watch {
    fn plot(&self, p: &mut Pen, v: Lens, rise: f32) {
        let b = &self.desk;
        let m = b.model();
        let u = v.u;
        let epoch = usize::from(b.log().epoch());
        let today = (epoch + 1) * 10;
        let active = match b.evidence().instrument {
            Instrument::PushY(i) | Instrument::PushW(i) => Some(usize::from(i)),
            _ => None,
        };
        for (i, label) in MARKS.iter().enumerate() {
            let star = if i == 0 {
                [1., 0.69, 0.45]
            } else if i == 1 {
                [0.55, 0.8, 1.]
            } else {
                IVORY
            };
            let picked = usize::from(b.log().aim()) == i && b.stage() == Stage::Fourth;
            let body = &m.trial.path;
            for d in 1..=60 {
                let [x0, y0] = v.point(body[d - 1][i]);
                let [x, y] = v.point(body[d][i]);
                let opacity = if d > today { 0.34 } else { 0.9 };
                let t = d as f32 / 60.;
                let sweep = 0.42 + 0.58 * smooth((rise - t) * 5. + 1.);
                p.ui.line(
                    x0,
                    y0,
                    x,
                    y,
                    (1.62 + t * 0.38) * u,
                    of(ICE, opacity * sweep),
                );
                if active == Some(i) && d > crate::dark_star::PULSE_DAY && d % 4 == 0 {
                    let [ox, oy] = v.point(m.old.path[d][i]);
                    p.ui.disc(ox, oy, 0.95 * u, of(MUTED, 0.58));
                }
            }
            let [x0, y0] = v.point(body[0][i]);
            let [x1, y1] = v.point(body[today][i]);
            let [ox, oy] = v.plate(b.evidence().after[epoch][i].xy);
            for (e, plate) in b.evidence().after.iter().enumerate() {
                let [x, y] = v.plate(plate[i].xy);
                p.ui.disc(
                    x,
                    y,
                    1.7 * u,
                    of(AMBER, if e <= epoch { 0.94 } else { 0.48 }),
                );
            }
            let px = (x1 - ox).hypot(y1 - oy);
            if px > 2.0 * u {
                p.ui.line(x1, y1, ox, oy, 1.2 * u, of(AMBER, 0.89));
                p.ui.ring(x1, y1, 4.1 * u, 1.4 * u, of(ICE, 1.));
            }
            let (dx, dy) = match i {
                0 => (1., -16.),
                1 => (-16., 4.),
                _ => (16., 4.),
            };
            let (tx, ty) = (x0 + dx * u, y0 + dy * u);
            let ink = if picked { AMBER } else { IVORY };
            p.ui.disc(tx, ty, 9.0 * u, of(DEEP, 0.95));
            p.ui.ring(
                tx,
                ty,
                9.1 * u,
                0.87 * u,
                of(ink, if picked { 0.9 } else { 0.42 }),
            );
            p.text(tx, ty + 4.35 * u, 12.5 * u, label, Center, of(ink, 1.));
            p.ui.disc(x0, y0, 2.1 * u, of(ICE, 0.88));
            if picked {
                p.ui.ring(x0, y0, 5.5 * u, 1.1 * u, of(AMBER, 0.85));
            }
            if active == Some(i) {
                let [x, y] = v.point(body[crate::dark_star::PULSE_DAY][i]);
                p.ui.ring(x, y, 4.9 * u, 1.1 * u, of(IVORY, 0.87));
            }
            p.ui.glow(ox, oy, (23. + 4. * i as f32) * u, of(star, 0.32));
            p.ui.glow(ox, oy, 10. * u, of(AMBER, 0.86));
            p.ui.line(ox - 7. * u, oy, ox + 7. * u, oy, 0.83 * u, of(IVORY, 0.87));
            p.ui.line(ox, oy - 7. * u, ox, oy + 7. * u, 0.83 * u, of(IVORY, 0.87));
            p.ui.disc(ox, oy, 3.1 * u, of(AMBER, 1.));
            p.ui.disc(ox, oy, 1.95 * u, of(IVORY, 1.));
        }
    }
    fn center(&self, p: &mut Pen, v: Lens, calm: bool) {
        let b = &self.desk;
        let path = &b.model().trial.path;
        let [x, y] = v.point(path[0][3]);
        let u = v.u;
        let known = b.verdict() == Verdict::Resolved;
        let r = (6.2 + 0.79 * f32::from(b.guess().mass)) * u;
        let hot = if known { ICE } else { AMBER };
        if !calm && self.flare > 0. && known {
            p.ui.ring(
                x,
                y,
                r + v.unit * (1. - self.flare) * 2.5,
                1.24 * u,
                of(ICE, self.flare * 0.72),
            );
        }
        p.ui.glow(x, y, 5.3 * r, of(hot, 0.23));
        p.ui.ring(x, y, r * 1.65, 0.89 * u, of(hot, 0.42));
        let angle = 0.46 * f32::from(b.guess().side);
        p.ui.arc_tilt(
            x,
            y,
            r * 1.95,
            1.8 * u,
            0.,
            std::f32::consts::PI,
            0.34,
            angle,
            of(hot, 0.66),
        );
        p.ui.disc(x, y, r, of(DEEP, 1.));
        p.ui.ring(x, y, r, 1.25 * u, of(IVORY, 0.93));
        p.ui.arc_tilt(
            x,
            y,
            r * 1.95,
            2.1 * u,
            -std::f32::consts::PI,
            0.,
            0.34,
            angle,
            of(hot, 0.98),
        );
        if known {
            let today = (usize::from(b.log().epoch()) + 1) * 10;
            for d in 1..=today {
                let [ox, oy] = v.point(path[d - 1][3]);
                let [ex, ey] = v.point(path[d][3]);
                p.ui.line(ox, oy, ex, ey, u, of(ICE, 0.86));
            }
            let [ox, oy] = v.point(path[today][3]);
            p.ui.disc(ox, oy, 2.1 * u, of(ICE, 1.));
        }
    }
}
impl Watch {
    /// An automatically scaled comparator. Absolute readings are printed
    /// too, so a one-pixel separation cannot impersonate firm evidence.
    fn readings(&self, p: &mut Pen, a: Area, u: f32) {
        let b = &self.desk;
        let e = usize::from(b.log().epoch());
        let d = b.detail(e).expect("six epochs");
        let compare = b.verdict() != Verdict::Track && b.stage() != Stage::Plane;
        let [cx, cy] = a.mid();
        let w = (a.w - 16. * u).min(429. * u);
        let h = (a.h - 10. * u).min(312. * u);
        let card = Area::new(cx - w * 0.5, cy - h * 0.5, w, h);
        let size = u.min(w / 264.).min(h / 183.);
        let axis = ["X  /  px", "Z  /  px", "红移 × 10000"][d.axis];
        let unit = if d.axis == 2 { "格" } else { "px" };
        p.ui.glow(cx, cy, h * 0.91, of(BLUE, 0.097));
        let top = format!(
            "第 {} 天    {}号星    {}",
            (e + 1) * 10,
            MARKS[d.star],
            axis
        );
        card.row(0., 0.18 * h)
            .caption(p, &top, 15. * size, IVORY, 1.);
        let rows = if compare { 3 } else { 2 };
        let errors = [
            0,
            i32::from(d.predicted) - i32::from(d.seen),
            i32::from(d.mirror) - i32::from(d.seen),
        ];
        let span = errors.iter().map(|q| q.abs()).max().unwrap().max(2);
        let breadth = w - 120. * size;
        let ruler = card.x + 52. * size + breadth * 0.5;
        let y0 = card.y + 0.21 * h;
        let lh = h * 0.54 / rows as f32;
        let tick = breadth * 0.5 / span as f32;
        for i in -4..=4 {
            let x = ruler + i as f32 * breadth * 0.125;
            p.ui.line(
                x,
                y0,
                x,
                y0 + lh * rows as f32,
                0.78 * u,
                of(
                    if i == 0 { AMBER } else { ICE },
                    if i == 0 { 0.64 } else { 0.12 },
                ),
            );
        }
        for i in 0..rows {
            let x = ruler + errors[i] as f32 * tick;
            let y = y0 + (i as f32 + 0.5) * lh;
            let color = [AMBER, ICE, [0.81, 0.74, 1.]][i];
            let value = [d.seen, d.predicted, d.mirror][i];
            p.text(
                card.x + 6. * size,
                y + 4.6 * size,
                14. * size,
                ["观测", "模型", "镜像"][i],
                Left,
                of(color, 1.),
            );
            p.ui.line(
                ruler - breadth * 0.5,
                y,
                ruler + breadth * 0.5,
                y,
                0.9 * u,
                of(color, 0.36),
            );
            p.ui.line(ruler, y, x, y, 2.4 * size, of(color, 0.74));
            p.ui.glow(x, y, 19. * size, of(color, 0.53));
            p.ui.disc(x, y, 4.4 * size, of(color, 0.94));
            p.text(
                card.x + w - 7. * size,
                y + 5.1 * size,
                15.6 * size,
                &format!("{value:+}"),
                Right,
                of(color, 1.),
            );
        }
        let label = if compare {
            let separation = d.predicted.abs_diff(d.mirror);
            if b.evidence().instrument == Instrument::Camera {
                "两面投影相同，单靠照片无法区分".to_string()
            } else {
                format!("这一张 · 两面差 {separation} {unit}")
            }
        } else {
            format!("原始照片 · 模型相差 {} px", d.seen.abs_diff(d.predicted))
        };
        card.row(h * 0.789, h * 0.18)
            .caption(p, &label, 13. * size, MUTED, 1.);
    }
}
