use super::{Act, Letter, MARKS, Phase, TURN, paper};
use crate::app::{
    pen::*,
    touch::{Key, id},
};
use inf_renderer::Align;

#[derive(Clone, Copy)]
pub(super) struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub u: f32,
}
impl Area {
    pub fn line(self, p: &mut Pen, dy: f32, px: f32, text: &str, c: [f32; 3]) {
        let px = px * self.u;
        let scale = (self.w / p.width(text, px).max(1.)).min(1.);
        p.text(
            self.x + 0.5 * self.w,
            self.y + dy * self.u,
            px * scale,
            text,
            Align::Center,
            of(c, 0.97),
        );
    }
    fn pad(self, g: f32) -> Self {
        Self {
            x: self.x + g,
            w: self.w - 2. * g,
            ..self
        }
    }
}
impl Letter {
    pub(super) fn panel(&mut self, p: &mut Pen) -> Act {
        let [x, y, r, b] = p.safe;
        let (w, h) = (p.w - x - r, p.h - y - b);
        let wide = w >= 1.16 * h;
        let u = p.u.min(w / 286.).min(h / if wide { 310. } else { 484. });
        let cx = x + w * 0.5;
        let edge = y + h;
        let mut a = Act::Stay;
        let phase = self.wind.phase();
        let main = Area { x, y, w, h, u };
        let hold = |k| p.touch.struck(k);
        let esc = p.touch.back || hold(Key::Escape);
        let (left, right, step) = (hold(Key::Left), hold(Key::Right), hold(Key::Space));
        let go = hold(Key::Enter);
        paper::night(p);
        main.pad(72. * u).line(p, 31., 19., "风写回信", IVORY);
        if p.orb(
            id("back"),
            x + 27. * u,
            y + 26. * u,
            18. * u,
            Icon::Back,
            0.,
        )
        .clicked
            || esc
        {
            return Act::Back;
        }
        let draw = phase == Phase::Draw;
        if p.pill(
            id("wind-head"),
            x + w - 70. * u,
            y + 6. * u,
            62. * u,
            40. * u,
            if draw { "换城" } else { "重写" },
            false,
        ) {
            a = if draw { Act::Other } else { Act::Reset };
        }
        let span = (w - 16. * u).min(500. * u);
        let foot = Area {
            x: cx - span / 2.,
            y: edge - 92. * u,
            w: span,
            h: 92. * u,
            u,
        };
        let gap = 8. * u;
        let rails = 58. * u;
        let y0 = y + 51. * u;
        let avail = foot.y - y0 - rails;
        let panel = |i: f32| {
            if wide {
                Area {
                    x: x + gap + i * (w - gap) * 0.5,
                    y: y0,
                    w: w * 0.5 - 1.5 * gap,
                    h: avail,
                    u,
                }
            } else {
                Area {
                    x: x + gap,
                    y: y0 + i * (avail * 0.5 + rails),
                    w: w - 2. * gap,
                    h: avail * 0.5,
                    u,
                }
            }
        };
        let bar = Area {
            x: foot.x,
            y: y0 + if wide { avail } else { avail * 0.5 },
            w: foot.w,
            h: rails,
            u,
        };
        paper::pages(self, p, [panel(0.), panel(1.)]);
        paper::scale(self, p, bar);
        let wind = &self.wind;
        let count = wind.mass();
        let hit = wind.recovered();
        let street = wind.street();
        let heading = match phase {
            Phase::Draw => {
                if count == 0 {
                    "在信纸上画一笔，或点「样字」".into()
                } else {
                    format!("{} 年 · {} · {} 户", street.year, street.name, street.homes)
                }
            }
            Phase::Lock => format!(
                "下排左移 {} 格  ·  对上 {} / {MARKS} 列",
                wind.gate(),
                self.matches()
            ),
            Phase::Result => format!("{} / {count} 颗同向归位  ·  第 {} 次", hit, wind.trials()),
            _ => {
                let name = match phase {
                    Phase::Outward => "送入街巷",
                    Phase::Retry => "重回门口",
                    _ => "逆风回信",
                };
                format!("{name}  ·  {} / {TURN} 拍", wind.time())
            }
        };
        let sub = match phase {
            Phase::Draw if count == 0 => "横穿一边会从另一边出现",
            Phase::Draw => "在信纸上添一笔，送出后试着找回原样",
            Phase::Lock if self.matches() == MARKS => "两排读数吻合，试着让墨点沿原路回来",
            Phase::Lock => "金色是离纸数，蓝色是入城数。对齐上下两排",
            Phase::Result if wind.solved() => "原信回来了，连每颗墨点的方向都一样",
            Phase::Result => "点「再试」把这次回信倒回门口",
            Phase::Return => "对照原稿，同时核对位置和方向",
            Phase::Retry => "让散开的字迹再走一次刚才的路",
            Phase::Outward => "墨点穿过纸边，在街巷间相撞和反弹",
        };
        foot.line(p, 16., 15., &heading, BRASS);
        foot.line(p, 36., 13., sub, IVORY);
        let key = |p: &mut Pen, i: usize, n: usize, k: &str, s: &str, on: bool| {
            let step = (foot.w + gap) / n as f32;
            p.pill(
                id(k),
                foot.x + i as f32 * step,
                edge - 48. * u,
                step - gap,
                42. * u,
                s,
                on,
            )
        };
        match phase {
            Phase::Draw => {
                if key(p, 0, 3, "wind-wipe", "清空", false) {
                    a = Act::Wipe
                }
                if key(p, 1, 3, "wind-sign", "样字", false) {
                    a = Act::Sign
                }
                if key(p, 2, 3, "wind-send", "送出", count != 0) || go {
                    a = Act::Send
                }
            }
            Phase::Lock => {
                if key(p, 0, 3, "wind-left", "左移", false) || left {
                    a = Act::Shift(1)
                }
                if key(p, 1, 3, "wind-right", "右移", false) || right {
                    a = Act::Shift(MARKS - 1)
                }
                if key(p, 2, 3, "wind-invert", "回信", self.matches() == MARKS) || go {
                    a = Act::Invert
                }
            }
            Phase::Result if wind.solved() => {
                if key(p, 0, 1, "wind-reset", "再写一封", true) || go {
                    a = Act::Reset
                }
            }
            Phase::Result => {
                if key(p, 0, 2, "wind-reset", "改写原信", false) {
                    a = Act::Reset
                }
                if key(p, 1, 2, "wind-retry", "再试", true) || go {
                    a = Act::Retry
                }
            }
            _ => {
                if key(
                    p,
                    0,
                    2,
                    "wind-pause",
                    if self.paused { "继续" } else { "暂停" },
                    true,
                ) || step
                {
                    a = Act::Pause
                }
                if key(p, 1, 2, "wind-step", "走一拍", false) || right {
                    a = Act::Step
                }
            }
        }
        a
    }
}
