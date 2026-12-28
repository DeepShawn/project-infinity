//! The sky and instruments share a single set of hit regions in both
//! orientations. All commands also work without dragging the small grid.
use super::{Act, Instrument, Modal, Stage, Step, Verdict, Watch};
use crate::app::{
    pen::*,
    touch::{id, nth},
};
use crate::dark_star::{GRID, MASSES};
use inf_renderer::Align::Center;
pub(super) const ICE: [f32; 3] = [0.46, 0.89, 0.86];
pub(super) const AMBER: [f32; 3] = [1.0, 0.73, 0.39];
pub(super) const MUTED: [f32; 3] = [0.64, 0.72, 0.78];
pub(super) const DEEP: [f32; 3] = [0.018, 0.035, 0.068];
pub(super) const MARKS: [&str; 3] = ["1", "2", "3"];

#[derive(Clone, Copy)]
pub(super) struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Area {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn cell(self, i: usize, n: usize) -> Self {
        let w = self.w / n as f32;
        Self {
            x: self.x + w * i as f32,
            w,
            ..self
        }
    }
    pub fn mid(self) -> [f32; 2] {
        [self.x + self.w * 0.5, self.y + self.h * 0.5]
    }
    pub fn row(self, top: f32, h: f32) -> Self {
        Self {
            y: self.y + top,
            h,
            ..self
        }
    }
    pub fn caption(self, p: &mut Pen, word: &str, size: f32, col: [f32; 3], a: f32) {
        let [x, y] = self.mid();
        let px = size * ((self.w - 5.) / p.width(word, size).max(1.)).clamp(0.32, 1.);
        p.text(x, y + 0.35 * px, px, word, Center, of(col, a));
    }
    fn selected(
        self,
        p: &mut Pen,
        k: u64,
        label: &str,
        u: f32,
        accent: [f32; 3],
        on: bool,
    ) -> bool {
        let r = p.press(k, self.x, self.y, self.w, self.h);
        let h = (self.h - 6. * u).min(40. * u);
        let y = self.mid()[1] - 0.5 * h;
        let fade = if r.down {
            0.29
        } else if on {
            0.14
        } else {
            0.036
        };
        p.ui.rect(
            self.x + 2. * u,
            y,
            self.w - 4. * u,
            h,
            9. * u,
            of(accent, fade),
        );
        p.ui.stroke(
            self.x + 2. * u,
            y,
            self.w - 4. * u,
            h,
            9. * u,
            0.85 * u,
            of(accent, if on { 0.62 } else { 0.2 }),
        );
        let ink = if on { accent } else { IVORY };
        if label == "−" || label == "+" {
            let [cx, cy] = self.mid();
            p.ui.line(cx - 6.2 * u, cy, cx + 6.2 * u, cy, 1.6 * u, of(ink, 0.97));
            if label == "+" {
                p.ui.line(cx, cy - 6.2 * u, cx, cy + 6.2 * u, 1.6 * u, of(ink, 0.97))
            }
        } else {
            self.caption(p, label, 14. * u, ink, 1.);
        }
        r.clicked
    }
}
impl Watch {
    pub(super) fn draw(&self, p: &mut Pen, calm: bool) -> Act {
        let [l, t, r, b] = p.safe;
        let (width, height) = (p.w - l - r, p.h - t - b);
        let side = width > height * 1.23 && width >= 510.;
        let u =
            p.u.max(0.96)
                .min(width / 310.)
                .min(height / if side { 288. } else { 486. });
        p.ui.grad(
            0.,
            0.,
            p.w,
            p.h,
            0.,
            [0.025, 0.046, 0.082, 1.],
            [0.012, 0.022, 0.047, 1.],
        );
        let title = 48. * u;
        let days = 42. * u;
        let (sky, controls) = if side {
            let w = (width * 0.48)
                .clamp(284. * u, 399. * u)
                .min(width - 185. * u);
            let h = height.min(293. * u);
            (
                Area::new(
                    l,
                    t + title,
                    width - w - 22. * u,
                    height - title - days - 4. * u,
                ),
                Area::new(l + width - w - 12. * u, t + 0.5 * (height - h), w, h),
            )
        } else {
            let w = (width - 22. * u).min(478. * u);
            let h = (height * 0.35).clamp(217. * u, 254. * u);
            let field = Area::new(
                l,
                t + title + 43. * u,
                width,
                height - title - 43. * u - h - days - 8. * u,
            );
            (
                field,
                Area::new(
                    l + (width - w) * 0.5,
                    field.y + field.h + days + 3. * u,
                    w,
                    h,
                ),
            )
        };
        let mut act = Act::None;
        let tabs = if side {
            controls.row(0., 43. * u)
        } else {
            controls.row(t + title - controls.y, 43. * u)
        };
        let desk = if side {
            controls.row(47. * u, controls.h - 47. * u)
        } else {
            controls
        };
        let canvas = Area::new(sky.x, t, sky.w, title);
        let [mid, cy] = canvas.mid();
        if p.orb(
            id("dark-back"),
            sky.x + 25. * u,
            cy,
            16. * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            act = Act::Back
        }
        if p.sign(
            id("dark-guide"),
            sky.x + sky.w - 25. * u,
            cy,
            16. * u,
            "?",
            0.,
        )
        .clicked
        {
            act = Act::Guide
        }
        let label = if self.desk.log().seed() == 0 {
            "暗星天平"
        } else {
            "暗星天平 · 远巡"
        };
        Area::new(canvas.x + 47. * u, canvas.y, canvas.w - 94. * u, canvas.h).caption(
            p,
            label,
            16.6 * u,
            IVORY,
            0.99,
        );
        self.sky(p, sky, u, calm, &mut act);
        let w = sky.w.min(460. * u) - 10. * u;
        let strip = Area::new(mid - w * 0.5, sky.y + sky.h, w, days);
        self.calendar(p, strip, u, &mut act);
        for (i, label) in ["定位", "测深", "第四维"].into_iter().enumerate() {
            let a = tabs.cell(i, 3);
            let stage = Stage::ALL[i];
            let on = stage == self.desk.stage();
            let done = self.desk.log().receipt(stage).is_some();
            let [x, y] = a.mid();
            let q = p.press(nth(id("dark-stage"), i), a.x, a.y, a.w, a.h);
            let color = if done {
                ICE
            } else if on {
                AMBER
            } else {
                MUTED
            };
            p.ui.line(
                a.x + 4. * u,
                a.y + a.h - 2. * u,
                a.x + a.w - 4. * u,
                a.y + a.h - 2. * u,
                if on { 1.7 * u } else { 0.6 * u },
                of(color, if on { 0.93 } else { 0.27 }),
            );
            let center = x + 6. * u;
            let ix = center - 0.5 * p.width(label, 14. * u) - 12. * u;
            if done {
                p.icon(Icon::Check, ix, y, 6.4 * u, of(ICE, 0.96))
            } else {
                p.text(
                    ix,
                    y + 4. * u,
                    11. * u,
                    &format!("0{}", i + 1),
                    Center,
                    of(color, 0.93),
                );
            }
            p.text(
                center,
                y + 4.6 * u,
                14. * u,
                label,
                Center,
                of(if on { IVORY } else { color }, 1.),
            );
            if q.clicked {
                act = Act::Stage(stage)
            }
        }
        self.console(p, desk, u, &mut act);
        if self.modal != Modal::Closed {
            return self.dialog(p, u);
        }
        act
    }

    fn calendar(&self, p: &mut Pen, a: Area, u: f32, act: &mut Act) {
        let [_, y] = a.mid();
        p.ui.line(a.x, y, a.x + a.w, y, 0.8 * u, of(MUTED, 0.23));
        // Exposures are ten days apart. The intervention falls six days
        // after the first plate, exactly 60% of the way to the second.
        if matches!(
            self.desk.evidence().instrument,
            Instrument::PushY(_) | Instrument::PushW(_)
        ) {
            let x = a.x + a.w * 1.1 / 6.;
            p.ui.line(x, y - 11. * u, x, y + 11. * u, 1.4 * u, of(AMBER, 0.9));
        }
        for i in 0..6 {
            let cell = a.cell(i, 6);
            let [x, y] = cell.mid();
            let on = i == usize::from(self.desk.log().epoch());
            if p.press(nth(id("dark-day"), i), cell.x, cell.y, cell.w, cell.h)
                .clicked
            {
                *act = Act::Frame(i as u8)
            }
            let r = if on { 16.4 * u } else { 13.8 * u };
            p.ui.disc(x, y, r, of(DEEP, 1.));
            if on {
                p.ui.ring(x, y, r, 1.1 * u, of(AMBER, 0.88));
                p.ui.glow(x, y, 25. * u, of(AMBER, 0.14));
            }
            cell.caption(
                p,
                &format!("{}", 10 * (i + 1)),
                13. * u,
                if on { AMBER } else { MUTED },
                1.,
            );
        }
    }
}
impl Watch {
    fn console(&self, p: &mut Pen, a: Area, u: f32, act: &mut Act) {
        let b = &self.desk;
        let k = b.guess();
        let stage = b.stage();
        let model = b.model();
        let lens = b.evidence().instrument;
        let solved = b.verdict() == Verdict::Resolved;
        let spread = match stage {
            Stage::Plane => format!("偏差 {} px", model.passive.pixels),
            Stage::Spectrum => format!("镜像差 {} 格", model.separation.spectrum),
            Stage::Fourth => format!("镜像差 {} px", model.separation.pixels),
        };
        let (word, status) = match b.verdict() {
            Verdict::Track => {
                let guide = if let Some((step, n)) = self.advice {
                    format!(
                        "试试 {}  ·  可降到 {n}",
                        ["X 减", "X 加", "Z 减", "Z 加", "减轻", "加重"][step as usize]
                    )
                } else if stage == Stage::Plane {
                    "移动暗星，让青线穿过金点".to_owned()
                } else if matches!(lens, Instrument::PushY(_) | Instrument::PushW(_)) {
                    "按读数，对准未施力的轨道".to_owned()
                } else {
                    "调位置与质量，弯曲差归零".to_owned()
                };
                (format!("弯曲差  {}", b.miss()), guide)
            }
            Verdict::Ambiguous => (
                spread,
                match lens {
                    Instrument::Camera if stage == Stage::Spectrum => "位置重合了，打开光谱",
                    Instrument::Camera => "镜像重合，给一颗星施力",
                    Instrument::PushY(_) => "沿 Y 推不开镜像，试 W",
                    Instrument::PushW(_) => "不到 2 px，换颗星再推",
                    _ => "两面差值还不够",
                }
                .to_owned(),
            ),
            Verdict::OtherSide => (spread, "模型和观测相反，翻面".to_owned()),
            Verdict::Resolved => (format!("已锁定  {}/3", b.log().count()), spread),
        };
        let color = if self.bad > 0. {
            RED
        } else if solved {
            ICE
        } else {
            AMBER
        };
        let head = a.row(0., a.h - 162. * u);
        let split = (a.w * 0.37).min(136. * u);
        Area { w: split, ..head }.caption(p, &word, 16.8 * u, color, 1.);
        Area {
            x: head.x + split,
            w: head.w - split,
            ..head
        }
        .caption(
            p,
            &status,
            13.1 * u,
            if self.helper { AMBER } else { IVORY },
            0.96,
        );
        let dial = a.row(head.h, 67. * u);
        let values = [
            format!("X  {:+.1}", f64::from(k.x) * GRID),
            format!("Z  {:+.1}", f64::from(k.z) * GRID),
            format!("质量  {:.1}", MASSES[usize::from(k.mass)]),
        ];
        for (i, s) in values.iter().enumerate() {
            let pair = dial.cell(i, 3);
            let fixed = i == 2 && stage == Stage::Plane;
            pair.row(0., 20. * u)
                .caption(p, s, 14. * u, if fixed { MUTED } else { IVORY }, 1.);
            let keys = pair.row(20. * u, 44. * u);
            if fixed {
                keys.caption(p, "已知", 12.8 * u, MUTED, 0.88);
                continue;
            }
            for j in 0..2 {
                let ix = i * 2 + j;
                let step = Step::ALL[ix];
                let cell = keys.cell(j, 2);
                if step.apply(k, stage).is_none() {
                    cell.caption(p, ["−", "+"][j], 16. * u, MUTED, 0.37);
                    continue;
                }
                let tip = self.advice.is_some_and(|(d, _)| d == step);
                if cell.selected(
                    p,
                    nth(id("dark-step"), ix),
                    ["−", "+"][j],
                    u,
                    if tip { AMBER } else { ICE },
                    tip,
                ) {
                    *act = Act::Nudge(step)
                }
            }
        }
        self.instruments(p, a.row(a.h - 95. * u, 46. * u), u, act);
        let bottom = a.row(a.h - 46. * u, 46. * u);
        let replay = b.log().receipt(stage).is_some() && !solved;
        let count = if solved || replay { 3 } else { 2 };
        if bottom.cell(0, count).selected(
            p,
            id("dark-read"),
            if self.inspect { "星图" } else { "读数" },
            u,
            ICE,
            self.inspect,
        ) {
            *act = Act::Inspect
        }
        if solved {
            if bottom
                .cell(1, 3)
                .selected(p, id("dark-enter"), "进沙盒", u, ICE, true)
            {
                *act = Act::Enter
            }
            if bottom.cell(2, 3).selected(
                p,
                id("dark-next"),
                if b.log().count() == 3 {
                    "新星场"
                } else {
                    "下一关"
                },
                u,
                AMBER,
                true,
            ) {
                *act = Act::Next
            }
        } else {
            if bottom.cell(1, count).selected(
                p,
                id("dark-hint"),
                if self.helper && b.verdict() == Verdict::Track {
                    "收起提示"
                } else if b.verdict() == Verdict::Track {
                    "提示一步"
                } else {
                    "看原理"
                },
                u,
                AMBER,
                self.helper,
            ) {
                *act = if b.verdict() == Verdict::Track {
                    Act::Hint
                } else {
                    Act::Guide
                }
            }
            if replay
                && bottom
                    .cell(2, 3)
                    .selected(p, id("dark-recall"), "回看解答", u, ICE, true)
            {
                *act = Act::Recall
            }
        }
    }
    fn instruments(&self, p: &mut Pen, a: Area, u: f32, act: &mut Act) {
        let b = &self.desk;
        let lens = b.evidence().instrument;
        let side = b.guess().side;
        let positive = side > 0;
        let aim = b.log().aim();
        let action = |test| {
            Act::Expose(if lens == test {
                Instrument::Camera
            } else {
                test
            })
        };
        if b.stage() == Stage::Plane {
            let d = b.detail(usize::from(b.log().epoch())).unwrap();
            let msg = format!(
                "{}号星  {}    观测 {:+}    模型 {:+}  px",
                MARKS[d.star],
                ["X", "Z"][d.axis],
                d.seen,
                d.predicted
            );
            a.caption(p, &msg, 13.2 * u, MUTED, 1.);
            return;
        }
        if b.stage() == Stage::Spectrum {
            if a.cell(0, 2).selected(
                p,
                id("dark-flip"),
                if positive {
                    "翻面   Y +0.8"
                } else {
                    "翻面   Y −0.8"
                },
                u,
                ICE,
                !positive,
            ) {
                *act = Act::Flip
            }
            let active = lens == Instrument::Spectrograph;
            if a.cell(1, 2).selected(
                p,
                id("dark-spectrum"),
                if active {
                    "关闭光谱"
                } else {
                    "打开光谱"
                },
                u,
                AMBER,
                active,
            ) {
                *act = action(Instrument::Spectrograph)
            }
            return;
        }
        let w = (a.w - 3. * 44. * u).min(a.w * 0.56);
        let flip = Area { w: w * 0.39, ..a };
        if flip.selected(
            p,
            id("dark-flip"),
            if positive { "翻 W+" } else { "翻 W−" },
            u,
            ICE,
            !positive,
        ) {
            *act = Act::Flip
        }
        let stars = Area {
            x: a.x + flip.w,
            w: a.w - w,
            ..a
        };
        for (i, label) in MARKS.iter().enumerate() {
            if stars.cell(i, 3).selected(
                p,
                nth(id("dark-aim"), i),
                label,
                u,
                AMBER,
                usize::from(aim) == i,
            ) {
                *act = Act::Aim(i as u8)
            }
        }
        let push = Area {
            x: stars.x + stars.w,
            w: w - flip.w,
            ..a
        };
        for (i, (shot, label)) in [
            (Instrument::PushY(aim), "推 Y"),
            (Instrument::PushW(aim), "推 W"),
        ]
        .into_iter()
        .enumerate()
        {
            let on = shot == lens;
            if push
                .cell(i, 2)
                .selected(p, nth(id("dark-push"), i), label, u, ICE, on)
            {
                *act = action(shot)
            }
        }
    }
}
impl Watch {
    fn dialog(&self, p: &mut Pen, u: f32) -> Act {
        let replacing = self.modal == Modal::Replace;
        let [l, t, r, b] = p.safe;
        let w = (p.w - l - r - 20. * u).min(390. * u);
        let h = if replacing {
            188. * u
        } else {
            (p.h - t - b - 16. * u).min(377. * u)
        };
        let a = Area::new((p.w + l - r - w) * 0.5, (p.h + t - b - h) * 0.5, w, h);
        p.block(id("dark-modal"));
        p.ui.rect(0., 0., p.w, p.h, 0., of(DEEP, 0.87));
        p.ui.grad(
            a.x,
            a.y,
            w,
            h,
            19. * u,
            [0.078, 0.125, 0.169, 1.],
            [0.031, 0.065, 0.111, 1.],
        );
        p.ui.stroke(a.x, a.y, w, h, 19. * u, 0.9 * u, of(AMBER, 0.52));
        let tip = match self.desk.stage() {
            Stage::Plane => [
                "把暗星放回它出发的地方。",
                "金点是三颗亮星的照片，青线是你的预测。",
                "拖动方格或按加减，试着让弯曲差归零。",
                "每格 0.2 天文单位。质量以太阳为单位。",
                "点下方日期切换照片，每张相隔十天。",
                "读数会挑出这天偏差最大的一颗星。",
                "提示只试相邻的格子，亮起更近的一步。",
            ],
            Stage::Spectrum => [
                "调位置与质量，让照片上的星轨重合。",
                "暗星距观测平面 0.8 天文单位。",
                "只测 X 和 Z，翻转 Y 不会改变星图。",
                "打开光谱，检查两面相差至少两格。",
                "每格代表光速的万分之一，正值表示远离。",
                "读数里的模型若与观测不同，试试翻面。",
                "锁定暗星后可以到沙盒里改变它的命运。",
            ],
            Stage::Fourth => [
                "这一次引力随距离的三次方衰减。",
                "用原始星轨找到位置和质量，再试第四维。",
                "选一颗亮星，回到第 16 天末沿正向推它。",
                "推 Y 仍然分不清两面，试试沿 W 推。",
                "两幅镜像要相差至少两个像素才可信。",
                "不够就换颗星再推。再按一次可撤回。",
                "读数吻合后，去沙盒比较干预前后两条线。",
            ],
        };
        let (title, lines): (&str, &[&str]) = if replacing {
            (
                "前往另一片星空？",
                &[
                    "三份解答和本次进度将被替换。",
                    "想留下它们，可先返回首页导出旅程。",
                ],
            )
        } else {
            (
                ["01   引力的指纹", "02   光谱的正负", "03   推向第四维"]
                    [self.desk.stage() as usize],
                &tip,
            )
        };
        let inner = Area {
            x: a.x + 10. * u,
            w: w - 20. * u,
            ..a
        };
        inner
            .row(4. * u, 47. * u)
            .caption(p, title, 18.5 * u, AMBER, 1.);
        let height = (h - 117. * u) / lines.len() as f32;
        for (i, line) in lines.iter().enumerate() {
            inner.row(52. * u + i as f32 * height, height).caption(
                p,
                line,
                14.2 * u,
                if i == 0 { ICE } else { IVORY },
                0.97,
            );
        }
        let keys = inner.row(h - 55. * u, 46. * u);
        if replacing {
            if keys
                .cell(1, 2)
                .selected(p, id("dark-new"), "更换星场", u, AMBER, true)
            {
                return Act::New;
            }
            if keys
                .cell(0, 2)
                .selected(p, id("dark-keep"), "留下", u, ICE, false)
            {
                return Act::Back;
            }
        } else if keys.selected(p, id("dark-close"), "回到观测台", u, ICE, true) {
            return Act::Back;
        }
        Act::None
    }
}
