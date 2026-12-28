use super::{Act, Watch};
mod reader;
use crate::app::{
    pen::*,
    touch::{id, nth},
};
use crate::bezel::{DELAY, GATE, HIGH, RAD, STEP, SYNC, receiver};
use inf_renderer::Align::{Center, Left, Right};
use std::f32::consts::{FRAC_PI_2, TAU};

type Tint = [f32; 3];
const NIGHT: Tint = [0.017, 0.027, 0.046];
const ICE: Tint = [0.40, 0.88, 1.];
const FIRE: Tint = [1., 0.61, 0.35];
const MINT: Tint = [0.42, 0.91, 0.76];
const BEAM: [Tint; 2] = [ICE, FIRE];

#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Area {
    fn mid(self) -> f32 {
        self.x + 0.5 * self.w
    }
    fn line(self, p: &mut Pen, dy: f32, s: &str, size: f32, tint: Tint) {
        let k = (self.w / p.width(s, size).max(1.)).min(1.);
        p.text(self.mid(), self.y + dy, k * size, s, Center, of(tint, 1.));
    }
}

fn interval(seconds: f64) -> String {
    if seconds >= 86400. {
        format!("{:.2} 天", seconds / 86400.)
    } else if seconds >= 3600. {
        format!("{:.2} 时", seconds / 3600.)
    } else if seconds >= 60. {
        format!("{:.1} 分", seconds / 60.)
    } else if seconds >= 0.1 {
        format!("{seconds:.2} 秒")
    } else {
        format!("{:.2e} 秒", seconds)
    }
}

impl Watch {
    pub(super) fn draw(&mut self, p: &mut Pen) -> Act {
        self.probe = None;
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let wide = w > h * 1.1 && w > 465.;
        let u =
            p.u.min(w / if wide { 490. } else { 302. })
                .min(h / if wide { 351. } else { 538. })
                .max(0.1);
        let safe = Area { x: l, y: t, w, h };
        if self.camera {
            return self.viewport(p, safe, u);
        }
        p.ui.rect(0., 0., p.w, p.h, 0., of(NIGHT, 1.));
        p.ui.glow(
            l + 0.26 * w,
            t + 0.25 * h,
            w.max(h) * 0.7,
            of([0.06, 0.16, 0.28], 0.31),
        );
        p.ui.glow(l + w, t + h, 0.6 * w, of([0.32, 0.13, 0.06], 0.21));
        let mut action = Act::None;
        if p.orb(
            id("echo-back"),
            l + 27. * u,
            t + 25. * u,
            18. * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            action = Act::Back
        }
        if p.orb(
            id("echo-help"),
            l + w - 27. * u,
            t + 25. * u,
            18. * u,
            if self.help { Icon::Close } else { Icon::List },
            0.,
        )
        .clicked
        {
            action = Act::Guide
        }
        safe.line(p, 23. * u, "归  光  钟", 18. * u, IVORY);
        safe.line(
            p,
            41. * u,
            &format!(
                "已校 {}/3   ·   一刻 {}",
                self.book.count(),
                interval(self.source.seconds)
            ),
            11. * u,
            BRASS,
        );
        let edge = 13. * u;
        let cw = if wide {
            (0.52 * w).max(274. * u).min(430. * u)
        } else {
            (w - 2. * edge).min(510. * u)
        };
        let ch = if wide {
            (h - 54. * u).min(390. * u)
        } else {
            (h * 0.43).clamp(295. * u, 403. * u)
        };
        let controls = Area {
            x: if wide {
                l + w - edge - cw
            } else {
                l + (w - cw) * 0.5
            },
            y: t + h - ch - if wide { (h - 50. * u - ch) * 0.5 } else { 0. },
            w: cw,
            h: ch,
        };
        let plate = Area {
            x: l + edge,
            y: t + 51. * u,
            w: if wide {
                w - cw - 3. * edge
            } else {
                w - 2. * edge
            },
            h: if wide { h - 54. * u } else { h - ch - 53. * u },
        };
        if self.help {
            self.guide(p, safe, u);
        } else {
            self.chart(p, plate, u);
            if !self.reader(p, plate, controls, u) {
                self.controls(p, controls, u, &mut action);
            }
        }
        action
    }

    fn dial_area(f: Area, u: f32) -> (f32, f32, f32) {
        (
            f.mid(),
            f.y + f.h * 0.49,
            (0.5 * f.w.min(f.h) - 19. * u).max(15. * u),
        )
    }
    fn chart(&self, p: &mut Pen, f: Area, u: f32) {
        let (x, y, radius) = Self::dial_area(f, u);
        let unit = radius / (RAD as f32);
        let loc = |q: [f64; 2]| (x + unit * q[0] as f32, y + unit * q[1] as f32);
        let on = |theta: f32, r: f32| {
            let (s, c) = theta.sin_cos();
            (x + r * s, y - r * c)
        };
        p.ui.glow(x, y, 1.32 * radius, of([0.19, 0.32, 0.5], 0.21));
        for k in 0..120 {
            let angle = TAU * k as f32 / 120.;
            let major = k % 10 == 0;
            let (ax, ay) = on(angle, radius + 3. * u);
            let (bx, by) = on(angle, radius + if major { 10. } else { 5. } * u);
            p.ui.line(
                ax,
                ay,
                bx,
                by,
                if major { 1.2 } else { 0.8 },
                of(BRASS, if major { 0.59 } else { 0.30 }),
            );
        }
        for dy in [0., 0.25, 0.5, 0.75] {
            let (x1, y1) = on(TAU * dy, 1.5 * unit);
            let (x2, y2) = on(TAU * dy, radius);
            p.ui.line(x1, y1, x2, y2, 0.8, of(BLUE, 0.18))
        }
        p.ui.ring(x, y, radius, 0.9, of(BRASS, 0.59));
        p.ui.glow(x, y, 3.1 * unit, of(FIRE, 0.45));
        p.ui.disc(x, y, unit, of([0., 0., 0.], 1.));
        p.ui.ring(x, y, unit, 1.2, of(FIRE, 0.89));
        p.ui.ring(x, y, unit * 1.5, 1.0, of(BRASS, 0.58));
        let c = &self.course;
        let begun = self.clock > 0. || self.running;
        for (j, beam) in c.beams.iter().take(c.count()).enumerate() {
            let color = BEAM[j];
            let local = self.clock - c.delay(j);
            let sign = if j == 0 { 1. } else { -1. };
            for seg in beam.path.windows(2) {
                let (a, b) = (seg[0], seg[1]);
                let (ax, ay) = loc(a.xy(sign));
                let (bx, by) = loc(b.xy(sign));
                let visible = begun && a.t <= local;
                let alpha = if visible {
                    0.91
                } else if begun {
                    0.15
                } else {
                    0.62
                };
                p.ui.line(
                    ax,
                    ay,
                    bx,
                    by,
                    if visible { 1.55 * u } else { 1.12 * u },
                    of(color, alpha),
                );
            }
            let (ex, ey) = on(beam.flight.arrival.phi as f32 * sign as f32, radius);
            p.ui.ring(ex, ey, 4.3 * u, 1.2, of(color, 0.95));
            if begun && local >= 0. {
                let (sx, sy) = loc(beam.at(local).xy(sign));
                p.ui.glow(sx, sy, 18. * u, of(color, 0.95));
                p.ui.disc(sx, sy, 3.5 * u, of(color, 1.));
                p.ui.disc(sx, sy, 1.7 * u, of(IVORY, 1.));
            }
        }
        let goal = receiver(c.stage, self.clock) as f32;
        let (tx, ty) = on(goal, radius);
        p.ui.arc(
            x,
            y,
            radius,
            5. * u,
            goal - FRAC_PI_2 - GATE as f32,
            goal - FRAC_PI_2 + GATE as f32,
            of(MINT, 0.83),
        );
        p.ui.glow(tx, ty, 25. * u, of(MINT, 0.64));
        p.ui.ring(tx, ty, 8. * u, 1.2, of(MINT, 1.));
        p.ui.disc(x, y - radius, 2.9 * u, of(IVORY, 1.));
        if c.stage == 2 && !begun {
            let (x2, y2) = on(receiver(c.stage, c.reading.times[0]) as f32, radius);
            p.ui.ring(x2, y2, 6. * u, 1., of(MINT, 0.68));
        }
    }
    fn controls(&self, p: &mut Pen, f: Area, u: f32, action: &mut Act) {
        let c = &self.course;
        let read = c.reading;
        let step = (f.h - 98. * u) / 4.45;
        let first = f.y + 18. * u;
        let gap = 6. * u;
        let width = (f.w - 2. * gap) / 3.;
        for (i, title) in ["一  回信", "二  对岸", "三  追星"].into_iter().enumerate() {
            let x = f.x + (width + gap) * i as f32;
            if p.pill(
                nth(id("echo-room"), i),
                x,
                first - 16. * u,
                width,
                32. * u,
                title,
                i == c.stage,
            ) {
                *action = Act::Stage(i);
            }
            if self.book.record(i).is_some() {
                p.ui.disc(x + width - 10. * u, first, 2.3 * u, of(MINT, 1.));
            }
        }
        let y = first + 41. * u;
        let length = f.w * 0.57;
        let q = p.press(id("echo-seek"), f.x, y - 12. * u, length, 24. * u);
        if q.down || q.clicked {
            *action = Act::Scrub(f64::from((q.at[0] - f.x) / length));
        }
        let mark = f.x + (self.clock / read.last) as f32 * length;
        p.ui.line(f.x, y, f.x + length, y, 1.1 * u, of(IVORY, 0.4));
        p.ui.line(f.x, y, mark, y, 1.5 * u, of(MINT, 0.83));
        for time in read.times {
            let x = f.x + (time / read.last) as f32 * length;
            p.ui.line(x, y - 4. * u, x, y + 4. * u, 0.9 * u, of(BRASS, 0.86));
        }
        p.ui.disc(mark, y, 4.1 * u, of(IVORY, 0.97));
        p.text(
            f.x + f.w,
            y + 4.2 * u,
            12. * u,
            &format!("{:.1} / {:.1} 刻", self.clock, read.last),
            Right,
            of(IVORY, 0.93),
        );
        let keys = c.dials.raw();
        for (k, n) in keys.into_iter().enumerate() {
            let index = k as f32;
            let cy = y + step * (index + 1.);
            if c.stage == 0 && k > 0 {
                let msg = if k == 1 {
                    "从白点出发，让蓝光绕一圈回到原处"
                } else {
                    "向右拨，光绕得更远 · 按住盘面放下悬钟"
                };
                f.line(
                    p,
                    cy + 4. * u - f.y,
                    msg,
                    13. * u,
                    if k == 1 { IVORY } else { BRASS },
                );
                continue;
            }
            let (tag, col, limit, low) = match k {
                0 => ("蓝", ICE, HIGH, 1),
                1 => ("橙", FIRE, HIGH, 1),
                _ => ("迟发", BRASS, DELAY, 0),
            };
            let left = f.x + 17. * u;
            let right = f.x + f.w - 17. * u;
            let x0 = left + 28. * u;
            let x1 = right - 28. * u;
            let track = x1 - x0;
            if p.orb(nth(id("echo-dec"), k), left, cy, 15. * u, Icon::Minus, 0.)
                .clicked
            {
                *action = Act::Dial(k, i32::from(n) - 1);
            }
            if p.orb(nth(id("echo-inc"), k), right, cy, 15. * u, Icon::Plus, 0.)
                .clicked
            {
                *action = Act::Dial(k, i32::from(n) + 1);
            }
            let q = p.press(nth(id("echo-dial"), k), x0, cy - 16. * u, track, 32. * u);
            if q.clicked || q.down {
                let position = f32::from(low) + f32::from(limit - low) * (q.at[0] - x0) / track;
                *action = Act::Dial(k, position.round() as i32);
            }
            let h = cy + 8. * u;
            for i in 0..=32 {
                let x = x0 + i as f32 * track / 32.;
                let hh = if i % 4 == 0 { 4. } else { 2. } * u;
                p.ui.line(x, h - hh, x, h + hh, 1., of(col, 0.47));
            }
            let x = x0 + f32::from(n - low) / f32::from(limit - low) * track;
            p.ui.glow(x, h, 11. * u, of(col, 0.54));
            p.ui.disc(x, h, 3.6 * u, of(col, 1.));
            let (label, note, hit) = if k < 2 {
                let e = read.errors[k];
                let note = if read.hit[k] {
                    "命中".to_string()
                } else {
                    format!(
                        "{} {:.1}°",
                        if e > 0. { "过" } else { "差" },
                        e.abs().to_degrees()
                    )
                };
                (
                    format!(
                        "{tag}  {n}   ·   {:.2} 圈",
                        c.beams[k].flight.arrival.phi / inf_core::m::TAU
                    ),
                    note,
                    read.hit[k],
                )
            } else {
                let okay = read.delta.abs() <= SYNC;
                let note = if okay {
                    "同刻".to_string()
                } else {
                    format!(
                        "橙{} {:.2}",
                        if read.delta > 0. { "早" } else { "晚" },
                        read.delta.abs()
                    )
                };
                (
                    format!("橙{tag}  {:.2} 刻", f64::from(n) * STEP),
                    note,
                    okay,
                )
            };
            let size = 12.
                * u
                * (track / (p.width(&label, 12. * u) + p.width(&note, 12. * u) + 6. * u).max(1.))
                    .min(1.);
            p.text(x0, cy - 2. * u, size, &label, Left, of(col, 1.));
            p.text(
                x1,
                cy - 2. * u,
                size,
                &note,
                Right,
                of(if hit { MINT } else { IVORY }, 1.),
            );
        }
        let note = if self.judged && read.solved {
            "收到回信 · 已校准"
        } else if read.solved {
            "已对准 · 发光验证"
        } else if c.stage == 0 {
            "拖动时间线，查看光在途中经过的位置"
        } else if c.stage == 1 {
            "蓝光多绕一圈，两束光在对岸同刻交会"
        } else {
            "接收台在移动 · 蓝光绕两圈后追上它"
        };
        f.line(
            p,
            y + 3.84 * step - f.y,
            note,
            12.3 * u,
            if read.solved { MINT } else { IVORY },
        );
        let foot = f.y + f.h - 45. * u;
        let half = (f.w - 2. * gap) * 0.30;
        if p.pill(id("echo-eye"), f.x, foot, half, 36. * u, "看光环", false) {
            *action = Act::Camera;
        }
        let next = self.judged && read.solved && c.stage + 1 < 3;
        if p.pill(
            id("echo-reset"),
            f.x + half + gap,
            foot,
            half,
            36. * u,
            "归零",
            false,
        ) {
            *action = Act::Scrub(0.);
        }
        let label = if next {
            "下一站"
        } else if self.running {
            "暂停"
        } else if self.clock >= read.last {
            "重发"
        } else if self.clock > 0. {
            "继续"
        } else {
            "发光"
        };
        if p.pill(
            id("echo-fire"),
            f.x + 2. * (half + gap),
            foot,
            f.w - 2. * (half + gap),
            36. * u,
            label,
            true,
        ) {
            *action = if next {
                Act::Stage(c.stage + 1)
            } else {
                Act::Run
            };
        }
    }

    fn guide(&self, p: &mut Pen, safe: Area, u: f32) {
        let w = (safe.w - 40. * u).min(450. * u);
        let left = safe.mid() - w * 0.5;
        let content = [
            (
                "轨道",
                "外圈是发射台的轨道。白点发光，绿圈接收。蓝光顺时针，橙光逆时针。中间黑圆是视界，金圈是光子球。光圈旁的小点标出预计落点。",
            ),
            (
                "刻度",
                "每向右拨四十八格，光线与临界冲量参数的差就缩小十倍。差几度就往右，过几度就往左。用两端的加减键微调。",
            ),
            (
                "同刻",
                "先让两束光命中，再调整橙光迟发的时长。橙光早就加，晚就减。相差不超过八分之一刻才会校准。第三站的接收台还在公转。",
            ),
            (
                "计时",
                "一刻是光在远方走过一个视界半径的时间。按住盘面放下一圈悬钟。向内拖，比较它们与发射台的走时。",
            ),
        ];
        for (i, (title, body)) in content.into_iter().enumerate() {
            let y = safe.y + 72. * u + (safe.h - 72. * u) * i as f32 / 4.;
            p.text(
                left,
                y,
                13. * u,
                title,
                Left,
                of(if i % 2 == 0 { ICE } else { BRASS }, 1.),
            );
            p.para(
                left + 42. * u,
                y,
                w - 42. * u,
                12.6 * u,
                1.45,
                body,
                Left,
                of(IVORY, 0.93),
            );
        }
    }
    fn viewport(&self, p: &mut Pen, safe: Area, u: f32) -> Act {
        let mut act = Act::None;
        let screen = p.press(
            id("echo-tilt"),
            safe.x,
            safe.y + 54. * u,
            safe.w,
            safe.h - 114. * u,
        );
        if screen.down {
            act = Act::Turn(
                f64::from(screen.by[0] / (160. * u)),
                f64::from(screen.by[1] / (175. * u)),
            );
        }
        // Keep the readouts on the dark side of each fade. The disk can
        // move to any edge of the screen when the observer turns.
        let top = safe.y + 61. * u;
        let base = safe.y + safe.h - 74. * u;
        p.ui.grad(0., 0., p.w, top, 0., of(NIGHT, 0.98), of(NIGHT, 0.91));
        p.ui.grad(0., top, p.w, 42. * u, 0., of(NIGHT, 0.91), of(NIGHT, 0.));
        p.ui.grad(
            0.,
            base - 44. * u,
            p.w,
            44. * u,
            0.,
            of(NIGHT, 0.),
            of(NIGHT, 0.93),
        );
        p.ui.grad(
            0.,
            base,
            p.w,
            p.h - base,
            0.,
            of(NIGHT, 0.93),
            of(NIGHT, 0.99),
        );
        if p.orb(
            id("echo-close"),
            safe.x + 27. * u,
            safe.y + 25. * u,
            18. * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            act = Act::Back;
        }
        safe.line(p, 24. * u, "发射台  ·  舷窗", 16. * u, IVORY);
        let shadow = inf_physics::photon::shadow(RAD).unwrap();
        let name = format!(
            "{:.2} 太阳质量   ·   阴影角半径 {:.5}°",
            self.source.sun,
            shadow.to_degrees()
        );
        let inset = Area {
            x: safe.x + 12. * u,
            w: safe.w - 24. * u,
            ..safe
        };
        inset.line(p, 51. * u, &name, 12.5 * u, BRASS);
        let scale = 0.5 * p.w.min(p.h) / 0.98;
        let (x, y) = (0.5 * p.w, 0.5 * p.h);
        let rim = scale * shadow.tan() as f32;
        for i in 0..self.course.count() {
            let sign = if i == 0 { 1. } else { -1. };
            let shade = BEAM[i];
            let angle = self.course.beams[i].flight.angle;
            let edge = x + sign * rim;
            let raw = x + sign * scale * angle.tan() as f32;
            let aim = raw.clamp(safe.x + 12. * u, safe.x + safe.w - 12. * u);
            p.ui.line(
                edge,
                y - 22. * u,
                edge,
                y + 22. * u,
                3.3 * u,
                of(NIGHT, 0.76),
            );
            p.ui.line(edge, y, aim, y, 3.1 * u, of(NIGHT, 0.74));
            p.ui.ring(aim, y, 6. * u, 3.7 * u, of(NIGHT, 0.8));
            p.ui.line(
                edge,
                y - 22. * u,
                edge,
                y + 22. * u,
                1.3 * u,
                of(IVORY, 0.92),
            );
            p.ui.line(edge, y, aim, y, 1.2 * u, of(shade, 0.81));
            p.ui.glow(aim, y, 15. * u, of(shade, 0.7));
            p.ui.ring(aim, y, 6. * u, 1.6 * u, of(shade, 1.));
            if raw != aim {
                p.icon(
                    if i == 0 { Icon::Next } else { Icon::Back },
                    aim,
                    y,
                    3.5 * u,
                    of(IVORY, 1.),
                );
            } else {
                p.ui.disc(aim, y, 2.1 * u, of(shade, 1.));
            }
            let label = if i == 0 { "蓝" } else { "橙" };
            let name = format!("{label}  {:.7}°", angle.to_degrees());
            let mid = safe.mid()
                + if self.course.count() == 1 {
                    0.
                } else {
                    sign * safe.w * 0.23
                };
            p.text(
                mid,
                safe.y + safe.h - 56. * u,
                12. * u,
                &name,
                Center,
                of(shade, 1.),
            );
        }
        inset.line(
            p,
            safe.h - 27. * u,
            "拖动环视 · 白线标出临界角，箭头指向视野外",
            11.5 * u,
            IVORY,
        );
        act
    }
}
