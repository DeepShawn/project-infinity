//! The optical bench uses the working gate network as its backdrop. A
//! received card shows only the three dimensions and its target distance.
use super::*;
use crate::app::{
    pen::*,
    strand::{self, BANDS, CORAL, MARKS, MINT},
    touch::{Key, id, nth},
};
use inf_renderer::Align;

fn put(p: &mut Pen, x: f32, y: f32, w: f32, px: f32, s: &str, c: [f32; 3]) {
    let px = px * (w / p.width(s, px).max(1.)).min(1.);
    p.text(x, y + px * 0.34, px, s, Align::Center, of(c, 0.99));
}

struct Layout {
    x: f32,
    y: f32,
    w: f32,
    u: f32,
    edge: f32,
    side: bool,
}
impl Layout {
    fn paint(p: &mut Pen) -> Self {
        let [l, t, r, b] = p.safe;
        let (aw, ah) = (p.w - l - r, p.h - t - b);
        let side = aw > ah * 1.27;
        let u = if side {
            p.u.min(aw / 608.).min(ah / 348.)
        } else {
            p.u.min(aw / 332.).min(ah / 400.)
        }
        .max(0.2);
        p.u = u;
        let w = if side {
            (aw * 0.518).min(397. * u)
        } else {
            (aw - 28. * u).min(432. * u)
        };
        let x = if side {
            p.w - r - w - 15. * u
        } else {
            l + (aw - w) * 0.5
        };
        let y = if side {
            t + (ah - 328. * u) * 0.5
        } else {
            p.h - b - 336. * u
        };
        let edge = if side { x - 14. * u } else { p.w - r };
        if side {
            p.ui.rect(edge, 0., p.w - edge, p.h, 0., of(INK, 0.955));
            p.ui.line(edge, 0., edge, p.h, 1., of(BRASS, 0.45));
            p.ui.grad(0., 0., edge, t + 98. * u, 0., of(INK, 0.93), of(INK, 0.));
            p.ui.grad(
                0.,
                p.h - b - 151. * u,
                edge,
                b + 151. * u,
                0.,
                of(INK, 0.),
                of(INK, 0.94),
            );
        } else {
            p.ui.grad(0., 0., p.w, t + 138. * u, 0., of(INK, 0.97), of(INK, 0.));
            p.ui.grad(
                0.,
                y - 90. * u,
                p.w,
                90. * u,
                0.,
                of(INK, 0.),
                of(INK, 0.966),
            );
            p.ui.rect(0., y, p.w, p.h - y, 0., of(INK, 0.966));
            p.ui.line(x, y, x + w, y, 1., of(BRASS, 0.36));
        }
        Self {
            x,
            y,
            w,
            u,
            edge,
            side,
        }
    }
    /// The lengths here are end to end. One increment moves each gate a metre.
    fn dimensions(&self, p: &mut Pen, lengths: Lengths, edit: bool) -> Action {
        let Self { x, y, w, u, .. } = *self;
        let mut act = Action::None;
        for (i, z) in lengths.into_iter().enumerate() {
            let yy = y + (24. + 44. * i as f32) * u;
            let color = BANDS[i];
            let label = ["甲乙", "丙丁", "戊己"][i];
            put(p, x + 17. * u, yy, 33. * u, 14. * u, label, color);
            put(
                p,
                x + 59. * u,
                yy,
                46. * u,
                14. * u,
                &format!("{} 米", 2 * z),
                IVORY,
            );
            let (a, b) = if edit {
                (x + 134. * u, x + w - 51. * u)
            } else {
                (x + 99. * u, x + w - 9. * u)
            };
            let at = |m: u8| a + (b - a) * f32::from(m - MIN) / f32::from(MAX - MIN);
            if edit {
                let minus = p.sign(nth(id("loom-less"), i), x + 103. * u, yy, 20. * u, "−", 0.);
                let plus = p.sign(
                    nth(id("loom-more"), i),
                    x + w - 20. * u,
                    yy,
                    20. * u,
                    "+",
                    0.,
                );
                let q = p.press(
                    nth(id("loom-span"), i),
                    a - 9. * u,
                    yy - 20. * u,
                    b - a + 18. * u,
                    40. * u,
                );
                if minus.clicked {
                    act = Action::Length(i, z.saturating_sub(1).max(MIN))
                } else if plus.clicked {
                    act = Action::Length(i, (z + 1).min(MAX))
                } else if q.down || q.clicked {
                    let t = ((q.at[0] - a) / (b - a)).clamp(0., 1.);
                    act = Action::Length(i, MIN + (t * f32::from(MAX - MIN)).round() as u8)
                }
            }
            if !edit {
                // A received dimension is a measured span, not a draggable thumb.
                let end = a + (b - a) * f32::from(z) / f32::from(MAX);
                p.ui.line(a, yy, end, yy, 1.8 * u, of(color, 0.82));
                for j in 0..=z {
                    let x = a + (end - a) * f32::from(j) / f32::from(z);
                    let h = if j == 0 {
                        6.
                    } else if j == z {
                        12.
                    } else {
                        3.
                    };
                    p.ui.line(
                        x,
                        yy - h * u,
                        x,
                        yy + h * u,
                        if j == 0 || j == z { 2. * u } else { 1. },
                        of(color, 0.92),
                    );
                }
                continue;
            }
            p.ui.line(a, yy, b, yy, 1., of(IVORY, 0.19));
            p.ui.line(a, yy, at(z), yy, 1.65 * u, of(color, 0.92));
            for j in MIN..=MAX {
                let x = at(j);
                let h = if j % 2 == 0 { 5. } else { 2.6 } * u;
                p.ui.line(
                    x,
                    yy - h,
                    x,
                    yy + h,
                    1.,
                    of(color, if j <= z { 0.79 } else { 0.38 }),
                );
            }
            p.ui.disc(at(z), yy, 6.3 * u, of(INK, 1.));
            p.ui.ring(at(z), yy, 6.1 * u, 1.4 * u, of(color, 1.));
            p.ui.disc(at(z), yy, 2.5 * u, of(color, 0.9));
        }
        act
    }
    fn ports(&self, p: &mut Pen, wk: &Work) -> Action {
        let Self { x, y, w, u, .. } = *self;
        let links = wk.page.wire.map(|v| Some(u16::from(v)));
        let widths = wk.catalog.widths();
        let hot = strand::handles(
            p,
            id("loom-port"),
            [x, y + 170. * u, w],
            &links,
            &widths,
            wk.selected,
        );
        let line = if let Some(i) = wk.selected {
            format!("{} 已选 · 再点一门，余下两端会相连", MARKS[usize::from(i)])
        } else {
            "点两门换线 · 门宽以米计".to_owned()
        };
        put(p, x + w * 0.5, y + 203. * u, w, 12. * u, &line, IVORY);
        hot.map_or(Action::None, Action::Port)
    }
}

impl Desk {
    pub(super) fn draw(&mut self, p: &mut Pen) -> Action {
        let back = p.touch.back || p.touch.struck(Key::Escape);
        if self.sheet != Sheet::Desk {
            return self.overlay(p, back);
        }
        let layout = Layout::paint(p);
        let Layout {
            x,
            y,
            w,
            u,
            side,
            edge,
        } = layout;
        let [left, t, _, bottom] = p.safe;
        let head = t + 30. * u;
        let title = if matches!(self.paper, Paper::Guest { .. }) {
            "三重廊 · 来信"
        } else {
            "折光工坊"
        };
        let mx = (left + edge) * 0.5;
        let my = if side {
            0.5 * (t + p.h - bottom)
        } else {
            (0.5 * (t + y)).max(t + 85. * u)
        };
        self.focus = [(2. * mx / p.w - 1.) as f64, (1. - 2. * my / p.h) as f64];
        if p.orb(
            id("loom-back"),
            left + 28. * u,
            head,
            20. * u,
            Icon::Back,
            0.,
        )
        .clicked
            || back
        {
            return Action::Back;
        }
        if p.sign(id("loom-help"), edge - 28. * u, head, 20. * u, "?", 0.)
            .clicked
        {
            return Action::Help;
        }
        put(p, mx, head, edge - left - 102. * u, 19. * u, title, IVORY);
        let author = matches!(self.paper, Paper::Author(_));
        let mid = x + w * 0.5;
        let mut action = layout.dimensions(p, self.lengths(), author);
        let tested = self.tested().is_some();
        let mut caption = String::new();
        let (line, note, color) = match &self.paper {
            Paper::Author(wk) => {
                let clicked = layout.ports(p, wk);
                if !matches!(clicked, Action::None) {
                    action = clicked
                }
                let r = wk.catalog.get(wk.page.wire).unwrap();
                let path = r
                    .path
                    .iter()
                    .take(r.period)
                    .map(|&v| MARKS[usize::from(v)])
                    .collect::<Vec<_>>()
                    .join(" → ");
                caption = format!("{}  ·  每圈尺长 ×{}", path, r.ratio);
                let msg = match self.card() {
                    Some(c) => format!(
                        "共 {} 种解法 · {}",
                        wk.catalog.solutions(c),
                        if tested {
                            "已试通"
                        } else {
                            "试通后可寄题"
                        }
                    ),
                    None if r.period < 3 => "没有走遍三座长廊".into(),
                    None if r.horizon.is_none() => "每圈都在变远，试着换一路".into(),
                    _ => "有走近路的解，再改一改".into(),
                };
                let value = r
                    .horizon
                    .map_or("发散  ∞".into(), |d| format!("尽头  {d:.3} 米"));
                (value, msg, if self.card().is_some() { MINT } else { CORAL })
            }
            Paper::Guest { card, .. } => {
                p.ui.line(x, y + 137. * u, x + w, y + 137. * u, 1., of(BRASS, 0.24));
                put(
                    p,
                    mid,
                    y + 161. * u,
                    w,
                    14. * u,
                    "进门后打开量尺，从甲出发。",
                    BRASS,
                );
                put(
                    p,
                    mid,
                    y + 186. * u,
                    w,
                    13. * u,
                    "把六扇门连成三对，让光穿过每一座长廊。",
                    IVORY,
                );
                (
                    format!("目标  {:.3} 米", card.target()),
                    if tested {
                        "你接通了三座长廊"
                    } else {
                        "量到尽头，留印后走向光心"
                    }
                    .to_owned(),
                    MINT,
                )
            }
        };
        let room = if side { p.h - bottom - head } else { y - head };
        if room >= 132. * u {
            let by = if side {
                p.h - bottom - 42. * u
            } else {
                y - 42. * u
            };
            let hint = if author {
                &caption
            } else {
                "甲丙戊窄，乙丁己宽"
            };
            put(p, mx, by, edge - left - 26. * u, 14. * u, hint, BRASS);
            put(
                p,
                mx,
                by + 21. * u,
                edge - left - 26. * u,
                11.6 * u,
                if author {
                    "门后是当前接线的真实空间"
                } else {
                    "门后是题目的初始状态"
                },
                IVORY,
            );
        }
        put(p, mid, y + 232. * u, w, 19.5 * u, &line, color);
        put(
            p,
            mid,
            y + 255. * u,
            w,
            12.7 * u,
            if self.note.1 > 0. { self.note.0 } else { &note },
            if self.note.1 > 0. { BRASS } else { IVORY },
        );
        let row = y + 278. * u;
        let gap = 6. * u;
        let n = if author { 4. } else { 2. };
        let bw = (w - gap * (n - 1.)) / n;
        let bx = |i: f32| x + i * (bw + gap);
        if let Paper::Author(wk) = &self.paper {
            let reset = wk.undo.is_empty();
            if p.pill(
                id("loom-undo"),
                x,
                row,
                bw,
                41. * u,
                if reset { "初始" } else { "撤销" },
                false,
            ) {
                action = if reset { Action::Reset } else { Action::Undo }
            }
            if p.pill(id("loom-next"), bx(1.), row, bw, 41. * u, "换一路", false) {
                action = Action::Next
            }
        }
        if p.pill(
            id("loom-play"),
            bx(n - 2.),
            row,
            bw,
            41. * u,
            if tested {
                "重走"
            } else if author {
                "试走"
            } else {
                "解题"
            },
            self.card().is_some() && !tested,
        ) {
            action = Action::Play
        }
        if p.pill(
            id("loom-send"),
            bx(n - 1.),
            row,
            bw,
            41. * u,
            "寄出",
            tested,
        ) {
            action = Action::Send
        }
        action
    }
}

impl Desk {
    fn overlay(&self, p: &mut Pen, back: bool) -> Action {
        let [l, t, r, b] = p.safe;
        let (aw, ah) = (p.w - l - r, p.h - t - b);
        let u = p.u.min(aw / 326.).min(ah / 337.);
        let (m, y) = (l + aw * 0.5, t + ah * 0.5);
        let w = (aw - 32. * u).min(391. * u);
        let x = m - w * 0.5;
        p.dim(id("loom-shade"), 0.95);
        let mut a = Action::None;
        if self.sheet == Sheet::Send
            && let Some(card) = self.tested()
        {
            put(p, m, y - 118. * u, w, 21. * u, "寄出三重廊", BRASS);
            let [d, e, f] = card.lengths().map(|v| 2 * v);
            put(
                p,
                m,
                y - 83. * u,
                w,
                15.5 * u,
                &format!("{d} / {e} / {f} 米  ·  尽头 {:.3} 米", card.target()),
                MINT,
            );
            put(
                p,
                m,
                y - 52. * u,
                w,
                12.5 * u,
                "朋友只收到廊长和目标，看不到你的接线。",
                IVORY,
            );
            let save = card.save();
            let code = save.to_code();
            put(p, m, y - 13. * u, w, 15. * u, &code, BRASS);
            let bw = (w - 14. * u) / 3.;
            for (i, (key, caption, choice)) in [
                ("loom-copy", "复制题码", Action::Copy),
                ("loom-file", "导出文件", Action::File),
                ("loom-share", "分享链接", Action::Share),
            ]
            .into_iter()
            .enumerate()
            {
                if p.pill(
                    id(key),
                    x + i as f32 * (bw + 7. * u),
                    y + 11. * u,
                    bw,
                    41. * u,
                    caption,
                    i == 2,
                ) {
                    a = choice
                }
            }
            let msg = if self.note.1 > 0. {
                self.note.0
            } else {
                "从首页打开来信，粘贴题码或读取文件。"
            };
            put(p, m, y + 78. * u, w, 12.3 * u, msg, IVORY);
        } else {
            put(p, m, y - 136. * u, w, 19. * u, "三重廊的接法", BRASS);
            let author = matches!(self.paper, Paper::Author(_));
            let para = if author {
                "改廊长，或点两扇门交换接线。余下两端会自动接好。换一路可轮流查看可寄出的接法。\n\n从甲测量。光要走过三座长廊再回到甲。过门后，尺长乘上出口宽与入口宽的比值。尺越长，同一段路量出来就越短。\n\n试走从三对独立的门开始。打开量尺，逐对接线，留印后走进光心。改题后要重新试走。"
            } else {
                "甲乙、丙丁、戊己各在一座长廊的两端。甲丙戊的门宽 1.25 米，乙丁己的门宽 2.5 米。光从第一间中央向甲出发。\n\n从窄门穿到宽门，尺长变成两倍。每过一次门都换一次尺，把各段路程折回原来的尺长。\n\n打开量尺，逐对点门接线，同门点两次可断开。量到目标时留印，再朝前走进光心。"
            };
            p.para(
                x,
                y - 106. * u,
                w,
                13.2 * u,
                1.41,
                para,
                Align::Left,
                of(IVORY, 0.96),
            );
        }
        if p.pill(
            id("loom-close"),
            m - 58. * u,
            y + 107. * u,
            116. * u,
            41. * u,
            "返回",
            false,
        ) || back
        {
            return Action::Close;
        }
        a
    }
}
