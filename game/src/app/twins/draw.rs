use super::{
    Act, Page, Ports,
    sky::{GOLD, MINT, Sky},
};
use crate::{
    app::{pen::*, touch::id},
    armillary::twins::Course,
};
use inf_renderer::Align::{Center, Left, Right};
use std::fmt::Write;

#[derive(Copy, Clone)]
struct Layout {
    sky: Sky,
    left: f32,
    top: f32,
    header: f32,
    u: f32,
    width: f32,
}
impl Layout {
    fn new(w: f32, h: f32, safe: [f32; 4], unit: f32) -> Self {
        let [l, t, r, b] = safe;
        let w = (w - l - r).max(1.);
        let h = (h - t - b).max(1.);
        let portrait = (w / 312.).min(h / 554.);
        let side = (w / 614.).min(h / 312.);
        let u = unit.min(portrait.max(side));
        if side > portrait {
            let panel = (w * 0.487).min(414. * u).max(300. * u);
            let size = (w - panel - 22. * u).min(h).min(536. * u);
            let x = l + 0.5 * (w - panel - 12. * u);
            let mid = t + h * 0.5;
            let sky = Sky { x, y: mid, size };
            Self {
                sky,
                left: x + size * 0.5 + 12. * u,
                top: mid - 81. * u,
                header: mid - 125. * u,
                u,
                width: panel,
            }
        } else {
            let width = (w - u * 20.).min(458. * u);
            let size = (h - 254. * u).min(w).min(525. * u);
            let middle = t + h * 0.5;
            let x = l + w * 0.5;
            let sky = Sky {
                x,
                y: middle - 76. * u,
                size,
            };
            let air = ((h - 254. * u - size) * 0.18).clamp(0., 34. * u);
            Self {
                sky,
                left: x - 0.5 * width,
                top: sky.y + 0.5 * size + air,
                header: sky.y - 0.5 * size - 23. * u - air,
                u,
                width,
            }
        }
    }
    fn mast(&self, p: &mut Pen, c: Course, act: &mut Act) {
        let (x, w, y, u) = (self.left, self.width, self.header, self.u);
        if p.orb(id("twin-back"), x + 18. * u, y, 17. * u, Icon::Back, 0.)
            .clicked
        {
            *act = Act::Back;
        }
        p.spaced(
            x + 47. * u,
            y + 6.5 * u,
            18.5 * u,
            0.10,
            "双生星港",
            Left,
            of(IVORY, 1.),
        );
        let label = if c.solved() {
            "寄回"
        } else if c.count() >= 3 {
            "寄题"
        } else {
            "邀请"
        };
        if p.pill(
            id("twin-mail"),
            x + w - 117. * u,
            y - 17. * u,
            70. * u,
            34. * u,
            label,
            false,
        ) {
            *act = Act::Mail;
        }
        if p.sign(id("twin-help"), x + w - 18. * u, y, 17. * u, "?", 0.)
            .clicked
        {
            *act = Act::Help;
        }
    }
    fn item(&self, p: &mut Pen, i: usize, n: usize, name: &str, label: &str, on: bool) -> bool {
        let u = self.u;
        let width = (self.width - 7. * u * (n - 1) as f32) / n as f32;
        p.pill(
            id(name),
            self.left + (width + 7. * u) * i as f32,
            self.top + 151. * u,
            width,
            43. * u,
            label,
            on,
        )
    }
    fn buttons(&self, p: &mut Pen, desk: &Ports, act: &mut Act) {
        let c = desk.c;
        let n = c.count();
        if n == 0 {
            if self.item(p, 0, 3, "twin-prev", "上一港", false) {
                *act = Act::Prev;
            }
            if self.item(p, 2, 3, "twin-next", "下一港", false) {
                *act = Act::Next;
            }
            p.text(
                self.left + 0.5 * self.width,
                self.top + 178. * self.u,
                15. * self.u,
                &format!("起点 {:02}", c.home() + 1),
                Center,
                of(GOLD, 1.),
            );
            return;
        }
        if n <= 2 {
            if self.item(p, 0, 2, "twin-undo", "撤一步", false) {
                *act = Act::Undo;
            }
            if self.item(p, 1, 2, "twin-again", "回到起点", false) {
                *act = Act::Again;
            }
            return;
        }
        let slots = 3;
        if n == 3 && self.item(p, 1, slots, "twin-dock", "转身", false) {
            *act = Act::Dock;
        }
        if desk.floor() < n {
            if self.item(p, 0, slots, "twin-undo", "撤一步", false) {
                *act = Act::Undo;
            }
        } else if self.item(p, 0, slots, "twin-reset", "自己出发", false) {
            *act = Act::Restart;
        }
        if c.solved() {
            if self.item(p, 1, 3, "twin-reset", "新一局", false) {
                *act = Act::Restart;
            }
            if self.item(p, 2, 3, "twin-launch", "去星盘", true) {
                *act = Act::Launch;
            }
        } else {
            if n > 3 && self.item(p, 1, 3, "twin-again", "重走回程", n == 6) {
                *act = Act::Again;
            }
            if n == 6 {
                if self.item(p, 2, 3, "twin-reset", "换去程", false) {
                    *act = Act::Restart;
                }
            } else if self.item(
                p,
                slots - 1,
                slots,
                "twin-hint",
                if desk.hint {
                    "收起指引"
                } else {
                    "找镜港"
                },
                desk.hint,
            ) {
                *act = Act::Hint;
            }
        }
    }

    /// Plot the two components of the tangent perpendicular to local north.
    /// The gold ring corresponds to zero deflection. The angle also
    /// distinguishes the two hemispheres when trying an open trajectory.
    fn meter(&self, p: &mut Pen, c: Course, trial: Option<Course>, flight: f32) {
        let (x, y, u) = (self.left, self.top, self.u);
        let [a, b, d] = if let Some(q) = trial {
            q.route().here().bearing()
        } else if flight < 1.
            && let Some(last) = c.undo()
        {
            last.transit(c.here(), smooth(flight) as f64)
                .unwrap_or_else(|| c.route().here().bearing())
        } else {
            c.route().here().bearing()
        };
        let (cx, cy, r) = (x + 30. * u, y + 35. * u, 26. * u);
        let color = if trial.is_some() {
            IVORY
        } else if c.count() >= 3 {
            MINT
        } else {
            GOLD
        };
        p.ui.disc(cx, cy, r, of(INK, 0.84));
        p.ui.ring(cx, cy, r, u, of(BLUE, 0.39));
        p.ui.ring(cx, cy, 5.5 * u, u * 1.4, of(GOLD, 0.91));
        for k in 0..12 {
            let (s, d) = (k as f32 * std::f32::consts::TAU / 12.).sin_cos();
            p.ui.line(
                cx + s * (r - u),
                cy + d * (r - u),
                cx + s * (r - 4. * u),
                cy + d * (r - 4. * u),
                u,
                of(BLUE, 0.54),
            );
        }
        let angle =
            inf_core::m::atan2(inf_core::m::sqrt(b * b + d * d), a) * 180. / inf_core::m::PI;
        let same = if angle < 0.000001 { 0. } else { angle };
        let px = cx + r * b as f32;
        let py = cy - r * d as f32;
        p.ui.line(cx, cy, px, py, 1.8 * u, of(color, 0.92));
        p.ui.glow(px, py, 12. * u, of(color, 0.78));
        p.ui.disc(px, py, 2.9 * u, of(IVORY, 1.));
        let tag = if trial.is_some() {
            "试航"
        } else if c.count() < 3 {
            "去程"
        } else if c.solved() {
            "归零"
        } else {
            "回程"
        };
        let q = trial.unwrap_or(c);
        p.spaced(
            x + 72. * u,
            y + 27. * u,
            14. * u,
            0.06,
            &format!("{tag}   {:02}  /  06", q.count()),
            Left,
            of(color, 1.),
        );
        p.text(
            x + self.width - 3. * u,
            y + 28. * u,
            18. * u,
            &format!("{same:.1}°"),
            Right,
            of(IVORY, 1.),
        );
        let mut path = String::new();
        for i in 0..=q.count() {
            if i > 0 {
                path.push('·');
            }
            let _ = write!(path, "{:02}", q.stop(i).unwrap() + 1);
        }
        let room = self.width - 75. * u;
        let px = 14.6 * u;
        let factor = (room / p.width(&path, px).max(1.)).min(1.);
        p.text(
            x + 72. * u,
            y + 53. * u,
            px * factor,
            &path,
            Left,
            of(IVORY, 0.85),
        );
    }
}

impl Ports {
    fn coach(&self) -> (String, String) {
        let c = self.c;
        if let Some((msg, _)) = self.notice {
            return (msg.to_owned(), "长按蓝星能试航，松手不会落子。".into());
        }
        if let Some(q) = self.trial.and_then(|i| c.step(i)) {
            let subtitle = if q.solved() {
                "针尖会归零。轻点这颗星。"
            } else if self.cursor.is_some() {
                "左右键换星，回车确认。"
            } else {
                "松手取消，轻点确认这一跳。"
            };
            return (format!("若停在 {:02}", q.here() + 1), subtitle.into());
        }
        if c.solved() {
            return (
                "回到了原点，也找回了北。".into(),
                if self.received {
                    "点「寄回」，把两条航线交给朋友。"
                } else {
                    "点「寄回」留个纪念，或去星盘试三角。"
                }
                .into(),
            );
        }
        if self.hint && (3..6).contains(&c.count()) {
            if let Some(q) = c.clue() {
                if c.count() == 5 {
                    return (
                        format!("回到 {:02}，看白点归零", q + 1),
                        "两颗镜港要按相反的顺序走。".into(),
                    );
                }
                return (
                    format!("找 {:02} 对面的 {:02}", c.opposite(q).unwrap() + 1, q + 1),
                    "沿虚线穿过中心，选青色星港。".into(),
                );
            }
            return (
                "这条路回不正了".into(),
                "点「撤一步」，退到重新出现虚线。".into(),
            );
        }
        match c.count() {
            0 => (
                "轻点一颗蓝星出发".into(),
                "围着起点走三步，看看指针会偏多少。".into(),
            ),
            1 => (
                "沿亮线再走一步".into(),
                "长按蓝星能试航，松手可换一颗。".into(),
            ),
            2 => (
                format!("点中心的 {:02} 回家", c.home() + 1),
                "记住去程的两颗星，稍后它们会关闭。".into(),
            ),
            3 => (
                if self.received {
                    "收到一条去程，接你回家".into()
                } else {
                    "回家了，针尖却偏了".into()
                },
                "两颗金星已关闭。再绕三步，试着归零。".into(),
            ),
            4 => (
                "去另一颗蓝星".into(),
                "两段旅程能互相抵消吗？可点「找镜港」。".into(),
            ),
            5 => (
                format!("最后一步，回到 {:02}", c.home() + 1),
                "只有回家时的偏角才决定输赢。".into(),
            ),
            _ => {
                // The reverse path encloses the same area with the
                // opposite orientation. Recognise it from the two ports.
                let a = c.stop(4).unwrap();
                let b = c.stop(5).unwrap();
                let mirror = |i| c.opposite(c.stop(i).unwrap()).unwrap();
                let (x, y) = (mirror(2), mirror(1));
                if a == y && b == x {
                    (
                        "两颗都找对了".into(),
                        "点「重走回程」，交换两颗星的顺序。".into(),
                    )
                } else if let Some(port) = [a, b].into_iter().find(|&i| i == x || i == y) {
                    (
                        format!("{:02} 是其中一颗镜港", port + 1),
                        "重走回程，在另一颗金星的对面找。".into(),
                    )
                } else {
                    (
                        "两颗都在镜港之外".into(),
                        "点「重走回程」，试试穿过起点的对角。".into(),
                    )
                }
            }
        }
    }

    pub(super) fn draw(&mut self, p: &mut Pen, calm: bool) -> Act {
        let l = Layout::new(p.w, p.h, p.safe, p.u);
        p.u = l.u;
        p.ui.grad(
            0.,
            0.,
            p.w,
            p.h,
            0.,
            [0.025, 0.045, 0.092, 1.],
            [0.025, 0.028, 0.063, 1.],
        );
        if self.page != Page::Play {
            return self.overlay(p);
        }
        let mut a = self.sky(p, l.sky, if calm { 0. } else { p.time as f32 });
        l.mast(p, self.c, &mut a);
        l.meter(
            p,
            self.c,
            self.trial.and_then(|i| self.c.step(i)),
            self.flight,
        );
        let (headline, subtitle) = self.coach();
        let (x, y, w, u) = (l.left, l.top, l.width, l.u);
        p.ui.line(x, y + 71. * u, x + w, y + 71. * u, u, of(BLUE, 0.26));
        for (label, px, at, color) in [
            (
                headline,
                18.5_f32,
                102.,
                if self.c.solved() { MINT } else { IVORY },
            ),
            (subtitle, 14., 130., [0.69, 0.80, 0.90]),
        ] {
            let k = px * u;
            let size = k * (w / p.width(&label, k).max(1.)).min(1.);
            p.text(x + 0.5 * w, y + at * u, size, &label, Center, of(color, 1.));
        }
        l.buttons(p, self, &mut a);
        a
    }
    fn overlay(&self, p: &mut Pen) -> Act {
        let [l, t, r, b] = p.safe;
        let u = p.u;
        let (w, h) = ((p.w - l - r).max(1.), (p.h - t - b).max(1.));
        let cx = l + 0.5 * w;
        let y = t + h * 0.5 - 143. * u;
        let width = (w - 26. * u).min(400. * u);
        let left = cx - width * 0.5;
        p.ui.glow(cx, y, 280. * u, of([0.05, 0.29, 0.5], 0.52));
        let mail = self.page == Page::Mail;
        let label = if !mail {
            "两程归零"
        } else if self.c.solved() {
            "寄回两段航线"
        } else if self.c.count() >= 3 {
            "寄出你的去程"
        } else {
            "邀请朋友出发"
        };
        p.spaced(cx, y + 30. * u, 20. * u, 0.1, label, Center, of(GOLD, 1.));
        let mut act = Act::None;
        if mail {
            let file = self.c.card();
            let code = file.to_code();
            let label = if self.c.solved() {
                "收到后可复走回程，核对偏角。"
            } else if self.c.count() >= 3 {
                "对方接着走，回程由对方来定。"
            } else {
                "只寄出起点，朋友可以自己选航线。"
            };
            p.text(cx, y + 64. * u, 14. * u, label, Center, of(IVORY, 0.97));
            let font = 15.5 * u;
            let size = (width / p.width(&code, font).max(1.)).min(1.) * font;
            p.text(cx, y + 108. * u, size, &code, Center, of(MINT, 1.));
            for (i, (key, name, op)) in [
                ("twin-copy", "复制码", Act::Copy),
                ("twin-link", "发链接", Act::Send),
                ("twin-file", "导文件", Act::File),
            ]
            .into_iter()
            .enumerate()
            {
                let v = (width - 16. * u) / 3.;
                if p.pill(
                    id(key),
                    left + (v + 8. * u) * i as f32,
                    y + 135. * u,
                    v,
                    42. * u,
                    name,
                    false,
                ) {
                    act = op;
                }
            }
            let note = self.notice.map_or("首页左上角「来信」可以打开。", |q| q.0);
            p.text(cx, y + 212. * u, 14. * u, note, Center, of(BLUE, 1.));
        } else {
            let rows = [
                "轻点蓝星走一步。长按、滑动能试航。",
                "先走两颗星，再点中心。两站会关闭。",
                "白点是针尖。再走三步，让偏角归零。",
                "卡住时点「找镜港」。箭头能指路。",
                "退出不改变星盘进度。可寄题给朋友。",
                "左右选星，回车确认。Z 撤回，G 提示。",
            ];
            for (i, s) in rows.iter().enumerate() {
                p.text(
                    cx,
                    y + (66. + i as f32 * 30.) * u,
                    14. * u,
                    s,
                    Center,
                    of(if i == 5 { BLUE } else { IVORY }, 1.),
                );
            }
        }
        if p.pill(
            id("twin-close"),
            cx - 92. * u,
            y + 238. * u,
            184. * u,
            42. * u,
            "回到星港",
            true,
        ) {
            act = Act::Back;
        }
        act
    }
}
