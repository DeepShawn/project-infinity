use super::{Action, From, Key, Relay, id};
use crate::app::pen::*;
use inf_renderer::Align;

fn elapsed(t: u64) -> String {
    format!(
        "{:02}:{:02}.{:02}",
        t / 3600,
        t / 60 % 60,
        t % 60 * 100 / 60
    )
}

impl Relay {
    pub(super) fn draw(&self, p: &mut Pen) -> Option<Action> {
        let f = self.film();
        let r = f.reel();
        let s = f.session();
        let [left, top, right, bottom] = p.safe;
        let (w, h, u) = (p.w - left - right, p.h - top - bottom, p.u);
        let cx = left + w * 0.5;
        let narrow = w < 362. * u;
        let y = top + 31. * u;
        let overlay = self.from == From::Resume;
        let practice = self.from == From::Practice;
        let export = self.copy.is_some();
        let mut a = None;
        p.ui.grad(
            -2.,
            -2.,
            p.w + 4.,
            top + 110. * u,
            0.,
            of(INK, 0.93),
            of(INK, 0.),
        );
        if p.orb(id("back"), left + 30. * u, y, 18. * u, Icon::Back, 0.)
            .clicked
        {
            a = Some(Action::Back)
        }
        let title = if practice {
            "分步练习"
        } else if overlay {
            "接续房间"
        } else {
            "房间接力"
        };
        p.spaced(
            cx,
            y - 1. * u,
            17. * u,
            0.22,
            title,
            Align::Center,
            of(IVORY, 1.),
        );
        let name = &s.level().name;
        let label = format!("{name}  ·  第 {} 段", f.segment() + 1);
        let px = (12.5 * u).min((w - 148. * u) / label.chars().count().max(1) as f32);
        p.text(cx, y + 19. * u, px, &label, Align::Center, of(BRASS, 1.));
        if export
            && p.pill(
                id("export-reel"),
                left + w - 70. * u,
                y - 17. * u,
                59. * u,
                34. * u,
                "导出",
                false,
            )
        {
            a = Some(Action::Export)
        }
        if !export && self.from == From::Local {
            p.text(
                left + w - 14. * u,
                y + 4. * u,
                11. * u,
                "无法导出",
                Align::Right,
                of(RED, 1.),
            );
        }
        let offset = self.turn.iter().any(|x| x.abs() > 0.00001) || (self.zoom - 1.).abs() > 0.001;
        if offset
            && p.orb(
                id("recenter"),
                left + 30. * u,
                y + 50. * u,
                17. * u,
                Icon::Eye,
                0.9,
            )
            .clicked
        {
            a = Some(Action::ResetView)
        }

        let rail = (w - 20. * u).min(580. * u);
        let x = cx - 0.5 * rail;
        let edge = x + rail;
        let y0 = top + h - 36. * u;
        let y1 = y0 - 55. * u;
        let y2 = y1 - 34. * u;
        p.ui.grad(
            -2.,
            y2 - 58. * u,
            p.w + 4.,
            62. * u,
            0.,
            of(INK, 0.),
            of(INK, 0.9),
        );
        p.ui.grad(
            -2.,
            y2 + 4. * u,
            p.w + 4.,
            p.h - y2 + 4. * u,
            0.,
            of(INK, 0.9),
            of(INK, 0.98),
        );

        let total = r.ticks();
        let played = f.elapsed();
        let count = format!("{} / {}", elapsed(played), elapsed(total));
        let tick = format!("房间 · 第 {} 拍", s.now().tick);
        p.text(
            x + 6. * u,
            y2,
            12.5 * u,
            &count,
            Align::Left,
            of(IVORY, 0.88),
        );
        p.text(
            edge - 6. * u,
            y2,
            12.5 * u,
            &tick,
            Align::Right,
            of(if f.verified() { BRASS } else { IVORY }, 0.98),
        );
        let ready = self.failed.is_none() && !overlay;
        let start = x + 53. * u;
        let end = edge - 53. * u;
        let width = end - start;
        let at = |t: u64| start + width * (t as f32 / total as f32);
        for cue in &self.cues {
            let x = at(cue.at);
            p.ui.disc(
                x,
                y1 - 20. * u,
                3.1 * u,
                of(BRASS, if cue.at == played { 1. } else { 0.7 }),
            );
        }
        let focus = self.seek.unwrap_or(played);
        let spot = at(focus);
        let stride = width / self.marks.len() as f32;
        // Every bar covers an equal interval of actual inputs. Blue bars
        // indicate turning out of the slice. Bright points denote actions.
        for (i, &(energy, four, act)) in self.marks.iter().enumerate() {
            let x = start + stride * (i as f32 + 0.5);
            let height = if four {
                9. * u
            } else {
                (1. + f32::from(energy) / 16.) * u
            };
            let color = if four {
                BLUE
            } else if x <= at(played) {
                BRASS
            } else {
                IVORY
            };
            let vivid = if x <= at(played) { 0.92 } else { 0.37 };
            p.ui.line(
                x,
                y1 - height,
                x,
                y1 + height,
                (stride * 0.48).max(0.7),
                of(color, vivid),
            );
            if act {
                p.ui.disc(x, y1 - 12. * u, 1.6 * u, of(BRASS, 1.))
            }
        }
        for (t, fork) in r.cuts() {
            let x = at(t);
            let color = if fork { BRASS } else { BLUE };
            p.ui.line(x, y1 - 13. * u, x, y1 + 14. * u, 1.5 * u, of(color, 1.));
            p.ui.ring(x, y1 + 14. * u, 2.6 * u, 1.4 * u, of(color, 1.));
        }
        p.ui.line(
            spot,
            y1 - 14. * u,
            spot,
            y1 + 14. * u,
            1.8 * u,
            of(IVORY, 1.),
        );
        p.ui.glow(spot, y1, 15. * u, of(BRASS, 0.68));
        p.ui.disc(spot, y1, 4.6 * u, of(IVORY, 1.));
        if ready {
            let scrub = p.press(
                id("scrub"),
                start - 7. * u,
                y1 - 19. * u,
                width + 14. * u,
                38. * u,
            );
            if scrub.down || scrub.clicked {
                let part = ((scrub.at[0] - start) / width).clamp(0., 1.);
                a = Some(Action::Seek((f64::from(part) * total as f64).round() as u64))
            }
            if p.orb(
                id("step-back"),
                x + 21. * u,
                y1,
                16.5 * u,
                if practice { Icon::Back } else { Icon::Minus },
                0.,
            )
            .clicked
                || p.touch.struck(Key::Left)
            {
                a = Some(Action::Step(-1))
            }
            if p.orb(
                id("step-next"),
                edge - 21. * u,
                y1,
                16.5 * u,
                if practice { Icon::Next } else { Icon::Plus },
                0.,
            )
            .clicked
                || p.touch.struck(Key::Right)
            {
                a = Some(Action::Step(1))
            }
        }
        let info_y = if h < 400. * u {
            y2 - 21. * u
        } else {
            y2 - 32. * u
        };
        let cue = self.cue_hint(p, offset);
        let (hint, color) = if let Some(e) = self.failed {
            (e, RED)
        } else if self.seek.is_some() {
            (
                if overlay {
                    "正在重建你的房间"
                } else {
                    "正在重演此前的操作"
                },
                BLUE,
            )
        } else if let Some(desc) = cue.as_deref() {
            (desc, BRASS)
        } else if let Some((text, until)) = self.notice
            && until > p.time
        {
            (text, BRASS)
        } else if s.now().done {
            (
                if f.verified() {
                    "终点一致 · 往回拖动可改写结局"
                } else {
                    "已抵达终点 · 试试从更早接手"
                },
                BRASS,
            )
        } else if f.verified() {
            (
                if overlay {
                    "终点一致 · 接手时保持暂停"
                } else {
                    "终点一致 · 可以从这里接手"
                },
                BRASS,
            )
        } else if offset {
            ("观察视角 · 点眼睛复位", IVORY)
        } else if self.running && s.level().four {
            ("双指转动 · 查看另一张切片", BLUE)
        } else if self.running {
            ("拖动画面 · 自由观察", IVORY)
        } else if r.turns() > 0 {
            ("竖线标出倒流 · 拖动或逐拍调整", BLUE)
        } else {
            ("拖动刻度选一拍 · 接手后独立游玩", IVORY)
        };
        let text_size = (13. * u).min((w - 26. * u) / (hint.chars().count() as f32));
        let tw = p.width(hint, text_size);
        p.ui.shade(
            cx - 0.5 * tw - 16. * u,
            info_y - 16. * u,
            tw + 32. * u,
            23. * u,
            11. * u,
            15. * u,
            of(INK, 0.75),
        );
        p.text(cx, info_y, text_size, hint, Align::Center, of(color, 0.98));

        if self.failed.is_some() {
            if p.pill(
                id("cancel-reel"),
                cx - 78. * u,
                y0 - 20. * u,
                156. * u,
                40. * u,
                "返回",
                false,
            ) {
                a = Some(Action::Back)
            }
        } else if overlay {
            if self.takeable()
                && (p.pill(
                    id("take"),
                    cx - 88. * u,
                    y0 - 20. * u,
                    176. * u,
                    40. * u,
                    "接手并继续",
                    true,
                ) || p.touch.struck(Key::Enter))
            {
                a = Some(Action::Take)
            }
        } else {
            let icon = if self.running {
                Icon::Pause
            } else if f.verified() {
                Icon::Reset
            } else {
                Icon::Play
            };
            if p.orb(
                id("replay"),
                x + 22. * u,
                y0,
                20. * u,
                icon,
                if self.running { 1. } else { 0. },
            )
            .clicked
                || p.touch.struck(Key::Space)
            {
                a = Some(Action::Play)
            }
            let speed = format!("{}×", self.rate);
            if p.pill(
                id("rate"),
                x + 53. * u,
                y0 - 18. * u,
                45. * u,
                36. * u,
                &speed,
                self.rate > 1,
            ) {
                a = Some(Action::Rate)
            }
            let gap = if narrow { 6. * u } else { 10. * u };
            let l = x + 98. * u + gap;
            let avail = edge - l - gap - 3. * u;
            let ew = avail * 0.43;
            if f.verified() {
                if p.pill(
                    id("relay-start"),
                    l,
                    y0 - 19. * u,
                    ew,
                    38. * u,
                    "回起点",
                    false,
                ) {
                    a = Some(Action::Seek(0))
                }
            } else if practice {
                if self.takeable()
                    && (p.pill(
                        id("show-step"),
                        l,
                        y0 - 19. * u,
                        ew,
                        38. * u,
                        "看一步",
                        false,
                    ) || p.touch.struck(Key::Up))
                {
                    a = Some(Action::Watch)
                }
            } else if p.pill(
                id("relay-end"),
                l,
                y0 - 19. * u,
                ew,
                38. * u,
                "到终点",
                false,
            ) {
                a = Some(Action::End)
            }
            let tx = l + ew + gap;
            if self.takeable() {
                if p.pill(
                    id("take"),
                    tx,
                    y0 - 20. * u,
                    avail - ew,
                    40. * u,
                    if practice {
                        "我来试"
                    } else {
                        "从这里接手"
                    },
                    true,
                ) || p.touch.struck(Key::Enter)
                {
                    a = Some(Action::Take)
                }
            } else if self.running {
                if p.pill(
                    id("freeze"),
                    tx,
                    y0 - 20. * u,
                    avail - ew,
                    40. * u,
                    "停在此刻",
                    true,
                ) {
                    a = Some(Action::Play)
                }
            } else if s.now().done
                && self.seek.is_none()
                && p.pill(
                    id("start-over"),
                    tx,
                    y0 - 20. * u,
                    avail - ew,
                    40. * u,
                    "再看一次",
                    true,
                )
            {
                a = Some(Action::Play)
            }
        }
        a
    }
}
