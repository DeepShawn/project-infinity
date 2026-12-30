use super::{Act, Fault, Forecast, Stop, Table, World, print};
use crate::{
    app::{
        pen::*,
        touch::{Key, id, nth},
    },
    explore::path::span,
    sandbox::flutter::{LIMIT, STEPS},
};
use inf_renderer::Align;

#[derive(Clone, Copy)]
pub(super) struct Space {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub u: f32,
}

impl Space {
    pub fn text(self, p: &mut Pen, dy: f32, px: f32, color: [f32; 3], s: &str) {
        let size = px * self.u;
        let scale = (self.w / p.width(s, size).max(1.)).min(1.);
        p.text(
            self.x + self.w * 0.5,
            self.y + dy * self.u,
            size * scale,
            s,
            Align::Center,
            of(color, 0.98),
        );
    }
    fn key(self, p: &mut Pen, y: f32, i: usize, n: usize, key: u64, s: &str, on: bool) -> bool {
        let gap = 6. * self.u;
        let slot = (self.w + gap) / n as f32;
        p.pill(
            key,
            self.x + i as f32 * slot,
            self.y + y * self.u,
            slot - gap,
            39. * self.u,
            s,
            on,
        )
    }
}

fn percent(v: i32) -> String {
    if v == 0 {
        "0.00%".into()
    } else {
        format!("{:+.2}%", v as f64 / 100.)
    }
}

fn diameter(n: f64) -> String {
    if n > 9999. {
        format!("{n:.2e}")
    } else {
        format!("{n:.3}")
    }
}

impl Table {
    pub(super) fn panel(&mut self, p: &mut Pen, w: &World) -> Act {
        let [l, t, r, b] = p.safe;
        let (width, height) = (p.w - l - r, p.h - t - b);
        let wide = width >= height * 1.12 && width > 485. * p.u;
        let u =
            p.u.min(width / 294.)
                .min(height / if wide { 330. } else { 506. });
        let edge = 14. * u;
        let top = Space {
            x: l,
            y: t,
            w: width,
            h: height,
            u,
        };
        print::night(p);
        let mut action = Act::Stay;
        let practice = self.practice.is_some();
        top.text(p, 34., 18., IVORY, "引力蝴蝶");
        if p.orb(
            id("flutter-back"),
            l + 26. * u,
            t + 27. * u,
            18. * u,
            Icon::Back,
            0.,
        )
        .clicked
            || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            p.touch.back = false;
            return Act::Back;
        }
        if p.pill(
            id("flutter-switch"),
            l + width - 89. * u,
            t + 9. * u,
            79. * u,
            36. * u,
            if practice { "用此宇宙" } else { "练习" },
            false,
        ) {
            action = Act::Practice
        }
        let bw = if wide {
            (width * 0.48).min(397. * u)
        } else {
            (width - 2. * edge).min(480. * u)
        };
        let y = t + height - 274. * u;
        let panel = Space {
            x: l + if wide {
                width - bw - edge
            } else {
                0.5 * (width - bw)
            },
            y,
            w: bw,
            h: 274. * u,
            u,
        };
        let chart = Space {
            x: l + edge,
            y: t + 54. * u,
            w: if wide {
                width - bw - 3. * edge
            } else {
                width - 2. * edge
            },
            h: if wide {
                height - 62. * u
            } else {
                height - 336. * u
            },
            u,
        };
        let current = self.practice.as_ref().unwrap_or(w);
        if let Ok(f) = &self.forecast {
            let complete = f.stop.is_some();
            let ready = complete && f.samples.len() > 1;
            if let Some(q) = print::orbits(
                p,
                chart,
                f,
                self.index,
                &mut self.angle,
                &mut self.fourth,
                current.now().laws.shape,
            ) && ready
            {
                action = Act::Slide(q)
            }
            let s = f.samples[self.index];
            let distance = format!(
                "相隔 {} 个直径  ·  {}",
                diameter(s.apart),
                span(s.elapsed * current.unit.year)
            );
            panel.text(p, 14., 15., IVORY, &distance);
            let status = match f.stop {
                None => format!("同一时刻推演两条线  ·  {} / {STEPS}", f.samples.len() - 1),
                Some(Stop::Contact(mask)) => format!(
                    "{}发生演变，停在前一拍",
                    match mask {
                        1 => "蓝线",
                        2 => "金线",
                        _ => "两条线",
                    }
                ),
                Some(Stop::Range) => "读数超出范围，保留前一拍".into(),
                Some(Stop::Horizon) if self.power == 0 => "零推力，两条线应当重合".into(),
                Some(Stop::Horizon) => {
                    if let Some(best) = self.best {
                        if let Some(k) = f.first {
                            format!("第 {k} 拍首次错开  ·  最轻 {}", percent(best))
                        } else {
                            format!("未错开一个直径  ·  最轻 {}", percent(best))
                        }
                    } else {
                        "只推两颗，让旁观星错开一个直径".into()
                    }
                }
            };
            panel.text(p, 35., 13.3, BRASS, &status);
            if ready {
                if panel.key(
                    p,
                    179.,
                    0,
                    3,
                    id("flutter-play"),
                    if self.playing.is_some() {
                        "停在这里"
                    } else {
                        "回放"
                    },
                    false,
                ) {
                    action = Act::Play
                }
                if panel.key(
                    p,
                    179.,
                    1,
                    3,
                    id("flutter-first"),
                    if f.first.is_some() {
                        "首次错开"
                    } else {
                        "最大偏移"
                    },
                    false,
                ) {
                    action = Act::First
                }
                if panel.key(p, 179., 2, 3, id("flutter-zero"), "归零", false) {
                    action = Act::Power(0)
                }
                if !Forecast::room(current) {
                    panel.text(p, 249., 13., IVORY, Fault::Full.message());
                } else if panel.key(
                    p,
                    225.,
                    0,
                    1,
                    id("flutter-add"),
                    if practice {
                        "进入临时沙盒 · 留下两条线"
                    } else {
                        "在此宇宙增加两条时间线"
                    },
                    true,
                ) {
                    action = Act::Commit
                }
            } else if complete {
                panel.text(p, 202., 13., IVORY, "起点太近。换一对或进入练习。");
            }
        } else if let Err(err) = self.forecast {
            chart.text(p, chart.h / (2. * u) - 15., 16., BRASS, err.message());
            chart.text(
                p,
                chart.h / (2. * u) + 14.,
                13.,
                IVORY,
                "练习会另开三体之舞，原宇宙保留。",
            );
            if !practice && panel.key(p, 225., 0, 1, id("flutter-try"), "去练习 · 三体之舞", true)
            {
                action = Act::Practice
            }
        }
        if let Some(trio) = self.trio {
            let labels = [
                format!("旁观 {}", trio.witness),
                format!("推 {}", trio.pair[0]),
                format!("推 {}", trio.pair[1]),
            ];
            for (i, text) in labels.iter().enumerate() {
                if panel.key(p, 46., i, 3, nth(id("flutter-star"), i), text, i == 0) {
                    action = Act::Choose(i)
                }
            }
            let sign = match self.power.cmp(&0) {
                std::cmp::Ordering::Equal => "无推力",
                std::cmp::Ordering::Less => "相向",
                std::cmp::Ordering::Greater => "向外",
            };
            panel.text(
                p,
                109.,
                14.,
                IVORY,
                &format!(
                    "{}  ·  {sign} {}",
                    if practice {
                        "三体练习"
                    } else {
                        "此宇宙"
                    },
                    percent(self.power)
                ),
            );
            let pad = 54. * u;
            let mut k =
                inf_core::m::pow((self.power.unsigned_abs() as f64) / (LIMIT as f64), 1. / 3.)
                    * self.power.signum() as f64;
            if p.slider(
                id("flutter-power"),
                panel.x + pad,
                panel.y + 145. * u,
                panel.w - 2. * pad,
                &mut k,
                -1.,
                1.,
                Some(0.),
            ) {
                action = Act::Power((k * k * k * LIMIT as f64).round() as i32)
            }
            for (i, s) in ["−", "+"].into_iter().enumerate() {
                if p.pill(
                    nth(id("flutter-step"), i),
                    panel.x + (panel.w - 40. * u) * i as f32,
                    panel.y + 125. * u,
                    40. * u,
                    40. * u,
                    s,
                    false,
                ) {
                    action =
                        Act::Power((self.power + if i == 0 { -1 } else { 1 }).clamp(-LIMIT, LIMIT))
                }
            }
        }
        action
    }
}
