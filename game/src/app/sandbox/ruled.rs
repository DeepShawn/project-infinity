//! What a program that rules the universe shows and sounds like, and how it hears the hand.

use super::*;
use crate::{app::scribe::tone, sandbox::{book::*, realm::{Finger, Mark, round, title}}};
use inf_core::{Quat, math::v4};
use inf_renderer::text::DOTS;
use inf_script::{COLOURS, tidy};

/// What a new page begins with.
pub const FIRST: &str = "// 我的律文：每次触碰，生出一颗星\n律 触碰(处) {\n  造(岩石, 处)\n}";

/// What the screen remembers about the program.
#[derive(Default)]
pub struct Stage {
    looked: Option<(V4, Option<f64>, Option<f64>)>, pub turn: Option<Quat>,
    /// Where notes were last played: the history and its tick.
    heard: (usize, u64),
    /// The finger that belongs to the program: where it came down, and on what.
    pub hand: Option<(i64, V4, u32)>,
    /// The little screen: whether it is large, where it lies in the atlas, and what is on it.
    big: Option<bool>, uv: [f32; 4], drawn: u64,
    /// Won or lost: whether one has heard of it, and whether the card has been put away.
    told: bool, shut: bool,
    /// How the device was held when it was first felt, and what the thumb says instead.
    rest: Option<[f32; 3]>, pad: [f32; 2], sensing: bool, basis: u32,
}
fn digest(b: &[u8]) -> u64 { hash::StateHasher::new().bytes(b).finish() }
/// How far away the eye has to be to see a field as wide as two and as high as three. Names lie
/// over the upper edge, so only `part` of the height counts.
pub fn fit(tan: [f64; 2], part: f64) -> f64 { (1.0 / tan[0]).max(1.5 / (part * tan[1])) }

impl Sandbox {
    /// Whether the program hears taps, and whether every movement of a finger belongs to it.
    pub fn ears(&self) -> (bool, bool) { self.w.mind().filter(|m| m.show.over.is_none() && m.machine.broken.is_none()).map_or((false, false), |m| (m.law.takes_tap(), m.law.takes_finger())) }
    /// Whether the hand is the program's, one way or another.
    pub fn listens(&self) -> bool { self.w.mind().is_some_and(|m| m.law.takes_tap() || m.law.takes_finger() || m.law.leans || m.law.takes_dots()) }
    fn tell(&mut self, f: Finger) {
        if speed(self.w.lever) == 0.0 { if f.what == 0 || f.what == 2 || f.what == 4 { self.say("时间停着，律文听不见。") } return }
        match self.w.touch(f) { Acted::Forked => self.say("过去变了。旧的未来还在，它成了另一条时间线。"), Acted::Full => self.say("时间线已经太多。先在「存取」里放下一条。"), Acted::Done => {} }
    }
    /// Gives a free finger to the program. Returns whether the camera and the tools leave it alone.
    pub fn listen(&mut self, q: &Pointer, at: &dyn Fn([f32; 2]) -> [f64; 2], grab: f64) -> bool {
        let (tap, all) = self.ears();
        if !(tap || all) { self.stage.hand = None; return false }
        let step = self.w.many.cur().now.step;
        let spot = |s: &Sandbox, p: [f32; 2]| round(s.eye.point(s.w.now(), at(p)).ext(s.eye.w), step);
        if q.fresh { self.stage.hand = Some((q.id, spot(self, q.start), self.under(at(q.start), grab).unwrap_or(0))) }
        let Some((_, from, on)) = self.stage.hand.filter(|h| h.0 == q.id) else { return all };
        if q.lost { self.stage.hand = None; return all }
        if q.up {
            self.stage.hand = None;
            let short = !q.moved && q.age < 0.6;
            if tap && short { self.tell(Finger { what: 0, at: from, from, on }) }
            if all { let here = spot(self, q.pos); self.tell(Finger { what: 2, at: here, from, on }) }
            return all || short;
        }
        if all { let here = spot(self, q.pos); self.tell(Finger { what: 1, at: here, from, on }) }
        // To one that hears taps only, a finger that moves is still the hand that turns the world.
        all
    }
    /// The camera goes where the program says, as soon as it says something new.
    pub fn look(&mut self, dt: f64) {
        let look = self.w.mind().and_then(|m| m.show.look);
        if look != self.stage.looked && let Some((at, far, above)) = look {
            let (old, from) = (self.stage.looked, self.eye.middle(self.w.now()));
            (self.eye.focus, self.eye.at, self.eye.slide) = (None, at.xyz(), from - at.xyz());
            if let Some(f) = far && old.is_none_or(|o| o.1 != far) { self.eye.to = Some(m::log10(f * fit(self.tan, self.part))) }
            if let Some(a) = above && old.is_none_or(|o| o.2 != above) { self.stage.turn = Some(Quat::axis_angle(V3::X, -a.to_radians())) }
        }
        self.stage.looked = look;
        if let Some(q) = self.stage.turn {
            self.eye.rot = self.eye.rot.slerp(q, 1.0 - m::exp(-5.0 * dt));
            if (self.eye.rot.rot(V3::Z) - q.rot(V3::Z)).len() + (self.eye.rot.rot(V3::X) - q.rot(V3::X)).len() < 2e-4 { self.eye.rot = q; self.stage.turn = None }
        }
    }
    /// Another program, or the same from its beginning: everything about the last one is forgotten.
    pub fn afresh(&mut self) { let uv = self.stage.uv; self.stage = Stage { uv, rest: self.stage.rest, ..Stage::default() }; self.pick = None; self.aim = false; self.drag = None; self.tool = None }

    /// Lines, circles and words that the program puts into space.
    pub fn marks(&self, p: &mut Pen) {
        let Some(mind) = self.w.mind() else { return };
        let c = self.w.now();
        let ([vx, vy, vw, vh], tan, u) = (self.win, self.tan, p.u);
        let at = |q: V3| { let s = self.eye.see(c, q); let (x, y) = (s.x / tan[0], s.y / tan[1]); (s.z > 0.0 && x.abs() < 12.0 && y.abs() < 12.0).then_some([vx + vw * (0.5 + 0.5 * x as f32), vy + vh * (0.5 - 0.5 * y as f32)]) };
        // What lies elsewhere along the fourth axis is faint.
        let far = 0.10 * self.eye.d();
        let near = |w: f64| if c.laws.dim == 4 { (1.0 / (1.0 + ((w - self.eye.w) / far).powi(2))) as f32 } else { 1.0 };
        for k in &mind.show.marks {
            match k {
                Mark::Line { from, to, tint } => if let (Some(a), Some(b)) = (at(from.xyz()), at(to.xyz())) { let t = tone(COLOURS[*tint as usize & 15]); p.ui.line2(a[0], a[1], b[0], b[1], 1.6, of(t, 0.85 * near(from.w)), of(t, 0.85 * near(to.w))) },
                Mark::Ring { at: q, radius, tint } => {
                    let t = of(tone(COLOURS[*tint as usize & 15]), 0.9 * near(q.w));
                    let n = 44;
                    let spot = |i: i32| { let a = i as f64 * m::TAU / n as f64; at(q.xyz() + inf_core::v3(m::cos(a), 0.0, m::sin(a)) * *radius) };
                    let mut a = spot(0);
                    for i in 1..=n { let b = spot(i); if let (Some(a), Some(b)) = (a, b) { p.ui.line(a[0], a[1], b[0], b[1], 1.5, t) } a = b }
                }
                Mark::Word { at: q, text, tint } => if let Some(a) = at(q.xyz()) { let k = 0.97 * near(q.w); let w = p.width(text, 13.0 * u); p.ui.shade(a[0] - 0.5 * w - 5.0 * u, a[1] - 9.0 * u, w + 10.0 * u, 18.0 * u, 9.0 * u, 9.0 * u, of(INK, 0.5 * k)); p.text(a[0], a[1] + 4.6 * u, 13.0 * u, text, Align::Center, of(tone(COLOURS[*tint as usize & 15]), k)); },
            }
        }
    }
    /// The little screen of a hundred and twenty-eight dots, a machine inside the machine.
    pub fn board(&mut self, p: &mut Pen, [l, t, r, b]: [f32; 4]) {
        let Some(mind) = self.w.mind().filter(|m| m.machine.screen.len() == (DOTS * DOTS) as usize) else { return };
        let (c, u) = (self.w.now(), p.u);
        let alone = c.bodies.is_empty() && c.dust.is_empty();
        let big = self.stage.big.unwrap_or(alone);
        let hears = mind.law.takes_dots() && mind.show.over.is_none();
        let key = hash::seed(digest(&mind.machine.screen), p.glyphs.epoch as u64) | 1;
        if key != self.stage.drawn { self.stage.uv = p.glyphs.dots(p.gpu, 0, &mind.machine.screen); self.stage.drawn = key }
        let dt = p.dt;
        let k = smooth(p.touch.ease(id("board-big"), if big { 1.0 } else { 0.0 }, 9.0, dt));
        let large = (r - l - 104.0 * u).min(b - t - 128.0 * u).min(430.0 * u);
        let side = 88.0 * u + (large - 88.0 * u) * k;
        let (x0, y0) = (l + 16.0 * u, t + 62.0 * u);
        let (x1, y1) = (0.5 * (l + r) - 0.5 * large, t + 72.0 * u + 0.42 * (b - t - 128.0 * u - large).max(0.0));
        let (x, y) = (x0 + (x1 - x0) * k, y0 + (y1 - y0) * k);
        let rim = (4.0 + 5.0 * k) * u;
        p.ui.shade(x - rim, y - rim, side + 2.0 * rim, side + 2.0 * rim, 10.0 * u, 18.0 * u, of(INK, 0.7));
        p.ui.rect(x - rim, y - rim, side + 2.0 * rim, side + 2.0 * rim, 9.0 * u, of([0.055, 0.058, 0.080], 1.0));
        p.ui.stroke(x - rim, y - rim, side + 2.0 * rim, side + 2.0 * rim, 9.0 * u, 1.2, of(BRASS, 0.6));
        p.ui.dots(x, y, side, side, 2.0 * u, self.stage.uv, [1.0; 4]);
        let q = p.press(id("board"), x, y, side, side);
        if big && hears {
            if let Some(f) = p.touch.on(id("board")).filter(|f| !f.up || f.fresh).copied() {
                let at = |v: f32, o: f32| (((v - o) / side * DOTS as f32).clamp(0.0, DOTS as f32 - 0.25) * 4.0).floor() as f64 / 4.0;
                let at = v4(at(f.pos[0], x), at(f.pos[1], y), 0.0, 0.0);
                self.tell(Finger { what: if f.fresh { 4 } else { 3 }, at, from: at, on: 0 });
            }
        } else if q.clicked && !(big && alone) { self.stage.big = Some(!big); p.play(Kind::Tick, 1.0, 1.1) }
        if big && hears && !alone && p.orb(id("board-less"), x + side + rim, y - rim, 12.0 * u, Icon::Minus, 0.0).clicked { self.stage.big = Some(false) }
    }
    /// Won or lost. The lever stays free: time may have an answer.
    /// Returns whether the card is there.
    pub fn verdict(&mut self, p: &mut Pen, [l, t, r, b]: [f32; 4]) -> bool {
        let Some((won, text)) = self.w.mind().and_then(|m| m.show.over.clone()) else { (self.stage.told, self.stage.shut) = (false, false); p.touch.forget(id("verdict-up")); return false };
        if !self.stage.told { self.stage.told = true; if won { p.play(Kind::Goal, 1.0, 1.0) } else { p.play(Kind::Paradox, 0.6, 0.8) } self.buzz = self.buzz.max(if won { 30 } else { 60 }) }
        if self.stage.shut { return false }
        let (u, dt) = (p.u, p.dt);
        let k = smooth(p.touch.ease_from(id("verdict-up"), 0.0, 1.0, 5.0, dt));
        // Below the field of the game, or beside it.
        let side = !p.portrait() && self.desk.is_none();
        let bw = if side { 0.33 * (r - l) } else { r - l - 60.0 * u }.min(300.0 * u);
        let n = p.lines(&text, 13.0 * u, bw - 40.0 * u) as f32;
        let bh = 108.0 * u + n * 20.0 * u;
        let (mid, y) = (if side { l + 0.19 * (r - l) } else { 0.5 * (l + r) }, if side { t + 0.52 * (b - t) - 0.5 * bh } else { b - 38.0 * u - bh } + 18.0 * u * (1.0 - k));
        p.ui.alpha = k;
        p.touch.area(id("verdict"), mid - 0.5 * bw, y, bw, bh);
        p.panel(mid - 0.5 * bw, y, bw, bh);
        p.spaced(mid, y + 36.0 * u, 21.0 * u, 0.3, if won { "成了" } else { "没成" }, Align::Center, of(if won { BRASS } else { IVORY }, 1.0));
        p.para(mid, y + 62.0 * u, bw - 40.0 * u, 13.0 * u, 1.54, &text, Align::Center, of(IVORY, 0.85));
        let (py, pw) = (y + bh - 43.0 * u, 0.5 * (bw - 46.0 * u));
        let again = p.pill(id("retry"), mid - pw - 5.0 * u, py, pw, 30.0 * u, "再来一次", !won);
        let stay = p.pill(id("stay"), mid + 5.0 * u, py, pw, 30.0 * u, "继续看", false);
        p.ui.alpha = 1.0;
        if stay { self.stage.shut = true }
        if again { self.restart() }
        true
    }
    /// The program and its universe from the beginning.
    pub fn restart(&mut self) { if self.w.again() { self.afresh() } else { self.say("时间线已经太多。先在「存取」里放下一条。") } }
    /// How the device leans, for a program that asks. Without a sensor a bead under the thumb says it.
    pub fn lean_pad(&mut self, cx: &mut Cx, [l, _, _, b]: [f32; 4]) {
        if !self.w.mind().is_some_and(|m| m.law.leans && m.show.over.is_none()) { self.stage.rest = None; return }
        use crate::app::motion::TILT;
        if self.stage.sensing && cx.touch.motion.watch(TILT).failed() {
            self.stage.sensing = false;
        }
        if self.stage.basis != cx.touch.motion.basis {
            self.stage.rest = None;
            self.stage.basis = cx.touch.motion.basis;
        }
        let felt = cx.touch.motion.tilt.filter(|_| self.stage.sensing);
        let mut want = false;
        {
            let mut p = cx.pen();
            let (u, dt) = (p.u, p.dt);
            let (x, y, r) = (l + 58.0 * u, b - 92.0 * u, 36.0 * u);
            let q = p.press(id("lean-pad"), x - r, y - r, 2.0 * r, 2.0 * r);
            let key = |p: &Pen, a: Key, b: Key| p.touch.key(a) as i32 as f32 - p.touch.key(b) as i32 as f32;
            let keys = if self.desk.is_some() { [0.0; 2] } else { [key(&p, Key::Right, Key::Left) + key(&p, Key::D, Key::A), key(&p, Key::Down, Key::Up) + key(&p, Key::S, Key::W)] };
            let mut to = keys;
            if let Some(g) = felt {
                // However it was held at first counts as level.
                let o = *self.stage.rest.get_or_insert(g);
                to = [to[0] + (g[0] - o[0]) * 1.6, to[1] - (g[1] - o[1]) * 1.6];
                if q.clicked && q.age < 0.3 { self.stage.rest = Some(g) }
            }
            if q.down && (q.age > 0.12 || q.by != [0.0; 2]) { to = [(q.at[0] - x) / r, (q.at[1] - y) / r] }
            let n = to[0].hypot(to[1]).max(1.0);
            let k = 1.0 - (-14.0 * dt).exp();
            for (v, t) in self.stage.pad.iter_mut().zip(to) { *v += (t / n - *v) * k }
            let [a, c] = self.stage.pad;
            p.ui.shade(x - r, y - r, 2.0 * r, 2.0 * r, r, 14.0 * u, of(INK, 0.55));
            p.ui.disc(x, y, r, of(INK, 0.35));
            p.ui.ring(x, y, r, 1.2, of(BRASS, 0.55));
            p.ui.ring(x, y, 0.36 * r, 0.8, of(IVORY, 0.3));
            for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] { p.ui.line(x + dx * 0.80 * r, y + dy * 0.80 * r, x + dx * r, y + dy * r, 1.0, of(BRASS, 0.7)) }
            p.ui.line2(x, y, x + a * 0.74 * r, y + c * 0.74 * r, 1.6, of(BRASS, 0.1), of(BRASS, 0.9));
            p.ui.glow(x + a * 0.74 * r, y + c * 0.74 * r, 14.0 * u, of(BRASS, 0.35));
            p.ui.disc(x + a * 0.74 * r, y + c * 0.74 * r, 7.0 * u, of(IVORY, 0.97));
            if cx.host.caps().motion {
                let mut p = cx.pen();
                want = p.pill(id("feel"), x - 34.0 * u, y - r - 34.0 * u, 68.0 * u, 26.0 * u,
                    if self.stage.sensing { "用手指" } else { "用倾斜" }, self.stage.sensing)
            }
        }
        if want {
            self.stage.sensing = !self.stage.sensing;
            self.stage.rest = None;
            if self.stage.sensing { cx.touch.motion.request(TILT) }
        }
        // The screen lies in the plane of the world, seen from above.
        let [a, c] = self.stage.pad;
        self.w.held(inf_core::v3(a as f64, -(1.0 - (a * a + c * c).min(1.0) as f64).sqrt(), c as f64));
    }
    /// The notes of this moment. Five tones to the octave: whatever comes together sounds well.
    pub fn chimes(&mut self, cx: &mut Cx) {
        let here = (self.w.many.active, self.w.tick());
        let on = here.0 != self.stage.heard.0 || here.1 > self.stage.heard.1;
        if here == self.stage.heard { return }
        self.stage.heard = here;
        let Some(m) = self.w.mind().filter(|_| on && self.w.goal.is_none()) else { return };
        for (n, g) in m.show.notes.iter().take(5) {
            let n = n.round() as i32;
            let half = [0, 2, 4, 7, 9][n.rem_euclid(5) as usize] + 12 * n.div_euclid(5);
            cx.sound.push(Sound::Hit(inf_audio::Hit { kind: Kind::Bell, gain: *g as f32, pan: 0.0, pitch: 2f32.powf(half as f32 / 12.0).clamp(0.15, 8.0) }));
        }
        self.buzz = self.buzz.max(m.show.buzz);
    }

    // ---- the desk and the shelf ------------------------------------------------------------------------
    /// Opens the desk on the program that rules here. Where there is none, a new one begins at once.
    pub fn write(&mut self) {
        let old = self.w.text().to_string();
        let new = old.trim().is_empty();
        let text = if new { FIRST.to_string() } else { old };
        self.desk = Some(Scribe::new(&text, !new));
        if new && self.w.teach(&tidy(&text), false).is_ok() { self.afresh(); if let Some(d) = &mut self.desk { d.begun() } }
        (self.pick, self.tool, self.aim, self.sheet) = (None, None, false, Sheet::None);
        self.said.clear();
    }
    /// Keeps what was written.
    pub fn shelve(&mut self, cx: &mut Cx) {
        let text = self.desk.as_ref().map_or_else(|| self.w.text().to_string(), |d| d.page.text.clone());
        let r = self.w.recipe;
        if self.books(cx).keep(Own { scene: r.scene, seed: r.seed, text }) { let b = self.shelf.as_ref().unwrap().store(); cx.host.save("scripts", Some(&b)) }
    }
    pub fn books(&mut self, cx: &mut Cx) -> &mut Shelf { self.shelf.get_or_insert_with(|| cx.host.load("scripts").and_then(|b| Shelf::load(&b)).unwrap_or_default()) }
    /// A universe that begins with a program.
    pub fn ruled(scene: usize, seed: u64, text: &str, tier: usize) -> Sandbox {
        let mut s = Sandbox::start(scene, seed, tier);
        s.said.clear();
        // The scene begins, and in its first moment the program does.
        s.w.live(1.0 / 60.0);
        if s.w.teach(text, false).is_err() { s.desk = Some(Scribe::new(text, false)) }
        let (_, line) = title(text);
        if !line.is_empty() { s.say(line) }
        s
    }
    /// The programs that came with the game, and one's own. Returns the universe that was chosen.
    pub fn shelves(&mut self, p: &mut Pen, [l, t, r, b]: [f32; 4], tier: usize) -> Option<Sandbox> {
        let u = p.u;
        let mut next = None;
        let running = self.w.mind().is_some();
        let bw = 0.5 * (r - l - 10.0 * u);
        if p.pill(id("pen"), l, t, bw, 34.0 * u, if running { "打开书桌" } else { "写新的律文" }, false) { self.write(); return None }
        if running { if p.pill(id("lift"), r - bw, t, bw, 34.0 * u, "收起律文", false) { let _ = self.w.teach("", false); self.afresh(); self.say("律文收起来了。宇宙还在，按它自己的样子走下去。"); self.sheet = Sheet::None; return None } }
        else if p.pill(id("blank"), r - bw, t, bw, 34.0 * u, "在空无里写", false) { let mut s = Sandbox::start(scenes::find("void").unwrap(), 1, tier); s.w.live(1.0 / 60.0); s.write(); return Some(s) }
        let own = self.shelf.as_ref().map_or(vec![], |s| s.list.clone());
        let (row, head) = (45.0 * u, 26.0 * u);
        let (y0, y1) = (t + 44.0 * u, b);
        let tall = head + BOOK.len() as f32 * row + if own.is_empty() { 0.0 } else { head + own.len() as f32 * row };
        p.touch.area(id("pages"), l - 10.0 * u, y0, r - l + 20.0 * u, y1 - y0);
        let mut by = p.touch.on(id("pages")).filter(|q| !q.up).map_or(0.0, |q| -q.by()[1]);
        if p.touch.hover(l, y0, r - l, y1 - y0) { by += p.touch.wheel[1] }
        p.ui.clip = [l - 12.0 * u, y0, r + 12.0 * u, y1];
        let mut y = y0 - self.pages;
        let now = tidy(self.w.text());
        let mut lose = None;
        let mut rows: Vec<(Option<usize>, &str, u8, u64)> = BOOK.iter().map(|b| (None, b.text, scenes::find(b.scene).unwrap_or(0) as u8, 7)).collect();
        rows.extend(own.iter().enumerate().map(|(i, o)| (Some(i), o.text.as_str(), o.scene, o.seed)));
        for (i, (mine, text, scene, seed)) in rows.iter().enumerate() {
            if i == 0 || *mine == Some(0) { p.text(l, y + 17.0 * u, 11.5 * u, if mine.is_some() { "你写的" } else { "随游戏而来" }, Align::Left, of(BRASS, 0.85)); y += head }
            let cy = y + 0.5 * row;
            y += row;
            if cy < y0 - row || cy > y1 + row { continue }
            // Only what can be seen can be touched.
            let (a, z) = ((cy - 0.5 * row).max(y0), (cy + 0.5 * row).min(y1));
            let wide = r - l + 16.0 * u - if mine.is_some() { 40.0 * u } else { 0.0 };
            let n = nth(id("page"), i);
            if z > a { p.touch.area(n, l - 8.0 * u, a, wide, z - a) }
            if let Some(q) = p.touch.on(n).filter(|q| !q.up) { by -= q.by()[1] }
            let down = p.touch.held(n);
            let here = running && now == tidy(text);
            if down || here { p.ui.rect(l - 8.0 * u, cy - 0.5 * row + 1.0, wide, row - 2.0, 8.0 * u, of(BRASS, if down { 0.16 } else { 0.08 })) }
            let (name, line) = title(text);
            sign(p, l + 11.0 * u, cy, 11.0 * u, text);
            p.text(l + 34.0 * u, cy - 1.5 * u, 14.0 * u, if name.is_empty() { "无名" } else { name }, Align::Left, of(IVORY, 0.95));
            let most = wide - 46.0 * u;
            let px = 10.5 * u;
            let mut s: String = line.into();
            if p.width(&s, px) > most { while p.width(&s, px) > most - px { s.pop(); } s.push('…') }
            p.text(l + 34.0 * u, cy + 13.0 * u, px, &s, Align::Left, of(IVORY, 0.55));
            if let Some(k) = mine && z - a > 0.7 * row && p.orb(nth(id("burn"), *k), r - 8.0 * u, cy, 11.0 * u, Icon::Trash, 0.0).clicked { lose = Some(*k) }
            if p.touch.clicked(n) && p.touch.on(n).is_some_and(|q| !q.moved) { p.play(Kind::Arrive, 0.9, 1.0); next = Some(Sandbox::ruled(*scene as usize, if mine.is_none() { hash::seed(*seed, p.time.to_bits()) } else { *seed }, text, tier)) }
        }
        p.ui.clip = [-1e6, -1e6, 1e6, 1e6];
        self.pages = (self.pages + by).clamp(0.0, (tall - (y1 - y0)).max(0.0));
        if tall > y1 - y0 { let k = (y1 - y0) / tall; p.ui.rect(r + 9.0 * u, y0 + self.pages * k, 2.0, (y1 - y0) * k, 1.0, of(BRASS, 0.35)) }
        if let Some(k) = lose && let Some(s) = &mut self.shelf { s.list.remove(k); self.lost_page = true }
        next
    }
}
/// A seal for a program: its words as marks round a circle, so that no two look the same.
fn sign(p: &mut Pen, x: f32, y: f32, r: f32, text: &str) {
    let h = digest(text.as_bytes());
    let n = 5 + (h % 5) as i32;
    let step = 1 + (h >> 8) as i32 % (n / 2);
    p.ui.ring(x, y, r, 1.0, of(BRASS, 0.55));
    let at = |k: i32| { let a = k as f32 / n as f32 * std::f32::consts::TAU - 1.57; [x + a.cos() * r * 0.82, y + a.sin() * r * 0.82] };
    for k in 0..n { let (a, b) = (at(k), at(k + step)); p.ui.line(a[0], a[1], b[0], b[1], 0.9, of(IVORY, 0.62)); if h >> (16 + k) & 1 == 1 { p.ui.disc(a[0], a[1], 1.9, of(BRASS, 0.95)) } }
    if h >> 40 & 1 == 1 { p.ui.disc(x, y, 0.18 * r, of(BRASS, 0.9)) }
}
