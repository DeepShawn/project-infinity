use super::{Act, Artist, Panel};
use crate::{
    app::{pen::*, touch::id},
    ripple::{BRIGHT, DARK, H, W},
};
use inf_physics::membrane::{END, PERIOD};
mod basin;
use inf_renderer::Align::Center;
const DARK_WATER: [f32; 3] = [0.016, 0.039, 0.072];
const SEA: [f32; 3] = [0.39, 0.83, 0.91];
const SALT: [f32; 3] = [0.66, 0.99, 0.80];
const OCHRE: [f32; 3] = [1., 0.76, 0.40];

#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Area {
    fn middle(self) -> f32 {
        self.x + self.w * 0.5
    }
    fn line(self, p: &mut Pen, t: f32, px: f32, s: &str, c: [f32; 3]) {
        let size = px * (self.w / p.width(s, px).max(1.)).min(1.);
        p.text(self.middle(), t + size * 0.34, size, s, Center, of(c, 1.));
    }
}
impl Artist {
    pub(super) fn draw(&self, p: &mut Pen) -> Act {
        let mut a = Act::None;
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let wide = w > h * 1.24 && w > 480.;
        let u =
            p.u.min(w / 290.)
                .min(h / if wide { 285. } else { 412. })
                .max(0.1);
        let head = t + 26. * u;
        p.ui.rect(0., 0., p.w, p.h, 0., of(DARK_WATER, 1.));
        p.ui.glow(l + w * 0.5, t, w * 0.72, of([0.02, 0.21, 0.34], 0.30));
        if p.orb(id("reef-back"), l + 26. * u, head, 18. * u, Icon::Back, 0.)
            .clicked
        {
            a = Act::Back
        }
        let top = Area {
            x: l + 46. * u,
            y: t,
            w: w - 92. * u,
            h: 52. * u,
        };
        let deck = Area {
            x: l + 16. * u,
            y: t + 54. * u,
            w: w - 32. * u,
            h: h - 63. * u,
        };
        let owner = self.desk.incoming().is_none();
        let title = match self.panel {
            Panel::Ocean if owner => "绘海   /   我的小岛",
            Panel::Ocean if self.desk.received() => "绘海   /   收到回信",
            Panel::Ocean => "绘海   /   来信的潮声",
            Panel::Guide => "绘海   /   潮汐手册",
            Panel::Mail(note) => {
                if note.reply.is_some() {
                    "寄出回信"
                } else {
                    "寄出海图"
                }
            }
        };
        top.line(p, head, 18.5 * u, title, IVORY);
        if self.panel != Panel::Ocean {
            self.sheet(p, deck, u, &mut a);
            return a;
        }
        if p.orb(
            id("reef-help"),
            l + w - 26. * u,
            head,
            18. * u,
            Icon::List,
            0.,
        )
        .clicked
        {
            a = Act::Help
        }
        let side = (w * 0.45).clamp(230. * u, 387. * u).min(deck.w * 0.50);
        let (map, bar) = if wide {
            let bw = side;
            let bh = (276. * u).min(deck.h);
            (
                Area {
                    w: deck.w - bw - 15. * u,
                    ..deck
                },
                Area {
                    x: deck.x + deck.w - bw,
                    y: deck.y + 0.5 * (deck.h - bh),
                    w: bw,
                    h: bh,
                },
            )
        } else {
            let bw = (443. * u).min(deck.w);
            let bh = (deck.h * 0.375).clamp(185. * u, 262. * u);
            (
                Area {
                    h: deck.h - bh - 4. * u,
                    ..deck
                },
                Area {
                    x: deck.middle() - bw * 0.5,
                    y: deck.y + deck.h - bh,
                    w: bw,
                    h: bh,
                },
            )
        };
        self.map(p, map, u);
        self.dial(p, bar, u, &mut a);
        a
    }
    fn map(&self, p: &mut Pen, f: Area, u: f32) {
        let d = &self.desk;
        let owner = d.incoming().is_none();
        let chart = d.chart();
        let unit = (f.w / (W - 1) as f32)
            .min((f.h - 35. * u) / (H - 1) as f32)
            .max(0.1);
        let (w, h) = (unit * (W - 1) as f32, unit * (H - 1) as f32);
        let x = f.middle() - 0.5 * w;
        // Reserve the same space while calculating, painting and solving.
        // A changing map rectangle would slide out from under a fingertip.
        let spare = f.h - 35. * u - h;
        let ribbon = if spare >= 48. * u {
            spare.min(76. * u)
        } else {
            0.
        };
        let y = f.y + (spare - ribbon) * 0.5;
        self.basin(p, Area { x, y, w, h }, u);
        if ribbon > 0. {
            self.oscilloscope(
                p,
                Area {
                    x,
                    y: y + h + 35. * u,
                    w,
                    h: ribbon,
                },
                u,
            );
        }
        let line = if owner {
            if d.painting() {
                format!("{} 格礁石   ·   松手后重算", chart.count())
            } else if let Some(s) = d.water().filter(|s| !s.ready()) {
                format!("演算海面  {} / {END}", s.tick())
            } else {
                format!("{} 格礁石   ·   拖动建岛，从岛上起笔擦除", chart.count())
            }
        } else if d.received() {
            "已重新计算来信  ·  两塔验证通过".into()
        } else {
            "来信的人画下了这些礁石".into()
        };
        f.line(p, y + h + 18. * u, 12.5 * u, &line, mix(SEA, IVORY, 0.60));
    }
    fn dial(&self, p: &mut Pen, f: Area, u: f32, a: &mut Act) {
        let d = &self.desk;
        let owner = d.incoming().is_none();
        let (x, w) = (f.x, f.w);
        let ry = |t: f32| f.y + t * f.h;
        let cy = ry(0.145);
        let q = d.phase();
        let r = 17.5 * u;
        for (j, (name, icon)) in [("reef-less", Icon::Minus), ("reef-more", Icon::Plus)]
            .into_iter()
            .enumerate()
        {
            let l = if j == 0 { x + 20. * u } else { x + w - 20. * u };
            if p.orb(id(name), l, cy, r, icon, 0.).clicked {
                *a = Act::Phase((q + PERIOD + 2 * j - 1) % PERIOD)
            }
        }
        let start = x + 50. * u;
        let step = (w - 100. * u) / (PERIOD - 1) as f32;
        f.line(
            p,
            cy - 9. * u,
            14. * u,
            &format!("B 相位   {}°", q * 15),
            OCHRE,
        );
        for i in 0..PERIOD {
            let cx = start + i as f32 * step;
            let h = if i == q {
                8.
            } else if i % 6 == 0 {
                5.
            } else {
                3.
            };
            p.ui.line(
                cx,
                cy + (10. - h) * u,
                cx,
                cy + (10. + h) * u,
                if i == q { 2.8 } else { 1.1 },
                of(OCHRE, if i == q { 1. } else { 0.65 }),
            );
        }
        let dial = p.press(id("reef-phase"), start, cy - 21. * u, w - 100. * u, 42. * u);
        if dial.down || dial.clicked {
            *a = Act::Phase(
                ((dial.at[0] - start) / step)
                    .round()
                    .clamp(0., (PERIOD - 1) as f32) as usize,
            )
        }
        let lights = d.lights();
        let width = 0.5 * w;
        for (i, lamp) in lights.into_iter().enumerate() {
            let card = Area {
                x: x + i as f32 * width + 3. * u,
                y: ry(0.33),
                w: width - 6. * u,
                h: f.h * 0.232,
            };
            let (name, tint, rule, good) = if i == 0 {
                (
                    "暗塔",
                    SEA,
                    format!("≤ {DARK}%"),
                    lamp.is_some_and(|x| x <= DARK),
                )
            } else {
                (
                    "明塔",
                    OCHRE,
                    format!("≥ {BRIGHT}%"),
                    lamp.is_some_and(|x| x >= BRIGHT),
                )
            };
            let number = lamp.map_or_else(|| "—".to_owned(), |n| format!("{n}%"));
            let col = if good { SALT } else { tint };
            card.line(
                p,
                card.y + card.h * 0.48,
                15. * u,
                &format!("{name}  {number}   {rule}"),
                col,
            );
            let end = card.x + card.w;
            let h = card.y + card.h - 3. * u;
            p.ui.line(card.x, h, end, h, 1., of(col, 0.28));
            let target = if i == 0 { DARK } else { BRIGHT };
            let marker = card.x + card.w * target as f32 / 200.;
            p.ui.line(marker, h - 4. * u, marker, h + 4. * u, u, of(IVORY, 0.90));
            if let Some(n) = lamp.filter(|n| *n > 0) {
                p.ui.line(
                    card.x,
                    h,
                    card.x + card.w * (n as f32 / 200.).min(1.),
                    h,
                    2.1 * u,
                    of(col, 0.95),
                );
            }
        }
        let line = if self.message.1 > 0. {
            self.message.0
        } else if !d.ready() {
            "落笔改岸，抬手重算"
        } else if d.sites().is_none() {
            "没有唯一解 · 试着拆掉几块礁石"
        } else if owner && d.solved() {
            "找到唯一解了 · 寄出的题卡不带相位"
        } else if d.received() {
            "回信已核对 · 试试其他角度"
        } else if d.solved() {
            "两塔达标 · 带上你的相位回信"
        } else if owner {
            "这幅海图有且只有一组解"
        } else {
            "移动相位，让一塔安静、一塔起浪"
        };
        f.line(
            p,
            ry(0.664),
            13. * u,
            line,
            if d.solved() { SALT } else { IVORY },
        );
        let h = (41. * u).min(f.h * 0.222);
        let y = f.y + f.h - h - 2. * u;
        if owner {
            let bt = 0.256 * w;
            if p.pill(id("reef-undo"), x, y, bt, h, "撤销", d.can_undo()) {
                *a = Act::Undo
            }
            if p.pill(id("reef-clear"), x + bt + 7. * u, y, bt, h, "清空", false) {
                *a = Act::Erase
            }
            let start = x + bt * 2. + 15. * u;
            if p.pill(
                id("reef-send"),
                start,
                y,
                x + w - start,
                h,
                "寄出海图",
                d.sites().is_some(),
            ) {
                *a = Act::Send
            }
        } else if d.received() {
            if p.pill(id("reef-finish"), x, y, w, h, "读完了", true) {
                *a = Act::Back
            }
        } else if p.pill(id("reef-send"), x, y, w, h, "寄回我的相位", d.solved()) {
            *a = Act::Send
        }
    }
    fn sheet(&self, p: &mut Pen, f: Area, u: f32, a: &mut Act) {
        let h = 39. * u;
        let bar = f.y + f.h - h - 3. * u;
        let w = f.w.min(444. * u);
        let x = f.middle() - 0.5 * w;
        match self.panel {
            Panel::Guide => {
                let lines = [
                    (
                        "一笔一岛",
                        "在海面拖动手指画出礁石。从已有的礁石起笔可以擦除。A 和 B 是波源，不能填埋。",
                    ),
                    (
                        "等潮起",
                        "松手后，海浪会沿新海岸传播。右侧两塔只有一个同时达标的角度。找不到塔时，给海浪多留些路。",
                    ),
                    (
                        "找相位",
                        "拖动刻度或点加减。暗塔不超过均值的 30%，明塔至少达到 170%。两条曲线是两塔最近两个周期的相对波幅。",
                    ),
                    (
                        "一封海图",
                        "寄出海图时，解题人只会收到礁石与塔位。解开谜题后可以回信。打开别人的海图不会改动你的岛。",
                    ),
                ];
                let row = (bar - f.y - 8. * u) / 4.;
                for (i, (title, note)) in lines.iter().enumerate() {
                    let y = f.y + row * i as f32;
                    let mut px = 14.25 * u;
                    let span = w - 79. * u;
                    while p.lines(note, px, span) as f32 * px * 1.35 > row - 4. * u && px > 8. * u {
                        px -= 0.3 * u;
                    }
                    p.text(
                        x + 69. * u,
                        y + px + 4. * u,
                        13.7 * u,
                        title,
                        inf_renderer::Align::Right,
                        of(OCHRE, 1.),
                    );
                    p.para(
                        x + 79. * u,
                        y + px + 4. * u,
                        span,
                        px,
                        1.35,
                        note,
                        inf_renderer::Align::Left,
                        of(IVORY, 0.96),
                    );
                }
                if p.pill(id("reef-close"), x, bar, w, h, "回到海上", true) {
                    *a = Act::Back
                }
            }
            Panel::Mail(note) => {
                let data = note.save();
                let code = data.to_code();
                let lines = code.len().div_ceil(24) as f32;
                let text_h = (85. + 20. * lines) * u;
                let deck = self.postcard(p, Area { h: bar - f.y, ..f }, u, text_h);
                let label = if let Some(t) = note.reply {
                    format!("回信带上了你找到的 {}° 相位", t * 15)
                } else {
                    "只有这片海岸与塔位，答案留给收信人".into()
                };
                deck.line(p, deck.y + 12. * u, 15. * u, &label, IVORY);
                for (i, line) in code.as_bytes().chunks(24).enumerate() {
                    deck.line(
                        p,
                        deck.y + (46. + i as f32 * 20.) * u,
                        14. * u,
                        std::str::from_utf8(line).unwrap(),
                        OCHRE,
                    );
                }
                let line = if self.message.1 > 0. {
                    self.message.0.to_owned()
                } else {
                    format!(
                        "{} 格礁石   /   {} 字节",
                        note.chart.count(),
                        data.encode().len()
                    )
                };
                deck.line(p, deck.y + deck.h - 16. * u, 13. * u, &line, SEA);
                let span = (w - 14. * u) / 3.;
                for (i, (key, text, how)) in [
                    (
                        "reef-copy",
                        if note.reply.is_some() {
                            "复制回信"
                        } else {
                            "复制题码"
                        },
                        Act::Copy,
                    ),
                    ("reef-link", "分享链接", Act::Link),
                    ("reef-file", "导出文件", Act::File),
                ]
                .into_iter()
                .enumerate()
                {
                    if p.pill(
                        id(key),
                        x + i as f32 * (span + 7. * u),
                        bar,
                        span,
                        h,
                        text,
                        i == 1,
                    ) {
                        *a = how
                    }
                }
            }
            _ => (),
        }
    }
}
