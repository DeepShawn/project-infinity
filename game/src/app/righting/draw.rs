use super::{
    Act, Bridge, POINTS, Page, Shape, Track,
    instrument::{Dial, GOLD, ICE, OK},
};
use crate::app::{pen::*, touch::id};
use inf_renderer::Align::{Center, Left, Right};

mod grid;

struct Layout {
    u: f32,
    dial: Dial,
    title: f32,
    gx: f32,
    gy: f32,
    step: f32,
    button: f32,
    read: f32,
    advice: f32,
    banner: f32,
    wide: bool,
}

impl Layout {
    fn new(p: &Pen) -> Self {
        let [l, t, r, b] = p.safe;
        let w = (p.w - l - r).max(1.);
        let h = (p.h - t - b).max(1.);
        let portrait = (w / 314.).min(h / 624.);
        let landscape = (w / 630.).min(h / 336.);
        let wide = landscape > portrait;
        let u = portrait.max(landscape).min(p.u * 1.38);
        let x = l + w * 0.5;
        let mid = t + h * 0.5;
        if wide {
            let shift = (w * 0.25).min(196. * u);
            let y = mid - 168. * u;
            let gx = x + shift;
            Self {
                u,
                wide,
                title: y + 25. * u,
                dial: Dial {
                    x: x - shift,
                    y: y + 162. * u,
                    r: 95. * u,
                },
                gx,
                gy: y + 119. * u,
                step: 46.5 * u,
                button: y + 241. * u,
                read: y + 282. * u,
                advice: y + 314. * u,
                banner: y + 260. * u,
            }
        } else {
            let extra = ((h / u - 624.) * 0.5).clamp(0., 65.);
            let y = mid - (312. + extra) * u;
            let top = extra * 0.72;
            let tail = extra * 1.28;
            Self {
                u,
                wide,
                title: y + 25. * u,
                dial: Dial {
                    x,
                    y: y + (151. + top) * u,
                    r: 92. * u,
                },
                gx: x,
                gy: y + (399. + top + tail * 0.65) * u,
                step: (45. + tail * 0.05).min(48.) * u,
                button: y + (529. + 2. * extra) * u,
                read: y + (269. + top) * u,
                advice: y + (294. + top) * u,
                banner: y + (505. + 2. * extra) * u,
            }
        }
    }
    fn mast(&self, p: &mut Pen, b: &Bridge, a: &mut Act) {
        let (x, y, u) = (self.dial.x, self.title, self.u);
        if p.orb(id("keel-back"), x - 133. * u, y, 17. * u, Icon::Back, 0.)
            .clicked
        {
            *a = Act::Back;
        }
        if p.orb(id("keel-help"), x + 84. * u, y, 16. * u, Icon::List, 0.)
            .clicked
        {
            *a = Act::Help;
        }
        if p.orb(id("keel-mail"), x + 133. * u, y, 17. * u, Icon::Share, 0.)
            .clicked
        {
            *a = Act::Mail;
        }
        p.spaced(
            x - 26. * u,
            y + 6. * u,
            18. * u,
            0.24,
            if b.page == Page::Replay {
                "动作回看"
            } else {
                "无火转身"
            },
            Center,
            of(IVORY, 1.),
        );
    }
    fn advice(&self, b: &Bridge, residual: f64) -> String {
        let d = b.flight.dock();
        let t = b.flight.track();
        if b.page == Page::Replay {
            return format!(
                "角动量之和  {:.3}   ·   第 {:.1} 步",
                residual.abs(),
                b.time
            );
        }
        if b.preview.is_some() {
            return "试走中，松手取消。".into();
        }
        if b.damage {
            return "轻点网点设红叉，再点一次修好。".into();
        }
        if b.flight.solved() {
            return format!(
                "对接成功   ·   误差 {:.2}°",
                (t.hull().degrees() - d.target().unwrap()).abs()
            );
        }
        if d.editable() {
            return if b.flight.seal().is_some() {
                "已归位。点「出题」就能隐藏走法。"
            } else if t.count() == 0 {
                "自由围一圈，回到左下角就能出题。"
            } else if t.count() == d.limit() {
                "步数已满。撤步或重画。"
            } else {
                "回到左下角。反向绕圈会抵消。"
            }
            .into();
        }
        if b.hint {
            if let Some(left) = b.flight.remaining() {
                return format!("跟金箭头走，还需 {left} 步。");
            }
            return "剩余步数不够。试着撤一步。".into();
        }
        if t.count() >= d.limit() {
            return if t.closed() {
                "试试反向或改变圈住的格数。"
            } else {
                "配重没回到原位。撤步再试。"
            }
            .into();
        }
        if t.count() == 0 {
            return match d.stage() {
                Some(0) => "先点右边的蓝圈，伸出配重。",
                Some(1) => "向上起步，反向围两格。",
                Some(_) => "避开红叉，回到金点。每格转 4.5°。",
                _ if d.source().is_some() => "取星港偏角，误差不超过 0.4°。",
                _ => "试着转到来信的角度再回到金点。",
            }
            .into();
        }
        if d.stage() == Some(0)
            && t.path()
                .iter()
                .map(|p| p.id())
                .eq([1, 6, 5].into_iter().take(t.count()))
        {
            return [
                "",
                "再点上方蓝圈，扭开配重。",
                "向左收回。此时船头朝向不变。",
                "向下回金点，看看船头。",
            ][t.count()]
            .into();
        }
        if t.closed() {
            return format!("回到起点，净面积 {:+} 格。", t.area());
        }
        "沿亮点回金点。长按可试走。".into()
    }
    fn item(
        &self,
        p: &mut Pen,
        row: u8,
        i: usize,
        n: usize,
        key: &str,
        label: &str,
        active: bool,
    ) -> bool {
        let u = self.u;
        let w = (298. - 6. * (n - 1) as f32) / n as f32;
        p.pill(
            id(key),
            self.gx + u * ((w + 6.) * i as f32 - 149.),
            self.button + u * 47. * f32::from(row),
            w * u,
            41. * u,
            label,
            active,
        )
    }
    fn commands(&self, p: &mut Pen, b: &mut Bridge, a: &mut Act) {
        let d = b.flight.dock();
        let t = b.flight.track();
        let u = self.u;
        if b.page == Page::Replay {
            let len = t.count() as f64;
            if p.slider(
                id("keel-time"),
                self.gx - 135. * u,
                self.button + 20. * u,
                270. * u,
                &mut b.time,
                0.,
                len,
                None,
            ) {
                b.play = false;
            }
            for (i, (key, label, act)) in [
                ("keel-prev", "上一步", Act::Prev),
                (
                    "keel-play",
                    if b.play { "暂停" } else { "播放" },
                    Act::Running,
                ),
                ("keel-next", "下一步", Act::Next),
                ("keel-return", "再画", Act::Back),
            ]
            .into_iter()
            .enumerate()
            {
                if self.item(p, 1, i, 4, key, label, false) {
                    *a = act;
                }
            }
            return;
        }
        for (i, (key, label, act, active)) in [
            ("keel-undo", "撤步", Act::Undo, false),
            ("keel-reset", "重画", Act::Again, false),
            if d.editable() && t.count() == 0 {
                (
                    "keel-edit",
                    if b.damage { "画线" } else { "坏点" },
                    Act::Repair,
                    b.damage,
                )
            } else if d.editable() || b.flight.solved() {
                (
                    "keel-invite",
                    if d.editable() { "出题" } else { "寄回" },
                    Act::Mail,
                    b.flight.solved() || b.flight.seal().is_some(),
                )
            } else {
                (
                    "keel-hint",
                    if b.hint { "收起" } else { "下一点" },
                    Act::Hint,
                    b.hint,
                )
            },
            ("keel-replay", "回看", Act::Replay, false),
        ]
        .into_iter()
        .enumerate()
        {
            if self.item(p, 0, i, 4, key, label, active) {
                *a = act;
            }
        }
        let line = d.stage().map_or_else(
            || d.name().to_owned(),
            |i| format!("{}  {}", i + 1, d.name()),
        );
        if d.stage().is_some() || d.editable() {
            if self.item(
                p,
                1,
                0,
                3,
                "keel-prev",
                if d.stage() == Some(0) {
                    "自由画"
                } else {
                    "上一关"
                },
                false,
            ) {
                *a = Act::Prev;
            }
            if self.item(
                p,
                1,
                2,
                3,
                "keel-next",
                if d.stage() == Some(4) {
                    "自由画"
                } else if d.editable() {
                    "第一关"
                } else {
                    "下一关"
                },
                b.flight.solved(),
            ) {
                *a = Act::Next;
            }
        } else {
            if self.item(p, 1, 0, 3, "keel-leave", "返回", false) {
                *a = Act::Back;
            }
            if self.item(p, 1, 2, 3, "keel-again", "再试", false) {
                *a = Act::Again;
            }
        }
        p.text(
            self.gx,
            self.button + 73. * u,
            14. * u,
            &line,
            Center,
            of(GOLD, 0.94),
        );
    }

    fn readout(&self, p: &mut Pen, b: &Bridge, t: f64, pose: inf_physics::righting::Pose) {
        let (x, y, u) = (self.dial.x, self.read, self.u);
        let d = b.flight.dock();
        let track = b.flight.track();
        let [hull, weights] = pose.angular_momentum();
        let angle = pose.hull.to_degrees();
        let actual = if angle.abs() < 0.005 { 0. } else { angle };
        let goal = d
            .target()
            .map_or_else(|| "自由".into(), |a| format!("目标 {a:+.2}°"));
        let n = if b.page == Page::Replay {
            t.floor() as usize
        } else {
            track.count()
        };
        p.text(x - 143. * u, y, 14.3 * u, &goal, Left, of(GOLD, 1.));
        p.text(
            x + 18. * u,
            y,
            16. * u,
            &format!("{actual:+.2}°"),
            Center,
            of(if b.preview.is_some() { ICE } else { IVORY }, 1.),
        );
        p.text(
            x + 143. * u,
            y,
            14. * u,
            &format!("{n}/{} 步", d.limit()),
            Right,
            of(ICE, 0.93),
        );
        let color = if b.flight.solved() { OK } else { IVORY };
        p.text(
            x,
            self.advice,
            13.2 * u,
            &self.advice(b, hull + weights),
            Center,
            of(color, 0.93),
        );
    }
    fn modal(&self, p: &mut Pen, b: &Bridge, a: &mut Act) {
        let u = self.u;
        let (x, y) = if self.wide {
            ((self.dial.x + self.gx) / 2., self.gy + 49. * u)
        } else {
            (self.gx, (self.title + self.button + 64. * u) / 2.)
        };
        p.dim(id("keel-modal"), 0.87);
        p.panel(x - 152. * u, y - 156. * u, 304. * u, 312. * u);
        if p.orb(
            id("keel-close"),
            x + 126. * u,
            y - 129. * u,
            16. * u,
            Icon::Close,
            0.,
        )
        .clicked
        {
            *a = Act::Back;
        }
        let text = |p: &mut Pen, dy: f32, size: f32, line: &str, color| {
            p.text(x, y + dy * u, size * u, line, Center, of(color, 1.));
        };
        if b.page == Page::Help {
            text(p, -116., 18., "无火转身", GOLD);
            for (i, line) in [
                "白针是船头，金色缺口是方向。",
                "从左下角出发，横竖相邻才能走。",
                "向右伸出配重，向上扭开。",
                "向左收回，再向下扭回。",
                "配重归位，船头却转了 4.5°。",
                "反向围一格就反向转。误差限 0.4°。",
                "按住起点画线，或轻点相邻的蓝圈。",
                "点回看，拖时间条看两边角动量。",
            ]
            .iter()
            .enumerate()
            {
                text(p, -75. + 29. * i as f32, 13.6, line, IVORY);
            }
        } else {
            text(
                p,
                -116.,
                18.,
                if b.share_reply {
                    "寄回航线"
                } else {
                    "寄出问题"
                },
                GOLD,
            );
            let d = b.flight.seal().unwrap_or_else(|| b.flight.dock());
            let angle = d.target().unwrap_or(0.);
            text(
                p,
                -74.,
                16.,
                &format!("{angle:+.2}°    {} 步内", d.limit()),
                IVORY,
            );
            text(
                p,
                -44.,
                13.4,
                if b.share_reply {
                    "对方能拖动时间条重看你的转身。"
                } else {
                    "只带目标与条件，收信人自己画。"
                },
                ICE,
            );
            if b.flight.solved()
                && p.pill(
                    id("keel-flip"),
                    x - 100. * u,
                    y - 20. * u,
                    200. * u,
                    39. * u,
                    if b.share_reply {
                        "改寄问题"
                    } else {
                        "改寄走法"
                    },
                    false,
                )
            {
                *a = Act::Flip;
            }
            for (i, (name, label, act)) in [
                ("keel-copy", "复制", Act::Copy),
                ("keel-send", "分享", Act::Send),
                ("keel-file", "文件", Act::File),
            ]
            .into_iter()
            .enumerate()
            {
                if p.pill(
                    id(name),
                    x + (i as f32 * 94. - 137.) * u,
                    y + 42. * u,
                    86. * u,
                    42. * u,
                    label,
                    i == 1,
                ) {
                    *a = act;
                }
            }
            if let Some((msg, _)) = b.note {
                text(p, 121., 12.8, msg, IVORY);
            }
        }
    }
}

impl Bridge {
    pub(super) fn draw(&mut self, p: &mut Pen) -> Act {
        let l = Layout::new(p);
        let page = self.page;
        let mut act = if page == Page::Pilot {
            l.input(p, self)
        } else {
            self.preview = None;
            Act::None
        };
        if matches!(page, Page::Help | Page::Mail) {
            l.modal(p, self, &mut act);
            return act;
        }
        p.ui.glow(l.gx, l.gy, 3.75 * l.step, of([0.032, 0.13, 0.19], 0.61));
        l.mast(p, self, &mut act);
        l.commands(p, self, &mut act);
        let (track, time) = self.visible();
        let pose = track.sample(time).unwrap();
        let dock = self.flight.dock();
        let done = self.flight.solved() && time >= track.count() as f64;
        l.dial.paint(p, pose, dock.target(), done);
        l.dial.momentum(p, pose, l.u);
        l.plot(p, self, track, time);
        l.readout(p, self, time, pose);
        if let Some((msg, _)) = self.note {
            let (x, y, u) = (l.gx, l.banner, l.u);
            p.ui.rect(
                x - 149. * u,
                y - 19. * u,
                298. * u,
                32. * u,
                12. * u,
                of(INK, 0.99),
            );
            p.text(x, y + 2. * u, 13. * u, msg, Center, of(GOLD, 1.));
        }
        act
    }
}
