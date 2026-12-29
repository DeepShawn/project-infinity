use super::{Act, DURATION, End, Mission, Port, necks};
use crate::app::{
    pen::*,
    touch::{id, nth},
};
use inf_renderer::Align::Center;

pub(super) const PALE: [f32; 3] = [0.86, 0.93, 0.95];
pub(super) const AQUA: [f32; 3] = [0.36, 0.93, 0.88];
pub(super) const GOLD: [f32; 3] = [1., 0.73, 0.41];
pub(super) const ROSE: [f32; 3] = [1., 0.46, 0.35];
pub(super) const SHADE: [f32; 3] = [0.014, 0.033, 0.075];
const QUIET: [f32; 3] = [0.58, 0.71, 0.78];

pub(super) fn label(
    p: &mut Pen,
    x: f32,
    y: f32,
    size: f32,
    text: &str,
    color: [f32; 3],
    opacity: f32,
) {
    p.text(x, y + 0.355 * size, size, text, Center, of(color, opacity));
}
#[derive(Clone, Copy)]
pub(super) struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Area {
    fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn center(self) -> [f32; 2] {
        [self.x + 0.5 * self.w, self.y + 0.5 * self.h]
    }
    fn row(self, d: f32, h: f32) -> Self {
        Self {
            y: self.y + d,
            h,
            ..self
        }
    }
    fn slice(self, d: f32, w: f32) -> Self {
        Self {
            x: self.x + d,
            w,
            ..self
        }
    }
    fn cell(self, i: usize, n: usize) -> Self {
        let step = self.w / n as f32;
        self.slice(step * i as f32, step)
    }
    fn say(self, p: &mut Pen, text: &str, size: f32, col: [f32; 3]) {
        let [x, y] = self.center();
        let scale = ((self.w - 4.) / p.width(text, size).max(1.)).min(1.);
        label(p, x, y, size * scale, text, col, 1.);
    }
    fn button(
        self,
        p: &mut Pen,
        key: u64,
        name: &str,
        ink: [f32; 3],
        active: bool,
        u: f32,
    ) -> bool {
        let r = p.press(key, self.x, self.y, self.w, self.h);
        let c = if r.down {
            0.32
        } else if active {
            0.17
        } else {
            0.042
        };
        let pad = 2.3 * u;
        let x = self.x + pad;
        let y = self.y + 3. * u;
        let w = self.w - 2. * pad;
        let h = self.h - 6. * u;
        p.ui.rect(x, y, w, h, 8. * u, of(ink, c));
        p.ui.stroke(
            x,
            y,
            w,
            h,
            8. * u,
            0.86 * u,
            of(ink, if r.down || active { 0.72 } else { 0.23 }),
        );
        self.slice(5. * u, self.w - 10. * u)
            .say(p, name, 14.5 * u, ink);
        r.clicked
    }
}

impl Port {
    pub(super) fn draw(&self, p: &mut Pen, calm: bool) -> Act {
        let [l, top, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - top - b);
        let landscape = w / h > 1.21 && w > 476.;
        let u =
            p.u.min(w / if landscape { 515. } else { 313. })
                .min(h / if landscape { 324. } else { 527. });
        p.u = u;
        p.ui.grad(
            0.,
            0.,
            p.w,
            p.h,
            0.,
            [0.021, 0.045, 0.085, 1.],
            [0.007, 0.014, 0.034, 1.],
        );
        let mut seed = 7099_u32;
        for _ in 0..148 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let x = p.w * (seed & 65535) as f32 / 65536.;
            let y = p.h * (seed >> 16) as f32 / 65536.;
            p.ui.disc(
                x,
                y,
                (0.47 + ((seed >> 19) & 3) as f32 * 0.114) * u,
                of(PALE, 0.11 + (seed % 17) as f32 * 0.019),
            );
        }
        if self.guide {
            return self.guide(p, Area::new(l, top, w, h), u);
        }
        let mut act = Act::None;
        let head = Area::new(l, top, w, 44. * u);
        let avail = h - 51. * u;
        let desk_w = if landscape {
            (w * 0.54).min(465. * u)
        } else {
            (w - 19. * u).min(466. * u)
        };
        let panel_h = if landscape {
            avail.min(333. * u)
        } else {
            (avail * 0.44).clamp(265. * u, 333. * u)
        };
        let mid = top + 44. * u;
        let gap = 6. * u;
        let (plot, board) = if landscape {
            (
                Area::new(l + gap, mid, w - desk_w - 4. * gap, avail),
                Area::new(
                    l + w - desk_w - 2. * gap,
                    mid + (avail - panel_h) * 0.5,
                    desk_w,
                    panel_h,
                ),
            )
        } else {
            (
                Area::new(l + gap, mid, w - 2. * gap, avail - panel_h - gap),
                Area::new(
                    l + 0.5 * (w - desk_w),
                    mid + avail - panel_h,
                    desk_w,
                    panel_h,
                ),
            )
        };
        if p.orb(
            id("burn-back"),
            l + 26. * u,
            top + 22. * u,
            16.5 * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            act = Act::Back
        }
        let name = format!("引力渡口   ·   {} / 5", self.desk.page().count());
        head.slice(65. * u, w - 130. * u)
            .say(p, &name, 17.8 * u, PALE);
        if head
            .slice(w - 64. * u, 58. * u)
            .button(p, id("burn-help"), "手册", GOLD, false, u)
        {
            act = Act::Guide
        }
        self.chart(p, plot, u, calm, &mut act);
        self.controls(p, board, u, &mut act);
        act
    }

    fn controls(&self, p: &mut Pen, b: Area, u: f32, act: &mut Act) {
        let d = &self.desk;
        let rows = b.h / 6.;
        let k = d.mission();
        let tabs = b.row(0., rows);
        for (i, m) in Mission::ALL.into_iter().enumerate() {
            let cell = tabs.cell(i, 6);
            let on = k == m;
            let key = nth(id("burn-trip"), i);
            if p.press(key, cell.x, cell.y, cell.w, cell.h).clicked {
                *act = Act::Mission(m)
            }
            let col = if on {
                AQUA
            } else if d.page().stamp(m).is_some() {
                GOLD
            } else {
                QUIET
            };
            if on {
                p.ui.rect(
                    cell.x + 2. * u,
                    cell.y + 3. * u,
                    cell.w - 4. * u,
                    cell.h - 7. * u,
                    10. * u,
                    of(col, 0.12),
                )
            }
            cell.say(p, m.title(), 14. * u, col);
            let [x, y] = cell.center();
            if d.page().stamp(m).is_some() {
                p.ui.disc(x, y + 13. * u, 1.75 * u, of(GOLD, 1.));
            }
            p.ui.line(
                cell.x,
                cell.y + rows - 0.8 * u,
                cell.x + cell.w,
                cell.y + rows - 0.8 * u,
                if on { 1.64 } else { 0.7 } * u,
                of(col, if on { 0.88 } else { 0.32 }),
            );
        }
        self.mission_row(p, b.row(rows, rows), u, act);
        for (i, turn) in [false, true].into_iter().enumerate() {
            self.ruler(p, b.row((i + 2) as f32 * rows, rows), turn, u, act);
        }
        self.tape(p, b.row(rows * 4., rows), u, act);
        let row = b.row(rows * 5., rows);
        let q = d.twin().is_some();
        let m = d.page().stamp(k).is_some();
        for (i, (name, key, a, lit, ink)) in [
            (
                if d.inertial() {
                    "惯性系"
                } else {
                    "共转系"
                },
                "burn-axes",
                Act::Shift,
                d.inertial(),
                AQUA,
            ),
            (
                if q { "去对照" } else { "留对照" },
                "burn-pin",
                Act::Pin,
                q,
                GOLD,
            ),
            (
                if m { "调原解" } else { "复位" },
                "burn-recall",
                if m { Act::Recall } else { Act::Mission(k) },
                false,
                PALE,
            ),
            (
                if d.parallel() {
                    "双线沙盒"
                } else {
                    "入沙盒"
                },
                "burn-world",
                Act::Universe,
                false,
                if self.bad > 0. { ROSE } else { PALE },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if row.cell(i, 4).button(p, id(key), name, ink, lit, u) {
                *act = a
            }
        }
    }

    fn mission_row(&self, p: &mut Pen, a: Area, u: f32, act: &mut Act) {
        let d = &self.desk;
        let m = d.mission();
        let f = d.arc();
        let t = d.time();
        let goal = match m {
            Mission::Gate => "穿 L1 送至伴星金圈",
            Mission::Flung => "掠过伴星 再穿 L2",
            Mission::Return => "掠过伴星 再回 L1",
            Mission::Lagoon => "抵达 L4 金圈",
            Mission::Long => "经 L4 金圈 再过 L3",
            Mission::Free => "自由试飞 · 拖星图瞄准",
        };
        let signal = f.log;
        let first = match m {
            Mission::Gate => signal.inner,
            Mission::Flung | Mission::Return => signal.near,
            Mission::Long => signal.lagoon,
            _ => 0.,
        };
        let crossed = first > 0. && t >= first;
        let mut banner = if m == Mission::Free {
            goal.into()
        } else {
            format!("{}  ·  限速 {:.2}", goal, f64::from(m.budget()) / 100.)
        };
        let mut ink = PALE;
        let gates = necks();
        let gate = match m {
            Mission::Gate | Mission::Return => Some(0),
            Mission::Flung => Some(1),
            Mission::Long => Some(2),
            _ => None,
        };
        let note = if d.is_delivered() {
            let end = m.delivery(f).unwrap();
            ink = AQUA;
            banner = format!("{}  ·  t {:.3} 送达", m.title(), end);
            let best = d.page().stamp(m).unwrap_or(f.burn);
            format!(
                "个人最低 {:.2}  ·  {}°",
                f64::from(best.speed()) / 100.,
                u16::from(best.heading()) * 5
            )
        } else if f.burn.speed() > m.budget() {
            ink = ROSE;
            "初速超出上限".into()
        } else if t >= f.duration {
            match f.end {
                End::Sun => "碰到主星",
                End::Moon => "碰到伴星",
                End::Rim => "已离开星图",
                End::Time => "时间窗结束",
            }
            .into()
        } else if let Some(i) = gate
            && f.level >= gates[i].level
        {
            ink = GOLD;
            format!("L{} 关闭 · 初速需超过 {:.3}", i + 1, gates[i].speed())
        } else if crossed {
            format!("第一站  t {:.3}  已过", first)
        } else if d.inertial() {
            "红纹随双星转动".into()
        } else if let Some(q) = d.twin() {
            format!(
                "对照  {:.2}  ·  {}°{}",
                f64::from(q.burn.speed()) * 0.01,
                u16::from(q.burn.heading()) * 5,
                if q.duration < t { "  已结束" } else { "" }
            )
        } else if let Some(i) = gate {
            format!("L{} 已开 · 拖星图调整方向", i + 1)
        } else {
            "红纹区无法到达".into()
        };
        let side = (a.w * 0.244).min(89. * u);
        let step = 41. * u;
        if p.orb(
            id("burn-event"),
            a.x + 0.5 * step,
            a.center()[1],
            15.5 * u,
            Icon::Next,
            0.,
        )
        .clicked
        {
            *act = Act::Time(d.next_mark())
        }
        let words = a.slice(step, a.w - side - step - 3. * u);
        words.row(0., a.h * 0.54).say(p, &banner, 14.7 * u, PALE);
        words.row(a.h * 0.54, a.h * 0.45).say(
            p,
            &note,
            12.6 * u,
            if ink == PALE { QUIET } else { ink },
        );
        let next = d.is_delivered();
        let button = if next {
            "下一站"
        } else if self.running {
            "暂停"
        } else if t >= f.duration {
            "重飞"
        } else if t > 0. {
            "继续"
        } else {
            "试飞"
        };
        if a.slice(a.w - side, side).button(
            p,
            id("burn-fly"),
            button,
            if next { AQUA } else { GOLD },
            true,
            u,
        ) {
            *act = if next {
                Act::Mission(m.next())
            } else {
                Act::Fly
            }
        }
    }
    fn ruler(&self, p: &mut Pen, row: Area, turn: bool, u: f32, act: &mut Act) {
        let k = self.desk.arc().burn;
        let (name, value, index, max, base) = if turn {
            (
                "方向",
                format!("{:03}°", u16::from(k.heading()) * 5),
                k.heading(),
                71,
                "burn-angle",
            )
        } else {
            (
                "初速",
                format!("{:.2}", f32::from(k.speed()) / 100.),
                (k.speed() - 60) / 2,
                32,
                "burn-speed",
            )
        };
        let col = if !turn && k.speed() > self.desk.mission().budget() {
            ROSE
        } else if turn {
            GOLD
        } else {
            AQUA
        };
        let width = 47. * u;
        let value_width = 58. * u;
        let unit = row.h * 0.5;
        row.slice(0., value_width)
            .row(0., unit)
            .say(p, name, 11.8 * u, QUIET);
        row.slice(0., value_width)
            .row(unit, unit)
            .say(p, &value, 16.9 * u, col);
        let mid = row.slice(value_width + width, row.w - value_width - 2. * width);
        for (i, side) in [
            row.slice(value_width, width),
            row.slice(row.w - width, width),
        ]
        .into_iter()
        .enumerate()
        {
            let hit = p.press(nth(id(base), i), side.x, side.y, side.w, side.h);
            let [x, y] = side.center();
            p.ui.ring(
                x,
                y,
                15.55 * u,
                1.03 * u,
                of(col, if hit.down { 0.94 } else { 0.35 }),
            );
            if hit.down {
                p.ui.disc(x, y, 14.8 * u, of(col, 0.16))
            }
            p.icon(
                if i == 0 { Icon::Minus } else { Icon::Plus },
                x,
                y,
                6.25 * u,
                of(PALE, 0.94),
            );
            if hit.clicked {
                *act = self.nudge(if i == 0 { -1 } else { 1 }, turn)
            }
        }
        let [_, y] = mid.center();
        let left = mid.x + 3. * u;
        let span = mid.w - 6. * u;
        let at = |i: u8| left + span * f32::from(i) / f32::from(max);
        let n = at(index);
        let answer = if let Some(q) = self.desk.twin() {
            Some(q.burn)
        } else {
            self.desk.page().stamp(self.desk.mission())
        };
        if let Some(s) = answer {
            let marker = if turn {
                s.heading()
            } else {
                (s.speed() - 60) / 2
            };
            let x = at(marker);
            p.ui.disc(x, y + 12. * u, 2. * u, of(GOLD, 0.94));
        }
        for i in 0..=max {
            let x = at(i);
            let high = if turn { i % 9 == 0 } else { i % 4 == 0 };
            let tick = if high { 7.3 } else { 3.2 } * u;
            let c = if !turn && i * 2 + 60 > self.desk.mission().budget() {
                ROSE
            } else {
                col
            };
            let ink = if i <= index { 0.68 } else { 0.26 };
            p.ui.line(x, y - tick, x, y + tick, 0.84 * u, of(c, ink));
        }
        p.ui.line(left, y, n, y, 1.3 * u, of(col, 0.70));
        p.ui.ring(n, y, 6.3 * u, 1.2 * u, of(col, 0.9));
        p.ui.disc(n, y, 4.75 * u, of(col, 0.93));
        let r = p.press(id(base), mid.x, mid.y, mid.w, mid.h);
        if r.down || r.by != [0., 0.] || r.clicked {
            let index = (((r.at[0] - left) / span).clamp(0., 1.) * f32::from(max)).round() as u8;
            *act = if turn {
                Act::Turn(index)
            } else {
                Act::Speed(60 + index * 2)
            };
        }
    }

    fn tape(&self, p: &mut Pen, row: Area, u: f32, act: &mut Act) {
        let end = self.desk.arc().duration;
        let edge = 48. * u;
        let a = row.slice(edge, row.w - 2. * edge);
        let y = a.center()[1];
        let at = |t: f64| a.x + 6. * u + (a.w - 12. * u) * (t / end) as f32;
        p.ui.line(at(0.), y, at(end), y, 2.5 * u, of(PALE, 0.21));
        for i in 0..=DURATION as usize {
            let k = i as f64;
            if k > end {
                break;
            }
            p.ui.line(
                at(k),
                y - 4. * u,
                at(k),
                y + 4. * u,
                0.93 * u,
                of(PALE, 0.29),
            );
        }
        for t in self.desk.arc().log.times().into_iter().filter(|&t| t > 0.) {
            p.ui.line(
                at(t),
                y - 7. * u,
                at(t),
                y + 6. * u,
                1.53 * u,
                of(GOLD, 0.67),
            );
            p.ui.disc(at(t), y - 8. * u, 2.2 * u, of(GOLD, 1.));
        }
        let t = self.desk.time();
        p.ui.line(at(0.), y, at(t), y, 2.56 * u, of(AQUA, 0.87));
        p.ui.disc(at(t), y, 5.18 * u, of(PALE, 1.));
        p.ui.ring(at(t), y, 7.55 * u, 1.05 * u, of(PALE, 0.7));
        if p.orb(
            id("burn-zero"),
            row.x + edge * 0.5,
            y,
            15.4 * u,
            Icon::Reset,
            0.,
        )
        .clicked
        {
            *act = Act::Zero
        }
        let clock = if self.running {
            Icon::Pause
        } else {
            Icon::Play
        };
        if p.orb(
            id("burn-play"),
            row.x + row.w - edge * 0.5,
            y,
            15.4 * u,
            clock,
            0.,
        )
        .clicked
        {
            *act = Act::Fly
        }
        let r = p.press(id("burn-clock"), a.x, a.y, a.w, a.h);
        if r.down || r.by != [0., 0.] || r.clicked {
            *act =
                Act::Time(f64::from(((r.at[0] - at(0.)) / (at(end) - at(0.))).clamp(0., 1.)) * end)
        }
    }
    fn guide(&self, p: &mut Pen, a: Area, u: f32) -> Act {
        let [x, y] = a.center();
        let fit = (a.w - 22. * u).min(440. * u);
        let h = a.h.min(497. * u);
        let board = Area::new(x - fit * 0.5, y - h * 0.5, fit, h);
        board
            .row(4. * u, 36. * u)
            .say(p, "渡口手册  ·  双星之间", 17.1 * u, GOLD);
        let body = board.row(41. * u, h - 92. * u);
        let notes = [
            "拖星图瞄准，或用两把尺。方向每格 5°。",
            "试飞到达目标即送达，之后撞星也算。",
            "窄门先过 L1。借力与返航要再掠过伴星。",
            "借力从 L2 向外飞，返航从 L1 折返。",
            "静海进 L4 金圈，远渡再从 L3 向外飞。",
            "红纹指此刻的禁区。调快初速打开关口。",
            "共转系里双星静止。换惯性系看它们公转。",
            "C 是雅可比常数。时间以双星转角计。",
            "拖时间轴回看，点左侧箭头跳到下一事件。",
            "留对照后改方向。红纹只对应当前青线。",
            "入沙盒会给探针质量。对照还在时带入双线。",
            "这是临时宇宙，想留下它请在沙盒内导出。",
        ];
        let step = body.h / notes.len() as f32;
        for (i, line) in notes.iter().enumerate() {
            let c = if [0, 5, 8, 10].contains(&i) {
                AQUA
            } else {
                PALE
            };
            body.row(i as f32 * step, step)
                .say(p, line, (14.1 * u).min(step * 0.82), c);
        }
        if board
            .slice(fit * 0.25, fit * 0.5)
            .row(h - 47. * u, 44. * u)
            .button(p, id("burn-close"), "回到渡口", GOLD, true, u)
        {
            Act::Guide
        } else {
            Act::None
        }
    }
}
