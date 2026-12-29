use super::{
    Act, Chart, Mode,
    dial::{Dial, MINT, SUN},
    places::{GROUPS, PLACES, group, page},
};
use crate::{
    app::{
        pen::*,
        touch::{id, nth},
    },
    armillary::{Guide, Test, chart},
};
use inf_renderer::Align::{Center, Left, Right};
use std::fmt::Write;

const CHART: [&str; 5] = ["三角", "转向", "换序", "南极", "漫游"];

/// Geometry is in device points. Keep a full circle with 24 separate
/// targets, even when the useful viewport excludes an asymmetric notch.
#[derive(Clone, Copy)]
pub(super) struct Layout {
    d: Dial,
    pub(super) x: f32,
    head: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) u: f32,
    extra: f32,
}
impl Layout {
    fn new(w: f32, h: f32, [l, t, r, b]: [f32; 4], unit: f32) -> Self {
        let (w, h) = ((w - l - r).max(1.), (h - t - b).max(1.));
        let column = (w / 338.).min(h / 616.);
        let row = (w / 635.).min(h / 320.);
        let wide = row > column;
        let u = unit.min(if wide { row } else { column });
        let (x, head, y, panel, d, extra) = if wide {
            let side = (w * 0.489).min(415. * u).max(315. * u);
            let band = (w - side - 27. * u).min(h).min(525. * u);
            let center = l + 0.5 * (w - band - side - 14. * u);
            let d = Dial {
                x: center + 0.5 * band,
                y: t + h * 0.5,
                r: band * 0.426,
            };
            let height = h.min(407. * u);
            let top = t + (h - height) * 0.5;
            (
                center + band + 14. * u,
                top + 27. * u,
                top + height - 255. * u,
                side,
                d,
                0.,
            )
        } else {
            let side = (w - 28. * u).min(439. * u);
            let cx = l + w * 0.5;
            let span = (h - 319. * u).min(w - 8. * u).min(518. * u);
            let extra = (h - span - 319. * u).min(150. * u);
            let top = t + (h - (span + 319. * u + extra)) * 0.5;
            let d = Dial {
                x: cx,
                y: top + 57. * u + span * 0.5 + 0.48 * extra,
                r: span * 0.426,
            };
            (
                cx - 0.5 * side,
                top + 27. * u,
                top + span + 62. * u + extra,
                side,
                d,
                extra / u,
            )
        };
        Self {
            d,
            x,
            head,
            y,
            w: panel,
            u,
            extra,
        }
    }
    pub(super) fn line(self, p: &mut Pen, at: f32, px: f32, text: &str, c: [f32; 3]) {
        let (u, w) = (self.u, self.w);
        let size = px * u * (w / p.width(text, px * u).max(1.)).min(1.);
        p.text(
            self.x + 0.5 * w,
            self.y + u * at,
            size,
            text,
            Center,
            of(c, 1.),
        );
    }
    fn title(self, p: &mut Pen, mode: Mode, guest: bool, act: &mut Act) {
        let (x, y, w, u) = (self.x, self.head, self.w, self.u);
        if p.orb(id("orbit-back"), x + 18. * u, y, 17.5 * u, Icon::Back, 0.)
            .clicked
        {
            *act = Act::Back
        }
        let narrow = w < 358. * u;
        p.spaced(
            x + 46. * u,
            y + 6. * u,
            18. * u,
            0.07,
            if guest {
                "断星来信"
            } else if narrow {
                "星盘"
            } else {
                "万象星盘"
            },
            Left,
            of(IVORY, 1.),
        );
        if !guest
            && let Some(i) = p.choice(
                id("orbit-mode"),
                x + w - 222. * u,
                y - 18. * u,
                177. * u,
                36. * u,
                &["星图", "回环", "干涉", "断星"],
                mode as usize,
            )
        {
            *act = Act::Select(Mode::ALL[i]);
        }
        if p.sign(id("orbit-help"), x + w - 18. * u, y, 17.5 * u, "?", 0.)
            .clicked
        {
            *act = Act::Help
        }
    }
}

impl Chart {
    pub(super) fn draw(&mut self, p: &mut Pen, calm: bool) -> Act {
        let l = Layout::new(p.w, p.h, p.safe, p.u);
        p.u = l.u;
        let (w, h, u) = (p.w, p.h, l.u);
        p.ui.grad(
            0.,
            0.,
            w,
            h,
            0.,
            [0.022, 0.042, 0.086, 1.],
            [0.026, 0.03, 0.062, 1.],
        );
        self.preview = if self.playing() && !self.help && !self.outbox {
            l.d.probe(p).and_then(|i| self.preview_to(i))
        } else {
            None
        };
        let guide = self.guidance();
        let mut act = self.dial(p, l.d, calm, guide);
        l.title(p, self.mode, self.desk.received().is_some(), &mut act);
        let side_gap = (l.y - l.head) / u;
        if l.extra > 58. || (l.d.x < l.x && side_gap > 63.) {
            let name = if self.mail() {
                self.letter_heading().into()
            } else if self.light() {
                format!("再转一圈   ·   已收录  {} / 4", self.plate.book.count())
            } else if self.playing() {
                format!("回环   ·   已收录  {} / 4", self.log.count())
            } else {
                String::from("二十四站   ·   触星选址，横滑换区")
            };
            p.spaced(
                l.x + l.w * 0.5,
                if l.d.x < l.x {
                    (l.head + l.y) * 0.5 + 13. * u
                } else {
                    l.head + (36. + 0.12 * l.extra) * u
                },
                13.3 * u,
                0.085,
                &name,
                Center,
                of(BLUE, 0.89),
            );
            if l.extra > 97. {
                let words = if self.mail() {
                    "一颗星暗下去，找回同一束光。"
                } else if self.light() {
                    "回到同一站，比较两束光。"
                } else if self.playing() {
                    "白针跟随你，金环留在终点。"
                } else {
                    "点中央晶体可直达这一站。"
                };
                l.line(p, -14., 13.5, words, mix(IVORY, BLUE, 0.54));
            }
        }
        if self.mail() {
            self.letter_controls(p, l, guide, &mut act)
        } else if self.light() {
            self.interference(p, l, guide, &mut act)
        } else if self.playing() {
            self.puzzle(p, l, guide, &mut act)
        } else {
            self.index(p, l, &mut act)
        }
        if self.outbox {
            self.envelope(p)
        } else if self.help {
            self.guide(p)
        } else {
            act
        }
    }

    fn index(&self, p: &mut Pen, l: Layout, act: &mut Act) {
        let Layout { x, y, w, u, .. } = l;
        let g = group(self.place);
        if let Some(g) = p.choice(id("sector"), x, y + 3. * u, w, 38. * u, &GROUPS, g) {
            *act = Act::Port(g * 2)
        }
        let col = (w - 9. * u) * 0.5;
        for (k, i) in page(g).into_iter().enumerate() {
            let xx = x + (k % 2) as f32 * (col + 9. * u);
            let yy = y + (53. + 50. * (k / 2) as f32) * u;
            let active = self.place == i;
            let pr = p.press(nth(id("station"), i), xx, yy, col, 42. * u);
            if pr.clicked {
                *act = Act::Port(i)
            }
            let lit = active || pr.down || pr.hover;
            let c = if active { SUN } else { BLUE };
            p.ui.rect(
                xx,
                yy,
                col,
                42. * u,
                9. * u,
                of(mix(INK, c, if lit { 0.145 } else { 0.056 }), 0.95),
            );
            p.ui.stroke(
                xx,
                yy,
                col,
                42. * u,
                9. * u,
                u,
                of(c, if lit { 0.8 } else { 0.24 }),
            );
            p.text(
                xx + 21. * u,
                yy + 26. * u,
                15. * u,
                &format!("{:02}", i + 1),
                Center,
                of(c, 1.),
            );
            p.ui.line(
                xx + 40. * u,
                yy + 11. * u,
                xx + 40. * u,
                yy + 31. * u,
                u,
                of(c, 0.42),
            );
            p.text(
                xx + 49. * u,
                yy + 27.2 * u,
                16.5 * u,
                PLACES[i].0,
                Left,
                of(if active { SUN } else { IVORY }, 1.),
            );
        }
        let (label, desc) = PLACES[self.place];
        if let Some((s, _)) = self.warning {
            l.line(p, 176., 15.5, s, RED)
        } else {
            l.line(p, 176., 15.5, desc, IVORY)
        }
        if p.pill(
            id("orbit-open"),
            x,
            y + 196. * u,
            w,
            46. * u,
            &format!("前往  ·  {label}"),
            true,
        ) {
            *act = Act::Launch
        }
    }

    fn puzzle(&self, p: &mut Pen, l: Layout, g: Option<Guide>, act: &mut Act) {
        let Layout { x, w, y, u, .. } = l;
        let t = self.log.test();
        let r = self.log.route();
        let done = r.meets(t);
        let end = r.count() == t.limit();
        let home = r.here().port() == 0;
        if let Some(k) = p.choice(
            id("loop-stage"),
            x,
            y + 3. * u,
            w,
            38. * u,
            &CHART,
            t as usize,
        ) {
            *act = Act::Pick(k)
        }
        for (i, s) in Test::ALL.into_iter().enumerate() {
            if self.log.kept(s).is_some() {
                p.ui.disc(
                    x + w * (i as f32 + 0.5) / 5.,
                    y + 39. * u,
                    2.6 * u,
                    of(MINT, 1.),
                )
            }
        }
        let title = match t {
            Test::Triangle => "走三步回 01。让白针和右侧白点都落入金环。",
            Test::Turn => "走四步回 01。这次，深度也要对准。",
            Test::Order => "第三、六步都回 01。换一下两圈的顺序呢？",
            Test::South => "六步回到 01，把指北针变成指南针。",
            Test::Free => "任走十二步。回到原点，指针还指北吗？",
        };
        l.line(p, 68., 15.5, title, IVORY);
        let mut path = String::from("01");
        for &next in r.hops() {
            let _ = write!(path, " · {:02}", next + 1);
        }
        if r.count() == 0 {
            path.push_str("   ·   轻点蓝星走，按住试航")
        }
        l.line(p, 99., 16.5, &path, SUN);
        let shown = self.preview.unwrap_or(r);
        let where_to = shown.here().port();
        let current = if self.preview.is_some() {
            format!("试航至 {:02}", where_to + 1)
        } else {
            format!("已走 {} / {} 步", r.count(), t.limit())
        };
        let angle = format!("离北 {:.2}°", shown.angle());
        let error = match shown.error(t) {
            _ if where_to != 0 || t == Test::Free => {
                format!("最短回程 {} 步", chart().distance_home(where_to).unwrap())
            }
            Some(d) => format!("差 {d:.2}°"),
            None => unreachable!(),
        };
        for (xx, align, c, s) in [
            (x, Left, BLUE, current),
            (x + 0.48 * w, Center, IVORY, angle),
            (x + w, Right, if done { MINT } else { SUN }, error),
        ] {
            p.text(xx, y + 131. * u, 14.5 * u, &s, align, of(c, 1.));
        }
        let (line, c) = if self.preview.is_some() {
            (
                format!("{}  ·  松开取消，轻点走这一步", PLACES[where_to].0),
                MINT,
            )
        } else if let Some((s, _)) = self.warning {
            (s.to_string(), RED)
        } else if done {
            (
                format!("方向吻合  ·  已收录  {} / 4", self.log.count()),
                MINT,
            )
        } else if t == Test::Free && home && r.count() != 0 {
            (format!("闭环  ·  北方转过 {:.3}°", r.angle()), MINT)
        } else if end && !home {
            ("还没有回到 01。可以撤回一步。".into(), RED)
        } else if end {
            ("回到了 01，针尖偏向别处。".into(), SUN)
        } else if let Some(g) = g {
            if g.count == 0 {
                ("走不通了。撤回到青色星出现时。".into(), RED)
            } else {
                (format!("顺着青色星走  ·  还剩 {} 条解", g.count), MINT)
            }
        } else if t.split(r.count() + 1) && !chart().linked(self.point(), 0) {
            ("第三步回不去，试试撤回。".into(), RED)
        } else if t.split(r.count() + 1) {
            ("第二圈要从 01 出发。".into(), SUN)
        } else if t == Test::Free {
            ("沿着亮星走，观察指针如何转动。".into(), BLUE)
        } else if self.log.kept(t).is_some() {
            ("已收录。试试另一条路线。".into(), MINT)
        } else {
            ("蓝星可达  ·  点「引航」查看可行方向".into(), BLUE)
        };
        p.ui.line(x, y + 148. * u, x + w, y + 148. * u, u, of(BLUE, 0.21));
        l.line(p, 177., 15., &line, c);
        let fourth = t == Test::Order && end && home;
        let kept = self.log.kept(t).is_some() && !done;
        let buttons = if t == Test::Free {
            2
        } else if fourth || kept || done {
            4
        } else {
            3
        };
        let width = (w - 8. * u * (buttons - 1) as f32) / buttons as f32;
        let mut pill = |k: usize, key, name, active, a| {
            if p.pill(
                id(key),
                x + k as f32 * (width + 8. * u),
                y + 196. * u,
                width,
                46. * u,
                name,
                active,
            ) {
                *act = a
            }
        };
        pill(0, "orbit-undo", "撤回", false, Act::Undo);
        pill(1, "orbit-reset", "重走", false, Act::Reset);
        if buttons >= 3 {
            if done {
                pill(
                    2,
                    "orbit-next",
                    if t == Test::South {
                        "漫游"
                    } else {
                        "下一题"
                    },
                    true,
                    Act::Page(1),
                )
            } else if end {
                pill(2, "orbit-retry", "引航重试", true, Act::Retry)
            } else {
                pill(
                    2,
                    "orbit-hint",
                    if self.hint { "关引航" } else { "引航" },
                    self.hint,
                    Act::Hint,
                )
            }
        }
        if buttons == 4 {
            if fourth {
                pill(3, "orbit-swap", "换序", true, Act::Exchange)
            } else if kept {
                pill(3, "orbit-recall", "调回", true, Act::Recall)
            } else {
                pill(3, "orbit-index", "星图", false, Act::Select(Mode::Map))
            }
        }
    }
    fn guide(&self, p: &mut Pen) -> Act {
        p.dim(id("orbit-dim"), 0.86);
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let u = p.u.min(h / 327.);
        let width = (w - 22. * u).min(421. * u);
        let cx = l + 0.5 * w;
        let cy = t + 0.5 * h;
        p.panel(cx - width * 0.5, cy - 154. * u, width, 308. * u);
        p.spaced(
            cx,
            cy - 113. * u,
            20. * u,
            0.08,
            if self.mail() {
                "断星来信"
            } else if self.light() {
                "再转一圈"
            } else if self.playing() {
                "绕一圈，北方去了哪里？"
            } else {
                "一颗星，一处世界"
            },
            Center,
            of(SUN, 1.),
        );
        let notes = if self.mail() {
            [
                "从 01 出发，六步回家，中途别重访。",
                "写信时选一站熄灭。只亮可解的站。",
                "收信时沿亮星绕路，避开红叉。",
                "空心环是原方向。实心点是你的指针。",
                "六步后针尖重合，还要让金灯全亮。",
                "长按试航。回信会附上成功的绕路。",
            ]
        } else if self.light() {
            [
                "一束粒子分两路。两灯显示各自占比。",
                "沿金线回到 01，与蓝色参照路合束。",
                "普通指针转一圈复原，旋量要转两圈。",
                "指针实心，参照空心。看金灯的明暗。",
                "在途按本站坐标预读，回到 01 才判定。",
                "试验台可换臂。点中央灯调整相位。",
            ]
        } else if self.playing() {
            [
                "每段航线都贴着四维空间里的球面。",
                "沿弧线带着指针走，一路不主动转它。",
                "轻点蓝星走一步，按住滑动试航。",
                "白针指方向，右边的白点标出深度。",
                "回到 01 时，两者都要正对金环。",
                "试试「引航」。走不通就撤回几步。",
            ]
        } else {
            [
                "外圈 01 至 12，内圈 13 至 24。",
                "点数字或下方的名字，选择一站。",
                "在星盘上横滑，或点分区切换。",
                "回环中途切回星图，选中你所在的星。",
                "按「回环」在正二十四胞体上航行。",
                "四道谜题与漫游路线都能装进行囊。",
            ]
        };
        for (k, s) in notes.into_iter().enumerate() {
            let size = (15.4 * u).min((width - 25. * u) / s.chars().count() as f32);
            p.text(
                cx,
                cy + (-77. + 29. * k as f32) * u,
                size,
                s,
                Center,
                of(if k == 2 { MINT } else { IVORY }, 1.),
            );
        }
        if p.pill(
            id("orbit-close"),
            cx - 78. * u,
            cy + 95. * u,
            156. * u,
            42. * u,
            "明白了",
            true,
        ) {
            Act::Help
        } else {
            Act::None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn room_for_sky_and_controls_inside_insets() {
        for (w, h) in [
            (320., 568.),
            (568., 320.),
            (393., 852.),
            (852., 393.),
            (1024., 768.),
            (540., 540.),
            (1366., 768.),
        ] {
            for safe in [[0.; 4], [43., 12., 24., 21.], [0., 58., 0., 34.]] {
                let [left, top, right, bottom] = safe;
                let l = Layout::new(w, h, safe, 1.45);
                let Dial { x, y, r } = l.d;
                let u = l.u;
                let radius = r * 1.13;
                assert!(x - radius >= left && x + radius <= w - right);
                assert!(y - radius >= top && y + radius <= h - bottom);
                assert!(l.x >= left && l.x + l.w <= w - right);
                assert!(l.head - 20. * u >= top && l.y + 242. * u <= h - bottom);
                assert!(l.head + 22. * u < l.y);
                assert!(x + radius < l.x || (y - radius > l.head + 20. * u && y + radius < l.y));
                assert!(0.366 * r > 40. * u);
            }
        }
    }
}
