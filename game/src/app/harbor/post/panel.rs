//! A spacetime diagram under the orbital view: horizontal position is
//! emission time, height is arrival time, the white line is the telescope.
use super::super::{
    chart::{ICE, SIGNALS},
    draw::{label, rule},
};
use super::{Act, Axis, Layout, Mailbox, Task};
use crate::{
    app::{
        pen::*,
        touch::{Key, id, nth},
    },
    postlight::Post,
};

const NAMES: [&str; 3] = ["甲", "乙", "丙"];
const TEAL: [f32; 3] = SIGNALS[0];

pub(super) fn plot_area(l: &mut Layout) -> Option<[f32; 4]> {
    let [x, y, w, h] = l.field;
    if h < 182. * l.u {
        return None;
    }
    let size = (h * 0.235).clamp(48. * l.u, 85. * l.u);
    let width = (w - 34. * l.u).min(465. * l.u);
    l.field[3] -= size + 6. * l.u;
    Some([x + (w - width) * 0.5, y + h - size, width, size])
}

fn graph(p: &mut Pen, post: &Post, area: [f32; 4]) -> Option<Act> {
    let [x, y, w, h] = area;
    let u = p.u;
    let end = post.path.last()?.t;
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for &t in &post.curve {
        low = low.min(t);
        high = high.max(t);
    }
    let pad = 0.09 * (high - low).max(1.);
    low -= pad;
    high += pad;
    let a = x + 53. * u;
    let b = x + w - 6. * u;
    let at = |time: f64| a + ((time - post.start) / (end - post.start)) as f32 * (b - a);
    let level = |time: f64| y + h * (1. - ((time - low) / (high - low)) as f32);
    p.ui.rect(
        x - 6. * u,
        y - 3. * u,
        w + 12. * u,
        h + 6. * u,
        6. * u,
        of(INK, 0.77),
    );
    for k in 0..=4 {
        let xx = a + (b - a) * k as f32 * 0.25;
        p.ui.line(xx, y, xx, y + h, 1., of(ICE, 0.11));
    }
    for k in 0..=2 {
        let yy = y + h * k as f32 * 0.5;
        p.ui.line(a, yy, b, yy, 1., of(ICE, 0.16));
    }
    let m = x + 21. * u;
    label(
        p,
        [m, y + 8. * u],
        46. * u,
        11.7 * u,
        "收信 ↑",
        of(BRASS, 0.95),
    );
    label(
        p,
        [m, y + h - 8. * u],
        46. * u,
        11.7 * u,
        "发信 →",
        of(IVORY, 0.86),
    );
    label(
        p,
        [m, y + h * 0.5],
        46. * u,
        12.1 * u,
        &format!("{:.1}", post.focus),
        of(ICE, 1.),
    );
    for (i, v) in post.curve.windows(2).enumerate() {
        let x1 = at(post.path[i].t);
        let x2 = at(post.path[i + 1].t);
        let col = if v[1] < v[0] { SIGNALS[2] } else { ICE };
        p.ui.line(x1, level(v[0]), x2, level(v[1]), 1.47 * u, of(col, 0.76));
    }
    for (l, color) in post.letters.iter().zip(SIGNALS) {
        let x = at(l.send.t);
        let y = level(l.receive.t);
        p.ui.glow(x, y, 12. * u, of(color, 0.51));
        p.ui.disc(x, y, 3.3 * u, of(color, 1.));
    }
    let scan = level(post.focus);
    if (y..=y + h).contains(&scan) {
        p.ui.line(a, scan, b, scan, 0.94 * u, of(IVORY, 0.86));
        for (i, e) in post.images.iter().enumerate() {
            let x = at(e.first.t);
            p.ui.ring(
                x,
                scan,
                5.7 * u,
                1.25 * u,
                of(if i == post.selected { BRASS } else { IVORY }, 1.),
            );
            if e.last.t > e.first.t {
                p.ui.line(x, scan, at(e.last.t), scan, 2.8 * u, of(TEAL, 0.95));
            }
        }
    }
    if !post.playing {
        let drag = p.press(id("post-scan"), x, y, w, h);
        if drag.down || drag.clicked {
            let f = ((drag.at[1] - y) / h).clamp(0., 1.);
            return Some(Act::Focus(high - f64::from(f) * (high - low)));
        }
    }
    None
}
impl Mailbox {
    fn header(&self, p: &mut Pen, l: &Layout) -> Option<Act> {
        let [f, _, w, _] = l.field;
        let u = p.u;
        let y = l.top + 25. * u;
        let mut action = None;
        if l.wide {
            p.ui.rect(
                l.x - 13. * u,
                0.,
                p.w - l.x + 13. * u,
                p.h,
                0.,
                of(INK, 0.94),
            );
            p.ui.line(l.x - 13. * u, 0., l.x - 13. * u, p.h, 1., of(ICE, 0.26));
        } else {
            p.ui.grad(
                0.,
                l.y - 30. * u,
                p.w,
                33. * u,
                0.,
                of(INK, 0.),
                of(INK, 0.95),
            );
            p.ui.rect(0., l.y + 3. * u, p.w, p.h - l.y, 0., of(INK, 0.95));
        }
        p.ui.grad(
            0.,
            0.,
            f + w,
            l.top + 84. * u,
            0.,
            of(INK, 0.92),
            of(INK, 0.),
        );
        if p.orb(id("post-back"), f + 26. * u, y, 17. * u, Icon::Back, 0.)
            .clicked
            || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            return Some(Act::Back);
        }
        if p.sign(id("post-guide"), f + 68. * u, y, 15.5 * u, "?", 0.)
            .clicked
        {
            action = Some(Act::Guide);
        }
        label(
            p,
            [f + w * 0.5, y],
            w - 178. * u,
            17. * u,
            "光行时邮局",
            of(IVORY, 1.),
        );
        if p.orb(id("post-eye"), f + w - 26. * u, y, 16. * u, Icon::Eye, 0.)
            .clicked
        {
            action = Some(Act::Eye);
        }
        if self.p.flight.sky.course == 2
            && p.sign(
                id("post-w"),
                f + w - 68. * u,
                y,
                15.5 * u,
                "W",
                if self.lens.fourth.abs() > 0.05 {
                    1.
                } else {
                    0.
                },
            )
            .clicked
        {
            action = Some(Act::Project)
        }
        let [x, y, w] = l.strip;
        if !self.p.playing {
            let s = w * 0.25;
            for (k, task) in Task::ALL.into_iter().enumerate() {
                let active = task == self.p.task;
                let a = x + s * k as f32;
                if p.pill(
                    nth(id("post-task"), k),
                    a + 2. * u,
                    y,
                    s - 4. * u,
                    34. * u,
                    task.name(),
                    active,
                ) && !active
                {
                    action = Some(Act::Choose(task));
                }
                if self.passed & (1 << k) != 0 {
                    p.ui.disc(a + s * 0.5, y + 29. * u, 1.7 * u, of(TEAL, 1.));
                }
            }
        } else {
            label(
                p,
                [x + 0.5 * w, y + 17. * u],
                w,
                15. * u,
                &format!(
                    "{}   ·   {}   ·   已收 {}/{}",
                    self.p.task.name(),
                    if self.paused { "暂停" } else { "传输中" },
                    self.p.received.len(),
                    self.p.letters.len()
                ),
                of(ICE, 1.),
            );
        }
        action
    }
    fn receipts(&self, p: &mut Pen, l: &Layout) -> Option<Act> {
        let mut action = None;
        let post = &self.p;
        let u = p.u;
        let (x, y, w) = (l.x, l.y, l.w);
        let c = x + w * 0.5;
        let span = w / post.letters.len() as f32;
        let ready = post.reachable();
        let tone = if ready { TEAL } else { BRASS };
        for (i, letter) in post.letters.iter().enumerate() {
            let col = SIGNALS[i];
            let name = NAMES[i];
            let message = if !post.playing || post.received.contains(&i) {
                format!("{name} {:.0} → {:.2}", letter.send.t, letter.receive.t)
            } else if post.now < letter.send.t {
                format!("{name}  {:.0} 拍发出", letter.send.t)
            } else {
                let ratio = (post.now - letter.send.t) / (letter.receive.t - letter.send.t);
                format!("{name}  在途 {:.0}%", (100. * ratio).floor())
            };
            let a = x + i as f32 * span;
            if post.finished() {
                let lit = post
                    .selected_event()
                    .is_some_and(|e| (e.t - letter.send.t).abs() < 1e-7);
                let button = p.press(
                    nth(id("post-letter"), i),
                    a + 2. * u,
                    y - 9. * u,
                    span - 4. * u,
                    31. * u,
                );
                if button.clicked {
                    action = Some(Act::Read(i));
                }
                p.ui.rect(
                    a + 2. * u,
                    y - 8. * u,
                    span - 4. * u,
                    27. * u,
                    5. * u,
                    of(col, if lit || button.down { 0.22 } else { 0.074 }),
                );
            }
            let t = if post.playing {
                ((post.now - letter.send.t) / (letter.receive.t - letter.send.t)).clamp(0., 1.)
                    as f32
            } else {
                1.
            };
            label(
                p,
                [a + span * 0.5, y + 5. * u],
                span - 6. * u,
                13.2 * u,
                &message,
                of(col, 1.),
            );
            p.ui.line(
                a + 3. * u,
                y + 19. * u,
                a + span - 3. * u,
                y + 19. * u,
                0.9,
                of(col, 0.22),
            );
            p.ui.line(
                a + 3. * u,
                y + 19. * u,
                a + 3. * u + (span - 6. * u) * t,
                y + 19. * u,
                1.6 * u,
                of(col, 0.76),
            );
        }
        let spread = post.spread();
        let goal = match post.task {
            Task::Reverse => format!(
                "让乙早到 10 拍以上   ·   乙{} {:.2} 拍",
                if post.lag() < 0. { "早" } else { "晚" },
                post.lag().abs()
            ),
            Task::Duet => format!("双影相差至多 1.25 拍   ·   差 {spread:.2} 拍"),
            Task::Trio => format!("三影相差至多 1 拍   ·   差 {spread:.2} 拍"),
            Task::Free => format!(
                "{} · {} 拍过门   ·   相差 {spread:.2} 拍",
                post.flight.sky.title(),
                post.start
            ),
        };
        let line = if self.warn > 0. {
            "无法读取这条历史，请检查航图".into()
        } else if post.playing {
            format!(
                "信号 {:.2} AU/年   ·   方位 {}°   ·   W {:+.1}",
                post.dials.per_year(),
                post.dials.degrees(),
                post.dials.fourth()
            )
        } else if post.finished() {
            let order = post
                .received
                .iter()
                .map(|&i| NAMES[i])
                .collect::<Vec<_>>()
                .join(" → ");
            let result = if post.solved {
                "送达目标"
            } else if post.task == Task::Free {
                "收到来信"
            } else {
                "未达目标"
            };
            format!("{result}  ·  {order}  ·  相差 {spread:.2} 拍")
        } else {
            goal
        };
        label(
            p,
            [c, y + 38. * u],
            w,
            14. * u,
            &line,
            of(if self.warn > 0. { RED } else { tone }, 1.),
        );
        action
    }
    fn tune(&self, p: &mut Pen, l: &Layout) -> Option<Act> {
        let u = p.u;
        let (x, y, w) = (l.x, l.y, l.w);
        let c = x + w * 0.5;
        let mut action = None;
        let axes = self.p.axes();
        let axis = self.axis();
        let d = self.p.dials;
        let row = y + 58. * u;
        if axes.len() > 1 {
            let names: Vec<_> = axes
                .iter()
                .map(|a| match a {
                    Axis::Speed => "信号速度",
                    Axis::Bearing => "站点方位",
                    Axis::Fourth => "站点 W",
                })
                .collect();
            if let Some(i) = p.choice(id("post-axis"), x, row, w, 34. * u, &names, self.knob) {
                action = Some(Act::Axis(i));
            }
        } else {
            let info = if axis == Axis::Speed {
                "冰星会追上自己的信，试着放慢信号"
            } else {
                "沿金色轨道移动收信站，让两封信同刻抵达"
            };
            label(p, [c, row + 17. * u], w, 13.4 * u, info, of(IVORY, 0.93));
        }
        let read = match axis {
            Axis::Speed => format!("信号速度  {:.2} AU/年   ·   每格 0.25", d.per_year()),
            Axis::Bearing => format!("收信站方位  {}°   ·   每格 5°", d.degrees()),
            Axis::Fourth => format!("收信站 W  {:+.1} AU   ·   每格 0.1", d.fourth()),
        };
        label(p, [c, y + 107. * u], w, 13.5 * u, &read, of(ICE, 1.));
        let (lo, hi) = axis.bounds();
        if let Some(v) = rule(
            p,
            "post-rule",
            [x, y + 134. * u, w, u],
            (lo, hi, d.read(axis)),
            ICE,
        ) {
            action = Some(Act::Set(v));
        }
        let bottom = y + 163. * u;
        let half = (w - 8. * u) * 0.5;
        if self.p.task != Task::Free {
            if p.pill(
                id("post-hint"),
                x,
                bottom,
                half,
                36. * u,
                if self.hint { "收起提示" } else { "提示" },
                false,
            ) {
                action = Some(Act::Hint);
            }
        } else if p.pill(
            id("post-tune-help"),
            x,
            bottom,
            half,
            36. * u,
            "读图方法",
            false,
        ) {
            action = Some(Act::Guide);
        }
        if p.pill(
            id("post-launch"),
            x + w - half,
            bottom,
            half,
            36. * u,
            "发信",
            true,
        ) || p.touch.struck(Key::Space)
            || p.touch.struck(Key::Enter)
        {
            action = Some(Act::Launch);
        }
        action
    }
}
impl Mailbox {
    fn playing(&self, p: &mut Pen, l: &Layout) -> Option<Act> {
        let u = p.u;
        let post = &self.p;
        let (x, y, w) = (l.x, l.y, l.w);
        let c = x + w * 0.5;
        let spent = (post.now - post.start) / (post.end - post.start);
        let mut action = None;
        let t = if post.now <= crate::harbor::LENGTH as f64 {
            format!("第 {:.1} 拍  ·  冰星沿白环前进", post.now)
        } else {
            format!("第 {:.1} 拍  ·  轨迹记录已结束，信号仍在传播", post.now)
        };
        label(p, [c, y + 69. * u], w, 14.2 * u, &t, of(IVORY, 0.97));
        let yy = y + 91. * u;
        let end = x + w * spent as f32;
        p.ui.line(x, yy, x + w, yy, 1.3 * u, of(IVORY, 0.25));
        p.ui.line(x, yy, end, yy, 1.3 * u, of(ICE, 0.85));
        for (letter, tint) in post.letters.iter().zip(SIGNALS) {
            let fraction = (letter.receive.t - post.start) / (post.end - post.start);
            let xx = x + w * fraction as f32;
            p.ui.line(xx, yy - 6. * u, xx, yy + 6. * u, 1.5 * u, of(tint, 0.85));
        }
        p.ui.glow(end, yy, 14. * u, of(ICE, 0.61));
        p.ui.disc(end, yy, 3.5 * u, of(ICE, 0.97));
        let n = post.received.len();
        let order = post
            .received
            .iter()
            .map(|&i| NAMES[i])
            .collect::<Vec<_>>()
            .join(" → ");
        let text = if n == 0 {
            "等待第一封信".into()
        } else {
            format!("已收  {order}")
        };
        label(p, [c, y + 119. * u], w, 16. * u, &text, of(BRASS, 1.));
        label(
            p,
            [c, y + 142. * u],
            w,
            12.5 * u,
            "短响是发信，钟声是抵达",
            of(IVORY, 0.8),
        );
        let row = y + 163. * u;
        let step = (w + 6. * u) / 3.;
        let pause = if self.paused { "继续" } else { "暂停" };
        if p.pill(
            id("post-pause"),
            x,
            row,
            step - 6. * u,
            36. * u,
            pause,
            true,
        ) || p.touch.struck(Key::Space)
        {
            action = Some(Act::Pause);
        }
        if p.pill(
            id("post-rate"),
            x + step,
            row,
            step - 6. * u,
            36. * u,
            if self.slow { "慢速" } else { "常速" },
            false,
        ) {
            action = Some(Act::Slow);
        }
        if p.pill(
            id("post-edit"),
            x + step * 2.,
            row,
            step - 6. * u,
            36. * u,
            "重调",
            false,
        ) {
            action = Some(Act::Retune);
        }
        action
    }
    fn review(&self, p: &mut Pen, l: &Layout) -> Option<Act> {
        let u = p.u;
        let post = &self.p;
        let (x, y, w) = (l.x, l.y, l.w);
        let c = x + w * 0.5;
        let m = post.mean();
        let mut action = None;
        let n = post.images.len();
        if n > 0 {
            // A recorded path with further folds still allows every image to
            // be chosen. The controls scroll as a group around the selection.
            let count = n.min(4);
            let first = post.selected.saturating_sub(1).min(n - count);
            let step = (w + 5. * u) / count as f32;
            for k in 0..count {
                let i = first + k;
                let t = post.images[i].first.t;
                let name = if n <= 2 {
                    format!("像 {}  ·  第 {:.2} 拍", i + 1, t)
                } else {
                    format!("{} · {:.2}", i + 1, t)
                };
                if p.pill(
                    nth(id("post-image"), i),
                    x + step * k as f32,
                    y + 56. * u,
                    step - 5. * u,
                    34. * u,
                    &name,
                    i == post.selected,
                ) {
                    action = Some(Act::Image(i));
                }
            }
        } else {
            label(
                p,
                [c, y + 73. * u],
                w,
                14. * u,
                "此刻无像，点「合焦」或拖动时钟",
                of(IVORY, 0.91),
            );
        }
        // Absolute scrub across the entire record. The two side buttons
        // preserve sub-tick precision even on the shortest screens.
        let a = x + 47. * u;
        let b = x + w - 47. * u;
        let yy = y + 130. * u;
        let time = |t: f64| a + ((t - post.start) / (post.end - post.start)) as f32 * (b - a);
        let label_text = post.selected_event().map_or_else(
            || format!("观测  {:.2} 拍", post.focus),
            |e| {
                format!(
                    "观测  {:.2}  ·  早 {:.2} 拍发出  ·  ±0.25",
                    post.focus,
                    post.focus - e.t
                )
            },
        );
        label(p, [c, y + 104. * u], w, 12.8 * u, &label_text, of(ICE, 1.));
        let touch = p.press(
            id("post-time"),
            a - 4. * u,
            yy - 16. * u,
            b - a + 8. * u,
            32. * u,
        );
        for i in 0..=50 {
            let height = if i % 5 == 0 { 6. } else { 3. } * u;
            let v = a + (b - a) * i as f32 * 0.02;
            p.ui.line(v, yy - height, v, yy + height, 0.9, of(IVORY, 0.46));
        }
        let v = time(post.focus);
        let aim = time(m);
        p.ui.line(aim, yy - 9. * u, aim, yy + 9. * u, 2. * u, of(BRASS, 0.94));
        p.ui.ring(v, yy, 8.5 * u, 1.2 * u, of(ICE, 1.));
        p.ui.disc(v, yy, 3.5 * u, of(ICE, 0.98));
        if touch.down || touch.clicked {
            let pos = ((touch.at[0] - a) / (b - a)).clamp(0., 1.);
            action = Some(Act::Focus(
                post.start + f64::from(pos) * (post.end - post.start),
            ))
        }
        if p.orb(id("post-minus"), x + 19. * u, yy, 16. * u, Icon::Minus, 0.)
            .clicked
            || p.touch.struck(Key::Left)
        {
            action = Some(Act::Focus(post.focus - 0.25))
        }
        if p.orb(
            id("post-plus"),
            x + w - 19. * u,
            yy,
            16. * u,
            Icon::Plus,
            0.,
        )
        .clicked
            || p.touch.struck(Key::Right)
        {
            action = Some(Act::Focus(post.focus + 0.25))
        }
        let row = y + 163. * u;
        let s = (w + 5. * u) * 0.22;
        let mut small = |key: &str, place: f32, name: &str| {
            p.pill(
                id(key),
                x + place * s,
                row,
                s - 5. * u,
                36. * u,
                name,
                false,
            )
        };
        if small("post-edit", 0., "重调") {
            action = Some(Act::Retune);
        }
        if small("post-center", 1., "合焦") {
            action = Some(Act::Focus(m));
        }
        if post.solved {
            if small(
                "post-next",
                2.,
                if post.task == Task::Trio {
                    "自选"
                } else {
                    "下一封"
                },
            ) {
                action = Some(Act::Choose(Task::ALL[post.task as usize + 1]));
            }
        } else if small("post-replay", 2., "重发") {
            action = Some(Act::Launch);
        }
        let a = x + s * 3.;
        if let Some(e) = post.selected_event() {
            let name = format!("去第 {} 拍", (e.t + 1e-9).floor() as u16);
            if p.pill(id("post-visit"), a, row, x + w - a, 36. * u, &name, true) {
                action = Some(Act::Visit);
            }
        } else {
            label(
                p,
                [(x + w + a) * 0.5, row + 18. * u],
                x + w - a,
                13.6 * u,
                "等待成像",
                of(IVORY, 0.7),
            );
        }
        action
    }
    fn summary(&self, p: &mut Pen, l: &Layout) {
        let [x, _, w, _] = l.field;
        let y = if l.wide {
            p.h - p.safe[3] - 17. * l.u
        } else {
            l.y - 17. * l.u
        };
        let post = &self.p;
        let n = post.images.len();
        let mut text = format!("观测 {:.2} 拍   ·   {n} 个像", post.focus);
        if self.hint {
            text = match post.hint() {
                Some((Axis::Speed, _)) => "把信号速度调到 4.00 AU/年".into(),
                Some((Axis::Bearing, t)) => format!("把收信站移到 {}°", t * 5),
                Some((Axis::Fourth, _)) => "方位保持 160°，把站点 W 调到 +0.5 AU".into(),
                _ => text,
            };
        } else if !post.playing && !post.finished() {
            text.push_str(if post.reachable() {
                "   ·   预报达标，发信试试"
            } else {
                "   ·   预报"
            });
        } else if post.finished() && n > 0 {
            text.push_str("   ·   点信或选像回到过去");
        }
        label(
            p,
            [x + 0.5 * w, y],
            w - 17. * l.u,
            13.3 * l.u,
            &text,
            of(if self.hint { BRASS } else { ICE }, 1.),
        );
    }
    pub(super) fn controls(&self, p: &mut Pen, l: &Layout, plot: Option<[f32; 4]>) -> Option<Act> {
        p.u = l.u;
        let header = self.header(p, l);
        let scan = plot.and_then(|r| graph(p, &self.p, r));
        self.summary(p, l);
        let read = self.receipts(p, l);
        let control = if self.p.playing {
            self.playing(p, l)
        } else if self.p.finished() {
            self.review(p, l)
        } else {
            self.tune(p, l)
        };
        header.or(control).or(scan).or(read)
    }
    pub(super) fn instructions(&self, p: &mut Pen) -> Option<Act> {
        p.dim(id("post-veil"), 0.93);
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let u = p.u.min(w / 329.).min(h / 328.);
        p.u = u;
        let width = (w - 26. * u).min(454. * u);
        let y = t + (h - 320. * u) * 0.5;
        let c = l + w * 0.5;
        label(
            p,
            [c, y + 20. * u],
            width,
            19. * u,
            "光行时邮局",
            of(BRASS, 1.),
        );
        for (i, s) in [
            "冰星出门后，每拍留下位置，也沿途发信。",
            "信号在慢介质里传播，冰星能跑在信的前面。",
            "金色菱形是收信站，白环是当时的冰星。",
            "彩环是波面切过站点所在平面留下的圆。",
            "图上横看发信、纵看收信，紫线表示逆序。",
            "上下拖图移动观测时刻，交点就是可见的像。",
            "试发后会自动合焦到各封信的平均到达时刻。",
            "选像进入沙盒，可回到发光前最近的整拍。",
            "「自选」用进入邮局时的渡星航路，不计分。",
        ]
        .iter()
        .enumerate()
        {
            label(
                p,
                [c, y + (52. + i as f32 * 24.7) * u],
                width,
                14.2 * u,
                s,
                of(
                    if i == 1 || i == 5 || i == 7 {
                        ICE
                    } else {
                        IVORY
                    },
                    0.97,
                ),
            );
        }
        if p.pill(
            id("post-close"),
            c - 91. * u,
            y + 274. * u,
            182. * u,
            36. * u,
            "返回观测",
            true,
        ) || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            Some(Act::Guide)
        } else {
            None
        }
    }
}
