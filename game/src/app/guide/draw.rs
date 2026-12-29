//! All coordinates are in logical display pixels. The navigation strip and
//! page-turn controls are independent of the height of a paragraph or a hint.
use super::{Action, Ink, Reader, layout::Block};
use crate::app::{
    pen::*,
    touch::{id, nth},
};
use inf_renderer::Align;

struct Frame {
    x: f32,
    top: f32,
    width: f32,
    height: f32,
    u: f32,
}

impl Frame {
    fn new(p: &Pen) -> Self {
        let [l, t, r, b] = p.safe;
        let w = (p.w - l - r).max(1.);
        let h = (p.h - t - b).max(1.);
        let u = p.u.min(w / 282.).min(h / 310.).min(1.28);
        let width = (w - 30. * u).min(550. * u);
        let height = h.min(830. * u);
        Self {
            x: l + (w - width) * 0.5,
            top: t + (h - height) * 0.5,
            width,
            height,
            u,
        }
    }

    fn sky(&self, p: &mut Pen) {
        p.ui.grad(
            0.,
            0.,
            p.w,
            p.h,
            0.,
            of([0.027, 0.067, 0.105], 1.),
            of([0.019, 0.022, 0.042], 1.),
        );
        let u = self.u;
        let cx = self.x + self.width * 0.86;
        let cy = self.top + 64. * u;
        p.ui.shade(
            cx - 20. * u,
            cy - 18. * u,
            40. * u,
            36. * u,
            18. * u,
            175. * u,
            of(BLUE, 0.105),
        );
        for (r, a) in [(98., 0.060), (110., 0.078), (168., 0.043), (256., 0.024)] {
            p.ui.ring(cx, cy, r * u, 0.9 * u, of(IVORY, a));
        }
        for i in 0..57 {
            let x = (i * 107 + 15) % 173;
            let y = (i * i * 73 + 29) % 181;
            p.ui.disc(
                x as f32 / 173. * p.w,
                y as f32 / 181. * p.h,
                if i % 6 == 1 { 1.1 * u } else { 0.64 * u },
                of(IVORY, 0.16),
            );
        }
    }

    fn block(&self, p: &mut Pen, b: &Block, top: f32, focus: bool, number: Option<&str>) -> bool {
        let u = self.u;
        let x = self.x + b.x;
        let y = top + b.y;
        let w = b.width;
        let h = b.height;
        let mut start = x + 4. * u;
        let mut tapped = false;
        let mut color = IVORY;
        let mut baseline = y + b.px * 1.04;
        if b.clickable() {
            let key = nth(id("wiki-item"), b.origin.0);
            let press = p.press(key, x, y, w, h);
            tapped = p.touch.on(key).is_some_and(|t| t.tapped()) && press.clicked;
            let active = focus || press.down || press.hover;
            let (ink, sign) = match b.ink {
                Ink::Card(_) => ([0.48, 0.89, 0.79], Icon::Play),
                Ink::Hint(_) => (BLUE, Icon::Spark),
                Ink::Answer(_) => (BRASS, Icon::Eye),
                _ => (if active { BRASS } else { IVORY }, Icon::Next),
            };
            color = ink;
            p.ui.rect(
                x,
                y,
                w,
                h,
                9. * u,
                of(ink, if active { 0.125 } else { 0.041 }),
            );
            p.ui.stroke(
                x,
                y,
                w,
                h,
                9. * u,
                1.,
                of(ink, if active { 0.70 } else { 0.18 }),
            );
            let cy = y + h * 0.5;
            let cx = x + 20. * u;
            if let Some(n) = number {
                p.text(cx, cy + 4.6 * u, 13. * u, n, Align::Center, of(BRASS, 0.94));
            } else {
                p.icon(sign, cx, cy, 7.9 * u, of(ink, 0.95));
            }
            baseline = cy - (b.lines.len() - 1) as f32 * b.lead * 0.5 + b.px * 0.34;
            start = x + 38. * u;
        } else if b.ink == Ink::Path {
            color = BRASS;
            p.ui.rect(
                x + 3. * u,
                y + 2. * u,
                2. * u,
                h - 6. * u,
                u,
                of(color, 0.85),
            );
            start = x + 15. * u;
        }
        for line in &b.lines {
            p.text(start, baseline, b.px, line, Align::Left, of(color, 0.97));
            baseline += b.lead;
        }
        tapped
    }
}

impl Reader {
    pub(super) fn draw(&mut self, p: &mut Pen) -> Action {
        let f = Frame::new(p);
        let Frame {
            x,
            top,
            width: w,
            height: h,
            u,
        } = f;
        f.sky(p);
        let (end, mid, cy) = (x + w, x + 0.5 * w, top + 30. * u);
        let n = self.position.number;
        let page = &self.book.pages[n];
        let mut action = Action::Idle;
        let lead = if self.failure {
            "题卡未打开"
        } else if n == 0 {
            "掌中无限"
        } else if page.key == "hint" {
            "提示"
        } else if page.key == "answer" {
            "解法"
        } else {
            "玩家 Wiki"
        };
        if p.orb(id("wiki-back"), x + 19. * u, cy, 17. * u, Icon::Back, 0.)
            .clicked
        {
            action = Action::Back
        }
        p.spaced(
            x + 50. * u,
            cy + 4.5 * u,
            13.5 * u,
            0.06,
            lead,
            Align::Left,
            of(BRASS, 0.93),
        );
        if p.pill(
            id("wiki-search"),
            end - 110. * u,
            cy - 16. * u,
            62. * u,
            32. * u,
            "查找",
            n == self.book.results,
        ) {
            action = Action::Search
        }
        if p.orb(id("wiki-exit"), end - 18. * u, cy, 17. * u, Icon::Close, 0.)
            .clicked
        {
            action = Action::Exit
        }
        let title = page.title;
        let mut available = w - 8. * u;
        let pin_y = top + 72. * u;
        if page.article() {
            let marked = self.bookmark == Some(n);
            if p.pill(
                id("wiki-pin"),
                end - 73. * u,
                pin_y - 16. * u,
                73. * u,
                32. * u,
                if marked { "已标记" } else { "放书签" },
                marked,
            ) {
                action = Action::Bookmark
            }
            available -= 76. * u;
        } else if n == 0
            && let Some(target) = self.bookmark
        {
            let name = format!("书签 · {}", self.book.pages[target].title);
            let space = (w - 124. * u).min(240. * u);
            let label = if p.width(&name, 14. * u) + 20. * u <= space {
                name.as_str()
            } else {
                "读书签"
            };
            if p.pill(
                id("wiki-mark"),
                end - space,
                pin_y - 16. * u,
                space,
                32. * u,
                label,
                true,
            ) {
                action = Action::Bookmark
            }
        }
        let wide = p.width(title, 22. * u) > available;
        let px = if wide { 16.5 * u } else { 22. * u };
        let d = p.ui.dpr;
        let lines = p.glyphs.wrap(title, (px * d).round(), available * d);
        let mut title_y = top + if wide { 71. * u } else { 78. * u };
        for s in lines {
            p.text(x + 3. * u, title_y, px, s, Align::Left, of(IVORY, 1.));
            title_y += px * 1.34;
        }
        let mut content = title_y;
        if n == 0 {
            content = top + 102. * u;
            if p.pill(
                id("wiki-first"),
                x,
                content - 10. * u,
                w * 0.46,
                45. * u,
                "三步回家",
                true,
            ) {
                action = Action::First
            }
            if p.pill(
                id("wiki-practice"),
                x + w * 0.46 + 8. * u,
                content - 10. * u,
                w * 0.54 - 8. * u,
                45. * u,
                "双生星港",
                true,
            ) {
                action = Action::Practice
            }
            content += 48. * u;
        }
        let foot = top + h - 33. * u;
        let free = (foot - content - 31. * u).max(86. * u);
        self.layout.ensure(p, n, page, w, free, u);
        self.sheet = self.layout.locate(self.position.anchor);
        let total = self.layout.sheets.len();
        let sheet = &self.layout.sheets[self.sheet];

        for b in sheet {
            let index = b.origin.0;
            let ordinal;
            let number = if let Ink::Link(i) = b.ink {
                if n == 0 {
                    ordinal = format!("{:02}", index + 1);
                    Some(ordinal.as_str())
                } else if page.chapter || n == self.book.results {
                    self.book.pages[i].station
                } else {
                    None
                }
            } else {
                None
            };
            if f.block(p, b, content, self.position.focus == Some(index), number) {
                action = Action::Select(index)
            }
        }
        let prev = self.sheet != 0;
        let next = self.sheet + 1 < total;
        if prev
            && p.orb(id("wiki-prev"), x + 20. * u, foot, 17.5 * u, Icon::Back, 0.)
                .clicked
        {
            action = Action::Turn(false)
        }
        if next
            && p.orb(
                id("wiki-next"),
                end - 20. * u,
                foot,
                17.5 * u,
                Icon::Next,
                1.,
            )
            .clicked
        {
            action = Action::Turn(true)
        }
        let ratio = (self.sheet + 1) as f32 / total as f32;
        p.ui.rect(x, foot - 29. * u, w, u, 0., of(IVORY, 0.14));
        p.ui.rect(x, foot - 29. * u, w * ratio, u, 0., of(BRASS, 0.88));
        let counter = format!("{} / {}", self.sheet + 1, total);
        if n == 0 && total == 1 {
            p.text(
                mid,
                foot + 5. * u,
                13. * u,
                "按站号或关键词查找",
                Align::Center,
                of(IVORY, 0.77),
            );
        } else if n == 0 {
            p.text(
                mid,
                foot + 5. * u,
                14. * u,
                &counter,
                Align::Center,
                of(IVORY, 0.88),
            );
        } else {
            if total > 1 {
                p.text(
                    mid + 42. * u,
                    foot + 5. * u,
                    13.5 * u,
                    &counter,
                    Align::Center,
                    of(IVORY, 0.91),
                );
            }
            let center = if total > 1 { mid - 35. * u } else { mid };
            if p.pill(
                id("wiki-contents"),
                center - 34. * u,
                foot - 16. * u,
                68. * u,
                32. * u,
                "目录",
                false,
            ) {
                action = Action::Top
            }
        }
        let dy = p.touch.wheel[1];
        if dy != 0. {
            self.wheel += dy;
            if self.turning <= 0. && self.wheel.abs() > 11. {
                action = Action::Turn(self.wheel > 0.);
                self.turning = 0.16;
                self.wheel = 0.;
            }
        } else if self.turning <= 0. {
            self.wheel = 0.;
        }
        // A turn that begins on a hint is still a turn. Never reveal the
        // answer when the player only intended to drag the page.
        for pt in &p.touch.list {
            if pt.up
                && !pt.lost
                && pt.moved
                && pt.start[1] > top + 50. * u
                && pt.start[1] < foot - 24. * u
            {
                let (dx, dy) = (pt.pos[0] - pt.start[0], pt.pos[1] - pt.start[1]);
                let by = if dx.abs() > dy.abs() { dx } else { dy };
                if by.abs() > 43. * u {
                    action = Action::Turn(by < 0.)
                }
            }
        }
        action
    }
}
