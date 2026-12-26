//! A letter has a fixed destination. While the sky is falling the player can
//! still walk, look around and compare both versions of this street.
use super::{Cx, Go, KEY, Key, Kind, Letter, Reply, energy, id};
use crate::app::pen::*;
use crate::{
    courier::{RECIPIENT, YEAR},
    explore::{Explorer, ground::Feet, view::Canvas},
};
use inf_renderer::Align;

pub(in crate::app) struct Delivery {
    mail: Letter,
    plaza: Feet,
    sent: bool,
    answered: bool,
    pulse: f32,
}
impl Delivery {
    pub(in crate::app) fn new(mut mail: Letter, plaza: Feet) -> Self {
        // Opening the street again after success replays the two histories.
        let sent = mail.board().is_some();
        if !sent {
            mail.result = None
        }
        Self { mail, plaza, sent, answered: false, pulse: 0.0 }
    }
    pub(in crate::app) fn frame(&mut self, cx: &mut Cx, c: &mut Canvas, x: &mut Explorer, here: Option<usize>) -> Go {
        let Some(hit) = self.mail.spark else { return Go::Pop(Reply::Left) };
        let sign = hit.sign(self.mail.layers);
        let landed = c.solid && !c.around().is_empty();
        let folk = &mut c.folk;
        if self.sent && !self.answered && !folk.waits() && (landed || !folk.signs().is_empty()) {
            if folk.signs().is_empty() {
                if folk.sign(sign) {
                    self.pulse = 1.0;
                }
            } else if let (Some(before), Some(now)) = (folk.before.as_ref(), folk.tale.as_ref())
                && (self.mail.sealed || self.mail.observe(before, now))
            {
                self.answered = true;
                cx.host.save(KEY, Some(&self.mail.pack()));
                cx.play(if self.mail.board().is_some() { Kind::Goal } else { Kind::Bell }, 0.82, 0.95)
            }
        }
        let ready = landed && here == Some(RECIPIENT) && !folk.waits();
        let seen = c.wild.town.as_ref().filter(|t| t.place == RECIPIENT);
        let title = seen.and_then(|v| folk.tale.as_ref().map(|h| h.city(v.place))).unwrap_or_else(|| "前往希安".into());
        let moment = if folk.signs().is_empty() { "原来的街道" } else { "星雨之后" };
        let year = YEAR as u32 / 10 * 10;
        let detail = if !landed {
            "正在生成街道".to_string()
        } else if folk.waits() {
            "编年重算中".to_string()
        } else if let Some(t) = seen {
            format!("{year} 年 · {moment} · {} 栋 · {} 处旧址", t.plan.homes, t.plan.ruins)
        } else {
            "正在生成街道".into()
        };
        let calm = cx.profile.calm;
        let mut p = cx.pen();
        let [l, t, r, b] = p.safe;
        let (w, h, u) = (p.w, p.h, p.u);
        let mid = (w + l - r) * 0.5;
        p.ui.grad(0., 0., w, t + 112. * u, 0., of(INK, 0.82), of(INK, 0.));
        p.spaced(mid, t + 31. * u, 18. * u, 0.19, &title, Align::Center, of(IVORY, 1.));
        p.text(mid, t + 55. * u, 11.5 * u, &detail, Align::Center, of(IVORY, 0.97));
        if p.orb(id("back"), l + 32. * u, t + 32. * u, 17. * u, Icon::Back, 0.).clicked
            || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            return Go::Pop(Reply::Left);
        }
        if p.orb(id("plaza"), w - r - 32. * u, t + 32. * u, 17. * u, Icon::Reset, 0.).clicked {
            x.feet = Some(self.plaza);
        }
        let y = h - b - 112. * u;
        p.ui.grad(0., y - 38. * u, w, h - y + 38. * u, 0., of(INK, 0.), of(INK, 0.95));
        let caption = |p: &mut Pen, s: &str| {
            p.caption(mid, y + 23. * u, 13.5 * u, w - l - r - 26. * u, s, 1.);
        };
        if self.answered {
            let success = self.mail.board().is_some();
            let advice = if success {
                "城印已拓好。走到另一段历史去回信。"
            } else if self.mail.result.as_ref().is_some_and(|r| r.ruins == r.old) {
                "未增加旧址。试着减少几层滤膜。"
            } else {
                "保住的房屋不足八成。再滤去一些能量。"
            };
            caption(&mut p, advice);
            if p.pill(id("compare"), mid - 137. * u, y + 48. * u, 128. * u, 40. * u, "换历史", false) {
                folk.switch();
            }
            if p.pill(
                id("accept-print"),
                mid + 9. * u,
                y + 48. * u,
                128. * u,
                40. * u,
                if success { "带走城印" } else { "再调一次" },
                true,
            ) {
                return Go::Pop(Reply::Left);
            }
        } else if self.sent {
            caption(&mut p, "人们正在重新度过这一年。");
        } else if ready {
            caption(&mut p, &format!("送达份量 {} · 目标是留下旧址，保住八成房屋", energy(hit.arrive(self.mail.layers))));
            let q = p.press(id("deliver"), mid - 94. * u, y + 46. * u, 188. * u, 44. * u);
            let level = if q.down { (q.age / 0.90).clamp(0.0, 1.0) } else { 0. };
            p.ui.rect(mid - 94. * u, y + 46. * u, 188. * u, 44. * u, 22. * u, of(INK, 0.78));
            p.ui.stroke(mid - 94. * u, y + 46. * u, 188. * u, 44. * u, 22. * u, 1.25 * u, of(BRASS, 0.9));
            p.ui.arc(
                mid - 65. * u,
                y + 68. * u,
                11. * u,
                2.4 * u,
                -std::f32::consts::FRAC_PI_2,
                -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * level,
                of(IVORY, 1.0),
            );
            p.icon(Icon::Star, mid - 65. * u, y + 68. * u, 6.5 * u, of(BRASS, 1.0));
            p.spaced(mid + 11. * u, y + 73. * u, 14. * u, 0.16, "按住投递星火", Align::Center, of(BRASS, 1.));
            if level >= 1. && folk.sign(sign) {
                self.sent = true;
                self.pulse = 1.;
                p.play(Kind::Fall, 0.77, 1.08);
            }
        } else if !landed || folk.waits() {
            caption(&mut p, "正在寻找收信的街道……");
        } else {
            caption(&mut p, "轻点右上方回到广场，再投递星火。");
        }
        if self.pulse > 0. {
            self.pulse = (self.pulse - p.dt * 0.92).max(0.);
            let q = self.pulse;
            if !calm {
                let k = 1. - q;
                let radius = (if sign.kind == 7 {
                    430.
                } else if sign.kind == 6 {
                    225.
                } else {
                    105.
                }) * u;
                for a in 0..3 {
                    let f = (k * 1.3 - 0.14 * a as f32).clamp(0., 1.);
                    p.ui.ring(mid, h * 0.5, 1. + radius * f, 1.35 * u, of(BRASS, (1. - f) * 0.73));
                }
                p.ui.glow(mid, h * 0.5, radius * (1.2 - q), of([1.0, 0.6, 0.3], q * 0.86));
            }
        }
        Go::Stay
    }
}
