use super::{Act, Range};
use crate::app::{
    pen::*,
    touch::{id, nth},
};
use crate::sling::{Aim, Burst, DELAYS, EDGES, LAST, ROOMS, SIDE, stars_at};
use inf_physics::sling::{EDGE, End, LIMIT, Xz};
use inf_renderer::Align::{Center, Left, Right};
use std::f32::consts::{FRAC_PI_2, TAU};

type Tint = [f32; 3];
const SKY: Tint = [0.025, 0.038, 0.065];
const ICE: Tint = [0.39, 0.85, 0.94];
const HONEY: Tint = [1., 0.68, 0.32];
const BOTH: Tint = [1., 0.97, 0.81];
const TINTS: [Tint; 2] = [ICE, HONEY];

#[derive(Clone, Copy)]
struct Box2 {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Box2 {
    fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }
    fn note(self, p: &mut Pen, dy: f32, s: &str, size: f32, tint: Tint) {
        let px = size * (self.w / p.width(s, size).max(1.)).min(1.);
        p.text(self.cx(), self.y + dy, px, s, Center, of(tint, 1.));
    }
}
impl Range {
    pub(super) fn draw(&self, p: &mut Pen) -> Act {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let wide = w > 1.1 * h && w >= 492.;
        let u =
            p.u.min(w / if wide { 492. } else { 306. })
                .min(h / if wide { 308. } else { 517. })
                .max(0.1);
        // Pen expands hit boxes on small screens. In a square viewport the
        // drawing scale can be smaller than that expansion. Reserve space
        // for the full targets even when the orbit must shrink.
        let target = 40. * p.u.min(1.1);
        let inset = target * 0.5 + 3. * u;
        let side = (27. * u).max(inset);
        let top = (25. * u).max(inset);
        let mut act = Act::None;
        let mid = l + 0.5 * w;
        p.ui.rect(0., 0., p.w, p.h, 0., of(SKY, 1.));
        p.ui.glow(
            l + 0.12 * w,
            t + 0.1 * h,
            0.64 * w,
            of([0.07, 0.2, 0.39], 0.36),
        );
        p.ui.glow(
            l + 0.88 * w,
            t + 0.67 * h,
            0.48 * w,
            of([0.38, 0.22, 0.11], 0.20),
        );
        if p.orb(id("shot-back"), l + side, t + top, 18. * u, Icon::Back, 0.)
            .clicked
        {
            act = Act::Back;
        }
        if p.orb(
            id("shot-help"),
            l + w - side,
            t + top,
            18. * u,
            if self.help { Icon::Close } else { Icon::List },
            0.,
        )
        .clicked
        {
            act = Act::Guide;
        }
        let head = Box2 {
            x: l + 52. * u,
            y: t,
            w: w - 104. * u,
            h: 50. * u,
        };
        head.note(p, 23. * u, "一 箭 双 界", 18. * u, IVORY);
        let room = ["同向", "错时", "容差"][self.room];
        head.note(
            p,
            42. * u,
            &format!(
                "{}   ·   乙晚发 {} 步   ·   已抵达 {} / 3",
                room,
                DELAYS[self.room],
                self.book.count()
            ),
            11.2 * u,
            BRASS,
        );
        let dy = (52. * u).max(top + inset);
        let height = h - dy - 10. * u;
        if self.help {
            let area = Box2 {
                x: l + 10. * u,
                y: t + dy,
                w: w - 20. * u,
                h: height,
            };
            if self.guide(p, area, u) {
                act = Act::Guide
            }
            return act;
        }
        let (lens, keys) = if wide {
            let left = (0.47 * w).min(height * 1.25).max(w.min(220. * u));
            let right = (w - left - 26. * u).min(475. * u);
            let x = mid - (left + right + 10. * u) * 0.5;
            (
                Box2 {
                    x,
                    y: t + dy,
                    w: left,
                    h: height,
                },
                Box2 {
                    x: x + left + 10. * u,
                    y: t + dy,
                    w: right,
                    h: height,
                },
            )
        } else {
            let extra = (target - 39. * u).max(0.);
            let field = (height * 0.477 - extra).min(1.06 * w);
            let right = (w - 22. * u).min(454. * u);
            (
                Box2 {
                    x: l + 6. * u,
                    y: t + dy,
                    w: w - 12. * u,
                    h: field,
                },
                Box2 {
                    x: mid - right * 0.5,
                    y: t + dy + field,
                    w: right,
                    h: height - field,
                },
            )
        };
        self.lens(p, lens, u, &mut act);
        self.pad(p, keys, u, &mut act);
        act
    }

    fn lens(&self, p: &mut Pen, f: Box2, u: f32, act: &mut Act) {
        let x = f.cx();
        let plot = f.h - 24. * u;
        let y = f.y + plot * 0.5;
        let radius = (plot.min(f.w) * 0.5 - 16. * u).max(1.);
        let conv = |q: Xz| {
            [
                x + q[0] as f32 / EDGE as f32 * radius,
                y - q[1] as f32 / EDGE as f32 * radius,
            ]
        };
        let tap = p.press(id("shot-lens"), x - radius, f.y, 2. * radius, plot);
        if let Some(finger) = p.touch.on(id("shot-lens")).filter(|f| !f.lost) {
            if finger.moved {
                if !self.flying {
                    let phase = (finger.pos[0] - x + radius) / (2. * radius);
                    *act = Act::Seek(phase as f64);
                }
            } else if tap.clicked {
                *act = Act::Lens
            }
        }
        p.ui.disc(x, y, radius, of(INK, 0.85));
        p.ui.glow(x, y, radius, of([0.22, 0.32, 0.52], 0.4));
        for k in 1..=3 {
            p.ui.ring(x, y, radius * k as f32 / 4., 0.73 * u, of(ICE, 0.12))
        }
        for k in 0..60 {
            let a = k as f32 * TAU / 60. - FRAC_PI_2;
            let (s, c) = a.sin_cos();
            let t = if k % 5 == 0 { 4. } else { 1.7 };
            p.ui.line(
                x + radius * c,
                y + radius * s,
                x + (radius + t * u) * c,
                y + (radius + t * u) * s,
                0.9 * u,
                of(IVORY, 0.56),
            );
            if k % 5 == 0 {
                let r = radius + 10. * u;
                p.text(
                    x + r * c,
                    y + r * s + 3.5 * u,
                    10.5 * u,
                    &(if k == 0 { 12 } else { k / 5 }).to_string(),
                    Center,
                    of(IVORY, 0.79),
                );
            }
        }
        let pair = self.pair();
        let views: [crate::sling::Reading; 2] =
            std::array::from_fn(|i| self.shot.lines[i].observe(pair.sky[i], self.clock));
        if self.inspecting {
            let start = x - radius;
            let end = x + radius;
            let ruler = f.y + plot + 1.5 * u;
            let phase = (self.clock / self.duration().max(f64::EPSILON)) as f32;
            let thumb = start + (end - start) * phase;
            p.ui.line(start, ruler, end, ruler, u, of(IVORY, 0.26));
            p.ui.line(start, ruler, thumb, ruler, 1.7 * u, of(BOTH, 0.88));
            p.ui.disc(thumb, ruler, 2.8 * u, of(BOTH, 1.));
        }
        for i in 0..12 {
            let center = i as f32 * TAU / 12. - FRAC_PI_2;
            p.ui.arc(
                x,
                y,
                radius,
                1. * u,
                center - 0.239,
                center + 0.239,
                of(IVORY, 0.3),
            )
        }
        for (i, color) in TINTS.into_iter().enumerate() {
            let trace = &self.shot.lines[i];
            let seen = self.lens == 0 || self.lens == i + 1;
            let a = pair.goals[i] as f32 * TAU / 12. - FRAC_PI_2;
            let tint = of(color, if seen { 1. } else { 0.18 });
            let r = radius - if i == 0 { 1. } else { 5. } * u;
            p.ui.arc(x, y, r, 3.4 * u, a - 0.24, a + 0.24, tint);
            if !seen {
                continue;
            }
            let view = views[i];
            let (tick, stars) = if self.rain.is_some() {
                (self.clock, stars_at(pair.sky[i], self.clock))
            } else {
                (view.tick, view.stars)
            };
            let at = tick.floor() as usize;
            // Both stars and probe occupy the same instant. Between
            // samples use the same straight drift as the collision test.
            for (j, star) in stars.into_iter().enumerate() {
                let recent = at.saturating_sub(18);
                let mut point = conv(pair.sky[i][recent][j]);
                for k in recent + 1..=at {
                    let next = conv(pair.sky[i][k][j]);
                    p.ui.line(
                        point[0],
                        point[1],
                        next[0],
                        next[1],
                        0.98 * u,
                        of(color, (k - recent) as f32 * 0.023),
                    );
                    point = next;
                }
                let [sx, sy] = conv(star);
                let danger = radius * (LIMIT / EDGE) as f32;
                p.ui.ring(sx, sy, danger, 0.75 * u, of(color, 0.36));
                p.ui.glow(sx, sy, danger * 1.72, of(color, 0.63));
                p.ui.disc(sx, sy, 2.5 * u, of(mix(color, IVORY, 0.66), 1.))
            }
            if let Some(b) = &self.rain {
                if b.ready() {
                    for d in b.drops() {
                        let l = &d.lines[i];
                        let t = self.clock.min(l.impact.tick);
                        let [px, py] = conv(l.at(t));
                        let arrived = self.clock >= l.impact.tick;
                        let hit = d.mask_at(self.clock) & (1 << i) != 0;
                        let terminal = if hit {
                            mix(color, IVORY, 0.55)
                        } else if matches!(l.impact.end, End::Hot(_)) {
                            RED
                        } else {
                            color
                        };
                        // Each miniature tail follows the measured drift. Faint
                        // terminal tails let us see where the fan spread out.
                        let mut from = [px, py];
                        for k in 1..=4 {
                            let to = conv(l.at(t - k as f64));
                            let alpha = (5 - k) as f32 * if arrived { 0.035 } else { 0.085 };
                            p.ui.line(from[0], from[1], to[0], to[1], 0.88 * u, of(color, alpha));
                            from = to;
                        }
                        if hit {
                            p.ui.glow(px, py, 7.5 * u, of(color, 0.21));
                        }
                        let alpha = if arrived && !hit { 0.58 } else { 0.93 };
                        p.ui.disc(
                            px,
                            py,
                            if hit { 1.88 * u } else { 1.32 * u },
                            of(if arrived { terminal } else { color }, alpha),
                        );
                    }
                }
                continue;
            }
            for (j, s) in trace.trail.windows(2).enumerate() {
                let [lx, ly] = conv(s[0]);
                let [rx, ry] = conv(s[1]);
                let live = j < at;
                if i == 0 || live || j % 6 < 4 {
                    let alpha = if live {
                        1.
                    } else if i == 0 {
                        0.64
                    } else {
                        0.95
                    };
                    p.ui.line(
                        lx,
                        ly,
                        rx,
                        ry,
                        if live { 2.05 * u } else { 1.18 * u },
                        of(color, alpha),
                    )
                }
            }
            let [px, py] = conv(view.probe);
            if self.inspecting {
                let [sx, sy] = conv(view.stars[view.nearest]);
                p.ui.line(px, py, sx, sy, 1.05 * u, of(color, 0.64));
                p.ui.ring(sx, sy, 4.5 * u, 1.05 * u, tint);
            }
            let [ex, ey] = conv(trace.impact.at);
            p.ui.ring(ex, ey, 3.4 * u, 1.25 * u, tint);
            p.ui.glow(px, py, 18. * u, tint);
            p.ui.disc(px, py, 2.7 * u, of(IVORY, 1.));
            if self.delivered && self.shot.mask & (1 << i) != 0 {
                p.ui.ring(ex, ey, 6.3 * u, 0.86 * u, tint)
            }
        }
        let row = f.y + plot + 15. * u;
        let gate = |n: u8| if n == 0 { 12 } else { n };
        for (i, color) in TINTS.into_iter().enumerate() {
            let end = match self.shot.lines[i].impact.end {
                End::Hot(_) => "过热".into(),
                End::Gate(n) => format!("{} 点", gate(n)),
                End::Drifting => "滞留".into(),
            };
            let name = if i == 0 { "甲" } else { "乙" };
            let text = if let Some(b) = &self.rain {
                format!(
                    "{name}  {} 点  ·  命中 {} / {}",
                    gate(pair.goals[i]),
                    b.counts(self.clock)[i],
                    b.total()
                )
            } else if self.inspecting {
                let t = views[i].tick + if i == 1 { DELAYS[self.room] as f64 } else { 0. };
                format!("{name}  {t:.1} 步  ·  {:.3} AU", views[i].distance)
            } else {
                format!("{name}  {end}  /  目标 {} 点", gate(pair.goals[i]))
            };
            let size = (12.0 * u).min((f.w * 0.47) / p.width(&text, 12. * u).max(1.) * 12. * u);
            let at = x + (i as f32 - 0.5) * f.w.min(386. * u) * 0.50;
            p.text(
                at,
                row,
                size,
                &text,
                Center,
                of(
                    color,
                    if self.lens == 0 || self.lens == i + 1 {
                        1.
                    } else {
                        0.45
                    },
                ),
            );
        }
    }
}

impl Range {
    fn pad(&self, p: &mut Pen, f: Box2, u: f32, act: &mut Act) {
        let [vx, vz] = self.shot.aim.velocity();
        let active = self.shot.solved;
        let rain_label;
        let hint = if let Some(b) = &self.rain {
            rain_label = if b.ready() {
                format!("试射  ·  双中 {} / {}", b.counts(self.clock)[2], b.total())
            } else {
                format!("计算中  {} / {}", b.drops().len(), b.total())
            };
            &rain_label
        } else if self.flying {
            "正在飞行"
        } else if self.delivered && active {
            "两界均已抵达"
        } else if self.delivered && self.shot.mask != 3 {
            "未同时命中"
        } else if active {
            "可以发射"
        } else if self.room == 2 {
            "十字五格都要亮"
        } else if self.shot.mask == 2 {
            "乙已命中，找甲"
        } else if self.shot.mask == 1 {
            "甲已命中，找乙"
        } else {
            "在图上找白点"
        };
        let px = 11.7 * u;
        let left = if self.rain.is_some() {
            format!("星雨  {:.1} 步", self.clock)
        } else {
            format!("初速  {vx:+.2}   {vz:+.3}")
        };
        p.text(f.x + 3. * u, f.y + 15. * u, px, &left, Left, of(IVORY, 0.9));
        p.text(
            f.x + f.w - 3. * u,
            f.y + 15. * u,
            px,
            hint,
            Right,
            of(if active { BOTH } else { BRASS }, 1.),
        );
        let bh = (39. * u).max(40. * p.u.min(1.1));
        let x = f.x;
        let y = f.y + 24. * u;
        let w = f.w;
        let bottom = f.y + f.h - bh;
        let row = bottom - bh - 6. * u;
        let h = (row - y - 7. * u).max(1.);
        let pitch = [w / SIDE as f32, h / SIDE as f32];
        p.ui.rect(x, y, w, h, 7. * u, of([0.012, 0.024, 0.04], 1.));
        if self.scan.is_some() {
            p.ui.spectrum(x, y, w, h, SIDE);
        }
        for i in 1..8 {
            let dx = w * (i as f32 * 0.125);
            let dy = h * (i as f32 * 0.125);
            let grid = of(ICE, if i == 4 { 0.24 } else { 0.095 });
            p.ui.line(x + dx, y, x + dx, y + h, 0.68 * u, grid);
            p.ui.line(x, y + dy, x + w, y + dy, 0.68 * u, grid)
        }
        let coord = |a: Aim| {
            let [i, j] = a.at();
            [
                x + (i as f32 + 0.5) * pitch[0],
                y + h - (j as f32 + 0.5) * pitch[1],
            ]
        };
        let dot = (pitch[0].min(pitch[1]) * 0.33).min(2.2 * u);
        for (index, &value) in self.survey.cells().iter().enumerate() {
            if value == 0 {
                continue;
            }
            let [cx, cy] = coord(Aim::from_index(index).unwrap());
            let c = if value == 3 {
                BOTH
            } else {
                TINTS[(value - 1) as usize]
            };
            if value == 3 {
                p.ui.glow(cx, cy, dot * 4.1, of(c, 0.48));
                p.ui.disc(cx, cy, dot * 1.1, of(c, 1.))
            } else {
                p.ui.disc(cx, cy, dot * 0.76, of(c, 0.82))
            }
        }
        if !self.survey.complete() {
            let done = self.survey.cells().len() as f32 / (SIDE * SIDE) as f32;
            let boundary = y + h - h * done;
            p.ui.line(
                x + 3. * u,
                boundary,
                x + w - 3. * u,
                boundary,
                u,
                of(ICE, 0.48),
            );
            p.ui.shade(
                x + 2. * u,
                boundary - 3. * u,
                w - 4. * u,
                3. * u,
                1.5 * u,
                3. * u,
                of(ICE, 0.22),
            );
        }
        if let Some((rows, size)) = self.scan {
            let progress = rows as f32 / size as f32;
            // The finely sampled field and the coarser proof map finish
            // independently. Keep this gauge out of the tappable grid.
            p.ui.line(
                x,
                y + h + 2.5 * u,
                x + w * progress,
                y + h + 2.5 * u,
                1.2 * u,
                of(HONEY, 0.76),
            );
        }
        p.ui.stroke(x, y, w, h, 7. * u, 0.9 * u, of(IVORY, 0.26));
        let hit = p.press(id("shot-map"), x, y, w, h);
        if hit.down || hit.clicked {
            let i = ((hit.at[0] - x) / pitch[0]).floor() as i32;
            let j = ((y + h - hit.at[1]) / pitch[1]).floor() as i32;
            if let Some(aim) = Aim::new(i.clamp(0, LAST), j.clamp(0, LAST)) {
                *act = Act::Pick(aim);
            }
        }
        let [cx, cy] = coord(self.shot.aim);
        let c = if active { BOTH } else { IVORY };
        p.ui.line(x, cy, x + w, cy, 0.75 * u, of(c, 0.48));
        p.ui.line(cx, y, cx, y + h, 0.75 * u, of(c, 0.48));
        p.ui.ring(cx, cy, 8.8 * u, 3.7 * u, of(INK, 0.89));
        p.ui.ring(cx, cy, 8.8 * u, 1.26 * u, of(c, 1.));
        if self.room == 2 {
            for (i, [dx, dy]) in EDGES.iter().copied().enumerate() {
                if let Some(at) = self.shot.aim.offset(dx, dy) {
                    let [a, b] = coord(at);
                    let col = if self.shot.neighbours[i] { BOTH } else { RED };
                    p.ui.disc(a, b, (dot * 0.92).max(1.28 * u), of(col, 1.));
                }
            }
        }
        if hit.down {
            self.loupe(p, Box2 { x, y, w, h }, u, None);
        } else if let Some(b) = self.rain.as_ref().filter(|b| b.ready()) {
            self.loupe(p, Box2 { x, y, w, h }, u, Some(b));
        }
        let gap = 6. * u;
        let step = (w + gap) / 4.;
        let fine = ["左", "右", "下", "上"];
        for i in 0..4 {
            let [dx, dy] = EDGES[i];
            if p.pill(
                nth(id("shot-nudge"), i),
                x + step * i as f32,
                row,
                step - gap,
                bh,
                fine[i],
                false,
            ) && let Some(q) = self.shot.aim.offset(dx, dy)
            {
                *act = Act::Pick(q);
            }
        }
        let select = (w * 0.56).min(215. * u);
        for i in 0..ROOMS {
            let width = select / ROOMS as f32;
            let pos = x + width * i as f32;
            let label = ["一", "二", "三"][i];
            if p.pill(
                nth(id("shot-room"), i),
                pos,
                bottom,
                width - gap,
                bh,
                label,
                i == self.room,
            ) {
                *act = Act::Room(i)
            }
            if self.book.mark_at(i).is_some() {
                p.ui.disc(
                    pos + (width - gap) * 0.5,
                    bottom + bh * 0.80,
                    1.72 * u,
                    of(ICE, 1.),
                );
            }
        }
        let fire = id("shot-fire");
        let finger = p.touch.on(fire).copied().filter(|f| !f.lost && !f.moved);
        let held = finger.is_some_and(|f| f.age >= 0.45);
        let send = if held {
            "松手试射星雨"
        } else if self.rain.is_some() {
            "轻点正式发射"
        } else if self.flying {
            "重新发射"
        } else if self.delivered && active {
            "重飞 · 长按星雨"
        } else {
            "发射 · 长按星雨"
        };
        if p.pill(fire, x + select, bottom, w - select, bh, send, true)
            && let Some(finger) = finger.filter(|f| f.up)
        {
            *act = if finger.tapped() {
                Act::Shoot
            } else {
                Act::Rain
            }
        }
        if let Some(f) = finger.filter(|f| !f.up) {
            let cx = x + (w + select) * 0.5;
            let half = (w - select - bh).max(1.) * 0.5 * (f.age / 0.45).clamp(0., 1.);
            let y = bottom + bh * 0.84;
            p.ui.line(cx - half, y, cx + half, y, 1.65 * u, of(ICE, 1.));
        }
    }
    /// A thumb can cover ten rows of the smallest map. Draw the current
    /// 5 × 5 patch on the other side without introducing another hit box.
    /// Only the live shot and already measured cells may light up.
    fn loupe(&self, p: &mut Pen, map: Box2, unit: f32, burst: Option<&Burst>) {
        let u = unit.min(map.h / 108.).min(map.w / 234.);
        let aim = self.shot.aim;
        let [i, j] = aim.at();
        let x = if i < 20 {
            map.x + map.w - 52. * u
        } else {
            map.x + 52. * u
        };
        let y = map.y + map.h * 0.5 - 8. * u;
        let (l, t) = (x - 44. * u, y - 42. * u);
        p.ui.rect(l, t, 88. * u, 100. * u, 10. * u, of(SKY, 0.99));
        p.ui.stroke(l, t, 88. * u, 100. * u, 10. * u, 1.1 * u, of(IVORY, 0.58));
        if let Some(b) = burst {
            for drop in b.drops() {
                let [dx, dy] = drop.offset;
                let a = x + 8.15 * f32::from(dx) * u;
                let q = y - 8.15 * f32::from(dy) * u;
                match drop.mask_at(self.clock) {
                    3 => p.ui.disc(a, q, 3.16 * u, of(BOTH, 1.)),
                    m @ 1..=2 => p.ui.disc(a, q, 2.53 * u, of(TINTS[(m - 1) as usize], 0.98)),
                    _ if drop.lines.iter().any(|l| l.impact.tick > self.clock) => {
                        p.ui.ring(a, q, 1.8 * u, 0.85 * u, of(IVORY, 0.52))
                    }
                    _ => p.ui.disc(a, q, 1.1 * u, of(IVORY, 0.35)),
                }
            }
            p.ui.ring(x, y, 4.56 * u, u, of(IVORY, 0.90));
            p.text(x, y + 51. * u, 11.8 * u, "试射不计分", Center, of(BOTH, 1.));
            return;
        }
        for k in -2..=2 {
            let d = k as f32 * 15. * u;
            let tint = of(ICE, if k == 0 { 0.44 } else { 0.12 });
            p.ui.line(x + d, y - 36. * u, x + d, y + 36. * u, 0.9 * u, tint);
            p.ui.line(x - 36. * u, y + d, x + 36. * u, y + d, 0.9 * u, tint);
        }
        for dy in -2..=2 {
            for dx in -2..=2 {
                let at = aim.offset(dx, dy);
                let a = x + dx as f32 * 15. * u;
                let b = y - dy as f32 * 15. * u;
                let tint = at.and_then(|q| self.survey.cells().get(q.index()).copied());
                // The third room integrates the four extra velocities on
                // selection, even before the background survey reaches us.
                if self.room == 2
                    && let Some(k) = EDGES.iter().position(|&d| d == [dx, dy])
                {
                    if self.shot.neighbours[k] {
                        p.ui.disc(a, b, 4.2 * u, of(BOTH, 1.));
                    } else {
                        for s in [-1., 1.] {
                            p.ui.line(
                                a - 3.5 * u,
                                b - s * 3.5 * u,
                                a + 3.5 * u,
                                b + s * 3.5 * u,
                                1.8 * u,
                                of(RED, 1.),
                            );
                        }
                    }
                    continue;
                }
                let mask = if at == Some(aim) {
                    Some(self.shot.mask)
                } else {
                    tint
                };
                match mask {
                    Some(3) => p.ui.disc(a, b, 4.1 * u, of(BOTH, 1.)),
                    Some(m @ 1..=2) => p.ui.disc(a, b, 3.1 * u, of(TINTS[(m - 1) as usize], 0.95)),
                    Some(_) => p.ui.disc(a, b, 1.25 * u, of(IVORY, 0.48)),
                    None if at.is_some() => p.ui.ring(a, b, 2.1 * u, u, of(IVORY, 0.38)),
                    None => {}
                }
            }
        }
        p.ui.ring(x, y, 6.6 * u, 1.2 * u, of(IVORY, 1.));
        p.text(
            x,
            y + 51. * u,
            12. * u,
            &format!("{i}  ·  {j}"),
            Center,
            of(BOTH, 1.),
        );
    }
    fn guide(&self, p: &mut Pen, f: Box2, u: f32) -> bool {
        let rows = [
            ("一根弦，两片天空", IVORY),
            ("甲与乙发射相同初速的探针。", ICE),
            ("乙的引力为甲的 88%，后两关还会晚发。", HONEY),
            ("拖动下方星图调初速，左右改横向，上下改纵向。", IVORY),
            ("按住看放大窗，红叉标出第三关会脱靶的方向。", IVORY),
            ("蓝点能让甲抵达，金点能让乙抵达。", IVORY),
            ("选白点发射。轻点圆盘，切换甲、乙航线。", BOTH),
            ("横拖圆盘，查看时刻和最近的恒星有多远。", IVORY),
            ("有星谱时，底色估计落点，白点以复算为准。", IVORY),
            ("长按发射再松手，试射一格内的星雨。", ICE),
            ("白色越多越稳。试射不计分，轻点才发射。", HONEY),
            ("碰到恒星周围的小圈，探针因过热而失联。", IVORY),
            ("第三关还要容许方向键上下左右偏差一格。", BOTH),
        ];
        let step = ((f.h - 46. * u) / rows.len() as f32).min(42. * u);
        let head = (f.h - 46. * u - step * rows.len() as f32) * 0.5;
        for (i, (line, color)) in rows.into_iter().enumerate() {
            f.note(
                p,
                head + step * (0.72 + i as f32),
                line,
                if i == 0 {
                    (17. * u).min(step * 0.93)
                } else {
                    (13.4 * u).min(step * 0.86)
                },
                color,
            )
        }
        let width = f.w.min(170. * u);
        p.pill(
            id("shot-resume"),
            f.cx() - width * 0.5,
            f.y + f.h - 40. * u,
            width,
            40. * u,
            "回到星图",
            true,
        )
    }
}
