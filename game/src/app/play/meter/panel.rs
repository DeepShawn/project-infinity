use super::*;
use inf_renderer::ui::Rgba;
const MINT: [f32; 3] = [0.52, 0.91, 0.78];
const CORAL: [f32; 3] = [1., 0.57, 0.44];
const BANDS: [[f32; 3]; 4] = [BRASS, BLUE, MINT, CORAL];

fn text(p: &mut Pen, x: f32, y: f32, w: f32, px: f32, s: &str, color: Rgba) {
    let size = px * (w / p.width(s, px).max(1.)).min(1.);
    p.text(x, y + size * 0.33, size, s, Align::Center, color);
}
fn sight(p: &mut Pen, x: f32, y: f32, mounted: bool) {
    let u = p.u;
    let c = if mounted { BRASS } else { MINT };
    for (a, b) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
        p.ui.line(
            x + a * 12. * u,
            y + b * 12. * u,
            x + a * 22. * u,
            y + b * 22. * u,
            1.6,
            of(INK, 0.8),
        );
        p.ui.line(
            x + a * 12. * u,
            y + b * 12. * u,
            x + a * 21. * u,
            y + b * 21. * u,
            1.,
            of(c, 1.),
        );
    }
    p.ui.ring(x, y, 10. * u, 2., of(INK, 0.7));
    p.ui.ring(x, y, 10. * u, 1., of(c, 0.9));
    p.ui.disc(x, y, 1.6 * u, of(c, 1.));
}

/// Space occupied by the scope below or beside the real room. All offsets
/// are in points, including on high-DPI displays with a reduced scene LOD.
#[derive(Clone, Copy)]
struct Layout {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    safe: [f32; 4],
    u: f32,
    side: bool,
    split: bool,
    wire: bool,
    compact: bool,
}
impl Layout {
    fn new(p: &Pen, wire: bool) -> Self {
        let [l, t, r, b] = p.safe;
        let (aw, ah) = (p.w - l - r, p.h - t - b);
        let u = p.u.min(aw / 350.).min(ah / 370.).max(0.2);
        let side = aw > 610. * u && aw > ah * 1.14;
        let w = if side {
            (aw * 0.39).min(373. * u)
        } else {
            (aw - 24. * u).min(458. * u)
        };
        let compact = !side && ah < (if wire { 636. } else { 498. }) * u;
        // On square displays keep the ray centre visible between the
        // connection strip and the measurement dial.
        let split = !side && wire && ah < 518. * u;
        let h = (if compact { 152. } else { 217. } + if wire && !split { 64. } else { 0. }) * u;
        let x = if side {
            p.w - r - w - 12. * u
        } else {
            l + (aw - w) * 0.5
        };
        let y = if side {
            t + (ah - h) * 0.5
        } else {
            p.h - b - h - 6. * u
        };
        Self {
            x,
            y,
            w,
            h,
            safe: p.safe,
            u,
            side,
            split,
            wire,
            compact,
        }
    }
    fn mat(&self, p: &mut Pen) {
        let Self {
            x,
            y,
            w,
            h,
            u,
            side,
            ..
        } = *self;
        if side {
            p.ui.grad(
                0.,
                0.,
                x,
                p.safe[1] + 83. * u,
                0.,
                of(INK, 0.9),
                of(INK, 0.),
            );
            p.ui.rect(x - 10. * u, 0., p.w - x + 10. * u, p.h, 0., of(INK, 0.935));
            p.ui.line(x - 10. * u, 0., x - 10. * u, p.h, 1., of(BRASS, 0.46));
        } else {
            let top = if self.split { p.safe[1] + 124. * u } else { 0. };
            if self.split {
                p.ui.rect(0., 0., p.w, top, 0., of(INK, 0.96));
            }
            p.ui.grad(
                0.,
                top,
                p.w,
                if self.split {
                    24. * u
                } else {
                    p.safe[1] + 86. * u
                },
                0.,
                of(INK, 0.96),
                of(INK, 0.),
            );
            p.ui.grad(
                0.,
                y - 42. * u,
                p.w,
                42. * u,
                0.,
                of(INK, 0.),
                of(INK, 0.955),
            );
            p.ui.rect(0., y, p.w, p.h - y, 0., of(INK, 0.955));
            p.ui.line(x, y, x + w, y, 1., of(BRASS, 0.34));
        }
        p.touch.area(id("ruler-panel"), x, y, w, h);
    }
    fn inner(&self) -> (f32, f32, f32) {
        (
            self.x + 8. * self.u,
            self.w - 16. * self.u,
            self.x + 0.5 * self.w,
        )
    }
}

/// Real distances up to the closing point. Lighter intervals show
/// explicitly labelled extrapolation of the measured circuit, if any.
fn spans(p: &mut Pen, l: Layout, r: &Reading, unit: f64, laps: u32) {
    let (x, w, m) = l.inner();
    let u = l.u;
    let y = l.y + 77. * u;
    let mut parts = Vec::new();
    let mut total = 0.;
    for leg in &r.legs {
        let d = leg.apparent() / unit;
        if d > 1e-12 {
            parts.push((d, false));
            total += d;
        }
    }
    let mut limit = None;
    if let End::Loop(c) = r.end {
        if let Extent::Finite(v) = c.extent {
            limit = Some(v / unit)
        }
        for n in 2..=laps.max(4) {
            let Some(v) = c.after(n) else { break };
            let d = v / unit - total;
            if d <= 1e-9 || !d.is_finite() {
                break;
            }
            parts.push((d, true));
            total += d;
        }
    }
    let max = limit.unwrap_or(total).max(total).max(1e-9);
    let pos = |d: f64| x + w * (d / max).clamp(0., 1.) as f32;
    p.ui.line(x, y, x + w, y, 1., of(IVORY, 0.22));
    let mut at = 0.;
    for (i, &(v, projected)) in parts.iter().enumerate() {
        let a = pos(at);
        at += v;
        let b = pos(at);
        let color = BANDS[i % 4];
        if b - a > 1. {
            p.ui.rect(
                a,
                y - 3. * u,
                (b - a - 1.).max(0.1),
                6. * u,
                0.85 * u,
                of(color, if projected { 0.38 } else { 0.86 }),
            );
            p.ui.line(a, y - 6. * u, a, y + 7. * u, 0.7, of(color, 0.7));
            let label = distance(v);
            if b - a > p.width(&label, 11.5 * u) + 7. * u {
                text(
                    p,
                    (a + b) * 0.5,
                    y - 14. * u,
                    b - a,
                    11.5 * u,
                    &label,
                    of(color, 0.98),
                );
            }
        }
    }
    if let Some(end) = limit {
        p.ui.line(
            pos(end),
            y - 7. * u,
            pos(end),
            y + 7. * u,
            1.3,
            of(BRASS, 1.),
        );
    }
    if let End::Loop(c) = r.end
        && let Some(v) = c.after(laps)
    {
        let q = pos(v / unit);
        p.ui.disc(q, y, 5.6 * u, of(INK, 1.));
        p.ui.ring(q, y, 4.2 * u, 1.4, of(IVORY, 1.));
    } else {
        let s = format!(
            "实测 {} 段，共 {} 米",
            r.legs.len(),
            distance(r.distance() / unit)
        );
        text(p, m, y + 20. * u, w, 12. * u, &s, of(IVORY, 0.8));
    }
}

impl Meter {
    /// A pair of real gate IDs. Tapping the same end twice disconnects it.
    fn wire(&mut self, p: &mut Pen, l: Layout, s: &Session, cmds: &mut Vec<Cmd>) {
        let c = s.now();
        let sh = &c.sheets[sheet(s)];
        let (x, w, mid) = l.inner();
        let u = l.u;
        let y = if l.split {
            l.safe[1] + 88. * u
        } else {
            l.y + l.h - 91. * u
        };
        let count = c.level.portals.len();
        let step = w / count as f32;
        let center = |i: usize| x + step * (i as f32 + 0.5);
        for (i, g) in c.level.portals.iter().enumerate() {
            let j = sh.links[i];
            let pair = j.map_or(i, |k| i.min(k as usize));
            let selected = self.selected == Some(i as u16);
            let color = if selected {
                IVORY
            } else if j.is_some() {
                BANDS[pair % 4]
            } else {
                BLUE
            };
            if let Some(k) = j
                && (k as usize) > i
            {
                let (a, b) = (center(i), center(k as usize));
                let dy = if (k as usize) - i > 1 { 14. } else { 6. };
                let bend = y - 17. * u - dy * u;
                p.ui.line(a, y - 14. * u, a, bend, 1., of(color, 0.7));
                p.ui.line(b, y - 14. * u, b, bend, 1., of(color, 0.7));
                p.ui.line(a, bend, b, bend, 1., of(color, 0.7));
            }
            let x = center(i);
            let q = p.press(
                nth(id("ruler-port"), i),
                x - step * 0.5 + 1.,
                y - 20. * u,
                step - 2.,
                40. * u,
            );
            let left = x - step * 0.5 + 3. * u;
            let radius = 7. * u;
            p.ui.rect(
                left,
                y - 15. * u,
                step - 6. * u,
                31. * u,
                radius,
                of(color, if selected || q.down { 0.28 } else { 0.08 }),
            );
            p.ui.stroke(
                left,
                y - 15. * u,
                step - 6. * u,
                31. * u,
                radius,
                1.,
                of(color, if selected { 1. } else { 0.47 }),
            );
            let label = format!("{} {:.2}", MARKS[i], 2. * g.gate.half.x);
            text(p, x, y, step - 9. * u, 13. * u, &label, of(color, 1.));
            if q.clicked && cmds.is_empty() {
                self.warned = false;
                if let Some(a) = self.selected.take() {
                    cmds.push(if a == i as u16 {
                        Cmd::Unsew(a)
                    } else {
                        Cmd::Sew(a, i as u16)
                    });
                } else {
                    self.selected = Some(i as u16);
                    p.play(Kind::Tick, 0.75, 1.);
                }
            }
        }
        let hint = if self.selected.is_some() {
            "再点一门连通 · 同门断开"
        } else {
            "点两门接线 · 数字是门宽（米）"
        };
        text(p, mid, y + 29. * u, w, 11.5 * u, hint, of(IVORY, 0.74));
    }

    fn help_sheet(&mut self, p: &mut Pen) {
        let [l, t, r, b] = p.safe;
        let w = p.w - l - r;
        let h = p.h - t - b;
        let u = p.u.min(w / 350.).min(h / 339.);
        let m = l + 0.5 * w;
        let width = w.min(494. * u) - 28. * u;
        let y = t + h * 0.5;
        p.dim(id("ruler-help-shade"), 0.94);
        p.spaced(
            m,
            y - 130. * u,
            20. * u,
            0.2,
            "闭路测量员",
            Align::Center,
            of(BRASS, 1.),
        );
        let prose = "随身尺从眼睛出发。拖动准星可量墙、物体和门后的距离。测站有固定的起点与方向。\n\n过门时，出口若比入口宽两倍，尺也变长两倍。此后长八米的廊道，换算回去只走了四米。\n\n同一点、同一方向再进同一扇门，光路闭合。拖动圈数，看总长收束到尽头，或一直增长。淡色段是按原路推算的后续路程。\n\n量尺会暂停时间。每次接线、断开或留印走一拍。只有测到目标才能留印。";
        p.para(
            m - width * 0.5,
            y - 100. * u,
            width,
            13. * u,
            1.42,
            prose,
            Align::Left,
            of(IVORY, 0.95),
        );
        if p.pill(
            id("ruler-help-close"),
            m - 55. * u,
            y + 117. * u,
            110. * u,
            36. * u,
            "继续测量",
            true,
        ) || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            self.help = false
        }
    }
}

impl Meter {
    fn dial(&mut self, p: &mut Pen, l: Layout, r: &Reading, scale: f64) {
        let (x, w, m) = l.inner();
        let u = l.u;
        let y = l.y + (if l.compact { 66. } else { 131. }) * u;
        if !l.compact {
            spans(p, l, r, scale, self.laps);
        }
        if let End::Loop(c) = r.end {
            let n = self.laps;
            let minus = p
                .sign(id("ruler-minus"), x + 18. * u, y, 15. * u, "−", 0.)
                .clicked;
            let plus = p
                .sign(id("ruler-plus"), x + w - 18. * u, y, 15. * u, "+", 0.)
                .clicked;
            let start = x + 48. * u;
            let span = w - 96. * u;
            let q = p.press(
                id("ruler-laps"),
                start - 8. * u,
                y - 17. * u,
                span + 16. * u,
                34. * u,
            );
            let at = |i: u32| start + i as f32 * span / 16.;
            if minus {
                self.laps = self.laps.saturating_sub(1)
            }
            if plus {
                self.laps = (self.laps + 1).min(16)
            }
            if q.down || q.clicked {
                self.laps = (((q.at[0] - start) / span).clamp(0., 1.) * 16.).round() as u32;
            }
            if self.laps != n {
                p.play(Kind::Tick, 0.6, 0.8 + 0.035 * self.laps as f32)
            }
            for i in 0..=16 {
                let h = if i % 4 == 0 { 7. } else { 3.5 };
                p.ui.line(
                    at(i),
                    y - h * u,
                    at(i),
                    y + h * u,
                    1.,
                    of(if i <= self.laps { BRASS } else { IVORY }, 0.57),
                );
            }
            p.ui.disc(at(self.laps), y, 5.5 * u, of(INK, 1.));
            p.ui.ring(at(self.laps), y, 5.5 * u, 1.4, of(BRASS, 1.));
            let v = c.after(self.laps).map_or("超出范围".into(), |d| {
                format!("{} 米", distance(d / scale))
            });
            let s = format!(
                "{} {} 圈后 · {v}",
                if self.laps > 1 { "推算" } else { "实测" },
                self.laps
            );
            text(p, m, y - 24. * u, w - 59. * u, 13. * u, &s, of(IVORY, 0.97));
        } else {
            let line = if self.station.is_none() {
                "拖动准星测量 · 当前时刻已暂停"
            } else if l.wire {
                "光路未闭合 · 改接下方门对"
            } else {
                "光路未闭合 · 检查遮挡物"
            };
            text(p, m, y - 3. * u, w, 13. * u, line, of(IVORY, 0.83));
        }
    }

    fn actions(
        &mut self,
        p: &mut Pen,
        l: Layout,
        s: &Session,
        r: &Reading,
        cmds: &mut Vec<Cmd>,
    ) -> bool {
        let (x, w, mid) = l.inner();
        let u = l.u;
        let y = l.y + l.h - 40. * u;
        let c = s.now();
        let stations = &c.built.stations;
        let n = stations.len();
        let gap = 7. * u;
        let slots = if n > 1 { 3. } else { 2. };
        let width = (w - (slots - 1.) * gap) / slots;
        if let Some(i) = self.station {
            if p.pill(id("ruler-free"), x, y, width, 35. * u, "随身尺", false) {
                self.station = None;
                self.warned = false;
                self.selected = None;
                self.origin = [0.; 2];
            }
            if n > 1
                && p.pill(
                    id("ruler-next"),
                    x + gap + width,
                    y,
                    width,
                    35. * u,
                    &format!("测站 {} →", MARKS[(i + 1) % n]),
                    false,
                )
            {
                self.station = Some((i + 1) % n);
                self.selected = None;
                self.warned = false;
                p.play(Kind::Choose, 0.6, 1.);
            }
            let stamped = self.stamped(s);
            let met = stations[i].goal.holds(r);
            let sh = &c.sheets[sheet(s)];
            let done = stations.iter().all(|t| sh.levers & t.bit != 0);
            let cmd = if done {
                "走向光心"
            } else if stamped {
                "已留印"
            } else if self.warned && !met {
                "尚未匹配"
            } else {
                "留印"
            };
            if p.pill(
                id("ruler-stamp"),
                x + w - width,
                y,
                width,
                35. * u,
                cmd,
                met || done,
            ) && cmds.is_empty()
            {
                if done {
                    return true;
                }
                if !stamped {
                    self.warned = !met;
                    cmds.push(Cmd::Survey(i as u8));
                }
            }
        } else {
            if p.pill(id("ruler-center"), x, y, width, 35. * u, "准星居中", false) {
                self.origin = [0.; 2];
            }
            if n > 0 {
                if p.pill(
                    id("ruler-fixed"),
                    mid + gap * 0.5,
                    y,
                    width,
                    35. * u,
                    "回到测站",
                    true,
                ) {
                    self.open(s);
                }
            } else if p.pill(
                id("ruler-return"),
                mid + gap * 0.5,
                y,
                width,
                35. * u,
                "继续行走",
                true,
            ) {
                return true;
            }
        }
        false
    }

    pub(in crate::app::play) fn frame(
        &mut self,
        cx: &mut Cx,
        s: &Session,
        tan: [f64; 2],
        cmds: &mut Vec<Cmd>,
    ) -> bool {
        self.tangent = tan;
        let c = s.now();
        let mount = self.mounted(s);
        let wire = mount.is_some()
            && c.level.powers & power::FOLD != 0
            && (2..=4).contains(&c.level.portals.len())
            && c.level.portals.iter().all(|q| q.free);
        let mut p = cx.pen();
        if self.help {
            self.help_sheet(&mut p);
            return false;
        }
        let l = Layout::new(&p, wire);
        p.u = l.u;
        let [left, top, right, _] = l.safe;
        let u = l.u;
        let edge = if l.side { l.x - 9. * u } else { p.w - right };
        let head = top + 29. * u;
        let wide = edge - left;
        let free = mount.is_none();
        p.block(id("ruler-field"));
        if free && let Some(q) = p.touch.on(id("ruler-field")) {
            let bottom = if l.side { p.h - p.safe[3] } else { l.y };
            let x = q.pos[0].clamp(left + 15. * u, (edge - 15. * u).max(left + 15. * u));
            let y = q.pos[1].clamp(top + 64. * u, (bottom - 15. * u).max(top + 64. * u));
            self.origin = [(2. * x / p.w - 1.) as f64, (1. - 2. * y / p.h) as f64];
        }
        let [x, y] = if free { self.origin } else { [0., 0.] };
        let (x, y) = ((1. + x as f32) * p.w * 0.5, (1. - y as f32) * p.h * 0.5);
        sight(&mut p, x, y, !free);
        l.mat(&mut p);
        if p.orb(
            id("ruler-back"),
            left + 27. * u,
            head,
            17. * u,
            Icon::Back,
            0.,
        )
        .clicked
            || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            return true;
        }
        if p.sign(id("ruler-help"), edge - 27. * u, head, 16. * u, "?", 0.)
            .clicked
        {
            self.help = true
        }
        let label = match (mount, self.station) {
            (Some(t), Some(i)) => format!("测站 {} · 目标 {}", MARKS[i], extent(t.goal)),
            _ => "随身尺 · 画面已暂停".into(),
        };
        text(
            &mut p,
            left + wide * 0.5,
            head,
            wide - 105. * u,
            16.5 * u,
            &label,
            of(IVORY, 1.),
        );
        let Some(r) = self.read(s) else { return false };
        let (_, w, mid) = l.inner();
        let scale = self.eye(s).3;
        let (caption, explanation, tone) = match r.end {
            End::Loop(q) => {
                let note = format!("每圈过 {} 门 · 尺长 ×{}", q.period, distance(q.ratio));
                match q.extent {
                    Extent::Finite(v) => (format!("尽头  {} 米", distance(v / scale)), note, MINT),
                    Extent::Infinite => ("发散  ∞".into(), note, BRASS),
                    Extent::Indeterminate => ("未定".into(), "比例过于接近 1".into(), BLUE),
                }
            }
            other => {
                let what = match other {
                    End::Hit(What::Body(_)) => "物体",
                    End::Hit(What::Solid(_)) => "实体表面",
                    End::Range => "超出量程",
                    _ => "尚未测完",
                };
                let prefix = if matches!(other, End::Hit(_)) {
                    ""
                } else {
                    "至少 "
                };
                (
                    format!("{prefix}{} 米", distance(r.distance() / scale)),
                    format!("{what} · 已过 {} 门", r.crossings()),
                    if free { IVORY } else { CORAL },
                )
            }
        };
        let mark = if self.stamped(s) { "已留印 · " } else { "" };
        if l.compact {
            text(
                &mut p,
                mid,
                l.y + 17. * u,
                w,
                14. * u,
                &format!("{mark}{caption} · {explanation}"),
                of(tone, 1.),
            );
        } else {
            text(
                &mut p,
                mid,
                l.y + 20. * u,
                w,
                21. * u,
                &caption,
                of(tone, 1.),
            );
            text(
                &mut p,
                mid,
                l.y + 43. * u,
                w,
                12.4 * u,
                &format!("{mark}{explanation}"),
                of(IVORY, 0.85),
            );
        }
        self.dial(&mut p, l, &r, scale);
        if wire {
            self.wire(&mut p, l, s, cmds)
        }
        self.actions(&mut p, l, s, &r, cmds)
    }
}
