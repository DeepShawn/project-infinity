use super::{
    Act, Scope, Voyage,
    art::{self, SEA, THREADS},
};
use crate::{
    app::{
        pen::*,
        touch::{id, nth},
    },
    braid::{self, CAPTURE, MAX},
    facets::TURN,
};
use inf_renderer::Align::{Center, Left, Right};

#[derive(Clone, Copy)]
pub(super) struct Field {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Field {
    pub fn center(self) -> [f32; 2] {
        [self.x + self.w * 0.5, self.y + self.h * 0.5]
    }
    fn label(self, p: &mut Pen, text: &str, y: f32, px: f32, color: [f32; 3], opacity: f32) {
        let size = px * ((self.w - 8.) / p.width(text, px).max(1.)).min(1.);
        p.text(
            self.x + self.w * 0.5,
            y + 0.34 * size,
            size,
            text,
            Center,
            of(color, opacity),
        );
    }
}
const TITLES: [&str; 3] = ["世界校样", "四维拓印", "合唱时钟"];
const SHORT: [&str; 3] = [
    "给三颗星选一条轨道",
    "从三道切痕找回角度",
    "让两把钟在第九拍相遇",
];

impl Voyage {
    pub(super) fn draw(&self, p: &mut Pen, calm: bool) -> Act {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let u = p.u.min(h / 306.).min(w / 298.);
        let mid = l + w * 0.5;
        p.ui.rect(0., 0., p.w, p.h, 0., [0.012, 0.027, 0.061, 1.]);
        let top = t + 56. * u;
        let free = h - 56. * u - 9. * u;
        let land = w > h * 1.22 && w > 508.;
        let (plot, desk) = if land {
            let span = (0.48 * w).min(374. * u).max(244.);
            let px = l + (w - span) * 0.5;
            let size = (w - span - 16. * u).min(free * 1.45);
            let dy = free.min(315. * u).max(210.).min(free);
            (
                Field {
                    x: px - 0.5 * size,
                    y: top,
                    w: size,
                    h: free,
                },
                Field {
                    x: l + w - span + 6. * u,
                    y: top + (free - dy) * 0.5,
                    w: span - 18. * u,
                    h: dy,
                },
            )
        } else {
            let height = (free * 0.40)
                .clamp(223. * u, 295. * u)
                .max(203.)
                .min(free * 0.64);
            let width = (w - 29. * u).min(477. * u);
            (
                Field {
                    x: l + 5. * u,
                    y: top,
                    w: w - 10. * u,
                    h: free - height - 4. * u,
                },
                Field {
                    x: mid - width * 0.5,
                    y: top + free - height,
                    w: width,
                    h: height,
                },
            )
        };
        let header = Field {
            x: l + 62. * u,
            y: t,
            w: w - 124. * u,
            h: 50. * u,
        };
        let time = if calm { 0. } else { p.time as f32 };
        if self.guide {
            header.label(p, "星路手记", t + 25. * u, 17. * u, IVORY, 1.);
            let body = Field {
                x: mid - (w - 42. * u).min(470. * u) * 0.5,
                y: top,
                w: (w - 42. * u).min(470. * u),
                h: free,
            };
            return self.instructions(p, body, u);
        }
        let shown = self.scope.as_ref().filter(|_| self.inside);
        header.label(
            p,
            if shown.is_some() {
                "同一刻"
            } else {
                "星路"
            },
            t + 18. * u,
            18.5 * u,
            IVORY,
            1.,
        );
        let caption = if let Some(scope) = shown {
            let r = &scope.record;
            format!(
                "引力 {}%  ·  初速 {}%  ·  XW {}°",
                r.point.gravity(),
                r.point.speed(),
                i32::from(r.pose[0]) * TURN
            )
        } else {
            let n = self.findings.marks().iter().filter(|s| **s).count();
            format!("同一刻   ·   已收集 {n} / 3")
        };
        header.label(p, &caption, t + 39. * u, 11.3 * u, BRASS, 0.99);
        let mut act = Act::None;
        if let Some(s) = shown {
            s.plot(p, plot, u, time, self.flash);
            let q = p.press(id("seam-orbit"), plot.x, plot.y, plot.w, plot.h);
            if q.down || q.by != [0., 0.] {
                act = Act::Orbit(q.by[0] / u, q.by[1] / u);
            }
            if q.clicked {
                act = Act::ResetView;
            }
            s.panel(self, p, desk, u, &mut act);
        } else {
            art::compass(p, plot, self.findings.marks(), time, u);
            self.itinerary(p, desk, u, &mut act);
            let gap=5.*u;
            let span=((plot.w-5.*gap)/4.).min(111.*u);
            let compact=span<66.*u;
            for (i,(key,label,target)) in [
                ("caustic",if compact {"五影"}else{"一星五影"},Act::Lens),
                ("dark-star",if compact {"暗星"}else{"暗星天平"},Act::Dark),
                ("narrows",if compact {"渡口"}else{"引力渡口"},Act::Narrows),
                ("seventh",if span<102.*u {"第七星"}else{"六站 · 第七星"},Act::Survey)
            ].into_iter().enumerate(){
                let x=plot.x+0.5*(plot.w-span)+(i as f32-1.5)*(span+gap);
                if p.pill(id(key),x,plot.y+3.*u,span,39.*u,label,false){act=target}
            }
        }
        if p.orb(
            id("seam-back"),
            l + 30. * u,
            t + 26. * u,
            17. * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            act = Act::Back;
        }
        if p.orb(
            id("seam-guide"),
            l + w - 30. * u,
            t + 26. * u,
            17. * u,
            Icon::List,
            0.,
        )
        .clicked
        {
            act = Act::Help;
        }
        act
    }
    fn itinerary(&self, p: &mut Pen, f: Field, u: f32, act: &mut Act) {
        let Field { x, y, w, h } = f;
        let known = self.findings.marks();
        let button = (43. * u).max(37.);
        let first = y + 28. * u;
        let stride = (h - button - 8. * u - 28. * u) / 3.;
        let right = x + w;
        let shown = self.scope.as_ref().map(|s| &s.exposure);
        let title = if shown.is_some_and(|q| q.framed()) {
            "三束信号已落在同一个截面上"
        } else if shown.is_some() {
            "三个时刻，能落在同一张底片上吗？"
        } else {
            "找回一条轨道、一个角度和一阵钟声"
        };
        f.label(p, title, y + 9. * u, 14. * u, IVORY, 0.95);
        for i in 0..3 {
            let cy = first + (i as f32 + 0.5) * stride;
            let ink = THREADS[i];
            let active = known[i];
            let q = p.press(
                nth(id("seam-station"), i),
                x,
                cy - stride * 0.5,
                w,
                stride - 1.,
            );
            let px = x + 21. * u;
            let r = 13. * u;
            if i < 2 {
                p.ui.line(px, cy + r, px, cy + stride - r, 0.86 * u, of(ink, 0.36));
            }
            if active || q.down {
                p.ui.glow(px, cy, r * 2.3, of(ink, 0.28));
            }
            p.ui.ring(
                px,
                cy,
                r,
                1.05 * u,
                of(ink, if active { 0.93 } else { 0.62 }),
            );
            if active {
                p.icon(Icon::Check, px, cy, 6. * u, of(ink, 1.));
            } else {
                p.text(
                    px,
                    cy + 4.2 * u,
                    12.8 * u,
                    &(i + 1).to_string(),
                    Center,
                    of(ink, 0.99),
                );
            }
            let small = w < 304. * u;
            let base = if small { cy - 3. * u } else { cy + 5. * u };
            p.text(
                x + 45. * u,
                base,
                14.8 * u,
                TITLES[i],
                Left,
                of(IVORY, if q.down { 0.58 } else { 1. }),
            );
            let detail = match i {
                0 => self
                    .findings
                    .point
                    .map(|q| format!("引力 {}%  初速 {}%", q.gravity(), q.speed())),
                1 => self
                    .findings
                    .pose
                    .map(|q| format!("镜中两面   XW {}°", i32::from(q[0]) * TURN)),
                _ => self
                    .findings
                    .chamber
                    .map(|_| "第九拍   门已打开".to_owned()),
            };
            let note = detail.as_deref().unwrap_or(SHORT[i]);
            let col = if active { ink } else { mix(IVORY, INK, 0.24) };
            let (sx, sy, align, span) = if small {
                (x + 45. * u, cy + 12. * u, Left, w - 74. * u)
            } else {
                (right - 29. * u, cy + 4. * u, Right, w - 146. * u)
            };
            let size = 11.8 * u * (span / p.width(note, 11.8 * u).max(1.)).min(1.);
            p.text(sx, sy, size, note, align, of(col, 0.95));
            p.icon(Icon::Next, right - 10. * u, cy, 6.4 * u, of(ink, 0.96));
            if q.clicked {
                *act = Act::Seek(i);
            }
        }
        let label = if let Some(k) = self.findings.next() {
            format!("前往{}", TITLES[k])
        } else if shown.is_some_and(|e| e.pins() == 3) {
            "重看这一刻".into()
        } else if shown.is_some_and(|e| e.pins() > 0) {
            "继续对齐".into()
        } else {
            "进入同一刻".into()
        };
        let gap=(6.*u).min(0.022*w);
        let left = 0.39 * w;
        let sea=0.26*w;
        let shot=x+left+sea+2.*gap;
        let foot = y + h - button;
        if p.pill(id("seam-go"), x, foot, left, button, &label, true) {
            *act = Act::Enter
        }
        if p.pill(
            id("phase-sea"),
            x + left + gap,
            foot,
            sea,
            button,
            "相位海",
            false,
        ) {
            *act = Act::Sea
        }
        if p.pill(id("sling"),shot,foot,x+w-shot,button,"一箭双界",false) {
            *act=Act::Sling
        }
    }
    fn instructions(&self, p: &mut Pen, f: Field, u: f32) -> Act {
        let tip = if self.inside {
            [
                "三颗星沿三个彩色的轨迹飞行。大圆环是它们各自发出信号的位置，小绿环是切面与轨迹相交的位置。",
                "拖动下方刻度，让亮起的信号贴上青色网面。虚线越短越好。轻点加减号能微调半度或一格。",
                "固定第一点后，面绕它转。再固定第二点，就只能绕两点的连线转。每个已固定的信号都会留在面上。",
                "拖星图换视角，轻点回正。这里把时间画在第四维，改变的是观测截面，原来的钟还在各自的时刻响起。",
            ]
        } else {
            [
                "进入世界校样第一题，让一颗星越过圆界。按提交反例，留下你找到的那组引力和初速。",
                "四维拓印第一题要同时贴合三道切痕。核对完成后，你找到的角度会带到星路。",
                "进入合唱时钟，点时钟，调好两道回声。门开后走到光里。回到星路，三颗星会收到三个不同的时刻。",
                "三站可以任选顺序。收齐后进入同一刻。试着让三个时刻都出现在同一张底片上。",
            ]
        };
        let button = (42. * u).max(37.);
        let span = (f.h - button - 8. * u) * 0.25;
        for (i, text) in tip.iter().enumerate() {
            let y = f.y + i as f32 * span;
            let color = THREADS.get(i).copied().unwrap_or(SEA);
            let mut size = 14. * u;
            while p.lines(text, size, f.w) as f32 * size * 1.36 > span - 3. * u && size > 9. * u {
                size -= 0.4 * u;
            }
            p.para(
                f.center()[0],
                y + size,
                f.w,
                size,
                1.36,
                text,
                Center,
                of(color, 0.99),
            );
        }
        if p.pill(
            id("seam-close"),
            f.x,
            f.y + f.h - button,
            f.w,
            button,
            "回到星路",
            true,
        ) {
            Act::Back
        } else {
            Act::None
        }
    }
}

impl Scope {
    fn panel(&self, owner: &Voyage, p: &mut Pen, f: Field, u: f32, action: &mut Act) {
        let Field { x, y, w, h } = f;
        let q = &self.exposure;
        let r = &self.record;
        let half = 0.5 * w;
        let button = (42. * u).max(37.).min(h * 0.21);
        let primary = y + h - button;
        let gap = (7. * u).max(5.);
        let other = primary - button - gap;
        let top = other - y;
        if q.pins() == 3 {
            let hits = self.sightings();
            let n = hits.len();
            f.label(p, "三束信号，同一个截面", y + top * 0.14, 17. * u, SEA, 1.);
            let mut counts = [0; 3];
            for (i, _) in &hits {
                counts[*i] += 1;
            }
            let line = if n > 3 {
                format!(
                    "三条轨迹上有 {}、{}、{} 个交点",
                    counts[0], counts[1], counts[2]
                )
            } else {
                "每条星轨都被切到了一次".into()
            };
            f.label(p, &line, y + top * 0.39, 13.5 * u, IVORY, 0.93);
            if let Some(&(i, e)) = hits.get(self.chosen) {
                let year = e.tick / TICKS_F;
                let label = if e.span() {
                    format!("第 {:.1} 到 {:.1} 步 · 重合", e.tick, e.until)
                } else {
                    format!("第 {:.2} 步    ·    {:.3} 年", e.tick, year)
                };
                f.label(
                    p,
                    &format!("{} 号星    {label}", i + 1),
                    y + top * 0.65,
                    14.5 * u,
                    THREADS[i],
                    1.,
                );
                f.label(
                    p,
                    "看光圈里的星，点下一处比较时刻",
                    y + top * 0.86,
                    11.7 * u,
                    IVORY,
                    0.76,
                );
            }
            if p.pill(
                id("seam-inspect"),
                x,
                other,
                w,
                button,
                &format!("下一处交点     {} / {n}", self.chosen + 1),
                true,
            ) {
                *action = Act::Examine;
            }
            let third = (w - 2. * gap) / 3.;
            for (i, (key, label, event)) in [
                ("seam-undo", "松开一点", Act::Undo),
                ("seam-again", "重来", Act::Again),
                ("seam-end", "回星路", Act::Back),
            ]
            .into_iter()
            .enumerate()
            {
                if p.pill(
                    id(key),
                    x + (third + gap) * i as f32,
                    primary,
                    third,
                    button,
                    label,
                    false,
                ) {
                    *action = event;
                }
            }
            return;
        }
        let mut counts = [0; 3];
        let cut = q.cut(r);
        let k = q.pins();
        let difference = q.gap(r);
        let fits = difference.abs() <= CAPTURE;
        let col = if fits { SEA } else { THREADS[k] };
        let mark = q.mark();
        let slider = other - 0.5 * button - gap;
        let room = slider - y - 0.5 * button;
        for (i, line) in r.stars.iter().enumerate() {
            braid::crossings(line, cut, |_| counts[i] += 1);
            let band = Field {
                x: x + w * i as f32 / 3.,
                y,
                w: w / 3.,
                h: room,
            };
            let text = if i < k {
                format!("{} 已固定", i + 1)
            } else {
                format!("{} 号 · {} 步", i + 1, r.ticks[i])
            };
            band.label(
                p,
                &text,
                y + room * 0.15,
                12.2 * u,
                if i < k { SEA } else { THREADS[i] },
                if i <= k { 1. } else { 0.6 },
            );
            let cx = band.center()[0];
            let a = band.w * 0.405;
            p.ui.line(
                cx - a,
                y + room * 0.35,
                cx + a,
                y + room * 0.35,
                if i == k { 1.8 } else { 0.85 },
                of(THREADS[i], if i == k { 0.82 } else { 0.25 }),
            );
        }
        let title = ["平移切面", "绕第一点旋转", "绕连线旋转"][k];
        let value = if k == 0 {
            format!("{:.2}", f32::from(mark) * 0.01)
        } else {
            format!("{:.1}°", f32::from(mark) * 0.5)
        };
        let reading = if fits {
            "已经贴合".into()
        } else {
            format!("间距 {:.3}", difference.abs())
        };
        f.label(
            p,
            &format!("{title}    {value}    ·    {reading}"),
            y + room * 0.58,
            14.5 * u,
            col,
            0.99,
        );
        let text = if fits {
            format!("固定第 {} 个信号，保留这次相交", k + 1)
        } else if self.hint {
            if q.nudge(r) > 0 {
                "向右拨，靠近以后点加号微调".into()
            } else {
                "向左拨，靠近以后点减号微调".into()
            }
        } else if owner.deny > 0. {
            "间距降到 0.028 以内才能固定".into()
        } else {
            format!(
                "切到了 {} 处 · 让虚线缩短到零",
                counts.iter().sum::<usize>()
            )
        };
        f.label(p, &text, y + room * 0.86, 11.7 * u, IVORY, 0.83);
        let side = (42. * u).max(40.);
        for (cx, key, inc, sign) in [
            (x + side * 0.5, "seam-minus", -1, Icon::Minus),
            (x + w - side * 0.5, "seam-plus", 1, Icon::Plus),
        ] {
            if p.orb(id(key), cx, slider, 16.5 * u, sign, 0.).clicked {
                *action = Act::Move(mark + inc);
            }
        }
        let start = x + side + gap;
        let span = w - 2. * (side + gap);
        p.ui.line(start, slider, start + span, slider, u, of(BLUE, 0.34));
        for i in 0..=24 {
            let pos = start + span * i as f32 / 24.;
            let length = if i % 6 == 0 { 6. } else { 2.5 } * u;
            p.ui.line(
                pos,
                slider - length,
                pos,
                slider + length,
                0.86 * u,
                of(IVORY, 0.64),
            );
        }
        let px = start + (0.5 + 0.5 * f32::from(mark) / f32::from(MAX)) * span;
        p.ui.glow(px, slider, 16. * u, of(col, 0.42));
        p.ui.disc(px, slider, 6. * u, of(INK, 1.));
        p.ui.ring(px, slider, 5.8 * u, 1.5 * u, of(col, 1.));
        let bar = p.press(id("seam-dial"), start, slider - button * 0.5, span, button);
        if bar.clicked || bar.down {
            let next = (2. * (bar.at[0] - start) / span - 1.).clamp(-1., 1.) * f32::from(MAX);
            *action = Act::Move(next.round() as i16);
        }
        let btn = if q.framed() {
            (w - 2. * gap) / 3.
        } else {
            half - gap * 0.5
        };
        if p.pill(
            id("seam-undo"),
            x,
            other,
            btn,
            button,
            if k > 0 { "松开一点" } else { "重置" },
            false,
        ) {
            *action = if k > 0 { Act::Undo } else { Act::Again };
        }
        if p.pill(
            id("seam-hint"),
            x + btn + gap,
            other,
            btn,
            button,
            if self.hint {
                "藏起提示"
            } else {
                "看提示"
            },
            self.hint,
        ) {
            *action = Act::Hint
        }
        if q.framed()
            && p.pill(
                id("seam-recall"),
                x + w - btn,
                other,
                btn,
                button,
                "取回底片",
                false,
            )
        {
            *action = Act::Recall;
        }
        let label = if k == 2 {
            "固定并显影".to_string()
        } else {
            format!("固定第 {} 个信号", k + 1)
        };
        if p.pill(id("seam-pin"), x, primary, w, button, &label, fits) {
            *action = Act::Pin;
        }
    }
}
const TICKS_F: f64 = crate::axiom::TICKS as f64;
