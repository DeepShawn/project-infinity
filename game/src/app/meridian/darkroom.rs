//! On the finder we outline the full pixel from each exposure and then
//! draw only their measured intersection. The lens never sees true rays.
use super::{
    NAMES, art,
    develop::{Desk, Move},
    draw::Field,
};
use crate::{
    app::{
        pen::*,
        touch::{id, nth},
    },
    meridian::{
        dither::{TAKE, TAPS},
        sky::au,
    },
};
use inf_renderer::Align::Center;

const ICE: [f32; 3] = [0.45, 0.88, 0.89];
const FILM: [[f32; 3]; 4] = [ICE, [0.57, 0.72, 1.], [0.91, 0.67, 0.90], BRASS];

impl Desk {
    pub(super) fn draw(&self, p: &mut Pen, calm: bool) -> Move {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let mid = l + w / 2.;
        let wide = w > 1.16 * h && w >= 475.;
        let u = p.u.min(w / 300.).min(h / if wide { 321. } else { 414. });
        let top = t + 54. * u;
        let height = h - 60. * u;
        p.ui.rect(0., 0., p.w, p.h, 0., [0.009, 0.024, 0.05, 1.]);
        let head = Field {
            x: l + 52. * u,
            y: t,
            w: w - 104. * u,
            h: 54. * u,
        };
        if self.notes {
            return self.instructions(p, head, height, u);
        }
        let mut a = Move::None;
        if p.orb(
            id("plate-back"),
            l + 27. * u,
            t + 26. * u,
            16. * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            a = Move::Back;
        }
        if p.orb(
            id("plate-note"),
            l + w - 27. * u,
            t + 26. * u,
            16. * u,
            Icon::List,
            0.,
        )
        .clicked
        {
            a = Move::Notes;
        }
        let n = self.taps.count_ones();
        let (title, caption) = if let Some(k) = self.selected {
            let matched = self.image.as_ref().map_or(0, |r| r.aligned(k));
            (
                if self.saved() {
                    "两 星 定 位"
                } else {
                    "比 对 三 镜"
                },
                format!("{:.2} 天文单位    ·    {matched} / 3 镜", au(k)),
            )
        } else {
            ("四 次 补 拍", format!("曝光   {n} / 4     ·     邻近星区"))
        };
        head.label(p, 15. * u, title, 18.8 * u, IVORY);
        head.label(p, 39. * u, &caption, 12.4 * u, BRASS);

        let (lens, desk) = if wide {
            let width = (0.52 * w).min(420. * u);
            let height2 = height.min(389. * u);
            (
                Field {
                    x: l + 6. * u,
                    y: top,
                    w: w - width - 17. * u,
                    h: height,
                },
                Field {
                    x: l + w - width,
                    y: top + (height - height2) * 0.5,
                    w: width - 12. * u,
                    h: height2,
                },
            )
        } else {
            let width = (w - 22. * u).min(410. * u);
            let height2 = (height * 0.53).clamp(266. * u, 365. * u);
            (
                Field {
                    x: l + 6. * u,
                    y: top,
                    w: w - 12. * u,
                    h: height - height2,
                },
                Field {
                    x: mid - width * 0.5,
                    y: top + height - height2,
                    w: width,
                    h: height2,
                },
            )
        };
        let time = if calm { 0. } else { p.time as f32 };
        let glow = if calm { 0. } else { self.pulse };
        art::sky(p, lens, time * 0.5, u);
        if let (Some(k), Some(image)) = (self.selected, self.image.as_ref()) {
            for (stack, colour) in image.plates.iter().zip(self.inks) {
                art::glass(p, lens, colour, &stack.plate, k, u);
            }
            let [x, y, r] = lens.lens();
            let tone = if self.saved() { BRASS } else { IVORY };
            p.ui.ring(x, y, r * 0.1, u, of(tone, 0.83));
            for i in [-1., 1.] {
                let start = i * r * 0.08;
                p.ui.line(x + start, y, x + start * 2.1, y, u, of(tone, 0.81));
                p.ui.line(x, y + start, x, y + start * 2.1, u, of(tone, 0.81));
            }
            if self.saved() {
                p.ui.glow(x, y, r * 0.57, of(BRASS, 0.37));
                p.ui.ring(x, y, r * 0.83, 1.4 * u, of(BRASS, 0.54));
                p.ui.ring(x, y, r * 0.88, u, of(BRASS, 0.8 * glow.min(1.)));
            }
            self.depths(p, desk, u, &mut a);
        } else {
            self.pixels(p, lens, glow, u);
            self.panel(p, desk, u, &mut a);
        }
        a
    }

    fn pixels(&self, p: &mut Pen, f: Field, glow: f32, u: f32) {
        let [x, y, r] = f.lens();
        let pitch = 0.68 * r;
        let start = self.image.as_ref().map(|image| image.widest());
        let (dx, dy) = start.map_or((0., 0.), |b| {
            let [a, b] = b.centre();
            (a as f32, b as f32)
        });
        for i in -4..=4 {
            let s = i as f32 * pitch * 0.25;
            p.ui.line(
                x + s,
                y - pitch,
                x + s,
                y + pitch,
                u * 0.76,
                of(IVORY, 0.09),
            );
            p.ui.line(
                x - pitch,
                y + s,
                x + pitch,
                y + s,
                u * 0.76,
                of(IVORY, 0.09),
            );
        }
        if let Some(bin) = start {
            for (frame, i) in (0..TAPS).filter(|i| self.taps & (1 << i) != 0).enumerate() {
                let [a, b] = bin.footprint(i).unwrap().left.map(|v| f32::from(v) / 8.);
                let (tx, ty) = (x + (a - dx) * pitch, y + (b - dy) * pitch);
                p.ui.rect(tx, ty, pitch, pitch, 1.5 * u, of(FILM[frame], 0.052));
                p.ui.stroke(
                    tx,
                    ty,
                    pitch,
                    pitch,
                    1.5 * u,
                    1.25 * u,
                    of(FILM[frame], 0.81),
                );
            }
            let [w, h] = bin.span().map(|v| f32::from(v) * pitch / 8.);
            let ink = if self.ready() { BRASS } else { ICE };
            p.ui.rect(x - w * 0.5, y - h * 0.5, w, h, 0., of(ink, 0.32));
            p.ui.stroke(x - w * 0.5, y - h * 0.5, w, h, 0., 1.6 * u, of(ink, 1.));
            p.ui.ring(
                x,
                y,
                self.image.as_ref().unwrap().uncertainty as f32 * pitch,
                1.1 * u,
                of(IVORY, 0.85),
            );
            p.ui.glow(x, y, r * (0.36 + glow), of(ink, 0.49));
            p.ui.disc(x, y, 2.4 * u, of(IVORY, 1.));
        } else {
            let a = pitch * 0.5;
            for q in [-1., 1.] {
                for s in [-1., 1.] {
                    p.ui.line(
                        x + q * a,
                        y + s * a,
                        x + q * a * 0.54,
                        y + s * a,
                        1.6 * u,
                        of(ICE, 0.95),
                    );
                    p.ui.line(
                        x + q * a,
                        y + s * a,
                        x + q * a,
                        y + s * a * 0.54,
                        1.6 * u,
                        of(ICE, 0.95),
                    );
                }
            }
            p.ui.glow(x, y, 0.7 * r, of(ICE, 0.26));
            p.ui.ring(x, y, r * 0.114, 1.3 * u, of(ICE, 0.62));
            p.ui.disc(x, y, u * 2., of(ICE, 0.8));
        }
    }

    fn panel(&self, p: &mut Pen, f: Field, u: f32, a: &mut Move) {
        let n = self.taps.count_ones();
        let tone = if self.ready() { BRASS } else { ICE };
        let value = self.image.as_ref().map_or_else(
            || "选一格拍摄   ·   目标 < 0.18 像素".into(),
            |s| format!("误差上限  {:.3}   ·   目标 < 0.18 像素", s.uncertainty),
        );
        f.label(p, 12. * u, &value, 14.3 * u, tone);
        let side = ((f.h - 97. * u) / 4.).min(f.w / 4.).min(67. * u);
        let x = f.x + (f.w - side * 4.) / 2.;
        let y = f.y + 25. * u + (f.h - 97. * u - side * 4.) * 0.5;
        // Each centre is the actual subpixel displacement in one detector cell.
        let mut frame = 0;
        for i in 0..TAPS {
            let j = i % 4;
            let k = i / 4;
            let (left, top) = (x + j as f32 * side, y + k as f32 * side);
            let hit = p.press(nth(id("plate-shift"), i), left, top, side, side);
            let active = self.taps & (1 << i) != 0;
            let ink = if active { FILM[frame] } else { ICE };
            let radius = side * 0.255;
            let (cx, cy) = (left + side * 0.5, top + side * 0.5);
            let fade = if active || hit.down { 1. } else { 0. };
            let s = side - 5. * u;
            p.ui.rect(
                cx - s / 2.,
                cy - s / 2.,
                s,
                s,
                5. * u,
                of(ink, 0.058 + fade * 0.16),
            );
            p.ui.stroke(
                cx - s / 2.,
                cy - s / 2.,
                s,
                s,
                5. * u,
                u,
                of(ink, 0.28 + fade * 0.64),
            );
            let x = cx + radius * (j as f32 - 1.5) * 0.5;
            let y = cy + radius * (k as f32 - 1.5) * 0.5;
            if active {
                frame += 1;
                p.ui.glow(x, y, side * 0.4, of(ink, 0.5));
            }
            p.ui.disc(x, y, u * (2.3 + fade * 0.65), of(ink, 0.8 + fade * 0.2));
            p.ui.ring(x, y, u * 6.6, u, of(ink, 0.3 + fade * 0.7));
            if hit.clicked {
                *a = Move::Shift(i)
            }
        }
        let hint = if self.deny > 0. && n < TAKE {
            "请选满四个不同的镜位"
        } else if self.deny > 0. && self.ready() {
            "已拍满四张，点亮格可撤回"
        } else if self.ready() {
            "范围已缩小，可以比对三镜"
        } else if n == TAKE {
            let [w, h] = self.image.as_ref().unwrap().widest().span();
            if w > h {
                "横向仍太宽，换到空列"
            } else if h > w {
                "纵向仍太宽，换到空行"
            } else {
                "试试让每张照片都错开行和列"
            }
        } else if n > 0 {
            "再选一格   ·   点亮格可撤回"
        } else {
            "四张照片，共用三台相机"
        };
        f.label(
            p,
            f.h - 59. * u,
            hint,
            12.3 * u,
            if n == TAKE && !self.ready() {
                [0.99, 0.66, 0.45]
            } else {
                IVORY
            },
        );
        let half = (f.w - 9. * u) * 0.5;
        let y = f.y + f.h - 44. * u;
        if p.pill(
            id("plate-clear"),
            f.x,
            y,
            half,
            42. * u,
            if n == 0 { "拍摄手记" } else { "重拍" },
            false,
        ) {
            *a = if n == 0 { Move::Notes } else { Move::Clear }
        }
        let btn = if self.ready() {
            "显影 · 比对"
        } else if self.deny > 0. && n < TAKE {
            "请继续拍摄"
        } else if self.deny > 0. {
            "请先换镜位"
        } else {
            "尝试显影"
        };
        if p.pill(
            id("plate-develop"),
            f.x + half + 9. * u,
            y,
            half,
            42. * u,
            btn,
            self.ready(),
        ) {
            *a = Move::Compare;
        }
    }

    fn depths(&self, p: &mut Pen, f: Field, u: f32, a: &mut Move) {
        let Some(frame) = &self.image else { return };
        let names = ["船上", NAMES[self.sites[0]], NAMES[self.sites[1]]];
        let band = f.w / 3.;
        for (i, (name, c)) in names.into_iter().zip(self.inks).enumerate() {
            let x = f.x + i as f32 * band;
            let size = (band - 20. * u).min(p.width(name, 13. * u));
            p.ui.disc(
                x + (band - size) * 0.5 - 6. * u,
                f.y + 13. * u,
                2.7 * u,
                of(c, 1.),
            );
            Field {
                x: x + 8. * u,
                w: band - 9. * u,
                ..f
            }
            .label(p, 13. * u, name, 13. * u, c);
        }
        let row = ((f.h - 100. * u) / 4.).min(54. * u);
        let y = f.y + 24. * u + 0.5 * (f.h - 100. * u - 4. * row);
        let w = f.w * 0.5;
        for (i, k) in frame.choices().enumerate() {
            let left = f.x + (i % 2) as f32 * w;
            let top = y + (i / 2) as f32 * row;
            let hit = p.press(nth(id("plate-depth"), i), left, top, w, row);
            if hit.clicked {
                *a = Move::Select(k);
            }
            let active = self.selected == Some(k);
            let colour = if active { BRASS } else { IVORY };
            p.ui.rect(
                left + 2. * u,
                top + 2. * u,
                w - 4. * u,
                row - 4. * u,
                6. * u,
                of(colour, if active || hit.down { 0.18 } else { 0.064 }),
            );
            p.ui.stroke(
                left + 2. * u,
                top + 2. * u,
                w - 4. * u,
                row - 4. * u,
                6. * u,
                u,
                of(colour, if active { 0.83 } else { 0.18 }),
            );
            let cy = top + row * 0.5;
            p.text(
                left + 0.268 * w,
                cy + 5. * u,
                14. * u,
                &format!("{:.2}", au(k)),
                Center,
                of(colour, 1.),
            );
            for j in 0..3 {
                let x = left + w * (0.556 + 0.154 * j as f32);
                let c = self.inks[j];
                if frame.masks[j] & (1 << k) != 0 {
                    p.ui.glow(x, cy, 10. * u, of(c, 0.4));
                    p.ui.disc(x, cy, 3.7 * u, of(c, 1.));
                } else {
                    p.ui.ring(x, cy, 3.4 * u, u, of(c, 0.58));
                }
            }
        }
        Field {
            x: f.x + w,
            w,
            y: y + 3. * row,
            h: row,
        }
        .label(p, 0.5 * row, "天文单位", 12. * u, BLUE);
        let (hint, tone) = if self.saved() {
            ("两次测距已写入行囊", BRASS)
        } else if self.deny > 0. {
            ("有镜头未对准，试试另一处", RED)
        } else {
            ("实心点代表对准   ·   寻找三个实心点", IVORY)
        };
        f.label(p, f.h - 63. * u, hint, 12. * u, tone);
        let half = (f.w - 9. * u) * 0.5;
        let top = f.y + f.h - 44. * u;
        if p.pill(
            id("plate-adjust"),
            f.x,
            top,
            half,
            42. * u,
            "查看底片",
            false,
        ) {
            *a = Move::Back
        }
        if p.pill(
            id("plate-save"),
            f.x + half + 9. * u,
            top,
            half,
            42. * u,
            if self.saved() {
                "回到星图"
            } else {
                "记录距离"
            },
            true,
        ) {
            *a = Move::Save;
        }
    }

    fn instructions(&self, p: &mut Pen, head: Field, avail: f32, u: f32) -> Move {
        head.label(p, 27. * u, "补 拍 手 记", 18. * u, IVORY);
        let width = (head.w + 70. * u).min(406. * u);
        let h = avail.min(410. * u);
        let area = Field {
            x: head.x + (head.w - width) * 0.5,
            y: head.y + 53. * u + (avail - h) * 0.5,
            w: width,
            h,
        };
        let sections = [
            (
                "一   ·   选镜位",
                "只知道星光落在哪一格，不知道格内位置。",
                "每格对应一个镜位，横竖相邻相差四分之一像素。",
            ),
            (
                "二   ·   叠四张",
                "方框是像素。亮区是四张底片共同覆盖的范围。",
                "让每次偏移都错开行和列，缩小白圈。",
            ),
            (
                "三   ·   找邻星",
                "误差上限低于 0.18 像素后，点显影。",
                "同一距离上，三个镜头都应对准。",
            ),
        ];
        let row = (h - 51. * u) / 3.;
        for (i, (label, first, next)) in sections.into_iter().enumerate() {
            let y = i as f32 * row;
            area.label(p, y + 0.17 * row, label, 14. * u, BRASS);
            area.label(p, y + 0.49 * row, first, 13. * u, IVORY);
            area.label(p, y + 0.78 * row, next, 13. * u, IVORY);
        }
        if p.pill(
            id("plate-close"),
            area.x + 0.19 * width,
            area.y + area.h - 45. * u,
            0.62 * width,
            43. * u,
            "回到望远镜",
            true,
        ) {
            return Move::Back;
        }
        Move::None
    }
}
