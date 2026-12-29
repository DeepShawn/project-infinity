use super::{Act, Port, Setting, Task, interval};
use crate::app::{
    panel::Area,
    pen::*,
    touch::{id, nth},
};
use inf_physics::returning::History;

pub(super) const PEARL: [f32; 3] = [0.95, 0.96, 0.99];
pub(super) const BLUE: [f32; 3] = [0.38, 0.83, 1.];
pub(super) const GOLD: [f32; 3] = [1., 0.72, 0.33];
pub(super) const ROSE: [f32; 3] = [1., 0.49, 0.44];
pub(super) const SKY: [f32; 3] = [0.66, 0.74, 0.88];
pub(super) const JADE: [f32; 3] = [0.39, 0.97, 0.78];
fn name(h: History) -> &'static str {
    if h.event.is_some() {
        "自碰"
    } else if h.trip.is_some() {
        "直穿"
    } else {
        "直行"
    }
}
fn clue(m: Task) -> &'static str {
    match m {
        Task::Direct => "直穿门 · 落在 165° ±4°",
        Task::Twin => "同一门位 · 点亮 164° 和 -164°，各 ±4°",
        Task::Early => "先抵达，后入门 · -45° ±5°",
        Task::Miss => "三种结局 · 0° ±5° / -49° ±6° / -114° ±6°",
        Task::North => "北斗三星 · -151° ±4° / 90° ±5° / 70° ±5°",
        Task::Chord => "162° ±5° / -57° ±7° / -92° ±7° · 自碰两路差 < 0.1 秒",
        Task::Free => "同一次发射 · 轻点外圈落点，切换历史",
    }
}
impl Port {
    pub(super) fn draw(&mut self, p: &mut Pen, calm: bool) -> Act {
        let [l, top, right, bottom] = p.safe;
        let (w, h) = (p.w - l - right, p.h - top - bottom);
        let wide = w > 1.21 * h && w > 476.;
        let u =
            p.u.min(w / if wide { 534. } else { 320. })
                .min(h / if wide { 330. } else { 594. });
        p.u = u;
        p.ui.grad(
            0.,
            0.,
            p.w,
            p.h,
            0.,
            [0.054, 0.062, 0.124, 1.],
            [0.011, 0.018, 0.044, 1.],
        );
        let mut seed = 102407_u32;
        for _ in 0..176 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let x = p.w * (seed & 65535) as f32 / 65536.;
            let y = p.h * (seed >> 16) as f32 / 65536.;
            p.ui.disc(
                x,
                y,
                (0.36 + ((seed >> 18) & 7) as f32 * 0.097) * u,
                of(SKY, 0.08 + (seed % 19) as f32 * 0.016),
            );
        }
        if self.guide {
            return self.manual(p, Area::new(l, top, w, h), u);
        }
        let mut a = Act::None;
        let gap = 7. * u;
        let sw = if wide {
            (w * 0.548).min(492. * u)
        } else {
            (w - 2. * gap).min(478. * u)
        };
        let desk_height = if wide {
            (h - 2. * gap).min(375. * u)
        } else {
            ((h - 88. * u) * 0.40).clamp(267. * u, 330. * u)
        };
        let left = if wide { w - sw - 2. * gap } else { w };
        let head = Area::new(l, top, left, 44. * u);
        if p.orb(
            id("rift-back"),
            l + 23. * u,
            top + 22. * u,
            16.5 * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            a = Act::Back
        }
        head.slice(42. * u, left - 106. * u).say(
            p,
            &format!("先到的我  ·  {} / 6", self.d.page().count()),
            18.0 * u,
            PEARL,
        );
        if head
            .slice(left - 63. * u, 58. * u)
            .button(p, id("rift-guide"), "手册", GOLD, false, u)
        {
            a = Act::Guide
        }
        let (face, tabs, body) = if wide {
            let panel = Area::new(
                l + w - gap - sw,
                top + 0.5 * (h - desk_height),
                sw,
                desk_height,
            );
            let tabs = panel.row(0., 43. * u);
            (
                Area::new(l + gap, top + 46. * u, left - gap, h - 51. * u),
                tabs,
                panel.row(43. * u, desk_height - 43. * u),
            )
        } else {
            let tabs = Area::new(l + (w - sw) * 0.5, top + 44. * u, sw, 43. * u);
            let panel = Area::new(tabs.x, top + h - gap - desk_height, sw, desk_height);
            (
                Area::new(
                    l + gap,
                    top + 90. * u,
                    w - 2. * gap,
                    panel.y - top - 94. * u,
                ),
                tabs,
                panel,
            )
        };
        for (i, m) in Task::ALL.into_iter().enumerate() {
            let cell = tabs.cell(i, 7);
            let ink = if self.d.page().seal(m).is_some() {
                JADE
            } else if m == self.d.task() {
                GOLD
            } else {
                SKY
            };
            if cell.button(
                p,
                nth(id("rift-task"), i),
                m.title(),
                ink,
                m == self.d.task(),
                u,
            ) {
                a = Act::Task(m)
            }
        }
        self.face(p, face, u, calm, &mut a);
        let step = body.h / 6.25;
        self.message_row(p, body.row(0., 1.25 * step), u);
        let solutions = body.row(1.25 * step, step);
        for (i, h) in self.d.all().iter().copied().enumerate() {
            let b = solutions.cell(i, self.d.all().len());
            let s = self.d.task().signal(self.d.all(), i);
            let lit = s.is_some_and(|n| self.d.seen() & (1 << n) != 0);
            let ink = if lit {
                JADE
            } else if self.d.rank() == i {
                PEARL
            } else {
                SKY
            };
            let text = format!("{} {:+.1}°", name(h), h.angle());
            if b.button(
                p,
                nth(id("rift-path"), i),
                &text,
                ink,
                self.d.rank() == i,
                u,
            ) {
                a = Act::Choose(i)
            }
            if lit {
                p.ui.disc(b.x + 7. * u, b.y + 8. * u, 2.7 * u, of(JADE, 1.))
            }
        }
        self.scale(p, body.row(2.25 * step, step), u, false, &mut a);
        self.scale(p, body.row(3.25 * step, step), u, true, &mut a);
        self.clock(p, body.row(4.25 * step, step), u, &mut a);
        let row = body.row(5.25 * step, step);
        let task = self.d.task();
        if task == Task::Free {
            if row.button(p, id("rift-restart"), "从第一关开始", GOLD, false, u) {
                a = Act::Task(Task::Direct)
            }
        } else {
            let w = row.w * 0.265;
            if row.slice(0., w).button(
                p,
                id("rift-recall"),
                "回看",
                SKY,
                self.d.page().seal(task).is_some(),
                u,
            ) {
                a = Act::Recall
            }
            if row.slice(w, w).button(
                p,
                id("rift-hint"),
                if self.hint.is_some() {
                    "收起"
                } else {
                    "提示"
                },
                GOLD,
                self.hint.is_some(),
                u,
            ) {
                a = Act::Hint
            }
            let text = if self.d.done() {
                format!("下一关 · {}", task.next().title())
            } else {
                format!(
                    "收录  {} / {}",
                    self.d.seen().count_ones(),
                    task.targets().len()
                )
            };
            let lit = self.d.done()
                || self.d.time() >= self.d.selected().duration() && self.d.target().is_some();
            if row
                .slice(2. * w, row.w - 2. * w)
                .button(p, id("rift-mark"), &text, JADE, lit, u)
            {
                a = Act::Record
            }
        }
        a
    }
    fn message_row(&self, p: &mut Pen, row: Area, u: f32) {
        let d = &self.d;
        let h = d.selected();
        let k = d.setting();
        let t = d.time();
        let title = clue(d.task());
        let win = d.done();
        let half = row.h * 0.5;
        row.row(0., half)
            .say(p, title, 14.9 * u, if win { JADE } else { PEARL });
        let text = if self.pulse > 0. {
            self.message.into()
        } else if let Some(s) = self.hint {
            if k == s {
                "保持这组门位 · 播到终场，逐条收录".into()
            } else {
                format!("试试门高 {:+.3} · 倒送 {:.2} 秒", s.height(), s.delay())
            }
        } else if win {
            "收齐 · 可调回这组门位".into()
        } else if d.task() == Task::Chord
            && let Some(delta) = interval(d.all())
        {
            format!(
                "抵达 {:.3} 秒 · 自碰两路差 {:.4} 秒",
                h.final_run.stop, delta
            )
        } else if t == 0. && d.task() == Task::Direct {
            "上拖双门 · 让白圈落在红弧，播完再收录".into()
        } else if let Some(g) = h.trip {
            let step = if t >= h.duration() {
                "闭合"
            } else if t >= h.final_run.stop {
                "先抵达"
            } else if t >= g.entry {
                "已入门"
            } else if h.event.is_some_and(|e| e.impact <= t) {
                "已自碰"
            } else if t >= g.exit {
                "已出门"
            } else {
                "待发"
            };
            format!(
                "{step} · 入门 {:.3} 秒 · 抵达 {:.3} 秒",
                g.entry, h.final_run.stop
            )
        } else {
            "直线未穿门 · 抵达 30.000 秒".into()
        };
        row.row(half, half).say(
            p,
            &text,
            13.7 * u,
            if self.hint.is_some() { GOLD } else { SKY },
        );
    }
    fn scale(&self, p: &mut Pen, row: Area, u: f32, delay: bool, a: &mut Act) {
        let k = self.d.setting();
        let (name, max, index, col, value) = if delay {
            (
                "rift-delay",
                48,
                k.ticks() - 32,
                BLUE,
                format!("{:.2}", k.delay()),
            )
        } else {
            (
                "rift-level",
                84,
                (k.level() + 42) as u8,
                GOLD,
                format!("{:+.3}", k.height()),
            )
        };
        let legend = 62. * u;
        let cap = 43. * u;
        let [_, y] = row.center();
        row.slice(0., legend).row(0., row.h * 0.44).say(
            p,
            if delay { "倒送 / 秒" } else { "门高" },
            11.98 * u,
            SKY,
        );
        row.slice(0., legend)
            .row(row.h * 0.44, row.h * 0.56)
            .say(p, &value, 16.4 * u, col);
        for i in 0..2 {
            let part = row.slice(if i == 0 { legend } else { row.w - cap }, cap);
            let [x, y] = part.center();
            let q = p.press(nth(id(name), i), part.x, part.y, part.w, part.h);
            p.ui.ring(
                x,
                y,
                15.6 * u,
                1.2 * u,
                of(col, if q.down { 1. } else { 0.43 }),
            );
            p.icon(
                if i == 0 { Icon::Minus } else { Icon::Plus },
                x,
                y,
                8.9 * u,
                of(col, 0.97),
            );
            if q.clicked {
                let delta = if i == 0 { -1 } else { 1 };
                *a = if delay {
                    self.nudge(0, delta)
                } else {
                    self.nudge(delta, 0)
                }
            }
        }
        let b = row.slice(legend + cap, row.w - legend - 2. * cap);
        let at = |i: u8| b.x + 7. * u + (b.w - 14. * u) * f32::from(i) / f32::from(max);
        let n = if b.w < 212. * u { 2 } else { 1 };
        for i in (0..=max).step_by(n) {
            let h = if i % if delay { 8 } else { 14 } == 0 {
                7. * u
            } else {
                3.15 * u
            };
            let x = at(i);
            p.ui.line(
                x,
                y - h,
                x,
                y + h,
                0.84 * u,
                of(col, if i <= index { 0.56 } else { 0.26 }),
            )
        }
        if let Some(s) = self.hint {
            let q = at(if delay {
                s.ticks() - 32
            } else {
                (s.level() + 42) as u8
            });
            p.ui.line(q, y - 12. * u, q, y + 12. * u, 1.86 * u, of(JADE, 0.96));
            p.ui.disc(q, y - 12. * u, 2.8 * u, of(JADE, 1.));
        }
        p.ui.line(at(0), y, at(index), y, 1.47 * u, of(col, 0.86));
        p.ui.disc(at(index), y, 4.2 * u, of(col, 0.93));
        p.ui.ring(at(index), y, 6.65 * u, 1.3 * u, of(col, 1.));
        let r = p.press(id(name), b.x, b.y, b.w, b.h);
        if r.down || r.by != [0., 0.] || r.clicked {
            let i = (((r.at[0] - at(0)) / (at(max) - at(0))).clamp(0., 1.) * f32::from(max)).round()
                as u8;
            let s = if delay {
                Setting::new(k.level(), i + 32)
            } else {
                Setting::new(i as i8 - 42, k.ticks())
            };
            if let Some(s) = s {
                *a = Act::Shift(s)
            }
        }
    }
    fn clock(&self, p: &mut Pen, row: Area, u: f32, a: &mut Act) {
        let [_, y] = row.center();
        let edge = 44. * u;
        for (i, icon) in [
            Icon::Reset,
            if self.running {
                Icon::Pause
            } else {
                Icon::Play
            },
        ]
        .into_iter()
        .enumerate()
        {
            let key = if i == 0 { "rift-zero" } else { "rift-play" };
            if p.orb(
                id(key),
                row.x + (i as f32 + 0.5) * edge,
                y,
                15.1 * u,
                icon,
                0.,
            )
            .clicked
            {
                *a = if i == 0 { Act::Seek(0.) } else { Act::Play }
            }
        }
        let d = &self.d;
        let h = d.selected();
        let t = d.time();
        let next = h.next(t);
        let end = 76. * u;
        if row.slice(row.w - end, end).button(
            p,
            id("rift-next"),
            if next > 0. { "下一幕" } else { "回起点" },
            BLUE,
            false,
            u,
        ) {
            *a = Act::Seek(next)
        }
        let b = row.slice(2. * edge, row.w - 2. * edge - end);
        let stop = d.horizon();
        let at = |t: f64| b.x + 8. * u + (b.w - 16. * u) * (t / stop) as f32;
        p.ui.line(at(0.), y, at(stop), y, 1.5 * u, of(SKY, 0.35));
        p.ui.line(at(0.), y, at(t), y, 2.53 * u, of(BLUE, 0.93));
        for (i, s) in h.times().into_iter().enumerate() {
            if s == 0. {
                continue;
            }
            let tint = [BLUE, PEARL, GOLD, JADE][i];
            let v = if i == 2 { 1. } else { -1. };
            let x = at(s);
            p.ui.line(
                x,
                y - v * 3. * u,
                x,
                y + v * 8. * u,
                1.35 * u,
                of(tint, 0.79),
            );
            p.ui.disc(x, y + v * 9.8 * u, 2.43 * u, of(tint, 0.99));
        }
        p.ui.disc(at(t), y, 5.16 * u, of(PEARL, 1.));
        p.ui.ring(at(t), y, 7.31 * u, 1.02 * u, of(PEARL, 0.79));
        let q = p.press(id("rift-clock"), b.x, b.y, b.w, b.h);
        if q.down || q.by != [0., 0.] || q.clicked {
            let f = ((q.at[0] - at(0.)) / (at(stop) - at(0.))).clamp(0., 1.);
            *a = Act::Seek(stop * f64::from(f))
        }
    }
    fn manual(&self, p: &mut Pen, view: Area, u: f32) -> Act {
        let [x, y] = view.center();
        let w = (view.w - 32. * u).min(590. * u);
        let step = (view.h / 12.9).min(32. * u);
        let a = Area::new(x - 0.5 * w, y - step * 5.84, w, step);
        a.say(p, "一球 · 两个年龄", 21. * u, GOLD);
        for (i, (text, col)) in [
            ("金球从左出发。穿过金门后，蓝球会提前从蓝门出来。", PEARL),
            ("蓝球就是稍后的你。它可能撞偏过去的自己。", BLUE),
            ("上下拖动圆盘改变门高。倒送每格相差 0.25 秒。", GOLD),
            ("点角度或外圈落点，可在同一时刻切换历史。", PEARL),
            ("虚线指向未来。台时是桌上的钟，球龄是球的钟。", SKY),
            ("拖时间杆回放，点下一幕走到出门、自碰、入门或抵达。", SKY),
            ("抵达可能早于入门。等两件事都发生，再点收录。", GOLD),
            ("同一组设置点亮所有红弧。换门位会清除本轮亮灯。", JADE),
            ("同刻只比较两条自碰路的抵达时间。回看可重放解法。", SKY),
        ]
        .into_iter()
        .enumerate()
        {
            a.row((i as f32 + 1.25) * step, step)
                .say(p, text, 15.6 * u, col)
        }
        let button = a.row(10.57 * step, 44. * u);
        if button.button(p, id("rift-close"), "回到圆盘", PEARL, true, u) {
            return Act::Guide;
        }
        Act::None
    }
}
