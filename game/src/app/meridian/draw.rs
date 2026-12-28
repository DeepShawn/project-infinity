use super::{Act, Bridge, NAMES, art};
use crate::{
    app::{
        pen::*,
        touch::{id, nth},
    },
    meridian::sky::{LAST, POSTS, au},
};
use inf_renderer::Align::{Center, Left, Right};
pub(super) const INKS: [[f32; 3]; POSTS] = [
    [0.33, 0.85, 0.91],
    [0.42, 0.88, 0.68],
    [0.98, 0.54, 0.33],
    [0.99, 0.76, 0.36],
    [0.77, 0.65, 1.],
    [0.48, 0.69, 1.],
];
#[derive(Clone, Copy)]
pub(super) struct Field {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Field {
    pub fn lens(&self) -> [f32; 3] {
        [
            self.x + 0.5 * self.w,
            self.y + 0.5 * self.h,
            0.465 * self.w.min(self.h),
        ]
    }
    pub(super) fn label(&self, p: &mut Pen, y: f32, s: &str, px: f32, c: [f32; 3]) {
        let sz = px * (self.w / p.width(s, px).max(1.)).min(1.);
        p.text(
            self.x + self.w * 0.5,
            self.y + y + sz * 0.34,
            sz,
            s,
            Center,
            of(c, 1.),
        );
    }
}
impl Bridge {
    pub(super) fn draw(&self, p: &mut Pen, calm: bool) -> Act {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let u = p.u.min(w / 308.).min(h / 324.);
        let mid = l + w * 0.5;
        let mut action = Act::None;
        let top = t + 54. * u;
        let avail = h - 63. * u;
        p.ui.rect(0., 0., p.w, p.h, 0., [0.011, 0.025, 0.052, 1.]);
        let head = Field {
            x: l + 57. * u,
            y: t,
            w: w - 114. * u,
            h: 54. * u,
        };
        if self.guide {
            return self.notes(p, head, avail, u);
        }
        let wide = w > h * 1.24 && w > 550.;
        let (art, book) = if wide {
            let span = (0.49 * w).min(442. * u);
            let ht = avail.min(340. * u);
            let right = l + w - span;
            (
                Field {
                    x: l + 7. * u,
                    y: top,
                    w: w - span - 21. * u,
                    h: avail,
                },
                Field {
                    x: right,
                    y: top + 0.5 * (avail - ht),
                    w: span - 16. * u,
                    h: ht,
                },
            )
        } else {
            let sz = (w - 30. * u).min(468. * u);
            let hh = (h * 0.43).clamp(288. * u, 365. * u).min(avail * 0.75);
            (
                Field {
                    x: l + 10. * u,
                    y: top,
                    w: w - 20. * u,
                    h: avail - hh - 3. * u,
                },
                Field {
                    x: mid - 0.5 * sz,
                    y: top + avail - hh,
                    w: sz,
                    h: hh,
                },
            )
        };
        if p.orb(
            id("star-back"),
            l + 28. * u,
            t + 26. * u,
            17. * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            action = Act::Back
        }
        if p.orb(
            id("star-help"),
            l + w - 28. * u,
            t + 26. * u,
            17. * u,
            Icon::List,
            0.,
        )
        .clicked
        {
            action = Act::Help
        }
        head.label(p, 16. * u, "第 七 星", 19. * u, IVORY);
        let caption = if !self.loaded() {
            "正在核对观测记录".to_string()
        } else if self.matched() && self.flat {
            "已定位   ·   轻点切回侧视".into()
        } else if self.matched() {
            "已定位   ·   拖动旋转，轻点切换".into()
        } else {
            format!(
                "已借 {} 座望远镜   ·   {} 处可能",
                self.survey.count(),
                self.survey.common().count_ones()
            )
        };
        head.label(p, 39. * u, &caption, 11.8 * u, BRASS);
        let time = if calm { 0. } else { p.time as f32 };
        let glow = if calm { 0. } else { self.flash };
        art::sky(p, art, time * 0.77, u);
        let drag = p.press(id("star-scope"), art.x, art.y, art.w, art.h);
        if !self.flat
            && self.matched()
            && let Some(record) = &self.saved
        {
            art::side(p, art, &self.survey, record, self.yaw, u, glow);
            if drag.down || drag.by != [0., 0.] {
                action = Act::Orbit(drag.by[0] / (90. * u));
            }
        } else {
            art::finder(p, art, &self.survey, self.focus, u, glow);
            if !self.matched() && (drag.down || drag.clicked) {
                let ratio = (drag.at[0] - art.x) / art.w;
                action = Act::Tune((f32::from(LAST) * ratio.clamp(0., 1.)).round() as u8)
            }
        }
        // A release inside the scene may also end an orbit drag. Only
        // a short, stationary gesture should switch between views.
        if self.matched()
            && drag.clicked
            && p.touch.on(id("star-scope")).is_some_and(|f| f.tapped())
        {
            action = Act::Toggle
        }
        self.scales(p, book, u, &mut action);
        self.stations(p, book, u, &mut action);
        action
    }
    fn scales(&self, p: &mut Pen, f: Field, u: f32, action: &mut Act) {
        let Field { x, y, w, .. } = f;
        let n = self.survey.matches(self.focus);
        let total = self.survey.count() + 1;
        let text = format!(
            "{:.2} 天文单位    ·    {n} / {total} 镜重合",
            au(self.focus)
        );
        f.label(
            p,
            10. * u,
            &text,
            14. * u,
            if n == total { BRASS } else { IVORY },
        );
        let yc = y + 45. * u;
        let r = 16. * u;
        if p.orb(id("star-minus"), x + 21. * u, yc, r, Icon::Minus, 0.)
            .clicked
        {
            *action = Act::Tune(self.focus.saturating_sub(1))
        }
        if p.orb(id("star-plus"), x + w - 21. * u, yc, r, Icon::Plus, 0.)
            .clicked
        {
            *action = Act::Tune((self.focus + 1).min(LAST))
        }
        let left = x + 49. * u;
        let span = w - 98. * u;
        let base = yc + 3. * u;
        let pos = |k: u8| left + span * f32::from(k) / f32::from(LAST);
        let b = p.press(id("star-focus"), left, yc - 20. * u, span, 40. * u);
        if b.down || b.clicked {
            let v = ((b.at[0] - left) / span).clamp(0., 1.);
            *action = Act::Tune((v * f32::from(LAST)).round() as u8);
        }
        p.ui.line(left, base, left + span, base, u, of(IVORY, 0.22));
        for i in 0..=LAST {
            let x = pos(i);
            let target = self.survey.sees(0, i);
            if target {
                p.ui.disc(x, base - 11. * u, 2.4 * u, of(BRASS, 1.));
                p.ui.line(x, base - 6. * u, x, base + 6. * u, 1.5 * u, of(BRASS, 0.97));
            } else if i % 2 == 0 {
                p.ui.line(x, base, x, base + 3. * u, u, of(IVORY, 0.32));
            }
            for j in 0..POSTS {
                if self.survey.sees(j + 1, i) {
                    p.ui.disc(
                        x,
                        base + u * (9. + j as f32 * 1.69),
                        1.65 * u,
                        of(INKS[j], 0.96),
                    );
                }
            }
        }
        let x = pos(self.focus);
        p.ui.glow(x, base, 16. * u, of(BLUE, 0.6));
        p.ui.disc(x, base, 4.5 * u, of(IVORY, 1.));
        p.ui.ring(x, base, 7. * u, 1.2 * u, of(IVORY, 0.64));
    }
    fn stations(&self, p: &mut Pen, f: Field, u: f32, action: &mut Act) {
        let Field { x, y, w, h } = f;
        let first = y + 74. * u;
        let foot = y + h - 43. * u;
        let stride = (foot - first - 8. * u) / 3.;
        let col = 0.5 * (w - 12. * u);
        for j in 0..POSTS {
            let color = INKS[j];
            let top = first + (j / 2) as f32 * stride;
            let cx = x + (j % 2) as f32 * (col + 12. * u);
            let hit = p.press(nth(id("star-post"), j), cx, top, col, stride - 1.);
            let seen = self.survey.reading(j);
            let active = self
                .survey
                .plate(j)
                .is_some_and(|a| a.candidate(self.focus));
            let mid = top + 0.5 * stride;
            let px = cx + 17. * u;
            p.ui.line(cx, top, cx + col, top, 0.9 * u, of(IVORY, 0.15));
            if active || hit.down {
                p.ui.glow(px, mid, 28. * u, of(color, 0.47));
            }
            let icon = [
                Icon::Rings,
                Icon::Paint,
                Icon::Fork,
                Icon::Hole,
                Icon::Sound,
                Icon::Undo,
            ][j];
            p.icon(
                icon,
                px,
                mid,
                9.4 * u,
                of(color, if hit.down { 0.55 } else { 1. }),
            );
            let x = cx + 35. * u;
            let label = NAMES[j];
            let m = (col - 56. * u) / p.width(label, 14.5 * u).max(1.);
            p.text(
                x,
                mid - 1.2 * u,
                14.5 * u * m.min(1.),
                label,
                Left,
                of(IVORY, 1.),
            );
            let detail = if let Some(q) = seen {
                let word = if active { "对准" } else { "已借镜" };
                if j == 1 {
                    format!("{word}  ·  {} 格", q.count())
                } else {
                    format!("{word}  ·  {} / 3", q.count())
                }
            } else if j >= self.next {
                "核对中".into()
            } else {
                [
                    "让一座塔安静",
                    "画岛生出双塔",
                    "两界同时命中",
                    "光绕黑洞回家",
                    "听出每个位置",
                    "倒放一段求救声",
                ][j]
                    .into()
            };
            let m = (col - 52. * u) / p.width(&detail, 11.5 * u).max(1.);
            p.text(
                x,
                mid + 14. * u,
                11.5 * u * m.min(1.),
                &detail,
                Left,
                of(
                    if seen.is_some() { color } else { IVORY },
                    if seen.is_some() { 1. } else { 0.69 },
                ),
            );
            if active {
                p.icon(Icon::Check, cx + col - 9. * u, mid, 6. * u, of(color, 1.))
            } else {
                p.icon(Icon::Next, cx + col - 9. * u, mid, 5.4 * u, of(color, 0.8))
            }
            if hit.clicked {
                *action = Act::Travel(j)
            }
        }
        if self.loaded() && self.matched() {
            let half = (w - 10. * u) * 0.5;
            let viewed = self
                .saved
                .as_ref()
                .is_some_and(|s| s.supplement().is_some());
            if p.pill(
                id("star-print"),
                x,
                foot,
                half,
                43. * u,
                "换一片天空",
                false,
            ) {
                *action = Act::Commit;
            }
            let label = if viewed {
                "回看补拍"
            } else {
                "四次补拍"
            };
            if p.pill(
                id("star-dither"),
                x + half + 10. * u,
                foot,
                half,
                43. * u,
                label,
                true,
            ) {
                *action = Act::Develop;
            }
            return;
        }
        let button = if !self.loaded() {
            "重读观测".into()
        } else if self.survey.count() < 2 {
            format!(
                "{}   ·   去{}",
                if self.survey.count() == 0 {
                    "任选两站"
                } else {
                    "再借一镜"
                },
                NAMES[self.recommend()]
            )
        } else if self.deny > 0. {
            "再调焦，所有镜头要同时对准".into()
        } else {
            "定星   ·   记录距离".into()
        };
        if p.pill(
            id("star-print"),
            x,
            foot,
            w,
            43. * u,
            &button,
            self.deny <= 0.,
        ) {
            *action = Act::Commit
        }
    }
    fn notes(&self, p: &mut Pen, head: Field, h: f32, u: f32) -> Act {
        head.label(p, 28. * u, "借镜手记", 18. * u, IVORY);
        let w = (head.w + 78. * u).min(510. * u);
        let x = head.x + 0.5 * (head.w - w);
        let y = head.y + 55. * u;
        let lines = [
            (
                "借镜",
                "六站里任选两站。每站解开一关，就能借一座望远镜。去绘海时，画出能点亮两座塔的岛就好。",
            ),
            (
                "视差",
                "远星和近星可能恰好排在一条线上。金色是船上的观测，同一颗星有七个可能的距离。换个位置看，近星就会露馅。",
            ),
            (
                "定星",
                "拖动刻度让彩点和金点落在同一列。用加减键微调。所有镜头都对准时，按定星。滑动侧视图看三道光如何交会。",
            ),
        ];
        let dy = (h - 49. * u) / 3.;
        let px = (dy / 5.5).min(14. * u);
        for (i, (a, b)) in lines.into_iter().enumerate() {
            let cy = y + i as f32 * dy + px * 1.2;
            p.text(x + 32. * u, cy, 13.5 * u, a, Right, of(INKS[i], 1.));
            p.para(
                x + 46. * u,
                cy,
                w - 47. * u,
                px,
                1.5,
                b,
                Left,
                of(IVORY, 0.9),
            );
        }
        if p.pill(
            id("star-close"),
            x,
            y + h - 45. * u,
            w,
            42. * u,
            "回到望远镜",
            true,
        ) {
            Act::Back
        } else {
            Act::None
        }
    }
}
