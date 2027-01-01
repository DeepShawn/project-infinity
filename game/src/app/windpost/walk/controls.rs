use super::{Act, Gallery, Move, label};
use crate::app::{
    pen::*,
    touch::{Key, id},
};
use inf_renderer::Align;
impl Gallery {
    pub(super) fn crossing_label(&self) -> &'static str {
        let c = self.player.at();
        if self.map.next(c, Move::Across).is_some() && !self.map.weave.forward_shaft(c) {
            "折返"
        } else {
            label(Move::Across)
        }
    }

    fn message(&self) -> String {
        if self.won() {
            return format!(
                "走出画信  ·  换层 {} 次  ·  最短 {} 步",
                self.player.crossed(),
                self.map.weave.maze.path.len() - 1
            );
        }
        if self.paused {
            return "已停步  ·  点右上角继续".into();
        }
        if self.player.blocked() {
            return "前方受阻，请重走".into();
        }
        if self.deny > 0. {
            return "这里没有通路，试试亮着的方向".into();
        }
        if let Some(d) = self.hint {
            return format!("下一步  ·  {}", label(d));
        }
        if let Some(d) = self.player.heading() {
            return if d == Move::Across {
                "转动第四维，穿过两层之间的井".into()
            } else {
                format!("向{}走", label(d))
            };
        }
        let at = self.player.at();
        let weave = &self.map.weave;
        if weave.forward_shaft(at) {
            return "站在双环上  ·  点「换层」穿过纸面".into();
        }
        match weave.crossings_left(at) {
            2 => "从白点走到双环，再换到青笔".into(),
            1 => "找另一处双环，回到金笔".into(),
            _ => "走向金笔右上角的菱形出口".into(),
        }
    }
    pub(super) fn controls(&self, p: &mut Pen) -> Act {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let wide = w > h * 1.15 && w >= 480.;
        let u = p.u.min(if wide {
            (w / 480.).min(h / 300.)
        } else {
            (w / 295.).min(h / 475.)
        });
        let x = l + w * 0.5;
        let edge = t + h;
        let (left, right) = (l + 26. * u, l + w - 26. * u);
        let top = t + 26. * u;
        let mut intent = Act::None;
        if p.orb(id("back"), left, top, 18. * u, Icon::Back, 0.)
            .clicked
            || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            return Act::Leave;
        }
        let done = self.won();
        if !done
            && (p
                .orb(
                    id("pause"),
                    right,
                    top,
                    18. * u,
                    if self.paused { Icon::Play } else { Icon::Pause },
                    0.,
                )
                .clicked
                || p.touch.struck(Key::Space))
        {
            return Act::Pause;
        }
        let gold = self.player.at()[2] == 0;
        let active = if gold { BRASS } else { BLUE };
        let title = format!("画中迷城  ·  {} 步", self.player.moves());
        let span = p.width(&title, 16. * u).min(w - 130. * u);
        p.ui.rect(
            x - span * 0.5 - 13. * u,
            top - 16. * u,
            span + 26. * u,
            32. * u,
            16. * u,
            of(INK, 0.74),
        );
        p.text(
            x,
            top + 5.5 * u,
            16. * u,
            &title,
            Align::Center,
            of(IVORY, 1.),
        );
        let side = if wide {
            (h - 109. * u).min(236. * u) * 0.5
        } else {
            (w * 0.39).min(115. * u)
        };
        let map_y = t + 68. * u;
        for n in 0..2 {
            let (xx, yy) = if wide {
                (l + 14. * u, map_y + n as f32 * (side + 30. * u))
            } else {
                (
                    x + (n as f32 - 1.) * side + (n as f32 - 0.5) * 20. * u,
                    map_y + 4. * u,
                )
            };
            self.sheet(p, n, xx, yy, side);
        }
        let last = done || self.player.blocked();
        let (mx, my, space) = if wide {
            (
                l + 0.5 * (w + side + 20. * u),
                t + 67. * u,
                w - side - 45. * u,
            )
        } else {
            (x, edge - 191. * u, w - 18. * u)
        };
        let msg = self.message();
        let em = (space / (msg.chars().count() as f32 + 1.)).min(14. * u);
        let ww = (p.width(&msg, em) + 24. * u).min(space);
        p.ui.rect(
            mx - ww * 0.5,
            my - 16. * u,
            ww,
            32. * u,
            15. * u,
            of(INK, 0.90),
        );
        p.text(
            mx,
            my + 5. * u,
            em,
            &msg,
            Align::Center,
            of(if self.deny > 0. { RED } else { IVORY }, 0.98),
        );
        let x0 = if wide { l + side + 32. * u } else { l };
        let x1 = l + w;
        let mid = (x0 + x1) * 0.5;
        if last {
            if done
                && (p.pill(
                    id("walk-shadow"),
                    mid - 89. * u,
                    edge - 132. * u,
                    178. * u,
                    45. * u,
                    "画中追影",
                    true,
                ) || p.touch.struck(Key::Space))
            {
                return Act::Chase;
            }
            if p.pill(
                id("walk-again"),
                mid - 129. * u,
                edge - 76. * u,
                120. * u,
                45. * u,
                "重走",
                false,
            ) || p.touch.struck(Key::R)
            {
                return Act::Again;
            }
            if p.pill(
                id("walk-return"),
                mid + 9. * u,
                edge - 76. * u,
                120. * u,
                45. * u,
                "回到画信",
                true,
            ) || p.touch.struck(Key::Enter)
            {
                return Act::Leave;
            }
            return intent;
        }
        if self.paused {
            if p.pill(
                id("walk-go"),
                mid - 72. * u,
                edge - 76. * u,
                144. * u,
                45. * u,
                "继续",
                true,
            ) {
                return Act::Pause;
            }
            return intent;
        }
        let pad = mid + ((x1 - x0) * 0.5 - 92. * u).min(170. * u);
        let cy = edge - 89. * u;
        let tools = mid - ((x1 - x0) * 0.5 - 55. * u).min(175. * u);
        if self.idle()
            && (p.pill(
                id("walk-help"),
                tools - 42. * u,
                cy - 55. * u,
                84. * u,
                45. * u,
                if self.hint.is_none() {
                    "提示"
                } else {
                    "收起"
                },
                self.hint.is_some(),
            ) || p.touch.struck(Key::H))
        {
            return Act::Hint;
        }
        if p.pill(
            id("walk-again"),
            tools - 42. * u,
            cy + 9. * u,
            84. * u,
            45. * u,
            "重走",
            false,
        ) || p.touch.struck(Key::R)
        {
            return Act::Again;
        }
        let drag = if wide {
            p.press(
                id("walk-look"),
                x0,
                t + 88. * u,
                x1 - x0,
                (h - 258. * u).max(38. * u),
            )
        } else {
            p.press(
                id("walk-look"),
                l,
                map_y + side + 14. * u,
                w,
                h - 304. * u - side,
            )
        };
        if drag.down && self.idle() {
            intent = Act::Look(drag.by);
        }
        let choices = [
            (Move::North, "walk-n", 0., -1., Key::Up, Key::W),
            (Move::East, "walk-e", 1., 0., Key::Right, Key::D),
            (Move::South, "walk-s", 0., 1., Key::Down, Key::S),
            (Move::West, "walk-w", -1., 0., Key::Left, Key::A),
            (Move::Across, "walk-cross", 0., 0., Key::E, Key::Enter),
        ];
        for (dir, key, dx, dy, a, b) in choices {
            let x = pad + 54. * u * dx;
            let y = cy + 54. * u * dy;
            let open = self.map.next(self.player.at(), dir).is_some();
            let chosen = self.hint == Some(dir) || self.player.heading() == Some(dir);
            let lit = (self.idle() && open) || chosen;
            let press = p.press(id(key), x - 25. * u, y - 25. * u, 50. * u, 50. * u);
            let color = if chosen {
                IVORY
            } else if dir == Move::Across {
                if gold { BLUE } else { BRASS }
            } else {
                active
            };
            p.ui.disc(
                x,
                y,
                23. * u,
                of(
                    if chosen { active } else { INK },
                    if lit { 0.91 } else { 0.65 },
                ),
            );
            p.ui.ring(
                x,
                y,
                23. * u,
                if chosen || press.down {
                    2.4 * u
                } else {
                    1.2 * u
                },
                of(color, if lit { 1. } else { 0.2 }),
            );
            if open && dir == Move::Across {
                p.ui.ring(x, y, 19. * u, 1. * u, of(color, 0.7));
            }
            let px = if dir == Move::Across {
                13. * u
            } else {
                16. * u
            };
            p.text(
                x,
                y + px * 0.36,
                px,
                if dir == Move::Across {
                    self.crossing_label()
                } else {
                    label(dir)
                },
                Align::Center,
                of(
                    if chosen { INK } else { color },
                    if lit { 1. } else { 0.45 },
                ),
            );
            if self.idle() && (press.clicked || p.touch.struck(a) || p.touch.struck(b)) {
                intent = Act::Step(dir)
            }
        }
        intent
    }
}
