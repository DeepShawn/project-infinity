//! A paused reading of the actual state and target, plus the player's
//! most recent original charts. The book never grants a mission result.
use super::{Action, Card, Harbor};
use crate::app::{
    Cx,
    pen::*,
    touch::{Key, id, nth},
};
use inf_renderer::Align;

impl Harbor {
    pub(super) fn send(&mut self, cx: &mut Cx, card: Card, copy: bool) {
        let save = card.store();
        if copy {
            let code = cx.host.link(&save.to_code());
            if cx.host.copy(&code) {
                self.say("航图已复制 · 可粘贴到来信")
            } else {
                self.say("无法使用剪贴板，请导出文件")
            }
        } else if cx.host.export("infinity-ferry.infinity", &save.encode()) {
            self.say("已交给系统保存")
        } else {
            self.say("无法导出，请复制航图")
        }
    }
    pub(super) fn logbook(&self, p: &mut Pen) -> Option<Action> {
        p.dim(id("ferry-veil"), 0.845);
        let [l, t, r, b] = p.safe;
        let span = p.w - l - r;
        let high = p.h - t - b;
        let u = p.u.min(span / 335.).min(high / 326.);
        p.u = u;
        let w = (span - u * 24.).min(445. * u);
        let x = l + (span - w) * 0.5;
        let y = t + (high - 316. * u) * 0.5;
        let c = x + w * 0.5;
        let mut action = None;
        let chart = self.page == 2;
        let back = p.touch.back || p.touch.struck(Key::Escape);
        p.ui.rect(
            x - 8. * u,
            y - 5. * u,
            w + 16. * u,
            326. * u,
            16. * u,
            of(INK, 0.84),
        );
        if p.orb(
            id("ferry-close"),
            x + 21. * u,
            y + 23. * u,
            16. * u,
            Icon::Close,
            0.,
        )
        .clicked
            || back
        {
            return Some(Action::Log);
        }
        if p.choice(
            id("ferry-page"),
            x + 49. * u,
            y + 6. * u,
            w - 49. * u,
            34. * u,
            &["航行指南", "航图册"],
            usize::from(chart),
        )
        .is_some()
        {
            action = Some(Action::Charts)
        }
        if chart {
            p.text(
                c,
                y + 69. * u,
                13. * u,
                "最近四次不同的试飞 · 保存在这份旅程",
                Align::Center,
                of(BRASS, 1.),
            );
            if self.folio.0.is_empty() {
                p.icon(Icon::Rings, c, y + 149. * u, 24. * u, of(BRASS, 0.9));
                p.text(
                    c,
                    y + 208. * u,
                    16. * u,
                    "还没有自己的航图",
                    Align::Center,
                    of(IVORY, 1.),
                );
                p.text(
                    c,
                    y + 237. * u,
                    13. * u,
                    "选「出题」飞完一次，终点就会记在这里。",
                    Align::Center,
                    of(IVORY, 0.72),
                );
            }
            for (i, card) in self.folio.0.iter().enumerate() {
                let at = y + (105. + 50. * i as f32) * u;
                p.ui.line(x, at - 24. * u, x + w, at - 24. * u, 1., of(BRASS, 0.24));
                p.text(
                    x + 6. * u,
                    at - 1. * u,
                    14. * u,
                    card.sky.title(),
                    Align::Left,
                    of(IVORY, 1.),
                );
                // A short label only for display. Reopening uses the full seed and controls.
                let name = format!(
                    "#{:08X}",
                    (card.sky.seed as u32) ^ ((card.sky.seed >> 32) as u32)
                );
                p.text(
                    x + 6. * u,
                    at + 15. * u,
                    11. * u,
                    &name,
                    Align::Left,
                    of(BRASS, 0.84),
                );
                let start = x + w - 193. * u;
                for (j, (key, name, value)) in [
                    ("ferry-use", "试解", Action::Shelf(i)),
                    ("ferry-save", "导出", Action::Send(i, false)),
                    ("ferry-link", "复制", Action::Send(i, true)),
                ]
                .into_iter()
                .enumerate()
                {
                    if p.pill(
                        nth(id(key), i),
                        start + j as f32 * 65. * u,
                        at - 16.5 * u,
                        60. * u,
                        33. * u,
                        name,
                        j == 0,
                    ) {
                        action = Some(value);
                    }
                }
            }
            let note = if self.notice.1 > 0. {
                self.notice.0
            } else {
                "航图只带种子和操作，可离线求解"
            };
            p.text(
                c,
                y + 307. * u,
                12. * u,
                note,
                Align::Center,
                of(IVORY, 0.82),
            );
        } else {
            let f = self.current();
            let course = f.sky.course;
            for (i, s) in [
                "让冰星在第 270 拍到达金色靶心。",
                "蓝线属于 A，双环把它送到引力不同的 B。",
                "调节下方刻度，让两项偏差都小于等于右值。",
                "位置要重合，速度的大小和方向也要吻合。",
                match course {
                    0 => "相邻两格相隔 6 拍。点「助航」获取方向。",
                    1 => "改变过门速度，试着借伴星的引力修正航向。",
                    _ => "调 W 可跳出轨道面。点 W 隐藏或恢复投影。",
                },
            ]
            .into_iter()
            .enumerate()
            {
                let size = if i == 0 { 15. } else { 13. };
                p.text(
                    c,
                    y + (72. + i as f32 * 22.) * u,
                    size * u,
                    s,
                    Align::Center,
                    of(if i == 0 { BRASS } else { IVORY }, 0.93),
                );
            }
            p.ui.line(
                x + 7. * u,
                y + 179. * u,
                x + w - 7. * u,
                y + 179. * u,
                1.,
                of(BRASS, 0.34),
            );
            if let Some(g) = self.goal {
                let q = f.sample().state;
                let dp = q.pos - g.target.pos;
                let dv = q.vel - g.target.vel;
                let time = if self.flight.is_none() {
                    "航路预报"
                } else {
                    "当前测量"
                };
                p.text(
                    c,
                    y + 200. * u,
                    12. * u,
                    &format!("{} · 第 {} 拍相对终点的偏差", time, f.time()),
                    Align::Center,
                    of(BRASS, 1.),
                );
                let labels = ["轴", "位置 / AU", "速度 · AU/年"];
                let xx = [x + 39. * u, x + w * 0.43, x + w * 0.79];
                let rows = [("X", dp.x, dv.x), ("Z", dp.z, dv.z), ("W", dp.w, dv.w)];
                for (i, name) in labels.into_iter().enumerate() {
                    p.text(
                        xx[i],
                        y + 224. * u,
                        12. * u,
                        name,
                        Align::Center,
                        of(IVORY, 0.74),
                    );
                }
                for (i, (name, dist, speed)) in rows.into_iter().enumerate() {
                    let shade = of(if i == 2 && course == 2 { BLUE } else { IVORY }, 0.92);
                    let yy = y + (245. + 20. * i as f32) * u;
                    for (j, s) in [
                        name.to_owned(),
                        format!("{dist:+.4}"),
                        format!("{speed:+.4}"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        p.text(xx[j], yy, 13. * u, &s, Align::Center, shade);
                    }
                }
            } else {
                for (i, s) in [
                    "试飞到终点后，设备会自动记录这张航图。",
                    "把它交给别人，对方的设备会重新推算目标。",
                    "可以换一组参数抵达同一个终点。",
                    "临时沙盒独立于你的主世界，离开前可导出。",
                ]
                .into_iter()
                .enumerate()
                {
                    p.text(
                        c,
                        y + (203. + i as f32 * 23.) * u,
                        13. * u,
                        s,
                        Align::Center,
                        of(if i == 0 { BRASS } else { IVORY }, 0.94),
                    );
                }
            }
            p.text(
                c,
                y + 308. * u,
                11. * u,
                "AU 是天文单位 · Y 恒为零 · 图上天体半径已放大",
                Align::Center,
                of(IVORY, 0.65),
            );
        }
        action
    }
}
