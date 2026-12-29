use super::{Act, Camera, SPACING, Task};
use crate::app::{
    panel::Area,
    pen::*,
    touch::{id, nth},
};

pub(super) const PEARL: [f32; 3] = [0.95, 0.97, 1.];
pub(super) const GOLD: [f32; 3] = [1., 0.748, 0.396];
pub(super) const SILVER: [f32; 3] = [0.65, 0.774, 0.862];
pub(super) const CORAL: [f32; 3] = [1., 0.456, 0.42];
pub(super) const NIGHT: [f32; 3] = [0.01, 0.023, 0.061];
pub(super) const JADE: [f32; 3] = [0.42, 0.934, 0.794];
pub(super) const SKY: [f32; 3] = [0.39, 0.79, 1.];

pub(super) fn colour(gain: f64) -> [f32; 3] {
    if gain > 0. { GOLD } else { SKY }
}

fn aim(task: Task) -> &'static str {
    match task {
        Task::Five => "拖动红点，长曝光收齐五个像",
        Task::Pair => "0.01 秒内收到两个正像",
        Task::Three => "1.8 秒后，在 0.12 秒内收到三个反像",
        Task::Tide => "0.1 秒内拍一正一反，各放大至少 5 倍",
        Task::Boat => "让同一艘船的三次闪光在 0.12 秒内抵达",
        Task::Free => "点星空移动光源，或载入渡口航线",
    }
}
impl Camera {
    pub(super) fn draw(&self, p: &mut Pen, calm: bool) -> Act {
        let [l, top, right, bottom] = p.safe;
        let (w, h) = (p.w - l - right, p.h - top - bottom);
        let wide = w > h * 1.16 && w > 485.;
        let u =
            p.u.min(w / if wide { 592. } else { 320. })
                .min(h / if wide { 367. } else { 616. });
        p.u = u;
        p.ui.grad(
            0.,
            0.,
            p.w,
            p.h,
            0.,
            [0.018, 0.048, 0.093, 1.],
            [0.012, 0.016, 0.046, 1.],
        );
        if self.guide {
            return self.guide(p, Area::new(l, top, w, h), u);
        }
        let mut a = Act::None;
        let controls = 264. * u;
        let row = 43. * u;
        let head = Area::new(l, top, w, 43. * u);
        let gap = 7. * u;
        let (face, tabs, panel) = if wide {
            let width = (w * 0.48).min(500. * u);
            let left = l + w - width - gap;
            let y = top + head.h + (h - head.h - controls - row) * 0.5;
            (
                Area::new(
                    l + gap,
                    top + head.h,
                    w - width - 3. * gap,
                    h - head.h - gap,
                ),
                Area::new(left, y, width, row),
                Area::new(left, y + row, width, controls),
            )
        } else {
            let width = (w - 2. * gap).min(532. * u);
            let x = l + (w - width) * 0.5;
            let y = top + head.h + row;
            let pane = Area::new(x, top + h - controls - gap, width, controls);
            (
                Area::new(x, y + 2. * u, width, pane.y - y - 5. * u),
                Area::new(x, top + head.h, width, row),
                pane,
            )
        };
        if p.orb(
            id("lens-back"),
            l + 24. * u,
            top + 21. * u,
            16.5 * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            a = Act::Back
        }
        if head.slice(45. * u, 63. * u).button(
            p,
            id("lens-table"),
            if self.table { "回目镜" } else { "时刻表" },
            SKY,
            self.table,
            u,
        ) {
            a = Act::Table
        }
        head.slice(110. * u, w - 174. * u).say(
            p,
            &format!("一星五影  ·  {} / 5", self.d.page().count()),
            18. * u,
            PEARL,
        );
        if head
            .slice(w - 61. * u, 56. * u)
            .button(p, id("lens-guide"), "手册", GOLD, false, u)
        {
            a = Act::Guide
        }
        for (i, task) in Task::ALL.into_iter().enumerate() {
            let c = if self.d.page().photo(task).is_some() {
                JADE
            } else if task == self.d.task() {
                GOLD
            } else {
                SILVER
            };
            if tabs.cell(i, 6).button(
                p,
                nth(id("lens-task"), i),
                task.name(),
                c,
                task == self.d.task(),
                u,
            ) {
                a = Act::Task(task)
            }
        }
        if self.table {
            self.timetable(p, face, u, &mut a);
        } else {
            self.telescope(p, face, u, calm, &mut a);
        }
        self.status(p, panel.row(0., 51. * u), u);
        self.controls(p, panel.row(51. * u, 126. * u), u, &mut a);
        self.clock(p, panel.row(177. * u, 44. * u), u, &mut a);
        self.footer(p, panel.row(221. * u, 43. * u), u, &mut a);
        a
    }
    fn status(&self, p: &mut Pen, b: Area, u: f32) {
        let d = &self.d;
        let t = d.task();
        let v = d.plate();
        let count = v.score(t, d.time());
        let r = if self.toast > 0. {
            self.message.into()
        } else if self.hint
            && let Some(k) = t.example()
        {
            if k == d.source() {
                format!("点下一束，停在 {:.4} 秒", v.solution(t).unwrap())
            } else {
                format!(
                    "镜距 {:.2}  ·  横 {:+}  ·  纵 {:+}",
                    SPACING[k.span() as usize],
                    k.x(),
                    k.y()
                )
            }
        } else if t == Task::Free
            && let Some(k) = v.signal.burn
        {
            let names = v
                .signal
                .pulses()
                .iter()
                .map(|s| s.name())
                .collect::<Vec<_>>()
                .join(" · ");
            format!(
                "{:.2} / {}°  ·  {names}",
                f32::from(k.speed()) * 0.01,
                u16::from(k.heading()) * 5
            )
        } else {
            aim(t).to_owned()
        };
        b.row(1. * u, 24. * u).say(
            p,
            &r,
            15.4 * u,
            if self.hint || self.toast > 0. {
                GOLD
            } else {
                PEARL
            },
        );
        let text = if t == Task::Free {
            format!("窗内 {count} 束")
        } else {
            format!("入镜 {count} / {}", t.target())
        };
        let mid = if t == Task::Boat {
            let mut flags = String::new();
            let incoming = v.closed(t, d.time());
            for (i, pulse) in v.signal.pulses().iter().enumerate() {
                if incoming.iter().any(|e| e.pulse == i) {
                    flags.push_str(pulse.name());
                    flags.push(' ');
                }
            }
            if flags.is_empty() {
                "进门 · 近月 · 回门".to_owned()
            } else {
                flags
            }
        } else if t == Task::Five && d.time() == 0. {
            "点播放或下一束".into()
        } else {
            format!("{} 像 · {} 束", v.sky.images().len(), v.echoes().len())
        };
        let info = b.row(24. * u, 23. * u);
        let c = b.w * 0.294;
        info.slice(0., c)
            .say(p, &format!("{:.4} 秒", d.time()), 14. * u, SKY);
        info.slice(c, b.w - 2. * c).say(p, &mid, 13.5 * u, SILVER);
        info.slice(b.w - c, c)
            .say(p, &text, 14. * u, if d.ready() { JADE } else { GOLD })
    }
    fn controls(&self, p: &mut Pen, b: Area, u: f32, a: &mut Act) {
        let s = self.d.source();
        let width = (b.w * 0.482).min(181. * u);
        self.chart(p, b.slice(0., width), u, a);
        let sliders = b.slice(width + 3. * u, b.w - width - 3. * u);
        for (i, (key, text, l, r)) in [
            (
                "lens-span",
                format!("镜距 {:.2}", SPACING[s.span() as usize]),
                self.spacing(-1),
                self.spacing(1),
            ),
            (
                "lens-x",
                format!("横  {:+}", s.x()),
                self.nudge(-1, 0),
                self.nudge(1, 0),
            ),
            (
                "lens-y",
                format!("纵  {:+}", s.y()),
                self.nudge(0, -1),
                self.nudge(0, 1),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let h = sliders.h / 3.;
            let bar = sliders.row(i as f32 * h, h);
            let [_, y] = bar.center();
            let pad = 21. * u;
            for (j, (action, icon, x)) in [
                (l, Icon::Minus, bar.x + pad),
                (r, Icon::Plus, bar.x + bar.w - pad),
            ]
            .into_iter()
            .enumerate()
            {
                if p.orb(nth(id(key), j), x, y, 15.5 * u, icon, 0.).clicked {
                    *a = action
                }
            }
            bar.slice(pad * 2., bar.w - 4. * pad).say(
                p,
                &text,
                15. * u,
                if i == 0 { GOLD } else { PEARL },
            )
        }
    }
    fn clock(&self, p: &mut Pen, b: Area, u: f32, a: &mut Act) {
        let d = &self.d;
        let plate = d.plate();
        let [_, y] = b.center();
        let next = 72. * u;
        if p.orb(id("lens-zero"), b.x + 20. * u, y, 15. * u, Icon::Reset, 0.)
            .clicked
        {
            *a = Act::Seek(0.)
        }
        if p.orb(
            id("lens-play"),
            b.x + 61. * u,
            y,
            16. * u,
            if self.playing {
                Icon::Pause
            } else {
                Icon::Play
            },
            0.,
        )
        .clicked
        {
            *a = Act::Play
        }
        if b.slice(b.w - next, next)
            .button(p, id("lens-next"), "下一束", SKY, false, u)
        {
            *a = Act::Seek(plate.next(d.time()))
        }
        let rule = b.slice(83. * u, b.w - next - 87. * u);
        let x0 = rule.x + 4. * u;
        let size = rule.w - 8. * u;
        let at = |t: f64| x0 + size * (t / plate.end()) as f32;
        let x = at(d.time());
        p.ui.line(x0, y, x0 + size, y, 1.25 * u, of(SILVER, 0.44));
        let open = d
            .task()
            .width()
            .map_or(0., |span| (d.time() - span).max(0.));
        let colour_bar = if d.ready() { JADE } else { GOLD };
        let width = (x - at(open)).max(1.7 * u);
        p.ui.rect(
            x - width,
            y - 14. * u,
            width,
            28. * u,
            0.,
            of(colour_bar, 0.18),
        );
        p.ui.line(
            x - width,
            y - 14. * u,
            x - width,
            y + 14. * u,
            0.8 * u,
            of(colour_bar, 0.69),
        );
        for e in plate.echoes() {
            let xy = at(e.arrival);
            let gain = plate.sky.images()[e.path].gain;
            let n = if gain > 0. { -1. } else { 1. };
            let dy = y + n * (5. + 3.9 * (e.pulse % 3) as f32) * u;
            let ink = colour(gain);
            let lit = e.arrival >= open && e.arrival <= d.time();
            p.ui.line(xy, y, xy, dy, 0.9 * u, of(ink, 0.62));
            p.ui.disc(
                xy,
                dy,
                if lit { 3.1 * u } else { 2.25 * u },
                of(ink, if lit { 1. } else { 0.8 }),
            );
        }
        p.ui.line(x, y - 16. * u, x, y + 16. * u, 1.2 * u, of(PEARL, 0.94));
        p.ui.disc(x, y, 4. * u, of(PEARL, 1.));
        let f = p.press(id("lens-clock"), rule.x, rule.y, rule.w, rule.h);
        if f.down || f.clicked {
            *a = Act::Seek(f64::from(((f.at[0] - x0) / size).clamp(0., 1.)) * plate.end())
        }
    }
    fn footer(&self, p: &mut Pen, b: Area, u: f32, a: &mut Act) {
        let d = &self.d;
        let k = d.task();
        if k == Task::Free {
            if b.cell(0, 2)
                .button(p, id("lens-dock"), "去引力渡口", SILVER, false, u)
            {
                *a = Act::Dock
            }
            if b.cell(1, 2).button(
                p,
                id("lens-guest"),
                if d.plate().signal.burn.is_some() {
                    "换回星闪"
                } else {
                    "载入渡口航线"
                },
                JADE,
                true,
                u,
            ) {
                *a = Act::Invite
            }
            return;
        }
        let photo = d.page().photo(k);
        if b.slice(0., b.w * 0.24).button(
            p,
            id("lens-recall"),
            "回看",
            if photo.is_some() { JADE } else { SILVER },
            false,
            u,
        ) {
            *a = Act::Recall;
        }
        if b.slice(b.w * 0.24, b.w * 0.24)
            .button(p, id("lens-hint"), "提示", GOLD, self.hint, u)
        {
            *a = Act::Hint;
        }
        let pass = d.ready() && photo.is_some_and(|v| v.source == d.source());
        let text = if pass {
            format!("去{}", k.next().name())
        } else if d.ready() {
            "拍下这一刻".to_owned()
        } else {
            "快门".to_owned()
        };
        if b.slice(b.w * 0.48, b.w * 0.52).button(
            p,
            id("lens-shoot"),
            &text,
            if pass { GOLD } else { JADE },
            d.ready(),
            u,
        ) {
            *a = if pass {
                Act::Task(k.next())
            } else {
                Act::Shoot
            };
        }
    }
    fn guide(&self, p: &mut Pen, b: Area, u: f32) -> Act {
        let [x, y] = b.center();
        let w = (b.w - 16. * u).min(534. * u);
        let h = (b.h - 13. * u).min(417. * u);
        let v = Area::new(x - w * 0.5, y - h * 0.5, w, h);
        p.ui.rect(v.x, v.y, w, h, 18. * u, of([0.039, 0.078, 0.125], 1.));
        p.ui.stroke(v.x, v.y, w, h, 18. * u, u, of(GOLD, 0.4));
        let text = v.slice(9. * u, w - 18. * u);
        text.row(0., 46. * u)
            .say(p, "把一束光分给五条路", 18. * u, GOLD);
        let lines = [
            "两颗暗星弯曲光路，一次闪光分成三或五像。",
            "拖小图红点移光源，也能直接在星空中拖。",
            "跨过金线，常有一对像出现或消失。",
            "金圈是正像，蓝圈是反像，倍率按点源计算。",
            "点时刻表，按发光时刻查每条光路。",
            "点每格跳到抵达时刻。亮格在快门内。",
            "拖时间线或点下一束，亮条是快门打开的时间。",
            "五影会一直曝光。其余关只收亮条内的光。",
            "同船取自渡口，依次在进门、近月、回门发信。",
            "自由可去渡口选航线。没过关口也能从起飞发光。",
            "光源固定，飞船只控制发光时刻。",
        ];
        let step = (h - 99. * u) / lines.len() as f32;
        for (i, line) in lines.into_iter().enumerate() {
            text.row(44. * u + i as f32 * step, step).say(
                p,
                line,
                14.8 * u,
                if i == 2 || i == 5 || i == 7 {
                    SKY
                } else {
                    PEARL
                },
            );
        }
        if text.row(h - 49. * u, 43. * u).button(
            p,
            id("lens-close"),
            if self.table {
                "回到时刻表"
            } else {
                "回到目镜"
            },
            JADE,
            true,
            u,
        ) {
            Act::Guide
        } else {
            Act::None
        }
    }
}
