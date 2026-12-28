use super::{Act, Coast};
use crate::{
    app::{
        pen::*,
        touch::{id, nth},
    },
    ripple::{BRIGHT, DARK, H, N, NAMES, PROBES, ROOMS, SOURCE, W, cell, pairs},
};
use inf_physics::membrane::{END, PERIOD};
use inf_renderer::Align::{Center, Left, Right};

const ABYSS: [f32; 3] = [0.012, 0.034, 0.066];
const MOON: [f32; 3] = [0.51, 0.88, 1.];
const SUN: [f32; 3] = [1., 0.74, 0.40];
const MINT: [f32; 3] = [0.58, 0.93, 0.76];

fn pct(v: Option<u16>) -> String {
    v.map_or_else(|| "—".to_owned(), |n| format!("{n}%"))
}
#[derive(Clone, Copy)]
struct Box2 {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Box2 {
    fn label(self, p: &mut Pen, y: f32, size: f32, text: &str, color: [f32; 3]) {
        let w = p.width(text, size).max(1.);
        let k = size * (self.w / w).min(1.);
        p.text(
            self.x + self.w * 0.5,
            y + 0.35 * k,
            k,
            text,
            Center,
            of(color, 1.),
        );
    }
}

impl Coast {
    pub(super) fn draw(&self, p: &mut Pen) -> Act {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let wide = w > h * 1.10 && w >= 484.;
        let u =
            p.u.min(w / 294.)
                .min(h / if wide { 300. } else { 445. })
                .max(0.1);
        let mid = l + w * 0.5;
        let mut a = Act::None;
        let y = t + 26. * u;
        p.ui.rect(0., 0., p.w, p.h, 0., of(ABYSS, 1.));
        p.ui.glow(mid, t, w * 0.64, of([0.04, 0.24, 0.33], 0.32));
        if p.orb(id("wave-back"), l + 27. * u, y, 18. * u, Icon::Back, 0.)
            .clicked
        {
            a = Act::Back
        }
        if p.orb(
            id("wave-help"),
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
        let head = Box2 {
            x: l + 50. * u,
            y: t,
            w: w - 218. * u,
            h: 50. * u,
        };
        let pool = &self.pool;
        if p.pill(id("reverse"),l+w-166.*u,y-16.*u,54.*u,32.*u,"逆潮",false){
            a=Act::Reverse
        }
        if p.pill(
            id("draw-reef"),
            l + w - 107. * u,
            y - 16. * u,
            54. * u,
            32. * u,
            "绘海",
            false,
        ) {
            a = Act::Draw
        }
        if head.w<136.*u{
            head.label(p,y-8.*u,15.*u,"相位海",IVORY);
            head.label(p,y+9.*u,11.*u,NAMES[pool.room],MOON);
        }else{
            head.label(p,y,18.*u,&format!("相位海 · {}",NAMES[pool.room]),IVORY);
        }
        let rest = h - 58. * u;
        let top = t + 50. * u;
        if self.help {
            self.guide(
                p,
                Box2 {
                    x: l + 14. * u,
                    y: top,
                    w: w - 28. * u,
                    h: rest,
                },
                u,
                &mut a,
            );
            return a;
        }
        let side = if wide {
            (w * 0.45).clamp(236. * u, 395. * u)
        } else {
            (w - 30. * u).min(492. * u)
        };
        let dh = if wide {
            rest.min(310. * u)
        } else {
            (rest * 0.46).clamp(216. * u, 312. * u)
        };
        let controls = Box2 {
            x: if wide {
                l + w - side - 12. * u
            } else {
                mid - side * 0.5
            },
            y: top + if wide { (rest - dh) * 0.5 } else { rest - dh },
            w: side,
            h: dh,
        };
        let sea = Box2 {
            x: l + 14. * u,
            y: top,
            w: if wide {
                w - side - 43. * u
            } else {
                w - 28. * u
            },
            h: if wide { rest } else { rest - dh },
        };
        self.chart(p, sea, u, &mut a);
        self.instrument(p, controls, u, &mut a);
        a
    }
    fn chart(&self, p: &mut Pen, f: Box2, u: f32, a: &mut Act) {
        let b = &self.pool;
        let pitch = (f.w / (W - 1) as f32)
            .min((f.h - 29. * u) / (H - 1) as f32)
            .max(0.1);
        let (w, h) = (pitch * (W - 1) as f32, pitch * (H - 1) as f32);
        let x = f.x + (f.w - w) * 0.5;
        let y = f.y + (f.h - 29. * u - h) * 0.5;
        // Every cell reads four samples from the selected, not necessarily
        // latest, slice. A phase change recombines that same slice.
        let phase = b.phase();
        let Some(slice) = b.sea.slice(b.cursor) else {
            return;
        };
        let v: [f32; N] = std::array::from_fn(|i| phase.value(slice[i]));
        let position = |i: usize| (x + pitch * (i % W) as f32, y + pitch * (i / W) as f32);
        super::surface(p, x, y, pitch, &v);
        if b.room != 0 {
            let mid = x + 0.5 * w;
            for row in 0..H {
                if !b.sea.shore.water(cell(24, row)) {
                    let lo = (row as f32 - 0.5).max(0.);
                    let hi = (row as f32 + 0.5).min((H - 1) as f32);
                    p.ui.rect(
                        mid - pitch * 0.56,
                        y + pitch * lo,
                        pitch * 1.12,
                        (hi - lo) * pitch + 0.15,
                        0.,
                        of(INK, 1.),
                    );
                    p.ui.line(
                        mid,
                        y + pitch * lo,
                        mid,
                        y + pitch * hi,
                        1.,
                        of(IVORY, 0.48),
                    );
                }
            }
            if let Some(links) = pairs(b.setting.port) {
                for (link, color) in links.chunks_exact(5).zip([MINT, SUN]) {
                    for i in [link[2].0, link[2].1] {
                        let (px, py) = position(i);
                        let tall = pitch * 2.4;
                        p.ui.line(px, py - tall, px, py + tall, 2.4 * u, of(color, 0.97));
                        for dy in [-tall, tall] {
                            p.ui.disc(px, py + dy, 2.6 * u, of(color, 1.));
                        }
                    }
                }
            }
        }
        p.ui.stroke(x, y, w, h, 0., 0.9, of(MOON, 0.46));
        for (i, s) in SOURCE.into_iter().enumerate() {
            let (px, py) = position(s);
            let color = if i == 0 { IVORY } else { SUN };
            p.ui.glow(px, py, 19. * u, of(color, 0.62));
            p.ui.ring(px, py, 7. * u, 1.4 * u, of(ABYSS, 0.94));
            p.ui.disc(px, py, 4. * u, of(color, 1.));
            p.text(
                px - 9. * u,
                py + 4. * u,
                11. * u,
                if i == 0 { "A" } else { "B" },
                Right,
                of(IVORY, 1.),
            );
        }
        let mut at_buoy = false;
        for (j, s) in PROBES[b.room]
            .into_iter()
            .take(if b.room == 0 { 1 } else { 2 })
            .enumerate()
        {
            let (px, py) = position(s);
            let color = [MOON, SUN][j];
            p.ui.disc(px, py, 9.4 * u, of(ABYSS, 0.91));
            p.ui.ring(px, py, 9. * u, 1.3 * u, of(color, 1.));
            p.icon(
                if j == 0 { Icon::Hole } else { Icon::Star },
                px,
                py,
                5.3 * u,
                of(color, 1.),
            );
            if b.probe == s {
                at_buoy = true;
                p.ui.ring(px, py, 12. * u, 1., of(IVORY, 0.76));
            }
        }
        if !at_buoy {
            let (px, py) = position(b.probe);
            p.ui.ring(px, py, 5. * u, 1., of(INK, 1.));
            p.ui.ring(px, py, 6. * u, 1., of(IVORY, 1.));
            p.ui.disc(px, py, 1.3 * u, of(IVORY, 1.));
        }
        let q = p.press(id("wave-map"), x, y, w, h);
        if q.down || q.clicked {
            let col = ((q.at[0] - x) / pitch).round().clamp(0., (W - 1) as f32) as usize;
            let row = ((q.at[1] - y) / pitch).round().clamp(0., (H - 1) as f32) as usize;
            *a = Act::Probe(cell(col, row));
        }
        let sample = if b.sea.tick() < END {
            format!("演算  {} / {END}", b.sea.tick())
        } else if b.setting.port == 0 && b.room == 2 {
            "海峡封闭  ·  选择门的接法".into()
        } else {
            format!(
                "探针  ({}, {})   {}      位移  {:+.3}",
                b.probe % W,
                b.probe / W,
                pct(b.power(b.probe)),
                v[b.probe]
            )
        };
        f.label(p, y + h + 14. * u, 12. * u, &sample, mix(IVORY, MOON, 0.65))
    }
    fn instrument(&self, p: &mut Pen, f: Box2, u: f32, a: &mut Act) {
        let b = &self.pool;
        let q = b.setting;
        let k = (f.h / 246.).min(u * 1.20);
        let row = |t: f32| f.y + f.h * 0.5 + (t - 123.) * k;
        let (x, w) = (f.x, f.w);
        let right = x + w;
        let mid = x + w * 0.5;
        let y = row(20.);
        let r = 17.2 * u.min(k * 1.12);
        if p.orb(
            id("wave-play"),
            x + 20. * u,
            y,
            r,
            if b.playing { Icon::Pause } else { Icon::Play },
            0.,
        )
        .clicked
        {
            *a = Act::Replay
        }
        let tx = x + 53. * u;
        let span = w - 119. * u;
        let tick = |i: usize| tx + span * (i as f32 / END as f32);
        p.ui.line(tx, y, tick(END), y, 1., of(IVORY, 0.25));
        p.ui.line(tx, y, tick(b.sea.tick()), y, 1.6 * u, of(MOON, 0.61));
        p.ui.line(tx, y, tick(b.cursor), y, 1.7 * u, of(MOON, 1.));
        for i in 0..=END / PERIOD {
            let z = tick(i * PERIOD);
            p.ui.line(z, y - 3. * u, z, y + 3. * u, 1., of(MOON, 0.75));
        }
        p.ui.disc(tick(b.cursor), y, 4.3 * u, of(MOON, 1.));
        p.text(
            right,
            y + 4. * u,
            12. * u,
            &format!("{} / {END}", b.cursor),
            Right,
            of(MOON, 1.),
        );
        let seek = p.press(id("wave-seek"), tx, y - r, span, 2. * r);
        if seek.down || seek.clicked {
            *a = Act::Seek(((seek.at[0] - tx) / span * END as f32).round().max(0.) as usize)
        }

        let y = row(66.);
        if p.orb(id("wave-less"), x + 20. * u, y, r, Icon::Minus, 0.)
            .clicked
        {
            *a = Act::Shift(-1)
        }
        if p.orb(id("wave-more"), right - 20. * u, y, r, Icon::Plus, 0.)
            .clicked
        {
            *a = Act::Shift(1)
        }
        let step = (w - 104. * u) / (PERIOD - 1) as f32;
        let start = x + 52. * u;
        p.text(
            mid,
            y - 5. * k,
            14. * u,
            &format!("B 相位   {}°", 15 * q.phase),
            Center,
            of(SUN, 1.),
        );
        for j in 0..PERIOD {
            let cx = start + step * j as f32;
            let on = j == q.phase;
            let tall = if on {
                9.
            } else if j % 6 == 0 {
                6.
            } else {
                3.
            };
            let color = of(SUN, if on { 1. } else { 0.57 });
            p.ui.line(
                cx,
                y + (9. - tall) * k,
                cx,
                y + (9. + tall) * k,
                if on { 2.7 } else { 1.2 },
                color,
            );
            if on {
                p.ui.glow(cx, y + 9. * k, 14. * u, of(SUN, 0.50));
            }
        }
        let dial = p.press(
            id("wave-phase"),
            start,
            y - 19. * k,
            step * (PERIOD - 1) as f32,
            38. * k,
        );
        if dial.down || dial.clicked {
            *a = Act::Phase(
                ((dial.at[0] - start) / step)
                    .round()
                    .clamp(0., (PERIOD - 1) as f32) as usize,
            )
        }
        if b.room == 2 {
            let gap = 6. * u;
            let bw = (w - gap * 3.) / 4.;
            for (i, name) in ["封闭", "直连", "错开", "交叉"].iter().enumerate() {
                let bx = x + (bw + gap) * i as f32;
                if p.pill(
                    nth(id("wave-port"), i),
                    bx,
                    row(111.) - 16. * k,
                    bw,
                    32. * k,
                    name,
                    i == q.port,
                ) {
                    *a = Act::Port(i)
                }
            }
        } else {
            f.label(
                p,
                row(111.),
                13.4 * u,
                if b.room == 0 {
                    "转动下方波源 B 的相位，让暗塔平静"
                } else {
                    "借两道窄缝，让暗塔安静、明塔起浪"
                },
                mix(IVORY, MOON, 0.35),
            );
        }
        let lamps = b.lights();
        let n = if b.room == 0 { 1 } else { 2 };
        let width = w / n as f32;
        for (i, &reading) in lamps.iter().take(n).enumerate() {
            let x = x + width * i as f32;
            let (color, title, goal, success) = if i == 0 {
                (
                    MOON,
                    "暗塔",
                    format!("≤ {DARK}%"),
                    reading.is_some_and(|r| r <= DARK),
                )
            } else {
                (
                    SUN,
                    "明塔",
                    format!("≥ {BRIGHT}%"),
                    reading.is_some_and(|r| r >= BRIGHT),
                )
            };
            let label = format!("{title}  {}   {goal}", pct(reading));
            let cy = row(153.);
            let e = Box2 {
                x: x + 6. * u,
                y: cy - 19. * k,
                w: width - 12. * u,
                h: 38. * k,
            };
            e.label(
                p,
                cy - 3. * k,
                15. * u,
                &label,
                if success { MINT } else { color },
            );
            let level = e.w * (reading.unwrap_or(0) as f32 / 200.).min(1.);
            let y = cy + 11. * k;
            p.ui.line(e.x, y, e.x + e.w, y, 1.1 * u, of(color, 0.26));
            if level > 0. {
                p.ui.line(e.x, y, e.x + level, y, 2.6 * u, of(color, 1.));
            }
            let pos = e.x + e.w * (if i == 0 { DARK } else { BRIGHT }) as f32 / 200.;
            p.ui.line(pos, y - 4. * k, pos, y + 4. * k, 1., of(IVORY, 0.82));
            if p.press(nth(id("wave-tower"), i), e.x, e.y, e.w, e.h)
                .clicked
            {
                *a = Act::Probe(PROBES[b.room][i])
            }
        }
        let marked = self.book.setting(b.room) == Some(q);
        let ready = b.sea.tick() == END;
        let solved = b.solved();
        let note = if self.notice > 0. && self.saved {
            if self.book.count() == ROOMS {
                "三岸已刻下  ·  潮声归档"
            } else {
                "潮印已保存  ·  可以去下一岸了"
            }
        } else if !ready {
            "正在计算最后两个周期…"
        } else if b.room == 2 && q.port == 0 {
            "没有来波，强度无法比较"
        } else if self.notice > 0. {
            "尚未达标  ·  调整相位再试"
        } else if marked {
            "潮印已保存  ·  可以重新刻下"
        } else if solved {
            "已达标  ·  刻下潮印保存"
        } else {
            "末两周期强度  /  全相位均值"
        };
        f.label(
            p,
            row(187.),
            12. * u,
            note,
            if solved { MINT } else { mix(IVORY, MOON, 0.33) },
        );
        let button = 38. * k;
        let y = row(224.) - button * 0.5;
        let sw = 0.248 * w;
        if p.pill(id("wave-prev"), x, y, sw, button, "上一岸", false) {
            *a = Act::Room((b.room + ROOMS - 1) % ROOMS)
        }
        let submit = if marked {
            format!("已存  {} / {ROOMS}", self.book.count())
        } else {
            "刻下潮印".into()
        };
        if p.pill(
            id("wave-print"),
            x + sw + 8. * u,
            y,
            w - 2. * sw - 16. * u,
            button,
            &submit,
            solved,
        ) {
            *a = Act::Print
        }
        if p.pill(id("wave-next"), right - sw, y, sw, button, "下一岸", false) {
            *a = Act::Room((b.room + 1) % ROOMS)
        }
    }
    fn guide(&self, p: &mut Pen, f: Box2, u: f32, a: &mut Act) {
        let notes = [
            (
                "相位",
                "左边的 A、B 同频振动。拖金色刻度改变 B 起振的角度。两列波峰相逢会加强，波峰和波谷相逢会抵消。",
            ),
            (
                "回看",
                "金色是波峰，蓝色是波谷。拖蓝轴查看任一已算时刻，点海面移动探针。位移读取当前帧。",
            ),
            (
                "潮印",
                "强度取末两周期的位移方差，100% 是同一地点全部相位的均值。让暗塔不超过 30%，有明塔时还要达到 170%。",
            ),
            (
                "相接",
                "第三岸的墙没有缝。选一种接法，让同色的门互通。换门会重新演算，断路不能留下潮印。",
            ),
        ];
        let dy = (f.h - 49. * u) / 4.;
        let width = (f.w - 62. * u).min(520. * u);
        let x = f.x + (f.w - width + 56. * u) * 0.5;
        for (i, (title, note)) in notes.iter().enumerate() {
            let y = f.y + dy * i as f32;
            let mut sz = 14.6 * u;
            while p.lines(note, sz, width) as f32 * sz * 1.34 > dy - 3. * u && sz > 8. * u {
                sz -= 0.25 * u;
            }
            p.text(
                x - 13. * u,
                y + sz + 4. * u,
                sz,
                title,
                Right,
                of([SUN, MOON, MINT, SUN][i], 1.),
            );
            p.para(
                x,
                y + sz + 4. * u,
                width,
                sz,
                1.34,
                note,
                Left,
                of(IVORY, 0.96),
            );
        }
        let w = (197. * u).min(f.w);
        if p.pill(
            id("wave-close"),
            f.x + (f.w - w) * 0.5,
            f.y + f.h - 44. * u,
            w,
            40. * u,
            "回到海上",
            true,
        ) {
            *a = Act::Help
        }
    }
}
