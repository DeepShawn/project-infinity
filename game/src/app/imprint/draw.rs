//! A three-depth comparator. Only the dials change the solid. Dragging
//! the illuminated glass turns the observer, including both sets of edges.
use super::{
    Act, Desk, Mode, Panel,
    crystal::{HONEY, JADE, View},
};
use crate::{
    app::{
        pen::*,
        touch::{id, nth},
    },
    facets::{LIMIT, TOLERANCE, TURN, workshop::NAMES},
};
use inf_renderer::Align::{Center, Left, Right};

struct Band {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Band {
    fn cx(&self) -> f32 {
        self.x + 0.5 * self.w
    }
}
impl Desk {
    pub(super) fn draw(&mut self, p: &mut Pen) -> Act {
        let [l, t, r, b] = p.safe;
        let w = p.w - l - r;
        let h = p.h - t - b;
        let u = p.u.min(h / 344.).min(w / 315.);
        let side = w > h * 1.05 || (h < 507. * u && w > 535. * u);
        let mx = l + w * 0.5;
        let top = t + 34. * u;
        p.ui.grad(
            0.,
            0.,
            p.w,
            p.h,
            0.,
            of([0.027, 0.065, 0.11], 1.),
            of([0.024, 0.028, 0.05], 1.),
        );
        let mut a = Act::None;
        let span = (w - 24. * u).min(if side { 922. } else { 496. } * u);
        if p.orb(
            id("back"),
            mx - span * 0.5 + 21. * u,
            top,
            20. * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            a = Act::Back
        }
        if p.sign(
            id("cast-help"),
            mx + span * 0.5 - 21. * u,
            top,
            20. * u,
            "?",
            0.,
        )
        .clicked
        {
            a = Act::Help
        }
        let stage = self.album.stage();
        let heading = match self.mode {
            Mode::Exercise => format!("0{}   {}", stage + 1, NAMES[stage]),
            Mode::Design => "刻一枚新印".into(),
            Mode::Guest(_) => "来信里的晶体".into(),
        };
        p.spaced(
            mx,
            top + 1. * u,
            19. * u,
            0.09,
            &heading,
            Center,
            of(IVORY, 1.),
        );
        let sub = if self.mode == Mode::Exercise {
            format!(
                "{}    ·    已收印 {} / 4",
                self.board.body.kind.name(),
                self.album.count()
            )
        } else {
            format!("四维拓印    ·    {}", self.board.body.kind.name())
        };
        p.text(mx, top + 21. * u, 12.8 * u, &sub, Center, of(JADE, 0.82));
        let y = t + 64. * u;
        let room = h - 74. * u;
        let dial_h = (if side { room } else { room * 0.49 }).clamp(249. * u, 318. * u);
        let pad = if side {
            let width = (0.48 * span).min(416. * u);
            Band {
                x: mx + span * 0.5 - width,
                y: y + (room - dial_h) * 0.5,
                w: width,
                h: dial_h,
            }
        } else {
            Band {
                x: mx - span * 0.5,
                y: y + room - dial_h,
                w: span,
                h: dial_h,
            }
        };
        let pane = if side {
            Band {
                x: mx - span * 0.5,
                y,
                w: span - pad.w - 14. * u,
                h: room,
            }
        } else {
            Band {
                x: pad.x,
                y,
                w: span,
                h: room - pad.h,
            }
        };
        self.observe(p, &pane, u, &mut a);
        self.controls(p, &pad, u, &mut a);
        if self.panel != Panel::Desk {
            a = self.paper(p, mx, t + h * 0.5, u);
        }
        a
    }
    fn observe(&mut self, p: &mut Pen, pane: &Band, u: f32, action: &mut Act) {
        let cx = pane.cx();
        let strip = pane.y + pane.h - 49. * u;
        let field = (strip - pane.y).max(0.);
        let q = p.press(id("cast-view"), pane.x, pane.y, pane.w, field);
        if (q.down || q.clicked) && self.panel == Panel::Desk {
            self.yaw = (self.yaw + q.by[0] * 0.014 / u).rem_euclid(std::f32::consts::TAU);
            self.pitch = (self.pitch + q.by[1] * 0.014 / u).clamp(-1.55, 1.55);
        }
        let v = View::new(
            cx,
            pane.y + field * 0.5,
            (field * 0.44).min(pane.w * 0.425),
            self.yaw,
            self.pitch,
        );
        v.instrument(p, self.flare);
        let b = &self.board;
        let i = self.focus;
        let hit = b.gaps.map(|g| g[i]);
        let same = hit.is_some_and(|d| d.distance <= TOLERANCE);
        for front in [false, true] {
            v.solid(p, &b.piece.0[i], front, same);
            if let Some(cast) = &b.mould
                && !same
            {
                v.ghost(p, &cast.0[i], front);
            }
        }
        if let Some(h) = hit {
            v.witness(p, h)
        }
        let size = pane.w / 3.;
        for (idx, name) in ["近层", "中层", "远层"].iter().enumerate() {
            let x = pane.x + idx as f32 * size;
            let now = i == idx;
            let color = if now { IVORY } else { mix(IVORY, INK, 0.30) };
            let ok = b.gaps.is_some_and(|g| g[idx].distance <= TOLERANCE);
            if p.press(nth(id("cast-layer"), idx), x, strip, size, 45. * u)
                .clicked
            {
                *action = Act::Layer(idx)
            }
            let mx = x + size * 0.5;
            let y = strip + 22. * u;
            if now {
                p.ui.rect(
                    x + 3. * u,
                    strip + 4. * u,
                    size - 6. * u,
                    36. * u,
                    7. * u,
                    of(JADE, 0.09),
                );
                p.ui.line(
                    x + size * 0.26,
                    y + 18. * u,
                    x + size * 0.74,
                    y + 18. * u,
                    1.8 * u,
                    of(JADE, 0.86),
                );
            }
            p.text(
                mx - 10. * u,
                y + 5. * u,
                15. * u,
                name,
                Center,
                of(color, 1.),
            );
            if ok {
                p.icon(Icon::Check, mx + 20. * u, y, 6.8 * u, of(JADE, 1.));
            } else if let Some(g) = b.gaps {
                let gap = g[idx].distance as f32;
                p.ui.ring(mx + 20. * u, y, 6. * u, 1.4 * u, of(HONEY, 0.33));
                p.ui.arc(
                    mx + 20. * u,
                    y,
                    6. * u,
                    1.9 * u,
                    -1.57,
                    -1.57 + (gap * 10.).clamp(0.45, 6.26),
                    of(HONEY, 0.92),
                );
            } else {
                p.text(
                    mx + 20. * u,
                    y + 4.8 * u,
                    13. * u,
                    &b.piece.0[idx].faces.len().to_string(),
                    Center,
                    of(JADE, 0.95),
                );
            }
        }
    }

    fn controls(&self, p: &mut Pen, pad: &Band, u: f32, action: &mut Act) {
        let b = &self.board;
        let (x, mx, w, y) = (pad.x, pad.cx(), pad.w, pad.y);
        let i = self.focus;
        let ok = b.exact();
        let hint = if self.notice.1 > 0. && self.panel == Panel::Desk {
            self.notice.0.clone()
        } else if let Some(g) = b.gaps {
            let q = g[i];
            if ok {
                "三层吻合   ·   可以收印".into()
            } else if q.distance <= TOLERANCE {
                "此层已合   ·   请再看两侧".into()
            } else {
                format!(
                    "{} {:.4}    ·    金线是印模",
                    if q.missing { "缺口" } else { "凸出" },
                    q.distance
                )
            }
        } else {
            format!("本层 {} 个面   ·   拨动转轴刻印", b.piece.0[i].faces.len())
        };
        p.text(
            mx,
            y + 18. * u,
            14. * u,
            &hint,
            Center,
            of(if ok { JADE } else { HONEY }, 0.99),
        );
        let row = (pad.h - 128. * u) / 3.;
        let radius = (row * 0.355).min(20. * u);
        let steps = (w - 176. * u) / 6.;
        for (idx, axis) in ["XW", "YW", "ZW"].iter().enumerate() {
            let level = b.pose[idx];
            let cy = y + 26. * u + row * (idx as f32 + 0.5);
            let active = idx < b.dials;
            let ink = if active {
                of(IVORY, 0.95)
            } else {
                of(IVORY, 0.33)
            };
            p.spaced(x + 6. * u, cy + 4. * u, 13. * u, 0.1, axis, Left, ink);
            let label = if active {
                format!("{}°", level as i32 * TURN)
            } else {
                "固定".into()
            };
            p.text(x + w - 5. * u, cy + 5. * u, 15. * u, &label, Right, ink);
            if !active {
                p.ui.line(
                    x + 56. * u,
                    cy,
                    x + w - 56. * u,
                    cy,
                    0.8 * u,
                    of(IVORY, 0.12),
                );
                continue;
            }
            let lx = mx - 3. * steps;
            let rx = mx + 3. * steps;
            let q = p.press(
                nth(id("cast-turn"), idx),
                lx - 9. * u,
                cy - row * 0.49,
                6. * steps + 18. * u,
                0.98 * row,
            );
            if q.down || q.clicked {
                let next = ((q.at[0] - mx) / steps).round().clamp(-3., 3.) as i8;
                if next != level {
                    *action = Act::Turn(idx, next)
                }
            }
            p.ui.line(lx, cy, rx, cy, 1. * u, of(JADE, 0.23));
            let pos = mx + level as f32 * steps;
            if level != 0 {
                p.ui.line(mx, cy, pos, cy, 1.5 * u, of(JADE, 0.85));
            }
            for tick in -LIMIT..=LIMIT {
                let tx = mx + tick as f32 * steps;
                let length = if tick == 0 { 6. } else { 3. };
                p.ui.line(
                    tx,
                    cy - length * u,
                    tx,
                    cy + length * u,
                    1.4 * u,
                    of(JADE, 0.62),
                );
            }
            p.ui.glow(pos, cy, 17. * u, of(JADE, 0.26));
            p.ui.disc(pos, cy, 5.5 * u, of(JADE, 1.));
            p.ui.ring(
                pos,
                cy,
                (if q.down { 10. } else { 8. }) * u,
                1. * u,
                of(JADE, 0.60),
            );
            for (key, change, icon) in [("cast-down", -1, Icon::Minus), ("cast-up", 1, Icon::Plus)]
            {
                let xx = if change < 0 {
                    x + 54. * u
                } else {
                    x + w - 54. * u
                };
                let next = level + change;
                if next.abs() <= LIMIT {
                    if p.orb(nth(id(key), idx), xx, cy, radius, icon, 0.).clicked {
                        *action = Act::Turn(idx, next)
                    }
                } else {
                    p.icon(icon, xx, cy, radius * 0.44, of(IVORY, 0.21))
                }
            }
        }
        let base = y + pad.h - 95. * u;
        let gap = 8. * u;
        let cw = if self.mode == Mode::Exercise {
            (w - 2. * gap) / 3.
        } else {
            (w - gap) / 2.
        };
        if p.pill(id("cast-reset"), x, base, cw, 39. * u, "复位", false) {
            *action = Act::Reset
        }
        if self.mode == Mode::Design {
            if p.pill(
                id("cast-next"),
                x + cw + gap,
                base,
                cw,
                39. * u,
                "换晶体",
                false,
            ) {
                *action = Act::Next
            }
        } else {
            if p.pill(
                id("cast-hint"),
                x + cw + gap,
                base,
                cw,
                39. * u,
                "提示",
                false,
            ) {
                *action = Act::Tip
            }
            if self.mode == Mode::Exercise
                && p.pill(
                    id("cast-next"),
                    x + w - cw,
                    base,
                    cw,
                    39. * u,
                    "换题",
                    false,
                )
            {
                *action = Act::Next
            }
        }
        let y = base + 49. * u;
        let lead = if self.mode == Mode::Exercise {
            let wid = w * 0.35;
            if p.pill(id("cast-design"), x, y, wid, 43. * u, "我来出题", false) {
                *action = Act::Design
            }
            wid + gap
        } else {
            0.
        };
        let label = if self.mode == Mode::Design {
            "留下三层拓印"
        } else if ok {
            "收下这枚印"
        } else {
            "核对三层"
        };
        if p.pill(
            id("cast-check"),
            x + lead,
            y,
            w - lead,
            43. * u,
            label,
            true,
        ) {
            *action = Act::Check
        }
    }

    fn paper(&self, p: &mut Pen, mx: f32, cy: f32, u: f32) -> Act {
        p.dim(id("cast-shade"), 0.83);
        let [l, _, r, _] = p.safe;
        let width = (p.w - l - r - 24. * u).min(376. * u);
        let x = mx - width * 0.5;
        let y = cy - 154. * u;
        let mut a = Act::None;
        p.panel(x, y, width, 308. * u);
        let title = match self.panel {
            Panel::Help => "把四维晶体压进印模",
            Panel::Success => "三层重合",
            Panel::Export => "把印模寄出去",
            Panel::Desk => return a,
        };
        p.spaced(mx, y + 42. * u, 19. * u, 0.10, title, Center, of(HONEY, 1.));
        match self.panel {
            Panel::Help => {
                let lines = [
                    ("01", "拖晶体，换视角。金线是目标，亮点标出越界的角。"),
                    ("02", "拨动 XW、YW、ZW，晶体会转入第四维。每格转 15 度。"),
                    (
                        "03",
                        "切换近、中、远三层。三处都吻合就能收印，也可以自己出题。",
                    ),
                ];
                for (i, (num, s)) in lines.into_iter().enumerate() {
                    let py = y + (81. + i as f32 * 55.) * u;
                    p.text(x + 19. * u, py, 13. * u, num, Left, of(JADE, 0.88));
                    p.para(
                        x + 49. * u,
                        py,
                        width - 69. * u,
                        14. * u,
                        1.42,
                        s,
                        Left,
                        of(IVORY, 0.94),
                    );
                }
            }
            Panel::Export => {
                let msg = if self.notice.1 > 0. {
                    &self.notice.0
                } else {
                    "题码只含晶体种类和印模采样，角度留给对方去找。"
                };
                p.para(
                    mx,
                    y + 78. * u,
                    width - 42. * u,
                    14.5 * u,
                    1.5,
                    msg,
                    Center,
                    of(IVORY, 0.95),
                );
                let wide = width - 42. * u;
                if p.pill(
                    id("cast-share"),
                    x + 21. * u,
                    y + 136. * u,
                    wide,
                    42. * u,
                    "分享链接",
                    true,
                ) {
                    a = Act::Share
                }
                let half = (wide - 9. * u) * 0.5;
                if p.pill(
                    id("cast-copy"),
                    x + 21. * u,
                    y + 190. * u,
                    half,
                    42. * u,
                    "复制题码",
                    false,
                ) {
                    a = Act::Copy
                }
                if p.pill(
                    id("cast-file"),
                    mx + 4.5 * u,
                    y + 190. * u,
                    half,
                    42. * u,
                    "导出文件",
                    false,
                ) {
                    a = Act::File
                }
            }
            Panel::Success => {
                let guest = matches!(self.mode, Mode::Guest(_));
                if guest {
                    p.para(
                        mx,
                        y + 91. * u,
                        width - 46. * u,
                        15. * u,
                        1.5,
                        "你从三个截面找回了这块晶体。来信和自己的印册分别保存。",
                        Center,
                        of(IVORY, 0.94),
                    );
                } else {
                    for i in 0..4 {
                        let xx = mx + (i as f32 - 1.5) * 54. * u;
                        let accepted = self.album.accepted(i);
                        p.ui.ring(
                            xx,
                            y + 93. * u,
                            18. * u,
                            1.1 * u,
                            of(if accepted { JADE } else { IVORY }, 0.55),
                        );
                        if accepted {
                            p.icon(Icon::Check, xx, y + 93. * u, 9. * u, of(JADE, 1.));
                        } else {
                            p.text(
                                xx,
                                y + 98. * u,
                                14. * u,
                                &(1 + i).to_string(),
                                Center,
                                of(IVORY, 0.56),
                            );
                        }
                    }
                    let s = if self.album.count() == 4 {
                        "四枚印已集齐。试试留题给远方的朋友。"
                    } else {
                        "同一具四维晶体，三个截面都能彼此容纳。"
                    };
                    p.para(
                        mx,
                        y + 140. * u,
                        width - 46. * u,
                        14.5 * u,
                        1.43,
                        s,
                        Center,
                        of(IVORY, 0.94),
                    );
                }
                let w = if guest {
                    width * 0.5 - 28.5 * u
                } else {
                    width - 48. * u
                };
                if guest
                    && p.pill(
                        id("cast-forward"),
                        x + 24. * u,
                        y + 189. * u,
                        w,
                        43. * u,
                        "转寄印模",
                        false,
                    )
                {
                    a = Act::Forward
                }
                if p.pill(
                    id("cast-next"),
                    x + width - 24. * u - w,
                    y + 189. * u,
                    w,
                    43. * u,
                    if guest {
                        "离开来信"
                    } else if self.station && self.album.stage() == 0 {
                        "回到星路"
                    } else {
                        "下一题"
                    },
                    true,
                ) {
                    a = Act::Next
                }
            }
            Panel::Desk => {}
        }
        if p.pill(
            id("cast-close"),
            x + 24. * u,
            y + 245. * u,
            width - 48. * u,
            42. * u,
            if self.panel == Panel::Help {
                "开始试印"
            } else {
                "返回查看"
            },
            false,
        ) {
            a = Act::Back
        }
        a
    }
}
