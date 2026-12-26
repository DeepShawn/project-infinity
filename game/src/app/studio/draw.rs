//! A drafting table in the same units as the touch surface.
use super::super::touch::nth;
use super::*;
use inf_renderer::Align;
use std::f32::consts::{FRAC_PI_2, TAU};

const JADE: [f32; 3] = [0.46, 0.91, 0.78];
const GILT: [f32; 3] = [1.0, 0.72, 0.34];
const SLATE: [f32; 3] = [0.13, 0.19, 0.26];
const MOOD: [&str; 8] = ["白昼", "星夜", "黄昏", "黎明", "虚空", "深海", "薄雾", "余烬"];
const TOOLS: [(u8, &str); 9] = [
    (ink::WALL, "墙"),
    (ink::EMPTY, "擦除"),
    (ink::START, "起点"),
    (ink::GOAL, "出口"),
    (ink::CUBE, "方块"),
    (ink::PLATE, "踏板"),
    (ink::DOOR, "闸门"),
    (ink::GOLD, "金门"),
    (ink::BLUE, "蓝门"),
];

fn tint(tile: u8) -> [f32; 3] {
    match ink::kind(tile) {
        ink::BLUE => BLUE,
        ink::GOLD | ink::GOAL => GILT,
        ink::START => JADE,
        ink::PLATE | ink::DOOR => [1.0, 0.57, 0.42],
        ink::CUBE => [0.84, 0.71, 1.0],
        _ => IVORY,
    }
}

fn stamp(p: &mut Pen, tile: u8, x: f32, y: f32, r: f32) {
    let k = ink::kind(tile);
    let c = tint(tile);
    let pen = of(c, 0.98);
    let lw = (r * 0.12).clamp(1.25, 2.25);
    let t = p.time as f32;
    match k {
        ink::WALL => {
            p.ui.rect(x - r, y - r + 0.1 * r, 2.0 * r, 2.0 * r, 0.13 * r, of(INK, 0.95));
            p.ui.grad(x - r, y - r, 2.0 * r, 1.84 * r, 0.12 * r, of([0.39, 0.49, 0.56], 1.0), of([0.17, 0.23, 0.32], 1.0));
            p.ui.stroke(x - r, y - r, 2.0 * r, 1.84 * r, 0.12 * r, 0.8, of(IVORY, 0.52));
            p.ui.line(x - 0.64 * r, y - 0.64 * r, x + 0.64 * r, y - 0.64 * r, 1.0, of(IVORY, 0.4));
            for s in [-1.0, 1.0] {
                p.ui.disc(x + s * r * 0.63, y + r * 0.46, lw * 0.55, of(INK, 0.45))
            }
        }
        ink::EMPTY => {
            p.ui.ring(x, y, r * 0.86, lw, of(c, 0.56));
            p.ui.line(x - r * 0.65, y + r * 0.65, x + r * 0.65, y - r * 0.65, lw, pen);
        }
        ink::START => {
            p.ui.glow(x, y, 1.5 * r, of(c, 0.38));
            p.ui.ring(x, y, 0.86 * r, lw, of(c, 0.65));
            for d in [-1.0, 1.0] {
                p.ui.line(x, y - 0.52 * r, x + d * r * 0.38, y + r * 0.41, lw, pen);
                p.ui.line(x, y + 0.18 * r, x + d * r * 0.38, y + r * 0.41, lw, pen);
            }
        }
        ink::GOAL => p.core(x, y, r * 0.82, 0.98, t),
        ink::CUBE => {
            p.ui.disc(x, y, 0.88 * r, of(c, 0.09));
            p.icon(Icon::Cube, x, y, r * 0.84, pen);
        }
        ink::PLATE => {
            p.ui.disc(x, y, 0.93 * r, of(c, 0.12));
            p.ui.ring(x, y, 0.84 * r, lw, pen);
            p.ui.ring(x, y, 0.58 * r, 1.0, of(c, 0.7));
            p.ui.disc(x, y, 0.29 * r, pen);
        }
        ink::DOOR => {
            p.ui.rect(x - r, y - r, 2.0 * r, 2.0 * r, 0.09 * r, of(c, 0.15));
            p.ui.stroke(x - r, y - r, 2.0 * r, 2.0 * r, 0.09 * r, lw, pen);
            for i in -1..=1 {
                let x = x + i as f32 * r * 0.47;
                p.ui.line(x, y - r, x, y + r, lw, pen)
            }
            p.ui.line(x - r, y, x + r, y, lw * 1.6, pen)
        }
        _ => {
            let angle = (tile - k) as f32 * FRAC_PI_2;
            let (sn, cs) = angle.sin_cos();
            let (dx, dy) = (-sn * r, cs * r);
            p.ui.rect(x - r, y - r, r * 2.0, r * 2.0, r * 0.13, of(INK, 0.93));
            p.ui.stroke(x - r, y - r, r * 2.0, r * 2.0, r * 0.13, 0.85, of(c, 0.6));
            p.ui.glow(x, y, 1.36 * r, of(c, 0.43));
            p.ui.arc_tilt(x, y, r * 0.78, lw, 0.0, TAU, 0.37, angle, pen);
            p.ui.line(
                x + dx * 0.9 - dy * 0.52,
                y + dy * 0.9 + dx * 0.52,
                x + dx * 0.9 + dy * 0.52,
                y + dy * 0.9 - dx * 0.52,
                lw,
                pen,
            );
            p.ui.disc(x + dx * 0.9, y + dy * 0.9, lw * 1.18, pen);
        }
    }
}

struct Desk {
    ox: f32,
    oy: f32,
    side: f32,
    x: f32,
    w: f32,
    head: f32,
    row: f32,
    foot: f32,
    u: f32,
}
impl Desk {
    fn fit(p: &Pen) -> Self {
        let [sl, st, sr, sb] = p.safe;
        let (aw, ah) = (p.w - sl - sr, p.h - st - sb);
        let wide = aw > ah * 1.12 && aw > 548.0 * p.u;
        let u = p.u.min(if wide { (ah / 328.0).min(aw / 620.0) } else { (ah / 474.0).min(aw / 328.0) }).max(0.12);
        let (cx, cy) = (sl + 0.5 * aw, st + 0.5 * ah);
        if wide {
            let w = (aw * 0.42).clamp(292.0 * u, 375.0 * u);
            let side = (aw - w - 62.0 * u).min(ah - 44.0 * u).min(500.0 * u);
            let ox = cx - (side + w + 34.0 * u) * 0.5;
            let x = ox + side + 34.0 * u + w * 0.5;
            let total = (ah - 14.0 * u).min(416.0 * u);
            let (head, foot) = (cy - total * 0.5 + 28.0 * u, cy + total * 0.5 - 24.0 * u);
            Self { ox, oy: cy - side * 0.5, side, x, w, head, row: cy - 18.0 * u, foot, u }
        } else {
            let w = (aw - 28.0 * u).min(424.0 * u);
            let side = (w - 18.0 * u).min(ah - 302.0 * u);
            let gap = ((ah - side - 302.0 * u) * 0.25).clamp(0.0, 28.0 * u);
            let total = side + 302.0 * u + 4.0 * gap;
            let oy = cy - total * 0.5 + 77.0 * u + gap;
            let foot = cy + total * 0.5 - 32.0 * u;
            Self { ox: cx - side * 0.5, oy, side, x: cx, w, head: oy - 46.0 * u - gap, row: oy + side + 37.0 * u + gap, foot, u }
        }
    }
}

impl Studio {
    fn paper(&mut self, p: &mut Pen, d: &Desk) {
        let Desk { ox: x, oy: y, side, u, .. } = *d;
        let step = side / WIDTH as f32;
        let q = p.press(id("paper"), x, y, side, side);
        let inside = |[a, b]: [f32; 2]| (x..x + side).contains(&a) && (y..y + side).contains(&b);
        let at =
            |[a, b]: [f32; 2]| (((a - x) / step) as usize).min(WIDTH - 1) + WIDTH * (((b - y) / step) as usize).min(WIDTH - 1);
        if self.menu == Menu::Shut && (q.down || q.clicked) && inside(q.at) {
            let mut hit = false;
            if q.fresh {
                self.stroke = None;
                if let Some(start) = p.touch.on(id("paper")).map(|f| f.start).filter(|c| inside(*c)) {
                    hit = self.stroke_to(at(start) + self.page * PAGE)
                }
            }
            if self.stroke_to(at(q.at) + self.page * PAGE) || hit {
                p.play(Kind::Tick, 0.55, 0.68 + (at(q.at) % WIDTH) as f32 * 0.06)
            }
        }
        if !q.down {
            self.stroke = None
        }
        let accent = if self.page == 1 {
            BRASS
        } else if self.page == 0 {
            BLUE
        } else {
            JADE
        };
        let b = 8.0 * u;
        p.ui.shade(x - b, y - b, side + b * 2.0, side + b * 2.0, b, 25.0 * u, of(INK, 0.84));
        p.ui.grad(
            x - b,
            y - b,
            side + b * 2.0,
            side + b * 2.0,
            b,
            of(mix(SLATE, accent, 0.04), 0.91),
            of([0.037, 0.067, 0.105], 1.0),
        );
        p.ui.stroke(x - b, y - b, side + b * 2.0, side + b * 2.0, b, 1.05, of(accent, 0.54));
        p.ui.stroke(x, y, side, side, 0.0, 1.0, of(accent, 0.58));
        for j in 0..=WIDTH {
            let a = x + j as f32 * step;
            let c = y + j as f32 * step;
            if j > 0 && j < WIDTH {
                p.ui.line(a, y, a, y + side, 1.0, of(BLUE, 0.21));
                p.ui.line(x, c, x + side, c, 1.0, of(BLUE, 0.21))
            }
            for i in 0..=WIDTH {
                let edge = j == 0 || j == WIDTH || i == 0 || i == WIDTH;
                p.ui.disc(
                    a,
                    y + i as f32 * step,
                    if edge { 1.5 * u } else { u },
                    of(if edge { accent } else { IVORY }, if edge { 0.91 } else { 0.4 }),
                );
            }
        }
        for i in 0..PAGE {
            let (a, c) = (x + (0.5 + (i % WIDTH) as f32) * step, y + (0.5 + (i / WIDTH) as f32) * step);
            let tile = self.plan.paper[i + self.page * PAGE];
            if tile != ink::EMPTY {
                stamp(p, tile, a, c, step * 0.419)
            } else if self.plan.four {
                // Tiny side-marks show the occupied layers without hiding this one.
                for j in 0..3 {
                    let other = self.plan.paper[i + j * PAGE];
                    if other != ink::EMPTY {
                        let off = (j as f32 - 1.0) * step * 0.23;
                        p.ui.stroke(
                            a + off - step * 0.065,
                            c - step * 0.066,
                            0.13 * step,
                            0.13 * step,
                            0.026 * step,
                            1.0,
                            of(tint(other), 0.54),
                        )
                    }
                }
            }
            if (q.down && inside(q.at) && i == at(q.at)) || (q.hover && p.touch.mouse.is_some_and(|m| at(m) == i)) {
                p.ui.rect(a - step * 0.5, c - step * 0.5, step, step, 2.0 * u, of(tint(self.brush), 0.15));
            }
        }
    }
    fn hint(&self) -> (&'static str, [f32; 3]) {
        if self.info.1 > 0.0 {
            return (self.info.0, BRASS);
        }
        if let Some(s) = self.plan.issue() {
            return (s, [1.0, 0.68, 0.54]);
        }
        (
            match self.brush {
                ink::GOLD | ink::BLUE => "同色门相通 · 再点转向，亮边是入口",
                ink::START => "点格子移动起点 · 出生时朝向纸的上方",
                ink::GOAL => "点格子移动出口 · 所有踏板须同时压下",
                ink::CUBE => "试玩时搬起方块，可以压住踏板",
                ink::PLATE | ink::DOOR => "同时压住所有踏板，闸门才会打开",
                ink::EMPTY => "拖动擦除 · 起点与出口只能移位",
                _ if self.plan.four => "三页沿 W 轴相叠 · 小方框标出别页的物体",
                _ if self.plan.echo => "试玩时倒流时间，留下过去的自己",
                _ => "选择画笔，点格子放置 · 拖动可连画墙",
            },
            IVORY,
        )
    }
    fn tools(&mut self, p: &mut Pen, d: &Desk, action: &mut Action) {
        let Desk { x, w, head: y, row, foot, u, .. } = *d;
        let l = x - w * 0.5;
        if p.orb(id("back"), l + 19.0 * u, y, 17.0 * u, Icon::Back, 0.0).clicked {
            *action = Action::Back
        }
        if p.orb(id("view"), l + w - 19.0 * u, y, 17.0 * u, Icon::Eye, 0.0).clicked {
            *action = Action::Look
        }
        let name = &self.plan.name;
        let px = (17.5 * u).min((w - 110.0 * u) / (name.chars().count() as f32 * 1.1));
        let a = p.press(id("rename"), l + 44.0 * u, y - 24.0 * u, w - 88.0 * u, 48.0 * u);
        p.spaced(x, y - 2.0 * u, px, 0.1, name, Align::Center, of(if a.down { BRASS } else { IVORY }, 0.96));
        let desc = match self.slot {
            None => "临时图纸",
            Some(i) => ["图册 一", "图册 二", "图册 三"][i],
        };
        let mark = if self.won() {
            "已解开"
        } else if self.carried.as_ref() == Some(&self.plan) {
            "随档已解"
        } else if self.plan.issue().is_some() {
            "待补全"
        } else {
            "待试玩"
        };
        p.spaced(
            x,
            y + 17.0 * u,
            11.0 * u,
            0.05,
            &format!("{desc}  ·  {}  ·  {mark}", MOOD[self.plan.mood as usize]),
            Align::Center,
            of(BRASS, 0.9),
        );
        if a.clicked {
            *action = Action::Rename
        }
        let mid = w - 150.0 * u;
        let inside = if self.plan.four { &["W−", "W0", "W+"][..] } else { &["正面"][..] };
        if let Some(i) =
            p.choice(id("layer"), l + 72.0 * u, row - 15.0 * u, mid, 30.0 * u, inside, if self.plan.four { self.page } else { 0 })
        {
            self.page = i;
            self.info.1 = 0.0;
            self.dirty = true;
        }
        if p.pill(id("four"), l, row - 15.0 * u, 63.0 * u, 30.0 * u, if self.plan.four { "四维" } else { "三维" }, self.plan.four)
        {
            if self.plan.four && !self.plan.flat() {
                self.say("请先擦空两张侧页，再收起第四维")
            } else {
                self.change(|p| p.four = !p.four);
                self.page = 1;
            }
        }
        if p.pill(
            id("echo"),
            l + w - 69.0 * u,
            row - 15.0 * u,
            69.0 * u,
            30.0 * u,
            if self.plan.echo { "回声 开" } else { "回声 关" },
            self.plan.echo,
        ) {
            self.change(|p| p.echo = !p.echo);
            self.say(if self.plan.echo { "时间回溯开启 · 可与过去的自己合力" } else { "已关闭回溯" })
        }
        let (hint, tint) = self.hint();
        let dy = (foot - row) / 4.0;
        let size = (12.0 * u).min(w / hint.chars().count() as f32);
        p.text(x, row + 0.92 * dy, size, hint, Align::Center, of(tint, 0.89));
        let tile = w / 5.0;
        for i in 0..10 {
            let (a, c) = (l + tile * (i % 5) as f32, row + (1.68 + (i / 5) as f32 * 1.1) * dy);
            let (ty, title) = TOOLS.get(i).copied().unwrap_or((u8::MAX, "天色"));
            let selected = ty == self.brush;
            let q = p.press(if i == 9 { id("mood") } else { nth(id("brush"), ty as usize) }, a, c - 0.53 * dy, tile, dy * 1.06);
            let warm = selected || q.down;
            let colour = if warm { BRASS } else { IVORY };
            p.ui.rect(
                a + 3.0 * u,
                c - dy * 0.52,
                tile - 6.0 * u,
                dy * 1.05,
                8.0 * u,
                of(
                    if selected { BRASS } else { SLATE },
                    if warm {
                        0.17
                    } else if q.hover {
                        0.78
                    } else {
                        0.35
                    },
                ),
            );
            if selected {
                p.ui.stroke(a + 3.0 * u, c - dy * 0.52, tile - 6.0 * u, dy * 1.05, 8.0 * u, 1.2, of(BRASS, 0.86))
            }
            let r = (dy * 0.245).min(10.2 * u);
            if i == 9 {
                p.sphere(a + tile * 0.5, c - dy * 0.133, r, 1.0, self.plan.mood as f32 + 1.4)
            } else {
                stamp(p, ty, a + tile * 0.5, c - dy * 0.133, r)
            }
            p.text(a + tile * 0.5, c + dy * 0.39, 11.6 * u, title, Align::Center, of(colour, 0.96));
            if q.clicked {
                p.play(Kind::Tick, 0.7, 1.15);
                if i == 9 {
                    *action = Action::Mood
                } else {
                    self.brush = ty;
                    self.info.1 = 0.0
                }
            }
        }
        for (i, k) in ["undo", "redo"].iter().enumerate() {
            let can = if i == 0 { !self.undo.is_empty() } else { !self.redo.is_empty() };
            let a = l + (i as f32 + 0.5) * 41.0 * u;
            let q = p.press(id(k), a - 19.0 * u, foot - 19.0 * u, 38.0 * u, 38.0 * u);
            let col = of(IVORY, if can { 0.95 } else { 0.27 });
            let s = if i == 0 { 1.0 } else { -1.0 };
            let r = 7.7 * u;
            let (lo, hi) = if i == 0 { (-FRAC_PI_2, 2.45) } else { (-2.45 - 2.0 * FRAC_PI_2, -FRAC_PI_2) };
            p.ui.arc(a, foot, r, 1.55, lo, hi, col);
            for j in [-1.0, 1.0] {
                p.ui.line(a - 0.37 * r * s, foot - r, a + 0.15 * r * s, foot - r + 0.55 * r * j, 1.55, col)
            }
            if can && (q.clicked || (p.touch.struck(Key::Z) && p.touch.key(Key::Shift) == (i == 1))) {
                self.turn_back(i == 1);
                p.play(Kind::Tick, 0.65, 0.96);
            }
        }
        let b = (w - 85.0 * u) / 3.0;
        let start = l + 85.0 * u;
        if p.pill(id("book"), start, foot - 17.5 * u, b - u * 6.0, 35.0 * u, "图册", false) {
            self.menu = Menu::Book
        }
        if p.pill(id("send"), start + b, foot - 17.5 * u, b - u * 6.0, 35.0 * u, "分享", false) {
            self.menu = Menu::Send
        }
        if p.pill(id("test"), start + b * 2.0, foot - 17.5 * u, b, 35.0 * u, "试玩", true) || p.touch.struck(Key::Enter) {
            *action = Action::Play
        }
    }
    pub(super) fn draw(&mut self, p: &mut Pen, action: &mut Action) {
        let desk = Desk::fit(p);
        let base = [
            [0.085, 0.14, 0.21],
            [0.11, 0.10, 0.21],
            [0.21, 0.13, 0.15],
            [0.22, 0.15, 0.15],
            [0.14, 0.09, 0.18],
            [0.04, 0.15, 0.19],
            [0.13, 0.17, 0.20],
            [0.19, 0.095, 0.08],
        ][self.plan.mood as usize];
        p.ui.grad(-2.0, -2.0, p.w + 4.0, p.h + 4.0, 0.0, of(base, 1.0), of(INK, 1.0));
        let center = (desk.ox + 0.5 * desk.side, desk.oy + 0.5 * desk.side);
        let r = desk.side;
        p.ui.glow(center.0, center.1, 1.2 * r, of(BLUE, 0.072));
        for i in 0..5 {
            p.ui.ring(center.0, center.1, r * (0.52 + i as f32 * 0.16), 0.7, of(BLUE, 0.083));
        }
        for i in 0..90 {
            let x = ((i * 113 + 51) % 103) as f32 / 103.0;
            let y = ((i * i * 47 + 17 * i + 5) % 127) as f32 / 127.0;
            let a = 0.27 + 0.16 * (p.time as f32 * 0.72 + i as f32).sin();
            p.ui.disc(x * p.w, y * p.h, (0.55 + (i % 3) as f32 * 0.32) * desk.u, of(IVORY, a))
        }
        self.paper(p, &desk);
        if self.menu == Menu::Shut { self.tools(p, &desk, action) } else { self.sheet(p, action) }
    }
}
