use super::{Act, Harbour, Rescue};
mod rescue;
use crate::{
    app::{
        pen::*,
        ripple::paint,
        touch::{id, nth},
    },
    ripple::{H, N, W, cell, pairs},
    undertow::{EARS, GRID, NAMES, site},
};
use inf_physics::membrane::mirror::SAMPLES;
use inf_renderer::Align::Center;
const DEEP: [f32; 3] = [0.012, 0.034, 0.066];
const SKY: [f32; 3] = [0.46, 0.83, 1.];
const WIN: [f32; 3] = [0.48, 0.96, 0.82];
const SAND: [f32; 3] = [1., 0.73, 0.41];

#[derive(Copy, Clone)]
struct Box2 {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Box2 {
    fn label(self, p: &mut Pen, y: f32, px: f32, s: &str, c: [f32; 3]) {
        let w = p.width(s, px);
        let sz = px * (self.w / w.max(1.)).min(1.);
        p.text(
            self.x + self.w * 0.5,
            y + sz * 0.35,
            sz,
            s,
            Center,
            of(c, 1.),
        );
    }
}
impl Harbour {
    pub(super) fn draw(&self, p: &mut Pen) -> Act {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let wide = w > h * 1.08 && w >= 488.;
        let u =
            p.u.min(w / 297.)
                .min(h / if wide { 310. } else { 458. })
                .max(0.1);
        let side = if wide {
            (w * 0.44).clamp(235. * u, 391. * u)
        } else {
            (w - 26. * u).min(514. * u)
        };
        let mut a = Act::None;
        let y = t + 25. * u;
        p.ui.rect(0., 0., p.w, p.h, 0., of(DEEP, 1.));
        p.ui.glow(l + 0.39 * w, t, w * 0.74, of([0.05, 0.25, 0.38], 0.36));
        if p.orb(id("return-back"), l + 27. * u, y, 18. * u, Icon::Back, 0.)
            .clicked
        {
            a = Act::Back
        }
        if p.orb(
            id("return-help"),
            l + w - 27. * u,
            y,
            18. * u,
            if self.help { Icon::Close } else { Icon::List },
            0.,
        )
        .clicked
        {
            a = Act::Help
        }
        let top = Box2 {
            x: l + 50. * u,
            y: t,
            w: w - 100. * u,
            h: 50. * u,
        };
        top.label(
            p,
            y,
            18. * u,
            &self.rescue.map_or_else(
                || format!("逆潮 · {}", NAMES[self.scope.stage()]),
                |r| format!("双灯求救 · 第 {} 声", r.round + 1),
            ),
            IVORY,
        );
        let y0 = t + 53. * u;
        let rest = h - 63. * u;
        if self.help {
            let d = Box2 {
                x: l + 15. * u,
                y: y0,
                w: w - 30. * u,
                h: rest,
            };
            return self.guide(p, d, u, a);
        }
        let height = if wide {
            rest.min(340. * u)
        } else {
            (rest * 0.46).clamp(238. * u, 335. * u)
        };
        let panel = Box2 {
            x: if wide {
                l + w - side - 11. * u
            } else {
                l + (w - side) * 0.5
            },
            y: y0
                + if wide {
                    (rest - height) * 0.5
                } else {
                    rest - height
                },
            w: side,
            h: height,
        };
        let chart = Box2 {
            x: l + 12. * u,
            y: y0,
            w: if wide {
                w - side - 35. * u
            } else {
                w - 24. * u
            },
            h: if wide { rest } else { rest - height },
        };
        self.water(p, chart, u, &mut a);
        self.panel(p, panel, u, &mut a);
        a
    }

    fn water(&self, p: &mut Pen, f: Box2, u: f32, a: &mut Act) {
        let sea = self.scope.sea();
        let t = self.scope.tuning();
        let pitch = (f.w / 48.).min((f.h - 24. * u) / 32.).max(0.1);
        let (w, h) = (pitch * 48., pitch * 32.);
        let x = f.x + (f.w - w) * 0.5;
        let y = f.y + (f.h - 23. * u - h) * 0.5;
        let at = |i: usize| (x + (i % W) as f32 * pitch, y + (i / W) as f32 * pitch);
        let time = self.frame_index();
        if let Some(frame) = sea.frame(time) {
            let values: [f32; N] = std::array::from_fn(|i| frame[i] * 0.32);
            paint(p, x, y, pitch, &values, inf_renderer::Ui::sounding);
        }
        // The wall is only drawn on cells which are dry in this propagation.
        if self.scope.stage() != 0 {
            for j in 0..H {
                if sea.shore.water(cell(24, j)) {
                    continue;
                }
                let lo = (j as f32 - 0.5).max(0.);
                let hi = (j as f32 + 0.5).min(32.);
                p.ui.rect(
                    x + 23.45 * pitch,
                    y + pitch * lo,
                    1.1 * pitch,
                    (hi - lo) * pitch + 0.1,
                    0.,
                    of(INK, 1.),
                );
                p.ui.line(
                    x + w * 0.5,
                    y + pitch * lo,
                    x + w * 0.5,
                    y + pitch * hi,
                    1.,
                    of(IVORY, 0.46),
                );
            }
            if let Some(links) = pairs(t.port as usize) {
                for (mouth, colour) in links.chunks_exact(5).zip([WIN, SAND]) {
                    for endpoint in [mouth[2].0, mouth[2].1] {
                        let (mx, my) = at(endpoint);
                        p.ui.line(
                            mx,
                            my - 2.4 * pitch,
                            mx,
                            my + 2.4 * pitch,
                            2.3 * u,
                            of(colour, 1.),
                        );
                    }
                }
            }
        }
        p.ui.stroke(x, y, w, h, 0., 0.8 * u, of(SKY, 0.39));
        // Each tick is exactly one lighthouse spacing. The gold tick pair
        // tracks the selected column and row, including in a still frame.
        for (count, vertical) in [(12, false), (8, true)] {
            for k in 0..=count {
                let off = k as f32 * 4. * pitch;
                let mark = self.target.is_some_and(|i| {
                    if vertical {
                        i / 5 + 1 == k
                    } else {
                        i % 5 + 7 == k
                    }
                });
                let color = of(if mark { SAND } else { SKY }, if mark { 1. } else { 0.54 });
                let len = if mark {
                    6.
                } else if k % 2 == 0 {
                    3.5
                } else {
                    2.
                } * u;
                let line = if mark { 2. } else { 0.86 } * u;
                if vertical {
                    p.ui.line(x, y + off, x + len, y + off, line, color);
                    p.ui.line(x + w - len, y + off, x + w, y + off, line, color);
                } else {
                    p.ui.line(x + off, y, x + off, y + len, line, color);
                    p.ui.line(x + off, y + h - len, x + off, y + h, line, color);
                }
            }
        }
        for (j, &pos) in EARS.iter().enumerate() {
            let (mx, my) = at(pos);
            let c = if j == 0 { SKY } else { SAND };
            let active = j == 0 || t.stereo;
            if active {
                p.ui.glow(mx, my, 22. * u, of(c, 0.27));
            }
            p.ui.disc(mx, my, 8. * u, of(INK, 0.76));
            p.ui.ring(
                mx,
                my,
                8. * u,
                1.1 * u,
                of(c, if active { 0.99 } else { 0.36 }),
            );
            if active {
                p.ui.disc(mx, my, 2.8 * u, of(c, 1.))
            } else {
                p.ui.line(
                    mx - 5. * u,
                    my + 5. * u,
                    mx + 5. * u,
                    my - 5. * u,
                    1.3 * u,
                    of(IVORY, 0.69),
                )
            }
            p.ui.rect(
                mx - 7. * u,
                my + 9. * u,
                14. * u,
                15. * u,
                4. * u,
                of(DEEP, 0.85),
            );
            p.text(
                mx,
                my + 20. * u,
                10. * u,
                if j == 0 { "甲" } else { "乙" },
                Center,
                of(IVORY, 0.96),
            );
        }
        let size = u.min(pitch / 4.2);
        for i in 0..GRID {
            let (mx, my) = at(site(i));
            let q = self.scope.confidence(i).unwrap_or_default();
            let lock = self.scope.matches(i);
            let cut = self.scope.after().is_some_and(|a| a.anchor == i);
            let chosen = self.target == Some(i);
            let c = if cut {
                SAND
            } else if lock {
                WIN
            } else if chosen {
                SAND
            } else {
                IVORY
            };
            if lock && time == SAMPLES {
                p.ui.glow(mx, my, 20. * size, of(WIN, 0.55))
            }
            if lock {
                p.ui.ring(mx, my, 7.4 * size, 1.7 * size, of(INK, 1.));
                p.ui.ring(mx, my, 7.4 * size, 0.82 * size, of(WIN, 0.97));
            }
            p.ui.disc(mx, my, 3.1 * size, of(DEEP, 0.85));
            p.ui.disc(mx, my, (if lock { 2.9 } else { 1.48 }) * size, of(c, 0.99));
            if q > 0.015 {
                p.ui.arc(
                    mx,
                    my,
                    5.5 * size,
                    1.35 * size,
                    -std::f32::consts::FRAC_PI_2,
                    q as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2,
                    of(c, 0.87),
                );
            }
            if cut {
                p.ui.ring(mx, my, 6.6 * size, 1.5 * size, of(c, 1.));
                let d = 4.7 * size;
                p.ui.line(mx - d, my + d, mx + d, my - d, 1.8 * size, of(c, 1.));
            }
            if chosen {
                p.ui.ring(mx, my, 8.8 * size, 1.6 * size, of(INK, 1.));
                p.ui.ring(mx, my, 9.7 * size, 1.2 * size, of(c, 1.));
            }
        }
        let r = p.press(
            id("return-grid"),
            x + 26. * pitch,
            y + 2. * pitch,
            20. * pitch,
            28. * pitch,
        );
        if r.clicked || r.down {
            let col = (((r.at[0] - x) / pitch - 26.) * 0.25).floor().clamp(0., 4.) as usize;
            let row = (((r.at[1] - y) / pitch - 2.) * 0.25).floor().clamp(0., 6.) as usize;
            *a = Act::Point(col + 5 * row);
        }
        let status = if !self.ready() {
            format!("重算海面   {} / {SAMPLES}", sea.tick())
        } else if self
            .scope
            .after()
            .is_some_and(|r| self.target == Some(r.anchor))
        {
            "这座塔的回声已消去".into()
        } else if let Some(i) = self.target {
            let score = self.scope.confidence(i).unwrap_or(0.);
            let wave = sea.frame(time).map_or(0., |v| v[site(i)]);
            format!("{} 号    位移 {wave:+.3}      相关 {:+.5}", i + 1, score)
        } else if self.scope.after().is_some() {
            "细线记录原声   ·   亮柱显示消去后的相关".into()
        } else if self.rescue.is_some() {
            "两声同时抵达   ·   哪一座最响？".into()
        } else {
            format!("右岸有 35 座灯塔   ·   {} 处吻合", self.scope.candidates())
        };
        f.label(
            p,
            f.y + f.h - 11. * u,
            12. * u,
            &status,
            if self.fit() { WIN } else { IVORY },
        );
    }

    fn panel(&self, p: &mut Pen, f: Box2, u: f32, a: &mut Act) {
        let t = self.scope.tuning();
        let (x, w) = (f.x, f.w);
        let step = f.h / 6.;
        let yc = |i: f32| f.y + (i + 0.5) * step;
        let bh = (step - 5. * u).min(42. * u);
        let y = yc(0.);
        let bx = x + 59. * u;
        let span = w - 159. * u;
        if p.pill(
            id("return-play"),
            x,
            y - bh * 0.5,
            51. * u,
            bh,
            if self.playing {
                "停住"
            } else if self.cursor == SAMPLES {
                "倒放"
            } else {
                "继续"
            },
            false,
        ) {
            *a = Act::Play
        }
        let dx = x + w - 74. * u;
        let size = (bh * 0.5).min(19. * u);
        let play = p.press(
            id("return-listen"),
            dx - size,
            y - size,
            2. * size,
            2. * size,
        );
        p.ui.disc(dx, y, size, of(INK, 0.75));
        let accent = if play.down { SAND } else { SKY };
        p.ui.ring(dx, y, size, u, of(accent, 0.7));
        p.icon(Icon::Sound, dx, y, size * 0.52, of(accent, 0.97));
        if play.clicked {
            *a = Act::Audition
        }
        let tape = self.scope.replay(&self.sound);
        for (j, c) in [SKY, SAND].into_iter().enumerate() {
            let h = bh * 0.235;
            let cy = y + (j as f32 - 0.5) * h * 2.12;
            p.ui.line(bx, cy, bx + span, cy, 0.66 * u, of(c, 0.44));
            for i in 1..SAMPLES {
                let at = |i: usize| {
                    (
                        bx + span * i as f32 / (SAMPLES - 1) as f32,
                        cy - tape[SAMPLES - 1 - i][j] as f32 * h,
                    )
                };
                let (ax, ay) = at(i - 1);
                let (cx, dy) = at(i);
                p.ui.line(
                    ax,
                    ay,
                    cx,
                    dy,
                    0.88 * u,
                    of(c, if j == 0 || t.stereo { 0.94 } else { 0.24 }),
                );
            }
        }
        let k = self.frame_index();
        let px = bx + span * k.saturating_sub(1) as f32 / (SAMPLES - 1) as f32;
        p.ui.line(px, y - bh * 0.5, px, y + bh * 0.5, 1.65 * u, of(IVORY, 1.));
        let drag = p.press(id("return-time"), bx, y - 0.5 * bh, span, bh);
        if drag.down || drag.clicked {
            *a = Act::Seek(
                1 + (((drag.at[0] - bx) / span).clamp(0., 1.) * (SAMPLES - 1) as f32).round()
                    as usize,
            )
        }
        if p.pill(
            id("return-end"),
            x + w - 46. * u,
            y - 0.5 * bh,
            46. * u,
            bh,
            &format!("{k}"),
            k == SAMPLES,
        ) {
            *a = Act::Seek(SAMPLES)
        }
        if let Some(r) = self.rescue {
            self.duo_panel(p, f, u, r, a);
            return;
        }
        let y = yc(1.);
        if self.scope.stage() == 0 {
            let sw = (w - 6. * u) * 0.5;
            for i in 0..2 {
                if p.pill(
                    nth(id("return-ears"), i),
                    x + (sw + 6. * u) * i as f32,
                    y - 0.5 * bh,
                    sw,
                    bh,
                    ["只听甲", "甲乙同听"][i],
                    (i == 1) == t.stereo,
                ) {
                    *a = Act::Listen(i == 1)
                }
            }
        } else {
            for (dir, key, name) in [(-1, "return-less", "−"), (1, "return-more", "+")] {
                let left = if dir < 0 { x } else { x + w - 42. * u };
                if p.pill(id(key), left, y - bh * 0.5, 42. * u, bh, name, false) {
                    *a = Act::Align((t.shift + dir).clamp(-8, 8))
                }
            }
            let ax = x + 54. * u;
            let size = w - 108. * u;
            for i in -8i8..=8 {
                let px = ax + size * (i + 8) as f32 / 16.;
                let h = if i % 4 == 0 { 5. } else { 2.6 } * u;
                p.ui.line(px, y - h, px, y + h, 1., of(IVORY, 0.72));
                if i == t.shift {
                    p.ui.disc(px, y, 6. * u, of(SAND, 1.));
                    p.ui.disc(px, y, 2.6 * u, of(INK, 1.));
                }
            }
            let q = p.press(
                id("return-dial"),
                ax - 6. * u,
                y - bh * 0.5,
                size + 12. * u,
                bh,
            );
            if q.down || q.clicked {
                *a = Act::Align((((q.at[0] - ax) / size).clamp(0., 1.) * 16.).round() as i8 - 8)
            }
        }
        let y = yc(2.);
        if self.scope.stage() == 2 {
            let sw = (w - 10. * u) / 3.;
            for i in 0..3 {
                if p.pill(
                    nth(id("return-port"), i),
                    x + (sw + 5. * u) * i as f32,
                    y - 0.5 * bh,
                    sw,
                    bh,
                    ["平行", "斜接", "交叉"][i],
                    t.port as usize == i + 1,
                ) {
                    *a = Act::Port(i as u8 + 1)
                }
            }
        } else if self.scope.stage() == 1 {
            f.label(
                p,
                y,
                14. * u,
                &format!("乙钟  {:+} 格     ·     双缝连通", t.shift),
                SAND,
            );
        } else {
            f.label(
                p,
                y,
                14. * u,
                if t.stereo {
                    "同一声敲击，两个方向"
                } else {
                    "哪两座灯塔的回声完全相同？"
                },
                SKY,
            );
        }
        let y = yc(3.);
        let msg = if !self.ready() {
            "重算海面…"
        } else if self.saved() {
            "方位已存 · 接听双灯或去下一岸"
        } else if self.scope.candidates() > 1 {
            "两个位置都吻合 · 接入第二只水听器"
        } else if self.scope.candidates() == 0 && self.scope.stage() == 2 {
            "移动乙钟，试试另一对海峡"
        } else if self.scope.candidates() == 0 {
            "拨动乙钟，找出一座绿环灯塔"
        } else if self.fit() {
            "已锁定唯一方位"
        } else if self.lost > 0. {
            "这里的录音不吻合 · 再试一处"
        } else {
            "点右岸唯一的绿环，再保存方位"
        };
        let status = if self.scope.stage() == 2 {
            format!("乙 {:+}  ·  {msg}", t.shift)
        } else {
            msg.to_owned()
        };
        f.label(p, y, 13. * u, &status, if self.fit() { WIN } else { IVORY });
        let save_w = if self.saved() { (w - 6. * u) * 0.45 } else { w };
        if self.saved()
            && p.pill(
                id("return-duet"),
                x + save_w + 6. * u,
                yc(4.) - bh * 0.5,
                w - save_w - 6. * u,
                bh,
                "双灯求救",
                true,
            )
        {
            *a = Act::Both;
        }
        if p.pill(
            id("return-save"),
            x,
            yc(4.) - 0.5 * bh,
            save_w,
            bh,
            if self.saved() {
                "已存方位"
            } else {
                "确认方位"
            },
            self.fit() && !self.saved(),
        ) {
            *a = Act::Stamp
        }
        let sw = (w - 10. * u) / 3.;
        for i in 0..3 {
            let title = if self.book.record(i).is_some() {
                format!("· {}", NAMES[i])
            } else {
                NAMES[i].to_owned()
            };
            if p.pill(
                nth(id("return-room"), i),
                x + (sw + 5. * u) * i as f32,
                yc(5.) - 0.5 * bh,
                sw,
                bh,
                &title,
                self.scope.stage() == i,
            ) {
                *a = Act::Room(i)
            }
        }
    }

    fn guide(&self, p: &mut Pen, f: Box2, u: f32, mut a: Act) -> Act {
        let rows = if self.rescue.is_some() {
            [
                (
                    "两座灯塔同时发声",
                    "每根柱子对应右岸一座塔，从左到右按行编号。柱高是回声的相关系数。滑动选塔，先试最高的一根。",
                ),
                (
                    "消去一声，听见另一声",
                    "点喇叭试听，消去后再听。细线记下原来的高度，亮柱显示消去后的相关。余波放大到新峰值，能量按原声计。",
                ),
                (
                    "如果绿环没有出现",
                    "恢复原声，换一座塔再消去。找到绿环就点它确认。救出两座塔后，比较推算出的发声振幅。",
                ),
            ]
        } else {
            [
                (
                    "海上有一座灯塔在求救",
                    "把录音倒放进海里，让波重新汇聚。拖动波形回看，点数字到最后一格。点喇叭以 32 倍速听正放和倒放。双耳时左甲右乙。",
                ),
                (
                    "哪一圈是它的回声？",
                    "蓝金底色显示真实波幅。圆弧表示录音与这座塔的吻合程度。接近满分的环变绿。点选唯一吻合的灯塔，确认方位。",
                ),
                (
                    "把乙钟对准甲钟",
                    "第二岸的两段录音错开了。左右拨钟，每格移动一次采样。最后一岸还要接对海峡。留意最亮的水波和绿环有多远。",
                ),
            ]
        };
        let w = f.w.min(440. * u);
        let mut size = 13. * u;
        let block = |p: &Pen, size: f32| {
            rows.iter()
                .map(|(_, s)| p.lines(s, size, w) as f32 * 1.5 * size + 29. * u)
                .sum::<f32>()
        };
        for _ in 0..14 {
            if block(p, size) < f.h - 47. * u {
                break;
            }
            size *= 0.94;
        }
        let mut y = f.y + ((f.h - 50. * u - block(p, size)) * 0.5).max(0.);
        for (name, txt) in rows {
            f.label(p, y + 10. * u, 15. * u, name, SAND);
            y += 24. * u;
            p.caption(f.x + (f.w - w) * 0.5, y + size, size, w, txt, 1.);
            y += p.lines(txt, size, w) as f32 * 1.5 * size + 5. * u;
        }
        if p.pill(
            id("return-close"),
            f.x + (f.w - w) * 0.5,
            f.y + f.h - 40. * u,
            w,
            37. * u,
            "去听海",
            true,
        ) {
            a = Act::Help
        }
        a
    }
}
