//! The overhead chart shares the observer frame used by the two rays.
//! An enlarged strip shows the signed angular displacement at focus.
use super::{Act, Block, Cx, Explore, MAX, MIN, NIGHTS, Phase, Plates, Roll, Scope, Trip, VISITS};
use crate::app::{
    pen::*,
    touch::{Key, id},
};
use inf_core::m;
use inf_life::folk::STEP;
use inf_renderer::Align;

mod archive;
const FAINT: [f32; 3] = [0.62, 0.72, 0.76];
const AQUA: [f32; 3] = [0.46, 0.84, 0.82];

struct Box2 {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Box2 {
    fn mid(&self) -> f32 {
        self.x + self.w * 0.5
    }
    fn bottom(&self) -> f32 {
        self.y + self.h
    }
    fn center(&self) -> f32 {
        self.y + self.h * 0.5
    }
}

fn line(p: &mut Pen, b: &Box2, y: f32, size: f32, word: &str, tone: [f32; 3]) {
    let px = size * p.u;
    let scale = (b.w / p.width(word, px).max(1.)).min(1.);
    p.text(b.mid(), y, scale * px, word, Align::Center, of(tone, 1.));
}

fn button(p: &mut Pen, b: &Box2, key: &str, s: &str, on: bool) -> bool {
    p.pill(id(key), b.x, b.y, b.w, b.h, s, on)
}

fn inset(b: &Box2, parts: usize, index: usize, gap: f32) -> Box2 {
    let w = (b.w + gap) / parts as f32;
    Box2 {
        x: b.x + index as f32 * w,
        y: b.y,
        w: w - gap,
        h: b.h,
    }
}

fn sky(p: &mut Pen, b: &Box2, q: &Plates, r: Roll) {
    let u = p.u;
    let night = r.night(q);
    let z = q.chart(night);
    let (x, y) = (b.mid(), b.center());
    let radius = (b.w.min(b.h) * 0.5 - 14. * u).min(167. * u);
    if radius < 25. * u {
        return;
    }
    p.ui.shade(
        x - radius,
        y - radius,
        radius * 2.,
        radius * 2.,
        radius,
        24. * u,
        of(INK, 0.7),
    );
    p.ui.disc(x, y, radius, of([0.023, 0.043, 0.072], 0.96));
    p.ui.glow(x, y, 1.31 * radius, of([0.09, 0.22, 0.34], 0.42));
    for d in [1., 2. / 3., 1. / 3.] {
        p.ui.ring(
            x,
            y,
            d * radius,
            0.84 * u,
            of(FAINT, if d == 1. { 0.6 } else { 0.24 }),
        );
    }
    let arc = radius * (1. - 8. / 90.);
    p.ui.ring(x, y, arc, 0.9 * u, of(BRASS, 0.54));
    for i in 0..72 {
        let (s, c) = m::sincos(m::TAU * f64::from(i) / 72.);
        let (dx, dy) = (s as f32, c as f32);
        let to = if i % 18 == 0 {
            0.
        } else {
            radius - if i % 3 == 0 { 5. * u } else { 2. * u }
        };
        p.ui.line(
            x + dx * radius,
            y + dy * radius,
            x + dx * to,
            y + dy * to,
            0.82 * u,
            of(FAINT, if i % 18 == 0 { 0.22 } else { 0.63 }),
        );
    }
    for (tag, dx, dy) in [
        ("北", 0., -1.),
        ("南", 0., 1.),
        ("东", -1., 0.),
        ("西", 1., 0.),
    ] {
        let d = radius + 8. * u;
        p.text(
            x + dx * d,
            y + dy * d + 3.2 * u,
            10. * u,
            tag,
            Align::Center,
            of(IVORY, 0.96),
        );
    }
    for &(v, brightness) in &q.field {
        let ([dx, dy], alt) = z.plot(v);
        if alt < 0. {
            continue;
        }
        let px = x + dx * radius;
        let py = y + dy * radius;
        let k = brightness.sqrt();
        if k > 0.5 {
            p.ui.glow(px, py, 6. * k * u, of(BLUE, 0.46));
        }
        p.ui.disc(px, py, (0.7 + k) * u, of(IVORY, (0.5 + k).min(1.)));
    }
    let ([a, b], _) = z.plot(q.target);
    let (px, py) = (x + a * radius, y + b * radius);
    let color = if night.clear(q.target) { BRASS } else { RED };
    p.ui.line2(x, y, px, py, u, of(color, 0.), of(color, 0.9));
    p.ui.glow(px, py, 16. * u, of(color, 0.52));
    p.ui.ring(px, py, 8. * u, 1.4 * u, of(color, 1.));
    if night.altitude(q.target) >= 0. {
        p.ui.disc(px, py, 2.8 * u, of(IVORY, 1.));
    } else {
        p.ui.line(
            px - 3. * u,
            py - 3. * u,
            px + 3. * u,
            py + 3. * u,
            1.4 * u,
            of(RED, 1.),
        );
        p.ui.line(
            px - 3. * u,
            py + 3. * u,
            px + 3. * u,
            py - 3. * u,
            1.4 * u,
            of(RED, 1.),
        );
    }
}

fn reticle(p: &mut Pen, b: &Box2, q: &Plates, r: Roll) {
    let Some(pair) = r.pair(q) else {
        return;
    };
    let Some(trial) = pair.shift(f64::from(r.dial) / 10.) else {
        return;
    };
    let u = p.u;
    let w = b.w.min(370. * u);
    let h = b.h.min(193. * u);
    if h < 88. * u {
        return;
    }
    let (x, y) = (b.mid(), b.center());
    let l = x - 0.5 * w;
    let top = y - h * 0.5;
    p.ui.shade(l, top, w, h, 16. * u, 23. * u, of(INK, 0.8));
    p.ui.grad(
        l,
        top,
        w,
        h,
        16. * u,
        of([0.037, 0.082, 0.109], 0.97),
        of(INK, 0.97),
    );
    p.ui.stroke(l, top, w, h, 16. * u, 1., of(FAINT, 0.38));
    let gap = w * 0.34;
    let a = x - gap;
    let end = x + gap;
    let middle = x;
    // First plate stays at the left reference, the second at the centre.
    // The prediction changes continuously. An arrow indicates off-scale.
    let px = a + (trial / pair.angle) as f32 * gap;
    let actual = px.clamp(a, end);
    let fs = 12. * u;
    let yi = top + 21. * u;
    p.text(a, yi, fs, "第一张", Align::Center, of(IVORY, 0.84));
    p.text(middle, yi, fs, "实测", Align::Center, of(BRASS, 1.));
    p.text(end, yi, fs, "预测", Align::Center, of(BLUE, 1.));
    p.ui.line(a, y, end, y, 0.9 * u, of(IVORY, 0.44));
    for i in 0..=40 {
        let t = a + gap * i as f32 / 20.;
        let d = if i % 10 == 0 {
            (0.18 * h).min(23. * u)
        } else if i % 5 == 0 {
            6. * u
        } else {
            2.4 * u
        };
        p.ui.line(t, y - d, t, y + d, 0.85 * u, of(FAINT, 0.45));
    }
    for (col, at) in [(IVORY, a), (BRASS, middle)] {
        p.ui.glow(at, y, 19. * u, of(col, 0.57));
        p.ui.disc(at, y, 3.8 * u, of(col, 1.));
    }
    if r.ready(q).is_ok() {
        p.ui.ring(middle, y, 15. * u, 1.4 * u, of(AQUA, 1.));
    }
    p.ui.ring(actual, y, 8. * u, 1.7 * u, of(BLUE, 1.));
    if px > end {
        for s in [-1., 1.] {
            p.ui.line(
                end + 12. * u,
                y + s * 4. * u,
                end + 17. * u,
                y,
                1.4 * u,
                of(BLUE, 1.),
            );
        }
    }
    let yy = top + h - 14. * u;
    if h >= 124. * u {
        let base = height_bar(h, u);
        p.ui.line(a, y + base, middle, y + base, 0.95 * u, of(BRASS, 0.75));
        p.ui.line(
            a,
            y + base + 6. * u,
            actual,
            y + base + 6. * u,
            0.95 * u,
            of(BLUE, 0.95),
        );
    }
    for (spot, word, col) in [
        (a, "0".to_string(), IVORY),
        (x, format!("{:.3}", pair.angle), BRASS),
        (end, format!("{trial:.3}"), BLUE),
    ] {
        p.text(spot, yy, fs, &word, Align::Center, of(col, 1.));
    }
}

fn height_bar(h: f32, u: f32) -> f32 {
    (0.19 * h).min(31. * u)
}

fn rail(p: &mut Pen, row: &Box2, q: &Plates, r: Roll, a: &mut Act) {
    let u = p.u;
    let y = row.center();
    let mid = row.mid();
    let active = r.phase == Phase::Focus;
    let (edge, extra) = (20. * u, 48. * u);
    let x = row.x + extra;
    let w = row.w - 2. * extra;
    let dec = if active { "glass-minus" } else { "glass-prev" };
    let inc = if active { "glass-plus" } else { "glass-next" };
    if p.orb(
        id(dec),
        row.x + edge,
        y,
        17. * u,
        if active { Icon::Minus } else { Icon::Back },
        0.,
    )
    .clicked
        || p.touch.struck(Key::Left)
        || p.touch.struck(Key::Minus)
    {
        *a = Act::Lower;
    }
    if p.orb(
        id(inc),
        row.x + row.w - edge,
        y,
        17. * u,
        if active { Icon::Plus } else { Icon::Next },
        0.,
    )
    .clicked
        || p.touch.struck(Key::Right)
        || p.touch.struck(Key::Equal)
    {
        *a = Act::Higher;
    }
    if active {
        let mut d = f64::from(r.dial);
        if p.slider(
            id("glass-dial"),
            x,
            y,
            w,
            &mut d,
            f64::from(MIN),
            f64::from(MAX),
            None,
        ) {
            *a = Act::Adjust(d.round() as u8);
        }
    } else {
        let gap = w / NIGHTS as f32;
        let first = r.page();
        p.ui.line(x, y, x + w, y, 0.9 * u, of(FAINT, 0.45));
        for i in 0..NIGHTS {
            let dot = x + (i as f32 + 0.5) * gap;
            let visible = q.nights[first][i].clear(q.target);
            let picked = r.nights[first] == i;
            if visible {
                p.ui.disc(dot, y, 3.5 * u, of(BRASS, 0.97));
            } else {
                p.ui.ring(dot, y, 2.7 * u, 1. * u, of(FAINT, 0.9));
            }
            if picked {
                p.ui.ring(
                    dot,
                    y,
                    (0.43 * gap).clamp(5. * u, 9. * u),
                    1.2 * u,
                    of(IVORY, 1.),
                );
            }
        }
        let t = p.press(id("glass-nights"), mid - w * 0.5, y - 19. * u, w, 38. * u);
        if t.down || t.clicked && t.at[0] != 0. {
            *a = Act::Adjust(((t.at[0] - x) / gap).floor().clamp(0., (NIGHTS - 1) as f32) as u8);
        }
    }
}
impl Scope {
    fn buttons(&self, p: &mut Pen, b: &Box2, q: &Plates, a: &mut Act) {
        let u = p.u;
        let bottom = b.bottom();
        let btn = Box2 {
            x: b.x,
            y: bottom - 43. * u,
            w: b.w,
            h: 41. * u,
        };
        let second = Box2 {
            x: b.x,
            y: bottom - 92. * u,
            w: b.w,
            h: 41. * u,
        };
        let enter = p.touch.struck(Key::Enter) || p.touch.struck(Key::Space);
        let r = self.roll;
        let note = self.message.map(|(s, _)| s);
        let status = |p: &mut Pen, s: &str, tone: [f32; 3]| {
            line(
                p,
                b,
                bottom - 106. * u,
                12.3,
                note.unwrap_or(s),
                if note.is_some() { IVORY } else { tone },
            )
        };
        if self.trip == Trip::Moving {
            line(
                p,
                b,
                bottom - 62. * u,
                13.,
                &format!(
                    "飞往{} · 距原星系 {:.3} 光年",
                    q.name,
                    r.pair(q).map_or(0., |z| z.range)
                ),
                BRASS,
            );
            return;
        }
        if self.failed || self.invalid || self.trip == Trip::Lost {
            let why = if self.invalid {
                "这份双片码不能复现有效测量"
            } else if self.failed {
                "这里的历史与星仪记录不符"
            } else {
                "未到达测得的星址"
            };
            line(p, b, bottom - 70. * u, 14., why, IVORY);
            if button(p, &btn, "glass-retry", "重新进城", true) || enter {
                *a = Act::Retry;
            }
            return;
        }
        let new_site = |p: &mut Pen, y: f32, a: &mut Act| {
            let row = Box2 {
                x: b.x,
                y,
                w: b.w,
                h: 38. * u,
            };
            for (i, tag) in ["glass-city0", "glass-city1", "glass-city2"]
                .iter()
                .enumerate()
            {
                if button(
                    p,
                    &inset(&row, 3, i, 7. * u),
                    tag,
                    ["奇恒", "索娅", "南北两城"][i],
                    false,
                ) {
                    *a = Act::Site(i);
                }
            }
        };
        if self.trip == Trip::Arrived {
            status(p, &format!("已到达{} · 选择下一站或留下来", q.name), AQUA);
            new_site(p, second.y, a);
            if button(p, &btn, "glass-explore", "在这里自由探索", true) || enter {
                *a = Act::Explore;
            }
            return;
        }
        if self.south {
            line(
                p,
                b,
                bottom - 151. * u,
                17.,
                &format!("{}在这里从不升起", q.name),
                IVORY,
            );
            line(
                p,
                b,
                bottom - 128. * u,
                12.,
                &format!(
                    "南城最高 {:+.1}°   北城最高 {:+.1}°",
                    self.heights[0], self.heights[1]
                ),
                BRASS,
            );
            status(p, "换到北半球，找一座有星仪的城。", IVORY);
            if button(p, &btn, "glass-north", "去北城 · 凯娅兰", true) || enter {
                *a = Act::North;
            }
            return;
        }
        if r.phase == Phase::Gap {
            let a_year = q.interval[0] as u32 * STEP as u32;
            let b_year = q.interval[1] as u32 * STEP as u32;
            let c_year = self.position().decade as u32 * STEP as u32;
            line(
                p,
                b,
                bottom - 164. * u,
                15.5,
                &format!(
                    "城里还有人，星仪却失传了 {} 年",
                    b_year - a_year - STEP as u32
                ),
                IVORY,
            );
            let ly = bottom - 124. * u;
            let start = b.x + b.w * 0.12;
            let end = b.x + b.w * 0.88;
            p.ui.line(start, ly, end, ly, u, of(FAINT, 0.6));
            for (i, at, year, caption) in [
                (0, start, a_year, "星仪"),
                (1, b.mid(), c_year, self.landmark),
                (2, end, b_year, "星仪"),
            ] {
                let tone = if i == 1 { IVORY } else { BRASS };
                p.text(
                    at,
                    ly - 10. * u,
                    11.7 * u,
                    &format!("{year}"),
                    Align::Center,
                    of(tone, 1.),
                );
                p.ui.disc(at, ly, 3. * u, of(tone, 1.));
                if i == 1 {
                    p.ui.ring(at, ly, 6. * u, u, of(tone, 0.85));
                }
                p.text(
                    at,
                    ly + 20. * u,
                    12. * u,
                    caption,
                    Align::Center,
                    of(tone, 1.),
                );
            }
            line(
                p,
                b,
                bottom - 72. * u,
                12.5,
                &format!("前后各拍一张{}，量出它有多远。", q.name),
                IVORY,
            );
            if button(
                p,
                &btn,
                "glass-begin",
                &format!("回到 {a_year} 年 · 找星仪"),
                true,
            ) || enter
            {
                *a = Act::Advance;
            }
            return;
        }
        if r.phase == Phase::Fixed {
            let Some(pair) = r.pair(q) else { return };
            let caption = if self.request.record.is_some() {
                "双片码已复算"
            } else {
                "两张底片已合焦"
            };
            line(
                p,
                b,
                bottom - 138. * u,
                17.,
                &format!("{} · {:.3} 光年", q.name, pair.range),
                BRASS,
            );
            status(
                p,
                &format!(
                    "{caption} · 第 {} 夜与第 {} 夜",
                    r.nights[0] + 1,
                    r.nights[1] + 1
                ),
                IVORY,
            );
            if button(
                p,
                &inset(&second, 2, 0, 7. * u),
                "glass-again",
                "重新调焦",
                false,
            ) {
                *a = Act::Rewind;
            }
            if button(
                p,
                &inset(&second, 2, 1, 7. * u),
                "glass-copy",
                "复制双片码",
                false,
            ) {
                *a = Act::Copy;
            }
            if button(
                p,
                &inset(&btn, 2, 0, 7. * u),
                "glass-library",
                "星光藏书",
                false,
            ) {
                *a = Act::Library;
            }
            if button(
                p,
                &inset(&btn, 2, 1, 7. * u),
                "glass-sail",
                &format!("飞往{}", q.name),
                true,
            ) || enter
            {
                *a = Act::Advance;
            }
            return;
        }
        let (rewind, go) = match r.phase {
            Phase::Focus => {
                line(
                    p,
                    b,
                    bottom - 142. * u,
                    17.,
                    &format!("{:.1} 光年", f64::from(r.dial) / 10.),
                    IVORY,
                );
                let hint = if r.ready(q).is_ok() {
                    "已到最近的刻度，按合焦确认"
                } else {
                    "拨动距离，让蓝圈套住金点 · 单位为角秒"
                };
                status(p, hint, if r.ready(q).is_ok() { AQUA } else { BRASS });
                ("重拍第二张", "合焦")
            }
            Phase::First | Phase::Second => {
                let i = r.nights[r.page()];
                let n = r.night(q);
                line(
                    p,
                    b,
                    bottom - 147. * u,
                    16.,
                    &format!(
                        "第 {} 夜   {} 高度 {:+.1}°",
                        i + 1,
                        q.name,
                        n.altitude(q.target)
                    ),
                    IVORY,
                );
                let (hint, tone) = match r.ready(q) {
                    Err(Block::Sun) => ("天还亮着，换个夜晚", RED),
                    Err(Block::Below) => ("太低了，滑到金点让星升到 8° 以上", IVORY),
                    Err(Block::Small) => ("两晚偏移不足 1 角秒，试试别的金点", IVORY),
                    Err(_) => ("没有能配对的第二张，换一夜", IVORY),
                    Ok(()) if r.phase == Phase::First => {
                        ("星已升起，可以拍了。换夜看高度变化。", BRASS)
                    }
                    Ok(()) => ("两次观测间隔足够，可以拍了。", AQUA),
                };
                status(p, hint, tone);
                if r.phase == Phase::First {
                    ("回看失传", "拍第一张")
                } else {
                    ("重拍第一张", "拍第二张")
                }
            }
            _ => return,
        };
        rail(p, &second, q, r, a);
        if button(p, &inset(&btn, 2, 0, 7. * u), "glass-rewind", rewind, false)
            || p.touch.struck(Key::Backspace)
        {
            *a = Act::Rewind;
        }
        if button(
            p,
            &inset(&btn, 2, 1, 7. * u),
            "glass-shoot",
            go,
            r.ready(q).is_ok(),
        ) || enter
        {
            *a = Act::Advance;
        }
    }
    pub(super) fn panel(&self, cx: &mut Cx, e: &Explore) -> Act {
        let mut p = cx.pen();
        let [left, top, right, bottom] = p.safe;
        let u = p.u;
        let (w, h) = (p.w, p.h);
        let aw = w - left - right;
        let ah = h - top - bottom;
        let center = left + aw * 0.5;
        let mut a = Act::Idle;
        let split = aw >= 550. * u && aw >= ah * 1.09;
        let area = if split { aw * 0.49 } else { aw };
        let x = if split {
            left + aw - area * 0.5
        } else {
            center
        };
        let controls = area.min(391. * u) - 26. * u;
        let foot = if split {
            (top + ah * 0.6 + 90. * u).min(h - bottom - 12. * u)
        } else {
            h - bottom - 13. * u
        };
        let cover = Box2 {
            x: x - controls * 0.5,
            y: foot - 180. * u,
            w: controls,
            h: 180. * u,
        };
        let frame = if split {
            Box2 {
                x: left + 12. * u,
                y: top + 65. * u,
                w: aw - area - 24. * u,
                h: ah - 79. * u,
            }
        } else {
            Box2 {
                x: left + 17. * u,
                y: top + 68. * u,
                w: aw - 34. * u,
                h: (cover.y - top - 79. * u).max(0.),
            }
        };
        let head = Box2 {
            x: left + 59. * u,
            y: top,
            w: aw - 118. * u,
            h: 57. * u,
        };
        let r = self.roll;
        let q = self.loaded.as_ref();
        let town = self.trip == Trip::Town;
        let trip = self.trip;
        let valid = self.clear();
        let material = town && r.phase != Phase::Gap && valid;
        p.ui.grad(0., 0., w, top + 113. * u, 0., of(INK, 0.95), of(INK, 0.));
        if split {
            p.ui.shade(
                cover.x - 6. * u,
                cover.y,
                cover.w + 12. * u,
                cover.h,
                15. * u,
                26. * u,
                of(INK, 0.82),
            );
        } else {
            p.ui.grad(
                0.,
                cover.y - 48. * u,
                w,
                h - cover.y + 48. * u,
                0.,
                of(INK, 0.),
                of(INK, 0.97),
            );
        }
        p.ui.grad(
            cover.x - 9. * u,
            cover.y - 6. * u,
            cover.w + 18. * u,
            cover.h + 11. * u,
            14. * u,
            of(INK, 0.76),
            of(INK, 0.85),
        );
        let title = match trip {
            Trip::Moving => "两张底片之间",
            Trip::Arrived => "抵达邻星",
            Trip::Lost => "星址失配",
            Trip::Town => match r.phase {
                Phase::Gap => "失传的星仪",
                Phase::First => "失传之前",
                Phase::Second => "失传之后",
                Phase::Focus => "双片测距",
                Phase::Fixed => "星址已定",
            },
        };
        line(&mut p, &head, top + 26. * u, 17., title, IVORY);
        let sub = match trip {
            Trip::Moving => format!("{} · {}", e.x.stage().name(), e.about().0),
            Trip::Arrived => e.x.here.system.as_ref().map_or(String::new(), |s| {
                format!("{} · {} 颗行星", s.name, s.planets.len())
            }),
            _ if self.failed => "记录不可用".into(),
            _ if self.place.is_empty() => "正在重建编年史".into(),
            _ => format!(
                "{} · {} 年 · {}",
                self.place,
                self.time().1 as u32,
                self.landmark
            ),
        };
        line(
            &mut p,
            &Box2 {
                x: head.x - 6. * u,
                w: head.w + 12. * u,
                ..head
            },
            top + 49. * u,
            11.5,
            &sub,
            BRASS,
        );
        if p.orb(
            id("back"),
            left + 29. * u,
            top + 29. * u,
            17. * u,
            Icon::Back,
            0.,
        )
        .clicked
            || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            return Act::Back;
        }
        if material
            && p.orb(
                id("glass-view"),
                w - right - 29. * u,
                top + 29. * u,
                17. * u,
                if self.view { Icon::Rings } else { Icon::Eye },
                0.,
            )
            .clicked
        {
            return Act::Toggle;
        }
        if town && !material && valid && !self.south {
            let next = (self.request.site + 1) % VISITS.len();
            if p.orb(
                id("glass-skip"),
                w - right - 29. * u,
                top + 29. * u,
                17. * u,
                Icon::Next,
                0.,
            )
            .clicked
            {
                return Act::Site(next);
            }
        }
        if self.failed {
            line(
                &mut p,
                &cover,
                foot - 72. * u,
                13.,
                "无法在这段历史找到两座星仪",
                IVORY,
            );
            if button(
                &mut p,
                &Box2 {
                    x: cover.x,
                    y: foot - 42. * u,
                    w: cover.w,
                    h: 40. * u,
                },
                "glass-retry",
                "重新进城",
                true,
            ) {
                return Act::Retry;
            }
            return a;
        }
        if let Some(q) = q
            && (self.stopped || !town || self.invalid)
        {
            if material && !self.view {
                match r.phase {
                    Phase::First | Phase::Second => sky(&mut p, &frame, q, r),
                    Phase::Focus | Phase::Fixed => reticle(&mut p, &frame, q, r),
                    _ => {}
                }
            }
            if material && self.view {
                line(
                    &mut p,
                    &cover,
                    cover.y + 15. * u,
                    10.,
                    "点右上角，打开星仪",
                    BRASS,
                );
            }
            self.buttons(&mut p, &cover, q, &mut a);
        } else {
            let label = if q.is_none() {
                "在一万两千年中寻找失传的年代"
            } else {
                "走进广场"
            };
            line(&mut p, &cover, cover.center() + 5. * u, 13., label, IVORY);
        }
        if self.flash > 0. {
            p.ui.rect(0., 0., w, h, 0., of(BRASS, 0.12 * self.flash * self.flash));
        }
        a
    }
}
