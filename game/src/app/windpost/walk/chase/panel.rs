use super::*;

impl Layout {
    pub(super) fn new(p: &Pen) -> Self {
        let [l, top, r, b] = p.safe;
        Self::fit(l, top, (p.w - l - r).max(1.), (p.h - top - b).max(1.), p.u)
    }
    fn fit(l: f32, top: f32, w: f32, h: f32, scale: f32) -> Self {
        let bottom = top + h;
        let centre = l + w * 0.5;
        // Only move the buttons to the right if both four-column
        // streets still allow taps of at least 32 logical pixels.
        let compact = w > 1.24 * h && h < 505. * scale && w >= 530. * scale;
        let u = scale
            .min(w / 320.)
            .min(if compact { h / 310. } else { h / 416. });
        let foot = bottom - 56. * u;
        let (plates, side, row, rail, controls) = if compact {
            let strip = (w * 0.30).min(212. * u);
            let left = w - strip;
            let x = l + left * 0.5;
            let side = ((left - 54. * u) * 0.5).min(h - 136. * u).max(u);
            let y = top + (h + 32. * u - side) * 0.5;
            let plates = [[x - side - 13. * u, y], [x + 13. * u, y]];
            (
                plates,
                side,
                true,
                [x, bottom - 24. * u, left - 50. * u],
                [l + left + strip * 0.5, foot, strip - 22. * u],
            )
        } else {
            let side_by_side = ((w - 62. * u) * 0.5).min(h - 246. * u);
            let stacked = ((h - 264. * u) * 0.5).min(w - 84. * u);
            let row = side_by_side > stacked;
            let side = if row { side_by_side } else { stacked }
                .min(340. * u)
                .max(u);
            let centre_y = top + (h - 58. * u) * 0.5;
            let plates = if row {
                [
                    [centre - side - 14. * u, centre_y - side * 0.5 + 7. * u],
                    [centre + 14. * u, centre_y - side * 0.5 + 7. * u],
                ]
            } else {
                [
                    [centre - side * 0.5, centre_y - side - 14. * u],
                    [centre - side * 0.5, centre_y + 14. * u],
                ]
            };
            (
                plates,
                side,
                row,
                [centre, bottom - 85. * u, (w - 66. * u).min(472. * u)],
                [centre, foot, (w - 24. * u).min(470. * u)],
            )
        };
        Self {
            plates,
            side,
            row,
            compact,
            u,
            centre,
            top,
            bottom,
            rail,
            controls,
        }
    }
    pub(super) fn point(&self, i: u8) -> [f32; 2] {
        let [x, y] = self.plates[(i / 16) as usize];
        let s = self.side * 0.25;
        [
            x + (0.5 + (i % 4) as f32) * s,
            y + (3.5 - ((i / 4) % 4) as f32) * s,
        ]
    }
}

impl Pursuit {
    fn status(&self) -> String {
        let g = &self.game;
        if self.mail.reading {
            return if g.next().is_none() {
                "两束光都接住了  ·  拖动拍线再看".into()
            } else if g.live().get(g.beat() + 1) == Some(&g.here()) {
                "下一拍原地等  ·  点接手改走自己的路".into()
            } else {
                "白点是朋友的路  ·  拖拍线或点下一拍".into()
            };
        }
        let Some(star) = g.next() else {
            if self.mail.friend(g.beat()).is_some() {
                return format!("一起接光  ·  共有 {} 拍走法不同", self.mail.apart(g));
            }
            return "隔纸相逢  ·  两束光都接住了".into();
        };
        if !g.possible() {
            return if g.can_step() {
                "来不及了  ·  退回还赶得上的一拍"
            } else {
                "错过了光  ·  点「回到岔路」再试"
            }
            .into();
        }
        if self.deny > 0. {
            return "走不过去  ·  点白点旁的亮圈".into();
        }
        if self.marked
            && let Some(to) = g.hint()
        {
            if to == g.here() {
                return "在星上等一拍，让影子追上来".into();
            }
            if to ^ g.here() == 16 {
                return "点另一张纸上的亮圈，穿井换层".into();
            }
            return "沿白线，点亮起的那一格".into();
        }
        if self.mail.friend(g.beat()).is_some_and(|i| i != g.here()) {
            return format!("菱形是朋友  ·  还剩 {} 拍接光", star.beat - g.beat());
        }
        if g.here() == star.tile {
            return format!("已到星上  ·  再等 {} 拍", star.beat - g.beat());
        }
        if g.links(g.here()) & (1 << (g.here() ^ 16)) != 0 && g.here() / 16 != star.tile / 16 {
            return "点另一张纸的双环换层".into();
        }
        if g.beat() == 0 && g.echo().omitted() > 0 {
            return format!("长路已收起 {} 步折返", g.echo().omitted());
        }
        let color = if star.tile < 16 { "金" } else { "青" };
        if g.beat() == 0 {
            return format!("点亮圈走一步  ·  第 {} 拍站上金星", star.beat);
        }
        format!(
            "第 {} 拍站上{}星  ·  还剩 {} 拍",
            star.beat,
            color,
            star.beat - g.beat()
        )
    }
    fn header(&self, p: &mut Pen, k: Layout) -> Act {
        let u = k.u;
        let mid = k.centre;
        let y = k.top + 25. * u;
        let [l, _, r, _] = p.safe;
        let g = &self.game;
        if p.orb(id("back"), l + 25. * u, y, 18. * u, Icon::Back, 0.)
            .clicked
            || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            return Act::Back;
        }
        if p.orb(
            id("shadow-reset"),
            p.w - r - 25. * u,
            y,
            18. * u,
            Icon::Reset,
            0.,
        )
        .clicked
            || p.touch.struck(Key::R)
        {
            return Act::Reset;
        }
        let right = p.w - r - 120. * u;
        if p.pill(
            id("shadow-post"),
            right,
            y - 20. * u,
            68. * u,
            40. * u,
            "寄影",
            false,
        ) || p.touch.struck(Key::F)
        {
            return Act::Post;
        }
        let title = format!(
            "{}  ·  {} / {} 拍",
            self.mail.title(),
            g.beat(),
            g.stars()[1].beat
        );
        let left = l + 51. * u;
        let size = 17. * u * ((right - left - 8. * u) / p.width(&title, 17. * u).max(1.)).min(1.);
        let align = mid.min(right - 4. * u - p.width(&title, size) * 0.5);
        p.text(
            align,
            y + 0.36 * size,
            size,
            &title,
            Align::Center,
            of(IVORY, 1.),
        );
        let legend = if k.compact {
            [k.controls[0], k.top + 61. * u]
        } else {
            [mid, y + 33. * u]
        };
        let [x, y] = legend;
        let step = if k.compact { 39. } else { 55. } * u;
        let white = if self.mail.reading {
            "白点 · 友"
        } else {
            "白点 · 你"
        };
        for (i, (name, c)) in [(white, IVORY), ("红环 · 影", CORAL)]
            .into_iter()
            .enumerate()
        {
            let at = x + if i == 0 { -step } else { step };
            if i == 0 {
                p.ui.disc(at - 30. * u, y, 4. * u, of(c, 1.))
            } else {
                p.ui.ring(at - 30. * u, y, 5. * u, 1.8 * u, of(c, 1.))
            }
            p.text(
                at + 9. * u,
                y + 4.5 * u,
                12.8 * u,
                name,
                Align::Center,
                of(c, 0.96),
            );
        }
        Act::Idle
    }
    fn rail(&self, p: &mut Pen, k: Layout) -> Act {
        let [mid, y, w] = k.rail;
        let u = k.u;
        let game = &self.game;
        let unit = w / game.stars()[1].beat as f32;
        let x = mid - w * 0.5;
        let edge = |t: usize| x + t as f32 * unit;
        p.ui.line(x, y, x + w, y, 1.25 * u, of(IVORY, 0.28));
        p.ui.line(x, y, edge(game.live().len() - 1), y, 2. * u, of(AQUA, 0.56));
        for t in 0..=game.stars()[1].beat {
            if t <= game.beat() && self.mail.friend(t).is_some_and(|a| a != game.live()[t]) {
                self.gem(p, edge(t), y - 14.5 * u, (3.25 * u).min(0.4 * unit));
            }
            p.ui.disc(
                edge(t),
                y,
                if t <= game.beat() { 2.6 * u } else { 1.8 * u },
                of(IVORY, if t <= game.beat() { 0.9 } else { 0.42 }),
            );
        }
        for (i, m) in game.stars().iter().enumerate() {
            let c = [GOLD, AQUA][i];
            let px = edge(m.beat);
            p.ui.disc(px, y, 7. * u, of(NIGHT, 1.));
            self.star(
                p,
                [px, y],
                7. * u,
                c,
                if game.caught() > i { 1. } else { 0.81 },
            );
        }
        let here = edge(game.beat());
        p.ui.ring(
            here,
            y,
            10. * u,
            1.7 * u,
            of(if game.possible() { IVORY } else { CORAL }, 1.),
        );
        p.ui.glow(here, y, 20. * u, of(AQUA, 0.16));
        let pressed = p.press(
            id("shadow-clock"),
            x - 12. * u,
            y - 21. * u,
            w + 24. * u,
            42. * u,
        );
        if pressed.down || pressed.clicked {
            let t = (((pressed.at[0] - x) / unit).round() as usize).min(game.live().len() - 1);
            if t != game.beat() {
                return Act::Seek(t);
            }
        }
        Act::Idle
    }
    fn footer(&self, p: &mut Pen, k: Layout) -> Act {
        let [mid, y, w] = k.controls;
        let u = k.u;
        let g = &self.game;
        let rescue = !g.possible();
        let done = g.next().is_none();
        let tint = if rescue {
            CORAL
        } else if g.caught() == 0 {
            GOLD
        } else {
            AQUA
        };
        let message = self.status();
        if k.compact {
            // Keep instructions between the legend and the first
            // button. Wrap on phrases so no final character sits alone.
            let center = (k.top + 81. * u + y - 100. * u) * 0.5;
            let lines = message
                .split_once("  ·  ")
                .or_else(|| message.split_once('，'));
            let line = |p: &mut Pen, s: &str, baseline| {
                let em = (16. * u).min(w / (s.chars().count() as f32 + 0.75));
                p.text(mid, baseline, em, s, Align::Center, of(tint, 1.));
            };
            if let Some((a, b)) = lines {
                line(p, a, center - 7. * u);
                line(p, b, center + 18. * u);
            } else {
                line(p, &message, center + 6. * u);
            }
        } else {
            let px = (15. * u).min(w / (message.chars().count() as f32 + 1.));
            p.text(
                mid,
                k.bottom - 114. * u,
                px,
                &message,
                Align::Center,
                of(tint, 1.),
            );
        }
        let tip = if rescue {
            "回到岔路"
        } else if self.marked {
            "收提示"
        } else {
            "提示"
        };
        let options = if self.mail.reading {
            [
                ("reply-prev", "上一拍", Act::Rewind, Key::Z, false),
                (
                    "reply-next",
                    if done { "重看" } else { "下一拍" },
                    Act::Seek(if done { 0 } else { g.beat() + 1 }),
                    Key::Space,
                    true,
                ),
                (
                    "reply-take",
                    if done { "我来追" } else { "接手" },
                    Act::Take,
                    Key::H,
                    false,
                ),
            ]
        } else {
            [
                ("shadow-undo", "退一拍", Act::Rewind, Key::Z, false),
                (
                    "shadow-wait",
                    if !done {
                        "等一拍"
                    } else if self.mail.incoming {
                        "返回"
                    } else {
                        "回到画中"
                    },
                    if done { Act::Back } else { Act::Step(g.here()) },
                    Key::Space,
                    done || !rescue,
                ),
                (
                    "shadow-help",
                    if done { "再追一次" } else { tip },
                    if done { Act::Take } else { Act::Hint },
                    Key::H,
                    rescue || self.marked,
                ),
            ]
        };
        for (i, (key, text, action, shortcut, lit)) in options.into_iter().enumerate() {
            let (x, at, bw) = if k.compact {
                (mid - w * 0.5, y - 50. * u * (2 - i) as f32, w)
            } else {
                let slot = (w + 8. * u) / 3.;
                (mid - 0.5 * w + slot * i as f32, y, slot - 8. * u)
            };
            if p.pill(id(key), x, at, bw, 44. * u, text, lit) || p.touch.struck(shortcut) {
                return action;
            }
        }
        Act::Idle
    }
    pub(super) fn paint(&self, p: &mut Pen) -> Act {
        let k = Layout::new(p);
        self.paper(p, k);
        let navigation = self.header(p, k);
        let movement = self.boards(p, k);
        let scrub = self.rail(p, k);
        let bottom = self.footer(p, k);
        for act in [navigation, bottom, scrub, movement] {
            if act != Act::Idle {
                return act;
            }
        }
        Act::Idle
    }
}

#[test]
fn touch_sheets_fit_short_tall_square_and_notched_screens() {
    // Include the square layouts between orientation changes. Both
    // grids are interactive, including the inactive paper's well.
    for width in (320..=1366).step_by(9) {
        for height in (320..=1366).step_by(11) {
            for (l, t, dx, dy) in [(0., 0., 0., 0.), (44., 16., 60., 40.), (0., 48., 0., 82.)] {
                let w = width as f32;
                let h = height as f32;
                let scale = ((w + dx).min(h + dy) / 390.).clamp(0.82, 1.45);
                let k = Layout::fit(l, t, w, h, scale);
                let [mx, by, bw] = k.controls;
                let [rx, ry, rw] = k.rail;
                let u = k.u;
                assert!(k.side >= 4. * 32., "{width}x{height} side {}", k.side);
                assert!(mx - bw / 2. >= l && mx + bw / 2. <= l + w);
                assert!(by + 44. * u <= t + h);
                assert!(rx - rw / 2. - 12. * u >= l && rx + rw / 2. + 12. * u <= l + w);
                let rail_half = (21. * u).max(20. * scale.min(1.1));
                for [x, y] in k.plates {
                    assert!(x >= l && x + k.side <= l + w && y > t + 48. * u);
                    assert!(y + k.side <= ry - rail_half);
                    if k.compact {
                        assert!(x + k.side < mx - bw / 2.);
                    }
                }
                if k.compact {
                    assert!(rx + rw / 2. + 12. * u < mx - bw / 2.);
                    assert!(t + 81. * u + 60. * u < by - 100. * u);
                } else {
                    assert!(ry + rail_half <= by);
                    assert!(k.plates[1][1] + k.side + 30. * u <= t + h - 114. * u);
                }
            }
        }
    }
}
