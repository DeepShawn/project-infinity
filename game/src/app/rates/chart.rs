//! The envelope preserves every one-second minimum and maximum when
//! there are more seconds than columns on a small display.
use super::*;
use inf_core::cadence::Second;
type Color = [f32; 3];
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Layout {
    pub u: f32,
    pub l: f32,
    pub w: f32,
    pub t: f32,
    pub h: f32,
    pub top: f32,
    pub base: f32,
}
impl Layout {
    pub fn measure(w: f32, h: f32, [l, t, r, b]: [f32; 4], unit: f32) -> Self {
        let (aw, ah) = ((w - l - r).max(1.), (h - t - b).max(1.));
        let u = unit.min(aw / 352.).min(ah / 340.);
        let width = (aw - 32. * u).min(740. * u);
        let height = ah.min(710. * u);
        let t = t + (ah - height) * 0.5;
        let extra = (height - 340. * u).min(210. * u);
        Self {
            u,
            l: l + (aw - width) * 0.5,
            w: width,
            t,
            h: height,
            top: t + 110. * u + extra * 0.21,
            base: t + height - 151. * u - extra * 0.23,
        }
    }
    pub fn mid(self) -> f32 {
        self.l + self.w * 0.5
    }
    pub fn end(self) -> f32 {
        self.t + self.h
    }
    pub fn wide(self) -> bool {
        self.h >= 490. * self.u
    }
}

pub(super) fn label(
    p: &mut Pen,
    x: f32,
    y: f32,
    width: f32,
    size: f32,
    text: &str,
    color: Color,
    alpha: f32,
) {
    let size = size.min(size * width / p.width(text, size).max(1.));
    p.text(x, y, size, text, Align::Center, of(color, alpha));
}
fn summary(p: &mut Pen, a: Layout, k: Reading) {
    let u = a.u;
    let metrics = [
        ("中位帧率", k.median as u64, IVORY),
        ("低 5% 帧率", k.fifth as u64, BLUE),
        ("超 100 ms", k.slow, BRASS),
    ];
    let y = (a.t + a.top) * 0.5 + 19. * u;
    let d = a.w / 3.;
    for (i, (name, v, ink)) in metrics.into_iter().enumerate() {
        let x = a.l + d * (i as f32 + 0.5);
        label(p, x, y - 8. * u, d - 6. * u, 12.5 * u, name, ink, 0.81);
        label(
            p,
            x,
            y + 16. * u,
            d - 6. * u,
            22. * u,
            &v.to_string(),
            ink,
            1.,
        );
    }
}
fn interval(s: &Second) -> String {
    if s.frames == 0 {
        "无提交".to_owned()
    } else if s.worst_us >= 1_000_000 {
        format!("{:.2} s", s.worst_us as f64 / 1e6)
    } else {
        format!("{:.1} ms", s.worst_us as f64 / 1e3)
    }
}
fn detail(p: &mut Pen, a: Layout, book: &Meter) -> usize {
    let u = a.u;
    let row = a.base + (a.end() - a.base - 84. * u) * 0.5;
    let x = a.mid();
    let mut index = book.selected;
    if p.orb(id("pace-left"), a.l + 20. * u, row, 17. * u, Icon::Back, 0.)
        .clicked
        || p.touch.struck(Key::Left)
    {
        index = index.saturating_sub(1)
    }
    if p.orb(
        id("pace-right"),
        a.l + a.w - 20. * u,
        row,
        17. * u,
        Icon::Next,
        0.,
    )
    .clicked
        || p.touch.struck(Key::Right)
    {
        index = (index + 1).min(book.bins.len() - 1)
    }
    let s = book.bins[index];
    let last = s.last;
    let num = book.first + index as u64;
    let width = a.w - 89. * u;
    let streak = if s.alerts > 0 {
        "内存警报"
    } else if s.tier_changes > 0 {
        "换档"
    } else {
        ["", "省电", "限热", "高热"][last.pressure as usize]
    };
    let a1 = format!("第 {num} 秒 · {} 帧 · {}", s.frames, interval(&s));
    let a2 = format!(
        "{}  {} × {} · {}  {}",
        storage::SCENES[last.scene as usize].1,
        last.width,
        last.height,
        super::super::TIER_NAMES[last.quality as usize],
        streak
    );
    let top = if a.wide() {
        row - 18. * u
    } else {
        row - 3. * u
    };
    label(p, x, top, width, 15. * u, &a1, IVORY, 1.);
    label(
        p,
        x,
        top + 20. * u,
        width,
        12.5 * u,
        &a2,
        if streak.is_empty() { BLUE } else { BRASS },
        0.92,
    );
    if a.wide() {
        let counts = format!(
            "{} · 换档 {} 次 · 内存警报 {} 次",
            storage::API[last.backend as usize],
            s.tier_changes,
            s.alerts
        );
        label(p, x, top + 39. * u, width, 12. * u, &counts, IVORY, 0.68)
    }
    index
}

pub(super) fn range(bins: &[Second], col: usize, cols: usize) -> (u32, u32, bool, bool) {
    let n = bins.len();
    let part = &bins[col * n / cols..(col + 1) * n / cols];
    let mut lo = u32::MAX;
    let mut hi = 0;
    let mut slow = false;
    let mut event = false;
    for s in part {
        lo = lo.min(s.frames);
        hi = hi.max(s.frames);
        slow |= s.slow > 0;
        event |= s.tier_changes > 0 || s.alerts > 0;
    }
    (lo, hi, slow, event)
}

pub(super) fn plot(p: &mut Pen, a: Layout, book: &mut Meter) {
    let u = a.u;
    let bins = &book.bins;
    summary(p, a, book.stats);
    let n = bins.len();
    let from = a.l + 29. * u;
    let width = a.w - 36. * u;
    let top = a.top + 9. * u;
    let base = a.base - 8. * u;
    let highest = book.peak.max(60) as f32;
    let ceiling = (highest / 30.).ceil() * 30.;
    let y = |v: f32| base - (base - top) * v / ceiling;
    let x = |i: usize, count: usize| from + width * (i as f32 + 0.5) / count as f32;
    let hit = p.press(id("pace-graph"), from, a.top, width, a.base - a.top);
    if hit.down || hit.clicked || hit.fresh {
        book.selected = (((hit.at[0] - from) / width * n as f32) as usize).min(n - 1);
    }
    book.selected = detail(p, a, book);
    p.ui.rect(from, top, width, base - top, 3. * u, of(BLUE, 0.037));
    for l in [0., ceiling * 0.5, ceiling] {
        let yy = y(l);
        label(
            p,
            a.l + 11. * u,
            yy + 4. * u,
            23. * u,
            11. * u,
            &format!("{l:.0}"),
            IVORY,
            0.65,
        );
        p.ui.line(from, yy, from + width, yy, 0.8, of(IVORY, 0.22));
    }
    let cols = n.min((width / (2.5 * u)).clamp(1., 420.) as usize);
    let bar = (width / cols as f32 * 0.78).clamp(1.2 * u, 16. * u);
    for i in 0..cols {
        let (lo, hi, slow, event) = range(bins, i, cols);
        let at = x(i, cols);
        let tint = if slow { BRASS } else { BLUE };
        let low = y(lo as f32);
        let high = y(hi as f32);
        p.ui.rect(
            at - 0.5 * bar,
            low - 1.,
            bar,
            base - low + 1.,
            0.,
            of(tint, 0.74),
        );
        if hi != lo {
            p.ui.rect(at - 0.5 * bar, high, bar, low - high, 0., of(tint, 0.34))
        }
        if slow {
            p.ui.disc(at, base + 4. * u, 1.6 * u, of(BRASS, 0.94))
        }
        if event {
            p.ui.disc(at, top - 4. * u, 1.8 * u, of(RED, 0.95))
        }
    }
    let selected = x(book.selected, n);
    let value = y(bins[book.selected].frames as f32);
    p.ui.line(selected, top, selected, base, 1.6 * u, of(IVORY, 0.92));
    p.ui.disc(selected, value, 4.8 * u, of(INK, 0.94));
    p.ui.disc(selected, value, 3.2 * u, of(IVORY, 1.));
}

pub(super) fn empty(p: &mut Pen, a: Layout, recording: bool, damaged: bool) {
    let u = a.u;
    let center = a.mid();
    let y = (a.t + a.end() - 30. * u) * 0.5;
    let (lead, hints) = if damaged {
        (
            "这份记录无法读取",
            ["原记录仍在本机。", "清空后才能重新记录。"],
        )
    } else if recording {
        (
            "返回游戏，玩上一会儿",
            ["满一秒就会画出第一根柱。", "回到设置，点「记录中」读图。"],
        )
    } else {
        (
            "看看哪里慢了下来",
            ["点「开始」，离开设置去玩。", "回到这里，拖动图表逐秒查看。"],
        )
    };
    label(p, center, y - 32. * u, a.w, 21. * u, lead, BRASS, 1.);
    for (i, t) in hints.iter().enumerate() {
        label(
            p,
            center,
            y + 6. * u + 24. * u * i as f32,
            a.w - 12. * u,
            15. * u,
            t,
            IVORY,
            0.93,
        )
    }
    if a.wide() {
        label(
            p,
            center,
            y + 75. * u,
            a.w,
            13. * u,
            "保留最近 30 分钟的完整秒",
            BLUE,
            0.92,
        );
        label(
            p,
            center,
            y + 96. * u,
            a.w,
            13. * u,
            "设置、手册和后台时间不计入",
            IVORY,
            0.77,
        )
    }
}
