//! A plate camera and a common strip of film. Layout in two panes, below
//! one another on tall screens and side by side in landscape.
use super::{Act, Desk};
use crate::{
    app::{pen::*, touch::*},
    umbra::{Exposure, LAST, Network},
};
use inf_renderer::Align;

const AQUA: [f32; 3] = [0.42, 0.86, 0.85];
const CORAL: [f32; 3] = [1., 0.60, 0.36];
const COLOR: [[f32; 3]; 3] = [AQUA, IVORY, CORAL];
const LENSES: [&str; 3] = ["east", "mid", "west"];

#[derive(Clone, Copy)]
struct Pane {
    c: f32,
    t: f32,
    w: f32,
    h: f32,
}
fn layout(p: &mut Pen) -> [Pane; 2] {
    let [l, t, r, b] = p.safe;
    let (w, h) = (p.w - l - r, p.h - t - b);
    let wide = w > h * 1.12;
    p.u = if wide {
        p.u.min(w / 636.).min(h / 308.)
    } else {
        p.u.min(w / 320.).min(h / 532.)
    };
    let u = p.u;
    let c = l + w * 0.5;
    if wide {
        let size = (w * 0.5).min(528. * u);
        let hh = h.min(465. * u);
        let left = Pane {
            c: c - size * 0.5,
            t: t + (h - hh) * 0.5,
            w: size - 14. * u,
            h: hh,
        };
        [
            left,
            Pane {
                c: c + size * 0.5,
                ..left
            },
        ]
    } else {
        let box_h = h.min(825. * u);
        let top = t + (h - box_h) * 0.5;
        let wh = (w - 12. * u).min(540. * u);
        let first = 300. * u + (box_h - 532. * u) * 0.50;
        [
            Pane {
                c,
                t: top,
                w: wh,
                h: first,
            },
            Pane {
                c,
                t: top + first,
                w: wh,
                h: box_h - first,
            },
        ]
    }
}
fn line(p: &mut Pen, x: f32, y: f32, px: f32, s: &str, color: [f32; 3], a: f32) {
    p.text(x, y, px * p.u, s, Align::Center, of(color, a));
}
fn clock(t: u16) -> String {
    format!("19:{:02}:{:02}", 40 + t / 60, t % 60)
}

impl Desk {
    pub(super) fn draw(&self, p: &mut Pen) -> Act {
        let [a, b] = layout(p);
        let u = p.u;
        p.ui.rect(0., 0., p.w, p.h, 0., of([0.016, 0.032, 0.055], 1.));
        p.ui.glow(
            a.c,
            a.t + a.h * 0.48,
            a.w * 0.94,
            of([0.11, 0.27, 0.34], 0.44),
        );
        if self.prints
            && let Some(n) = &self.network
        {
            return self.day_book(p, n);
        }
        if self.guide {
            return self.instructions(p);
        }
        let mut act = Act::Stay;
        if p.orb(
            id("back"),
            a.c - a.w * 0.5 + 25. * u,
            a.t + 28. * u,
            18. * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            act = Act::Back
        }
        if p.orb(
            id("guide"),
            a.c + a.w * 0.5 - 25. * u,
            a.t + 28. * u,
            18. * u,
            Icon::List,
            0.,
        )
        .clicked
        {
            act = Act::Guide
        }
        p.spaced(
            a.c - 52. * u,
            a.t + 29. * u,
            18. * u,
            0.10,
            "三城同刻",
            Align::Center,
            of(IVORY, 1.),
        );
        line(
            p,
            a.c - 52. * u,
            a.t + 50. * u,
            10.8,
            "岫舟丙 · 11760 年",
            BRASS,
            0.91,
        );
        if self.error || self.need() {
            let x = p.w * 0.5;
            let y = p.h * 0.52;
            let q = p.time as f32;
            p.ui.ring(x, y - 37. * u, 23. * u, 1., of(AQUA, 0.25));
            if self.error {
                line(p, x, y + 13. * u, 15., "未能重建城史", IVORY, 1.);
                if p.pill(
                    id("retry"),
                    x - 60. * u,
                    y + 38. * u,
                    120. * u,
                    43. * u,
                    "再试",
                    true,
                ) {
                    act = Act::Retry
                }
            } else {
                p.ui.arc(
                    x,
                    y - 37. * u,
                    23. * u,
                    2. * u,
                    q * 2.,
                    q * 2. + 1.2,
                    of(AQUA, 0.9),
                );
                let s = if self.network.is_some() {
                    "乙史  ·  古书留下后，重算万年城史"
                } else {
                    "甲史  ·  推演三城的兴衰"
                };
                line(p, x, y + 16. * u, 15., s, IVORY, 1.);
            }
            return act;
        }
        let n = self.network.as_ref().unwrap();
        if p.pill(
            id("day-book"),
            a.c + 1. * u,
            a.t + 12. * u,
            97. * u,
            42. * u,
            &format!("月影入城 {}/3", self.album.count()),
            self.album.count() == 3,
        ) {
            act = Act::Album
        }
        let shot = n.expose(self.plate);
        self.plates(p, a, n, shot, &mut act);
        self.strip(p, b, n, shot, &mut act);
        if self.flash > 0. {
            p.ui.rect(
                0.,
                0.,
                p.w,
                p.h,
                0.,
                of(BRASS, 0.13 * self.flash * self.flash),
            )
        }
        act
    }

    fn instructions(&self, p: &mut Pen) -> Act {
        let (w, h, u) = (p.w, p.h, p.u);
        let c = 0.5 * w;
        let y = h * 0.5 - 125. * u;
        p.spaced(
            c,
            y + 5. * u,
            20. * u,
            0.15,
            "借来的日食",
            Align::Center,
            of(BRASS, 1.),
        );
        for (j, s) in [
            "一颗卫星的影子，正扫过三座城。",
            "甲史里，苏玛的星仪已被石碑取代。",
            "在 2510 年留下古书，生成另一段历史。",
            "点任一镜面，为那座城切换甲史与乙史。",
            "拖动曲线，找左侧变暗、右侧变亮的交点。",
            "两侧都要遮住 10% 至 90%，相差不超过",
            "2.5 个百分点。中间必须全食。微调到秒。",
            "按下快门。底片随行囊带走，打开时复算。",
        ]
        .iter()
        .enumerate()
        {
            let yy = y + (35. + j as f32 * 22. + (j / 4) as f32 * 7.) * u;
            line(p, c, yy, 14., s, IVORY, 0.92);
        }
        if p.pill(
            id("back"),
            c - 73. * u,
            y + 215. * u,
            146. * u,
            42. * u,
            "回到观测镜",
            true,
        ) {
            Act::Guide
        } else {
            Act::Stay
        }
    }

    fn plates(&self, p: &mut Pen, a: Pane, n: &Network, s: Exposure, act: &mut Act) {
        let u = p.u;
        let step = a.w / 3.;
        let extra = (a.h / u - 300.).max(0.);
        let cy = a.t + (144. + 0.50 * extra) * u;
        let r = (step * 0.43).min((42. + 0.28 * extra) * u).min(79. * u);
        let mut reticle = None;
        for i in 0..3 {
            let x = a.c + (i as f32 - 1.) * step;
            let tint = COLOR[i];
            let selected = self.selected == i;
            let book = self.plate.branch(i);
            let site = &n.sites[i];
            let top = cy - r;
            let end = cy + r;
            let finger = p.press(
                id(LENSES[i]),
                x - step * 0.5 + u,
                top - 32. * u,
                step - 2. * u,
                2. * r + 90. * u,
            );
            if finger.clicked || p.touch.struck(Key::Digit(i as u8 + 1)) {
                *act = Act::City(i)
            }
            let strength = if selected || finger.down { 1. } else { 0.67 };
            line(p, x, top - 15. * u, 15., &site.name, IVORY, strength);
            p.ui.ring(x, cy, r + 4. * u, 1.25 * u, of(tint, strength * 0.75));
            if selected {
                p.ui.ring(x, cy, r + 7. * u, 0.8 * u, of(tint, 0.40))
            }
            for (dx, dy) in [(0., -1.), (0., 1.), (1., 0.), (-1., 0.)] {
                p.ui.line(
                    x + dx * (r - 2. * u),
                    cy + dy * (r - 2. * u),
                    x + dx * (r + 6. * u),
                    cy + dy * (r + 6. * u),
                    1. * u,
                    of(tint, 0.78),
                )
            }
            if let Some(v) = s.eyes[i] {
                p.ui.eclipse(x, cy, r, v, 1.);
                p.ui.ring(x, cy, r * 0.64, 0.85 * u, of(IVORY, 0.13));
                let amount = if v.covered >= 1. {
                    "全食".into()
                } else {
                    format!("{:.1}%", v.covered * 100.)
                };
                line(p, x, end + 25. * u, 16., &amount, tint, 1.);
            } else {
                p.ui.disc(x, cy, r, of(INK, 0.95));
                for j in -4..=4 {
                    let d = j as f32 * 0.19;
                    let l = (0.92 - d * d).sqrt() * r;
                    p.ui.line(
                        x - l,
                        cy + d * r,
                        x + l,
                        cy + d * r,
                        0.8 * u,
                        of(tint, 0.16),
                    );
                }
                p.ui.disc(x, cy, 23. * u, of(INK, 0.93));
                line(p, x, cy + 5. * u, 14., "失传", tint, 0.88);
                line(p, x, end + 25. * u, 14., "无星仪", tint, 0.86);
            }
            line(
                p,
                x,
                end + 46. * u,
                13.,
                if book {
                    "乙 · 留书"
                } else {
                    "甲 · 原史"
                },
                if book { BRASS } else { IVORY },
                strength,
            );
            if selected {
                reticle = Some((x, end + 54. * u, tint))
            }
        }
        if let Some((x, y, col)) = reticle {
            p.ui.line(x - 13. * u, y, x + 13. * u, y, 1. * u, of(col, 0.8))
        }
        let site = &n.sites[self.selected];
        let census = site.census(self.plate.branch(self.selected)).unwrap();
        let by = a.t + a.h - 49. * u;
        let tx = a.c - a.w * 0.17;
        let s = if census.works() {
            "星仪可用"
        } else if census.past {
            "星仪已拆"
        } else {
            "暂无星仪"
        };
        line(
            p,
            tx,
            by + 14. * u,
            13.,
            &format!("{}人 · {}", census.people, s),
            IVORY,
            0.92,
        );
        line(
            p,
            tx,
            by + 34. * u,
            12.,
            if census.past {
                "十年前这里还有星仪"
            } else {
                "十年前也没有星仪"
            },
            IVORY,
            0.58,
        );
        if p.pill(
            id("street"),
            a.c + a.w * 0.5 - 107. * u,
            by,
            99. * u,
            42. * u,
            &format!("去{}", site.name),
            false,
        ) {
            *act = Act::Street
        }
    }
}

impl Desk {
    fn strip(&self, p: &mut Pen, a: Pane, n: &Network, s: Exposure, act: &mut Act) {
        let u = p.u;
        let x = a.c - a.w * 0.5 + 13. * u;
        let w = a.w - 26. * u;
        let extra = (a.h / u - 232.).max(0.);
        let top = a.t + 7. * u;
        let cy = top + (18. + extra * 0.08) * u;
        let done = self.saved == Some(self.plate);
        let goal = if done {
            "同刻已收录   ·   底片随行囊带走"
        } else if !self.message.is_empty() {
            self.message
        } else if !n.pair() {
            "有城失传了透镜，回到过去留一本书"
        } else if s.eyes.iter().any(Option::is_none) {
            "点各城镜面，在甲乙两史中找回星仪"
        } else if s.matches() {
            "两侧等深，中央全食。现在拍下！"
        } else {
            "找两侧偏食等深、中央全食的那一秒"
        };
        line(
            p,
            a.c,
            cy,
            14.,
            goal,
            if done || s.matches() { AQUA } else { IVORY },
            0.98,
        );
        let note = if let Some(d) = s.delta {
            if s.total && s.crossing {
                format!("遮光率差 {:.2}   /   允许 2.50 个百分点", d.abs() * 100.)
            } else {
                "左入影   ·   中全食   ·   右复明".into()
            }
        } else if n.pair() {
            "甲 · 原来的历史     乙 · 留下古书".into()
        } else {
            format!("2510 年   ·   {}   ·   古书改变技术传播", n.scribe)
        };
        line(p, a.c, cy + 21. * u, 12.5, &note, BRASS, 0.94);
        let y = cy + (34. + extra * 0.12) * u;
        let h = (46. + extra * 0.55) * u;
        let pos = x + w * self.plate.second as f32 / LAST as f32;
        let key = id("sky-time");
        p.touch.area(key, x, y - 4. * u, w, h + 10. * u);
        if let Some(f) = p.touch.on(key)
            && !f.lost
        {
            *act = Act::Seek((((f.pos[0] - x) / w).clamp(0., 1.) * LAST as f32).round() as u16);
        }
        p.ui.rect(x, y, w, h, 2. * u, of([0., 0.01, 0.026], 0.62));
        for j in 0..=12 {
            let q = x + w * j as f32 / 12.;
            p.ui.line(
                q,
                y,
                q,
                y + h,
                0.8 * u,
                of(IVORY, if j % 3 == 0 { 0.20 } else { 0.09 }),
            );
        }
        for (i, color) in COLOR.into_iter().enumerate() {
            for (k, pair) in self.curve.windows(2).enumerate() {
                if let (Some(v), Some(v2)) = (pair[0][i], pair[1][i]) {
                    let px = x + k as f32 * w / 120.;
                    p.ui.line(
                        px,
                        y + h * (1. - v),
                        px + w / 120.,
                        y + h * (1. - v2),
                        1.4 * u,
                        of(color, 0.83),
                    );
                }
            }
            if let Some(v) = s.eyes[i] {
                p.ui.disc(pos, y + h * (1. - v.covered as f32), 3.2 * u, of(color, 1.))
            }
        }
        p.ui.line(
            pos,
            y - 3. * u,
            pos,
            y + h + 6. * u,
            1.3 * u,
            of(IVORY, 0.95),
        );
        let row = y + h + (29. + extra * 0.09) * u;
        let t = self.plate.second;
        line(p, a.c, row + 6. * u, 21., &clock(t), IVORY, 1.);
        let less = p.pill(
            id("sky-minus"),
            x,
            row - 19. * u,
            65. * u,
            38. * u,
            "−1 秒",
            false,
        );
        let more = p.pill(
            id("sky-plus"),
            x + w - 65. * u,
            row - 19. * u,
            65. * u,
            38. * u,
            "+1 秒",
            false,
        );
        if less || p.touch.struck(Key::Left) {
            *act = Act::Seek(t.saturating_sub(1))
        }
        if more || p.touch.struck(Key::Right) {
            *act = Act::Seek(t + 1)
        }
        let low = row + (29. + extra * 0.12) * u;
        let height = 43. * u;
        let full = n.pair() && self.saved.is_some() && !done;
        let side = if full { 80. } else { 88. } * u;
        if p.pill(
            id("sky-run"),
            x,
            low,
            side,
            height,
            if self.run { "暂停" } else { "12× 播放" },
            false,
        ) || p.touch.struck(Key::Space)
        {
            *act = Act::Play
        }
        let (key, label) = if n.pair() {
            (
                "sky-shot",
                if done {
                    "已拍下 · 再观"
                } else {
                    "拍下同刻"
                },
            )
        } else {
            ("sky-book", "给过去留一本书")
        };
        let pad = if full { side + 6. * u } else { 0. };
        if p.pill(
            id(key),
            x + side + 6. * u,
            low,
            w - side - 6. * u - pad,
            height,
            label,
            true,
        ) || p.touch.struck(Key::Enter)
        {
            *act = if !n.pair() {
                Act::Book
            } else if done {
                Act::Seek(0)
            } else {
                Act::Take
            }
        }
        if full
            && p.pill(
                id("sky-recall"),
                x + w - side,
                low,
                side,
                height,
                "看底片",
                false,
            )
        {
            *act = Act::Recall
        }
    }
}
