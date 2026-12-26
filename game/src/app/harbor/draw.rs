//! The two clocks share one graduated rule, sized for the shorter edge.
use super::{Action, Harbor, Mode};
use crate::app::{
    Cx,
    pen::*,
    touch::{Key, id, nth},
};
use crate::harbor::{LENGTH, STEP};
use inf_renderer::Align;

pub(super) struct Layout {
    pub field: [f32; 4],
    pub u: f32,
    pub wide: bool,
    pub top: f32,
    pub strip: [f32; 3],
    pub x: f32,
    pub y: f32,
    pub w: f32,
}
impl Layout {
    pub fn new(cx: &Cx) -> Self {
        let [l, t, r, b] = cx.safe;
        let (w, h) = (cx.w - l - r, cx.h - t - b);
        let wide = w > 1.22 * h && w > 480.;
        let u =
            cx.u.min(w / 337.)
                .min(if wide { h / 289. } else { h / 449. });
        let pad = 16. * u;
        let width = if wide {
            (w * 0.43).clamp(271. * u, 390. * u)
        } else {
            (w - 2. * pad).min(480. * u)
        };
        let x = if wide {
            l + w - width - pad
        } else {
            l + (w - width) * 0.5
        };
        let y = if wide {
            t + (h - 196. * u) * 0.5 + 26. * u
        } else {
            t + h - 206. * u
        };
        let strip = [x, if wide { y - 55. * u } else { t + 52. * u }, width];
        let field = if wide {
            [l, t + 50. * u, x - l - pad, h - 84. * u]
        } else {
            [l, t + 92. * u, w, (y - t - 125. * u).max(70. * u)]
        };
        Self {
            field,
            u,
            wide,
            top: t,
            strip,
            x,
            y,
            w: width,
        }
    }
}

pub(super) fn label(p: &mut Pen, at: [f32; 2], width: f32, px: f32, text: &str, color: [f32; 4]) {
    let size = px * (width / p.width(text, px).max(0.1)).min(1.);
    p.text(at[0], at[1] + 0.36 * size, size, text, Align::Center, color);
}

pub(super) fn rule(
    p: &mut Pen,
    name: &str,
    at: [f32; 4],
    bounds: (i16, i16, i16),
    accent: [f32; 3],
) -> Option<i16> {
    let [x, y, w, u] = at;
    let (lo, hi, current) = bounds;
    if hi <= lo {
        return None;
    }
    let a = x + 50. * u;
    let b = x + w - 50. * u;
    let spot = |i: i16| a + (b - a) * f32::from(i - lo) / f32::from(hi - lo);
    let hit = p.press(id(name), a - 6. * u, y - 20. * u, b - a + 12. * u, 40. * u);
    let step = if hi - lo > 60 { 3 } else { 1 };
    for i in (lo..=hi).step_by(step) {
        let t = spot(i);
        let h = if i == 0 {
            10.
        } else if i.rem_euclid(5 * step as i16) == 0 {
            7.
        } else {
            3.8
        };
        p.ui.line(
            t,
            y - h * u,
            t,
            y + h * u,
            1.,
            of(
                if i <= current { accent } else { IVORY },
                if i <= current { 0.86 } else { 0.32 },
            ),
        );
    }
    let v = spot(current);
    p.ui.line(a, y, b, y, 1., of(IVORY, 0.14));
    p.ui.glow(v, y, 22. * u, of(accent, 0.35));
    p.ui.disc(v, y, 4. * u, of(IVORY, 1.));
    p.ui.ring(v, y, 10. * u, 1., of(accent, 0.85));
    let dec = p
        .orb(id("ferry-dec"), x + 19. * u, y, 16.5 * u, Icon::Minus, 0.)
        .clicked
        || p.touch.struck(Key::Left);
    let inc = p
        .orb(
            id("ferry-inc"),
            x + w - 19. * u,
            y,
            16.5 * u,
            Icon::Plus,
            0.,
        )
        .clicked
        || p.touch.struck(Key::Right);
    if dec || inc {
        return Some((current + if inc { 1 } else { -1 }).clamp(lo, hi));
    }
    if hit.down || hit.clicked {
        let pos = ((hit.at[0] - a) / (b - a)).clamp(0., 1.);
        let next = lo + (pos * f32::from(hi - lo)).round() as i16;
        if next != current {
            if hi - lo <= 30 {
                p.play(inf_audio::Kind::Tick, 0.33, 0.82 + pos * 0.43)
            }
            return Some(next);
        }
    }
    None
}

impl Harbor {
    pub(super) fn controls(&self, p: &mut Pen, l: &Layout) -> Option<Action> {
        let [left, _, width, _] = l.field;
        let (u, x, y, w) = (l.u, l.x, l.y, l.w);
        // Match the expansion of small controls to the usable safe area.
        p.u = u;
        let center = x + w * 0.5;
        let back = p.touch.back || p.touch.struck(Key::Escape);
        let mut action = None;
        let top = l.top + 25. * u;
        let card = if matches!(self.mode, Mode::Author) {
            "出题"
        } else if matches!(self.mode, Mode::Letter) {
            "来信"
        } else {
            "渡星"
        };
        let sky = self.plan.sky;
        if l.wide {
            p.ui.rect(x - 13. * u, 0., p.w - x + 13. * u, p.h, 0., of(INK, 0.88));
            p.ui.line(x - 13. * u, 0., x - 13. * u, p.h, 1., of(BRASS, 0.23));
        } else {
            p.ui.grad(
                0.,
                y - 46. * u,
                p.w,
                55. * u,
                0.,
                of(INK, 0.),
                of(INK, 0.92),
            );
            p.ui.rect(0., y + 9. * u, p.w, p.h - y, 0., of(INK, 0.92));
        }
        p.ui.grad(
            0.,
            0.,
            left + width,
            l.top + 76. * u,
            0.,
            of(INK, 0.83),
            of(INK, 0.),
        );
        if p.orb(
            id("ferry-back"),
            left + 26. * u,
            top,
            17. * u,
            Icon::Back,
            0.,
        )
        .clicked
            || back
        {
            return Some(Action::Back);
        }
        if p.orb(
            id("ferry-log"),
            left + 68. * u,
            top,
            16. * u,
            Icon::List,
            0.,
        )
        .clicked
        {
            action = Some(Action::Log);
        }
        let title = format!("{}  ·  {}", card, sky.title());
        label(
            p,
            [left + width * 0.5, top],
            width - 185. * u,
            17. * u,
            &title,
            of(IVORY, 1.),
        );
        if p.orb(
            id("ferry-eye"),
            left + width - 26. * u,
            top,
            16. * u,
            Icon::Eye,
            0.,
        )
        .clicked
        {
            action = Some(Action::Center);
        }
        if sky.course == 2
            && p.sign(
                id("ferry-w"),
                left + width - 68. * u,
                top,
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
            action = Some(Action::Project)
        }
        let [sx, sy, sw] = l.strip;
        let editing = self.flight.is_none();
        let step = sw / 5.;
        if p.pill(
            id("ferry-post"),
            sx + sw - step + 2. * u,
            sy,
            step - 4. * u,
            34. * u,
            "光邮",
            false,
        ) {
            action = Some(Action::Post)
        }
        if editing && !matches!(self.mode, Mode::Letter) {
            for (i, name) in ["初渡", "双星潮", "第四轴", "出题"].into_iter().enumerate()
            {
                let xx = sx + i as f32 * step;
                let selected = match self.mode {
                    Mode::Mission(k) => i == k,
                    Mode::Author => i == 3,
                    _ => false,
                };
                if p.pill(
                    nth(id("ferry-map"), i),
                    xx + 2. * u,
                    sy,
                    step - 4. * u,
                    34. * u,
                    name,
                    selected,
                ) && !selected
                {
                    action = Some(Action::Select(i));
                }
                if i < 3 && self.passed & (1 << i) != 0 {
                    p.ui.disc(xx + step * 0.5, sy + 29. * u, 1.7 * u, of(BRASS, 1.));
                }
            }
        } else {
            let d = self.plan.dial;
            let text = if editing {
                format!("收到的航图  ·  第 {} 拍相会", LENGTH)
            } else {
                format!(
                    "第 {} 拍过门   ·   {:.1}%   ·   W {:+}°",
                    d.gate(),
                    100. * d.factor(),
                    d.degrees()
                )
            };
            label(
                p,
                [sx + (sw - step) * 0.5, sy + 17. * u],
                sw - step - 4. * u,
                13. * u,
                &text,
                of(BRASS, 1.),
            );
        }
        self.readings(p, l);
        let shortcut = p.touch.struck(Key::Space) || p.touch.struck(Key::Enter);
        let row = y + 59. * u;
        let line = y + 134. * u;
        let bottom = y + 163. * u;
        if editing {
            if sky.course > 0 {
                let names = ["过门时刻", "速度", "转向 W"];
                if let Some(i) = p.choice(
                    id("ferry-axis"),
                    x,
                    row,
                    w,
                    34. * u,
                    &names[..sky.course as usize + 1],
                    self.axis.into(),
                ) {
                    action = Some(Action::Axis(i as u8));
                }
            } else {
                label(
                    p,
                    [center, row + 16. * u],
                    w,
                    14. * u,
                    "调节过门时刻，两项偏差都要达标",
                    of(IVORY, 0.88),
                );
            }
            let d = self.plan.dial;
            let read = match self.axis {
                1 => format!("飞出速度  {:.1}%  ·  每格 2.5%", 100. * d.factor()),
                2 => format!("向 W 转动  {:+}°  ·  每格 5°", d.degrees()),
                _ => format!(
                    "第 {} 拍过门  ·  {:.1} 天",
                    d.gate(),
                    f64::from(d.gate()) * STEP * 365.25
                ),
            };
            label(p, [center, y + 108. * u], w, 13. * u, &read, of(BRASS, 1.));
            if let Some(v) = rule(p, "ferry-rule", [x, line, w, u], self.bounds(), BRASS) {
                action = Some(Action::Set(v));
            }
            let mut start = x;
            if matches!(self.mode, Mode::Author) {
                let small = w * 0.28;
                if p.pill(
                    id("ferry-course"),
                    start,
                    bottom,
                    small,
                    37. * u,
                    "换星系",
                    false,
                ) {
                    action = Some(Action::Course)
                }
                start += small + 7. * u;
                if p.pill(
                    id("ferry-seed"),
                    start,
                    bottom,
                    small,
                    37. * u,
                    "新种子",
                    false,
                ) {
                    action = Some(Action::New)
                }
                start += small + 7. * u;
            } else {
                let small = w * 0.34;
                if p.pill(
                    id("ferry-hint"),
                    start,
                    bottom,
                    small,
                    37. * u,
                    "助航",
                    false,
                ) {
                    action = Some(Action::Hint)
                }
                start += small + 9. * u;
            }
            let launch = if self.interrupted {
                "请改航路"
            } else if matches!(self.mode, Mode::Author) {
                "试飞"
            } else {
                "发射冰星"
            };
            if p.pill(
                id("ferry-launch"),
                start,
                bottom,
                x + w - start,
                37. * u,
                launch,
                true,
            ) || shortcut
            {
                action = Some(Action::Launch)
            }
        } else if let Some(f) = &self.flight {
            let turn = f.time();
            if p.orb(
                id("ferry-pause"),
                x + 19. * u,
                row + 17. * u,
                16. * u,
                if self.paused { Icon::Play } else { Icon::Pause },
                0.,
            )
            .clicked
                || shortcut
            {
                action = Some(Action::Pause)
            }
            if p.pill(
                id("ferry-rate"),
                x + 45. * u,
                row,
                55. * u,
                34. * u,
                if self.slow { "1/4×" } else { "1×" },
                false,
            ) {
                action = Some(Action::Speed)
            }
            if p.pill(
                id("ferry-edit"),
                x + 107. * u,
                row,
                w - 107. * u,
                34. * u,
                "重新调节",
                false,
            ) {
                action = Some(Action::Refine)
            }
            let status = format!(
                "{} 历史  ·  第 {} / {} 拍",
                if f.sample().line == 0 { "A" } else { "B" },
                turn,
                LENGTH
            );
            label(
                p,
                [center, y + 108. * u],
                w,
                13. * u,
                &status,
                of(BRASS, 1.),
            );
            if let Some(v) = rule(
                p,
                "ferry-time",
                [x, line, w, u],
                (0, f.end() as i16, turn as i16),
                if f.sample().line == 0 { BLUE } else { BRASS },
            ) {
                action = Some(Action::Seek(v as u16))
            }
            let mut buttons = vec![("ferry-world", "临时沙盒", Action::Enter)];
            if turn == LENGTH {
                match self.mode {
                    Mode::Author => {
                        buttons = vec![
                            ("ferry-world", "沙盒", Action::Enter),
                            ("ferry-solve", "自测", Action::Solve),
                            ("ferry-file", "导出", Action::Export),
                            ("ferry-copy", "复制航图", Action::Copy),
                        ];
                    }
                    Mode::Mission(i) if self.arrived() => buttons.push((
                        "ferry-next",
                        if i == 2 { "自己出题" } else { "下一程" },
                        Action::Select(i + 1),
                    )),
                    Mode::Letter if self.arrived() => {
                        buttons.push(("ferry-next", "自己出题", Action::Select(3)))
                    }
                    _ => buttons.push(("ferry-retry", "再试一次", Action::Refine)),
                }
            }
            let step = (w + 6. * u) / buttons.len() as f32;
            for (i, (key, text, a)) in buttons.into_iter().enumerate() {
                if p.pill(
                    id(key),
                    x + step * i as f32,
                    bottom,
                    step - 6. * u,
                    37. * u,
                    text,
                    i > 0,
                ) {
                    action = Some(a)
                }
            }
        }
        action
    }
    fn readings(&self, p: &mut Pen, l: &Layout) {
        let (u, x, y, w) = (l.u, l.x, l.y, l.w);
        let [fx, fy, fw, fh] = l.field;
        let c = fx + 0.5 * fw;
        let desktop = if l.wide {
            fy + fh + 14. * u
        } else {
            y - 17. * u
        };
        let f = self.current();
        let mut color = IVORY;
        let text = if self.notice.1 > 0. {
            color = BRASS;
            self.notice.0.to_owned()
        } else if self.interrupted {
            "冰星失去联络 · 改变过门时刻或速度".into()
        } else if self.arrived() {
            color = BRASS;
            "已相会  ·  位置与速度均达标".into()
        } else if self.flight.is_some() && self.final_goal().is_some() {
            if self.goal.is_some() {
                "错过了 · 微调后再试".into()
            } else {
                "航图已生成 · 分享给另一位领航人".into()
            }
        } else if self.flight.is_some() {
            format!(
                "{}  ·  速度 {:.2} 千米/秒",
                if f.time() < f.dial.gate() {
                    "等待过门"
                } else {
                    "穿越完成"
                },
                f.sample().state.vel.len() * 4.74047
            )
        } else if self.goal.is_none() {
            "完成试飞 · 用抵达位置与速度出题".into()
        } else if self.error().is_some_and(crate::harbor::Error::arrived) {
            color = BRASS;
            "航路可行 · 发射后验证".into()
        } else if f.sky.course == 2 {
            let a = if self.lens.fourth.abs() < 0.05 {
                "已隐藏 W"
            } else {
                "W 投影"
            };
            format!("{}  ·  点 W 切换，双指旋转", a)
        } else {
            "蓝线出发 · 穿过双环 · 在金色靶心相会".into()
        };
        label(
            p,
            [c, desktop],
            fw - 20. * u,
            13. * u,
            &text,
            of(color, 0.94),
        );
        if let Some(goal) = self.goal {
            // While flying, show the difference *now*. Neither a cached
            // forecast nor the live value alone can award a destination.
            let e = goal.miss(f.sample().state);
            let (r, v) = f.sky.tolerance();
            let now = self.flight.is_some() && f.time() < LENGTH;
            let msg = if now {
                "此刻"
            } else if self.flight.is_none() {
                "预计"
            } else {
                "抵达"
            };
            for (i, (name, q, limit)) in [("位置", e.range, r), ("速度", e.speed, v)]
                .into_iter()
                .enumerate()
            {
                let px = x + (i as f32 + 0.5) * w * 0.5;
                let ok = q <= limit;
                let color = if ok { [0.51, 0.93, 0.78] } else { IVORY };
                let a = format!(
                    "{}{}差  ·  {}",
                    msg,
                    name,
                    if i == 0 { "AU" } else { "AU/年" }
                );
                let b = format!("{:.3} / {:.3}", q, limit);
                label(p, [px, y + 12. * u], w * 0.46, 12. * u, &a, of(IVORY, 0.72));
                label(p, [px, y + 33. * u], w * 0.46, 17. * u, &b, of(color, 1.));
                let x0 = px - w * 0.19;
                p.ui.line(
                    x0,
                    y + 49. * u,
                    x0 + w * 0.38,
                    y + 49. * u,
                    1.7 * u,
                    of(IVORY, 0.18),
                );
                p.ui.line(
                    x0,
                    y + 49. * u,
                    x0 + w * 0.38 * (limit / q.max(limit)) as f32,
                    y + 49. * u,
                    1.7 * u,
                    of(if ok { color } else { BRASS }, 0.9),
                );
            }
        } else {
            let a = format!("种子  {:016X}", f.sky.seed);
            let q = f.sample().state;
            let b = format!("W {:+.2} AU  ·  速度 {:.2} AU/年", q.pos.w, q.vel.len());
            label(
                p,
                [x + w / 2., y + 13. * u],
                w,
                12. * u,
                &a,
                of(IVORY, 0.68),
            );
            label(p, [x + w / 2., y + 37. * u], w, 15. * u, &b, of(BLUE, 1.));
        }
    }
}
