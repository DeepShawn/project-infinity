//! The time axis, geometrical paths and observation log all use the
//! numbers sent to the civilization worker. A bright bead marks a sample
//! of the calculated path and has no bearing on progression.
use super::super::{
    Cx, STEP,
    archive::{Choose, Library, Mode},
};
use super::{AQUA, Box2, FAINT, button, inset, line};
use crate::app::{
    pen::*,
    touch::{Key, id},
};
use crate::parallax::library::{Reading, year};
use inf_renderer::Align;

const OCHRE: [f32; 3] = [0.97, 0.67, 0.31];
const MIST: [f32; 3] = [0.21, 0.35, 0.45];

impl Library {
    fn label(&self) -> String {
        if self.shelf.beams == 2 {
            "让星仪守住两段金色年代".into()
        } else {
            format!("让星仪在 {} 年重现", self.shelf.target() * 10)
        }
    }

    fn beam_label(&self, k: usize) -> String {
        let n = self.turns[k];
        let at = self.shelf.light[usize::from(n - 1)].arrival;
        let prefix = if self.shelf.beams == 1 {
            ""
        } else if k == 0 {
            "甲 · "
        } else {
            "乙 · "
        };
        format!("{prefix}{n} 圈 · {:.1} 年", (at * 10.).floor() / 10.)
    }

    fn plot(&self, p: &mut Pen, b: &Box2, city: &str, star: &str) {
        let h = b.h.min(262. * p.u);
        let u = p.u.min(h / 157.);
        if u < 0.45 {
            return;
        }
        let w = b.w.min(436. * p.u);
        let frame = Box2 {
            x: b.mid() - w * 0.5,
            y: b.center() - h * 0.5,
            w,
            h,
        };
        let left = frame.x + 24. * u;
        let right = frame.x + w - 24. * u;
        let x0 = year(self.shelf.first);
        let x1 = year(self.shelf.last + 1);
        let scale = (right - left) / (x1 - x0) as f32;
        let px = |t: f64| left + (t - x0) as f32 * scale;
        let top = frame.y + 39. * u;
        let base = frame.bottom() - 57. * u;
        p.ui.grad(
            frame.x,
            frame.y,
            w,
            h,
            16. * u,
            of([0.025, 0.059, 0.09], 0.975),
            of(INK, 0.94),
        );
        p.ui.stroke(frame.x, frame.y, w, h, 16. * u, 1., of(MIST, 0.86));
        let n = self.shelf.span();
        let dt = (right - left) / n as f32;
        for i in 0..n {
            let x = left + dt * i as f32;
            let requested = self.shelf.goal & (1 << i) != 0;
            if requested {
                p.ui.rect(
                    x,
                    top - 8. * u,
                    dt,
                    base - top + 14. * u,
                    2. * u,
                    of(OCHRE, 0.092),
                );
                p.ui.line(
                    x,
                    base + 7. * u,
                    x + dt,
                    base + 7. * u,
                    2.2 * u,
                    of(OCHRE, 1.),
                );
            }
            p.ui.line(x, top - 6. * u, x, base + 6. * u, 0.8 * u, of(MIST, 0.45));
            if self.mode == Mode::Inspect {
                let filled = self.actual & (1 << i) != 0;
                let color = if self.sent { AQUA } else { BRASS };
                if filled {
                    p.ui.disc(x + dt * 0.5, base + 17. * u, 3.3 * u, of(color, 1.));
                } else {
                    p.ui.ring(
                        x + dt * 0.5,
                        base + 17. * u,
                        2.5 * u,
                        1. * u,
                        of(FAINT, 0.75),
                    );
                }
            }
        }
        for y in [top, base] {
            p.ui.line(left, y, right, y, 1. * u, of(FAINT, 0.48));
        }
        p.ui.glow(left, top, 16. * u, of(IVORY, 0.29));
        p.ui.disc(left, top, 3. * u, of(IVORY, 1.));
        p.ui.disc(left, base, 3.3 * u, of(AQUA, 1.));
        p.text(
            left,
            top - 15. * u,
            13. * u,
            star,
            Align::Left,
            of(IVORY, 1.),
        );
        let distance = (self.shelf.light[0].reflection - self.shelf.light[0].departure).abs();
        p.text(
            right,
            top - 15. * u,
            12. * u,
            &format!("单程 {distance:.3} 光年"),
            Align::Right,
            of(FAINT, 1.),
        );
        p.text(
            left,
            base + 38. * u,
            12. * u,
            &format!("{} · {} 年", city, self.shelf.first * 10),
            Align::Left,
            of(AQUA, 1.),
        );
        p.text(
            right,
            base + 38. * u,
            12. * u,
            &format!("{} 年", self.shelf.last * 10),
            Align::Right,
            of(FAINT, 1.),
        );
        let selected = self.turns[self.selected] as usize;
        let upto = self.turns[self.shelf.beams - 1] as usize;
        let sampled = self.shelf.light[0].departure
            + self.angle * (self.shelf.light[selected - 1].arrival - self.shelf.light[0].departure);
        for (i, leg) in self.shelf.light.iter().take(upto).enumerate() {
            let a = px(leg.departure);
            let m = px(leg.reflection);
            let z = px(leg.arrival);
            let tone = if i >= selected { MIST } else { AQUA };
            p.ui.line(a, base, m, top, 1.18 * u, of(tone, 0.94));
            p.ui.line(m, top, z, base, 1.18 * u, of(tone, 0.79));
            p.ui.disc(m, top, 1.9 * u, of(tone, 1.));
            p.ui.disc(z, base, 1.9 * u, of(tone, 1.));
            if self.turns.contains(&((i + 1) as u8)) {
                p.ui.ring(
                    z,
                    base,
                    5.8 * u,
                    1.1 * u,
                    of(if i + 1 == selected { IVORY } else { BRASS }, 1.),
                );
            }
            if sampled >= leg.departure && sampled < leg.arrival && self.mode == Mode::Plan {
                let f = if sampled < leg.reflection {
                    (sampled - leg.departure) / (leg.reflection - leg.departure)
                } else {
                    (leg.arrival - sampled) / (leg.arrival - leg.reflection)
                };
                let y = base + (top - base) * f as f32;
                p.ui.glow(px(sampled), y, 15. * u, of(IVORY, 0.52));
                p.ui.disc(px(sampled), y, 2.7 * u, of(IVORY, 1.));
            }
        }
        if self.mode == Mode::Inspect {
            let x = px(year(self.cursor) + STEP / 2.);
            p.ui.line(x, top - 8. * u, x, base + 11. * u, 1.4 * u, of(IVORY, 1.));
            p.ui.ring(x, base + 17. * u, 6. * u, 1. * u, of(IVORY, 0.9));
        }
    }

    fn routes(&self, p: &mut Pen, b: &Box2, a: &mut Choose) {
        let u = p.u;
        let y = b.center();
        let i = self.selected;
        let old = self.turns[i];
        let max = self.shelf.light.len() as u8;
        let mut current = f64::from(old);
        if p.slider(
            id("shelf-line"),
            b.x + 45. * u,
            y,
            b.w - 90. * u,
            &mut current,
            1.,
            f64::from(max),
            None,
        ) {
            *a = Choose::Turn(current.round() as u8);
        }
        if p.orb(id("shelf-less"), b.x + 18. * u, y, 17. * u, Icon::Minus, 0.)
            .clicked
            || p.touch.struck(Key::Left)
            || p.touch.struck(Key::Minus)
        {
            *a = Choose::Turn(old.saturating_sub(1));
        }
        if p.orb(
            id("shelf-more"),
            b.x + b.w - 18. * u,
            y,
            17. * u,
            Icon::Plus,
            0.,
        )
        .clicked
            || p.touch.struck(Key::Right)
            || p.touch.struck(Key::Equal)
        {
            *a = Choose::Turn(old + 1);
        }
    }

    fn log(&self, p: &mut Pen, b: &Box2, a: &mut Choose) {
        let n = self.shelf.span();
        let u = p.u;
        let dx = b.w / n as f32;
        let y = b.center() - 2. * u;
        let r = (dx * 0.25).min(9. * u);
        p.ui.line(
            b.x + dx / 2.,
            y,
            b.x + b.w - dx / 2.,
            y,
            1. * u,
            of(FAINT, 0.42),
        );
        for i in 0..n {
            let x = b.x + dx * (i as f32 + 0.5);
            let color = if self.sent { AQUA } else { BRASS };
            if self.actual & (1 << i) != 0 {
                p.ui.disc(x, y, 3.7 * u, of(color, 1.));
            } else {
                p.ui.ring(x, y, 3. * u, 1. * u, of(FAINT, 1.));
            }
            if self.shelf.first + i == self.cursor {
                p.ui.ring(x, y, r, 1.15 * u, of(IVORY, 1.));
            }
            if self.shelf.goal & (1 << i) != 0 {
                let x0 = b.x + dx * i as f32;
                p.ui.line(x0, y + 14. * u, x0 + dx, y + 14. * u, 2. * u, of(OCHRE, 1.));
            }
        }
        let t = p.press(id("shelf-log"), b.x, b.y, b.w, b.h);
        if t.down || t.clicked {
            let k = (((t.at[0] - b.x) / dx) as usize).min(n - 1);
            *a = Choose::Scrub(self.shelf.first + k);
        }
        if p.touch.struck(Key::Left) {
            *a = Choose::Scrub(self.cursor.saturating_sub(1));
        }
        if p.touch.struck(Key::Right) {
            *a = Choose::Scrub(self.cursor + 1);
        }
    }

    fn controls(&self, p: &mut Pen, b: &Box2, a: &mut Choose) {
        let u = p.u;
        let touch = |y: f32| Box2 {
            x: b.x,
            y: b.bottom() - y * u,
            w: b.w,
            h: 41. * u,
        };
        let last = touch(42.);
        let mid = touch(90.);
        let surface = touch(137.);
        let enter = p.touch.struck(Key::Enter) || p.touch.struck(Key::Space);
        let label =
            |p: &mut Pen, s: &str, c: [f32; 3]| line(p, b, b.bottom() - 166. * u, 16.5, s, c);
        let note =
            |p: &mut Pen, s: &str, c: [f32; 3]| line(p, b, b.bottom() - 143. * u, 12.4, s, c);
        match self.mode {
            Mode::Plan => {
                label(p, &self.label(), IVORY);
                let action = if self.shelf.beams == 2 {
                    "点甲、乙分别调圈数，金线是目标"
                } else {
                    "让光在两星间往返，调节回信年份"
                };
                let tip = if self.touched {
                    if self.aim() >= self.shelf.last {
                        "这时城里已经重建星仪"
                    } else if self.aim() <= self.shelf.first {
                        "送得太快，星仪还在"
                    } else if (self.shelf.goal >> (self.aim() - self.shelf.first)) & 1 == 1 {
                        if self.shelf.beams == 2 {
                            "这一封对准了金线，再检查另一封"
                        } else {
                            "回信落在金色年代里，试试寄出图纸"
                        }
                    } else if self.shelf.beams == 2 {
                        "点甲或乙，把两封信分到两段金线上"
                    } else {
                        "太早抵达，城里可能还读不懂图纸"
                    }
                } else {
                    action
                };
                note(p, tip, BRASS);
                self.routes(p, &surface, a);
                if self.shelf.beams == 1 {
                    line(
                        p,
                        &mid,
                        mid.center() + 5. * u,
                        15.,
                        &self.beam_label(0),
                        AQUA,
                    );
                } else {
                    for (i, key) in ["shelf-a", "shelf-b"].into_iter().enumerate() {
                        // The year contains mostly half-width digits. Measure the
                        // actual glyphs so a narrow phone can still show both.
                        let area = inset(&mid, 2, i, 7. * u);
                        let chosen = self.selected == i;
                        if button(p, &area, key, "", chosen) {
                            *a = Choose::Beam(i);
                        }
                        let n = self.turns[i];
                        let at = self.shelf.light[usize::from(n - 1)].arrival;
                        let marker = if i == 0 { "甲" } else { "乙" };
                        let stamp = format!("{marker}  {n}圈 · {:.1}年", (at * 10.).floor() / 10.);
                        line(
                            p,
                            &Box2 {
                                x: area.x + 10. * u,
                                w: area.w - 20. * u,
                                ..area
                            },
                            area.center() + 5. * u,
                            14.5,
                            &stamp,
                            if chosen { BRASS } else { IVORY },
                        );
                    }
                }
                if button(
                    p,
                    &last,
                    "shelf-send",
                    if self.ready {
                        "寄出制镜图"
                    } else {
                        "正在进城"
                    },
                    self.ready,
                ) || enter
                {
                    *a = Choose::Post;
                }
            }
            Mode::Waiting => {
                label(p, "制镜图已经寄出", AQUA);
                note(p, "正在重演这座城的历史", IVORY);
                for k in 0..self.shelf.beams {
                    line(
                        p,
                        b,
                        surface.center() + u * (5. + 38. * k as f32),
                        14.,
                        &self.beam_label(k),
                        BRASS,
                    );
                }
            }
            Mode::Inspect => {
                let Some(r) = &self.report else {
                    return;
                };
                let read = (self.shelf.goal & r.mask).count_ones();
                let need = self.shelf.goal.count_ones();
                let heading = if !self.sent {
                    "原来的城 · 同年对照".into()
                } else if r.won {
                    "藏书成功 · 寄信后".into()
                } else {
                    format!("寄信后 · 守住了 {read} / {need} 处")
                };
                label(
                    p,
                    &heading,
                    if !self.sent {
                        BRASS
                    } else if r.won {
                        AQUA
                    } else {
                        IVORY
                    },
                );
                let tip = match self.copied {
                    Some(true) => "已请求复制藏书码",
                    Some(false) => "无法使用剪贴板",
                    None if !self.ready => "正在核对这一年的广场",
                    None if !self.sent => "再点「看寄信后」，对照同一年的广场",
                    None if r.won => "滑过各个年代，实心点表示有星仪",
                    None if r.readings.contains(&Reading::TooEarly) => "信到时旧星仪还在，多绕几圈",
                    None if r.readings.contains(&Reading::After) => "信到时星仪已经重建，少绕几圈",
                    None if r.readings.contains(&Reading::MissingType) => {
                        "信到了，还缺印刷或计数的知识"
                    }
                    None if r.readings.contains(&Reading::Lost) => "图纸没能留下来，试试别的年份",
                    None => "信送到了，没守住所有金色年代",
                };
                note(p, tip, BRASS);
                self.log(p, &surface, a);
                let k = inset(&mid, 2, 0, 7. * u);
                let m = inset(&mid, 2, 1, 7. * u);
                if button(
                    p,
                    &k,
                    "shelf-original",
                    if self.sent {
                        "看原来的城"
                    } else {
                        "看寄信后"
                    },
                    self.ready,
                ) {
                    *a = Choose::Other;
                }
                if button(p, &m, "shelf-again", "重寄", false) {
                    *a = Choose::Again;
                }
                if r.won {
                    if button(p, &last, "shelf-copy", "复制藏书码", true) {
                        *a = Choose::Copy;
                    }
                } else if button(
                    p,
                    &last,
                    "shelf-show",
                    if self.overview {
                        "看广场"
                    } else {
                        "查看光路"
                    },
                    false,
                ) {
                    *a = Choose::Toggle;
                }
            }
            Mode::Failed => {
                label(p, "这封信没能送达", IVORY);
                note(p, "底片已保留，可以重新选择光路", BRASS);
                if button(p, &last, "shelf-return", "回到底片", true) || enter {
                    *a = Choose::Close;
                }
            }
        }
    }

    pub(in crate::app::explore::glass) fn panel(
        &self,
        cx: &mut Cx,
        city: &str,
        star: &str,
        landmark: &str,
    ) -> Choose {
        let mut p = cx.pen();
        let [left, top, right, bottom] = p.safe;
        let u = p.u;
        let (w, h) = (p.w, p.h);
        let aw = w - left - right;
        let ah = h - top - bottom;
        let split = aw >= 550. * u && aw >= ah * 1.09;
        let area = if split { aw * 0.49 } else { aw };
        let center = left + aw - area * 0.5;
        let controls = area.min(392. * u) - 26. * u;
        let foot = if split {
            (top + ah * 0.6 + 95. * u).min(h - bottom - 12. * u)
        } else {
            h - bottom - 13. * u
        };
        let cover = Box2 {
            x: center - controls * 0.5,
            y: foot - 190. * u,
            w: controls,
            h: 190. * u,
        };
        let frame = if split {
            Box2 {
                x: left + 12. * u,
                y: top + 65. * u,
                w: aw - area - 24. * u,
                h: ah - 79. * u,
            }
        } else {
            Box2 {
                x: left + 17. * u,
                y: top + 68. * u,
                w: aw - 34. * u,
                h: (cover.y - top - 79. * u).max(0.),
            }
        };
        let head = Box2 {
            x: left + 59. * u,
            y: top,
            w: aw - 118. * u,
            h: 57. * u,
        };
        p.ui.grad(0., 0., w, top + 113. * u, 0., of(INK, 0.95), of(INK, 0.));
        p.ui.grad(
            cover.x - 9. * u,
            cover.y - 7. * u,
            cover.w + 18. * u,
            cover.h + 14. * u,
            15. * u,
            of(INK, 0.82),
            of(INK, 0.94),
        );
        line(&mut p, &head, top + 26. * u, 17., "星光藏书", IVORY);
        let sub = format!("{} · {} 年 · {}", city, self.cursor * 10, landmark);
        line(&mut p, &head, top + 49. * u, 11.5, &sub, BRASS);
        if p.orb(
            id("back"),
            left + 29. * u,
            top + 29. * u,
            17. * u,
            Icon::Back,
            0.,
        )
        .clicked
            || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            return Choose::Close;
        }
        if p.orb(
            id("shelf-chart"),
            w - right - 29. * u,
            top + 29. * u,
            17. * u,
            if self.overview {
                Icon::Eye
            } else {
                Icon::Rings
            },
            0.,
        )
        .clicked
        {
            return Choose::Toggle;
        }
        let mut a = Choose::Idle;
        if self.overview {
            self.plot(&mut p, &frame, city, star);
        }
        self.controls(&mut p, &cover, &mut a);
        a
    }
}
