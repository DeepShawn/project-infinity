use super::*;
use crate::app::touch::Key;

impl Console {
    pub(super) fn draw(&mut self, p: &mut Pen, r: &Readout) -> Action {
        let [l, t, rt, b] = p.safe;
        let (w, h) = (p.w - l - rt, p.h - t - b);
        let u = p.u.min(w / 300.).min(h / 340.);
        let top = t + 8. * u;
        let mx = l + 0.5 * w;
        let q = r.score;
        let n = q.periods.len();
        let left = l + 12. * u;
        let mut result = Action::None;
        p.dim(id("beat-block"), 0.90);
        let back = p.touch.back || p.touch.struck(Key::Escape);
        if self.help {
            let a = (w - 26. * u).min(395. * u);
            let x = mx - a * 0.5;
            let y = t + (h - 321. * u) * 0.5;
            p.panel(x, y, a, 321. * u);
            label(
                p,
                mx,
                y + 34. * u,
                a - 24. * u,
                19. * u,
                "给未来留下一拍",
                BRASS,
            );
            let lines = [
                "一拍只能敲一个键。敲下后，指针前进一拍。再敲同一键会改写它。",
                "每转完自己的周期，回声响一次。让各圈的亮点都落到金色星标。",
                if r.pads == 2 {
                    "先在原地合奏，等回声相遇。倒回首拍后走到右边的踏板，留下的你会重新敲。"
                } else {
                    "读钟时世界暂停。按「到星门」走完这一段，也可以回房间看门自己打开。"
                },
            ];
            for (i, msg) in lines.iter().enumerate() {
                let yy = y + (73. + i as f32 * 63.) * u;
                p.text(
                    x + 15. * u,
                    yy,
                    14. * u,
                    &format!("0{}", i + 1),
                    Left,
                    of(MINT, 0.87),
                );
                p.para(
                    x + 45. * u,
                    yy,
                    a - 60. * u,
                    13.4 * u,
                    1.4,
                    msg,
                    Left,
                    of(IVORY, 0.93),
                );
            }
            if p.pill(
                id("beat-ready"),
                x + 20. * u,
                y + 260. * u,
                a - 40. * u,
                43. * u,
                "回到时钟",
                true,
            ) || back
            {
                self.help = false
            }
            return result;
        }
        let tall = h >= 508. * u && h > w * 0.98;
        let c = r.c;
        let beat = r.beat();
        if p.orb(
            id("beat-exit"),
            left + 19. * u,
            top + 19. * u,
            18. * u,
            Icon::Back,
            0.,
        )
        .clicked
            || back
        {
            return Action::Close;
        }
        if p.pill(
            id("beat-help"),
            l + w - 75. * u,
            top,
            64. * u,
            39. * u,
            "读钟",
            false,
        ) {
            self.help = true
        }
        label(
            p,
            mx,
            top + 17. * u,
            w - 163. * u,
            20. * u,
            "合 唱 时 钟",
            IVORY,
        );
        let band = (h - 66. * u).min(if tall { 728. * u } else { 422. * u });
        let y0 = t + 55. * u + (h - 66. * u - band) * 0.5;
        let info = (132. + n as f32 * 56.) * u;
        let gap = 8. * u;
        let (cx, cy, radius, x, y, span, height) = if tall {
            let width = (w - 28. * u).min(414. * u);
            let rows = info.min(band - 135. * u);
            let size = ((band - rows - 30. * u) * 0.48).min(150. * u);
            (
                mx,
                y0 + 0.5 * (band - rows - 28. * u),
                size,
                mx - 0.5 * width,
                y0 + band - rows,
                width,
                rows,
            )
        } else {
            let total = (w - 22. * u).min(892. * u);
            let ww = (total * 0.545).max(206. * u).min(442. * u);
            let half = (total - ww - gap) * 0.5;
            let rows = band.min(info + 34. * u);
            (
                mx - total * 0.5 + half,
                y0 + band * 0.5 - 16. * u,
                (half - 5. * u).min((band - 40. * u) * 0.47),
                mx + total * 0.5 - ww,
                y0 + (band - rows) * 0.5,
                ww,
                rows,
            )
        };
        dial::wheel(p, r, cx, cy, radius);
        let star = if r.pads == 2 {
            format!("星门 {:02} · 踏板 {}/2", q.target, r.pressure.count_ones())
        } else {
            format!("星门在第 {:02} 拍", q.target)
        };
        label(
            p,
            cx,
            cy + radius + 16. * u,
            if tall { w - 40. * u } else { 2.1 * radius },
            14. * u,
            &star,
            BRASS,
        );

        let button = (42. * u).max(32.).min(height * 0.156);
        let controls = 2. * button + gap;
        let caption = (34. * u).min(height * 0.135);
        let row = (height - controls - caption) / n as f32;
        let button_y = y + height - controls;
        let half = (span - gap) * 0.5;
        let m = x + span * 0.5;
        let notice = if self.busy() {
            format!("正在走过第 {} 拍", beat)
        } else {
            r.status()
        };
        label(
            p,
            m,
            y + caption * 0.42,
            span,
            14.2 * u,
            &notice,
            if r.open { MINT } else { IVORY },
        );
        for (i, &period) in q.periods.iter().enumerate() {
            let y = y + caption + i as f32 * row;
            let rh = (row - 5. * u).min(61. * u);
            let center = y + rh * 0.5;
            let hit = p.press(nth(id("beat-key"), i), x, y, span, rh);
            let tone = PALETTE[i];
            let h = c.strike(i);
            let aligned = c.in_phase(q, i);
            let live = r.signals & (1 << i) != 0;
            p.ui.rect(
                x,
                y,
                span,
                rh,
                10. * u,
                of(tone, if hit.hover || live { 0.17 } else { 0.056 }),
            );
            p.ui.stroke(
                x,
                y,
                span,
                rh,
                10. * u,
                1.1,
                of(tone, if live { 0.97 } else { 0.38 }),
            );
            label(p, x + 19. * u, center, 26. * u, 17. * u, MARKS[i], tone);
            let wide = span > 282. * u;
            let distance = (u64::from(q.target) + u64::from(period) - beat % u64::from(period))
                % u64::from(period);
            let action = if self.hint && !aligned {
                if distance == 0 {
                    "现在敲".into()
                } else {
                    format!("等 {} 拍", distance)
                }
            } else if h.is_none() {
                "敲一下".into()
            } else if aligned {
                "已对齐".into()
            } else {
                "重敲".into()
            };
            let status_color = if self.hint && !aligned {
                BRASS
            } else if aligned {
                MINT
            } else {
                IVORY
            };
            label(
                p,
                x + span - 37. * u,
                center,
                63. * u,
                13.5 * u,
                &action,
                status_color,
            );
            let start = x + 39. * u;
            let end = x + span - 74. * u;
            let desc = match h {
                Some(at) => format!("{period} 拍一圈 · 录于 {at}"),
                None if wide => format!("{period} 拍一圈 · 未录"),
                None => format!("{period} 拍一圈"),
            };
            let xx = start + (end - start) * 0.5;
            label(
                p,
                xx,
                center - rh * 0.13,
                end - start,
                12.3 * u,
                &desc,
                tone,
            );
            let width = (end - start).min(126. * u);
            let step = width / period as f32;
            let radius = (step * 0.24).min(3.1 * u);
            for j in 0..period {
                let a = xx - width * 0.5 + step * (j as f32 + 0.5);
                let b = center + rh * 0.21;
                let at = beat % u64::from(period) == u64::from(j);
                let on = h.is_some_and(|k| k % u64::from(period) == u64::from(j));
                p.ui.disc(a, b, radius, of(tone, if on { 1. } else { 0.24 }));
                if at {
                    p.ui.ring(a, b, radius + 1.6 * u, 1.0, of(IVORY, 0.9))
                }
            }
            if hit.clicked {
                result = Action::Key(i as u8)
            }
        }
        let x2 = x + half + gap;
        if p.pill(id("beat-rest"), x, button_y, half, button, "空一拍", false) {
            result = Action::Key(REST)
        }
        if p.pill(
            id("beat-window"),
            x2,
            button_y,
            half,
            button,
            "到星门",
            !self.busy(),
        ) {
            result = Action::Window
        }
        let bottom = button_y + button + gap;
        if p.pill(
            id("beat-hint"),
            x,
            bottom,
            half,
            button,
            if self.hint {
                "收起提示"
            } else {
                "对拍提示"
            },
            self.hint,
        ) {
            self.hint = !self.hint
        }
        if r.can_repeat {
            if p.pill(id("beat-echo"), x2, bottom, half, button, "倒回首拍", true) {
                result = Action::Reprise
            }
        } else if p.pill(
            id("beat-return"),
            x2,
            bottom,
            half,
            button,
            "回房间",
            r.open || r.echo,
        ) {
            result = Action::Close
        }
        result
    }
}
