//! The look of the interface: ivory, brass and ink, thin lines and arcs, like an armillary sphere.

use super::touch::*;
use inf_audio::{Cmd, Hit, Kind};
use inf_renderer::{Align, Ui, text::Text, ui::Rgba};

pub const IVORY: [f32; 3] = [0.96, 0.93, 0.86];
pub const BRASS: [f32; 3] = [0.88, 0.71, 0.42];
pub const INK: [f32; 3] = [0.030, 0.036, 0.058];
pub const BLUE: [f32; 3] = [0.46, 0.76, 1.0];
pub const RED: [f32; 3] = [1.0, 0.45, 0.32];
pub const fn of(c: [f32; 3], a: f32) -> Rgba { [c[0], c[1], c[2], a] }
pub fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
pub fn smooth(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Fades in, stays, fades out: `t` seconds after the beginning.
pub fn swell(t: f32, fade: f32, stay: f32, out: f32) -> f32 { smooth(t / fade).min(1.0 - smooth((t - fade - stay) / out)) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon { Back, Close, Check, Pause, Play, Hourglass, Down, Throw, Rings, Eye, Fork, Plus, Minus, Trash, Share, Gear, Star, Planet, Hole, Undo, Gate, Cube, Tilt, Turn, Spark, Code, List, Link, Reset, Next, Phone, Save, Open, Move, Paint, Sound, Copy }

pub struct Pen<'a> {
    pub ui: &'a mut Ui, pub glyphs: &'a mut Text, pub touch: &'a mut Touch, pub sound: &'a mut Vec<Cmd>,
    pub dt: f32, pub time: f64, pub w: f32, pub h: f32, /** Left, top, right, bottom: covered by notches and bars. */ pub safe: [f32; 4],
    /// The unit of the layout: 1 on a phone.
    pub u: f32,
}
/// How something is being touched.
#[derive(Clone, Copy, Debug, Default)]
pub struct Press { pub clicked: bool, pub down: bool, pub hover: bool, pub by: [f32; 2], pub at: [f32; 2], pub fresh: bool, pub age: f32 }

impl Pen<'_> {
    pub fn portrait(&self) -> bool { self.h >= self.w }
    pub fn play(&mut self, kind: Kind, gain: f32, pitch: f32) { self.sound.push(Cmd::Hit(Hit { kind, gain, pan: 0.0, pitch })) }
    // ---- text ------------------------------------------------------------------------------------
    pub fn text(&mut self, x: f32, y: f32, px: f32, s: &str, a: Align, c: Rgba) -> f32 { self.ui.text(self.glyphs, x, y, px, s, a, c) }
    pub fn spaced(&mut self, x: f32, y: f32, px: f32, track: f32, s: &str, a: Align, c: Rgba) -> f32 { self.ui.spaced(self.glyphs, x, y, px, track, s, a, c) }
    pub fn para(&mut self, x: f32, y: f32, max: f32, px: f32, lead: f32, s: &str, a: Align, c: Rgba) -> f32 { self.ui.para(self.glyphs, x, y, max, px, lead, s, a, c) }
    pub fn width(&self, s: &str, px: f32) -> f32 { let k = self.ui.dpr; self.glyphs.width(s, (px * k).round()) / k }
    /// Lines a text of this width needs.
    pub fn lines(&self, s: &str, px: f32, max: f32) -> usize { let k = self.ui.dpr; self.glyphs.wrap(s, (px * k).round(), max * k).len() }
    /// Bright words on a soft shadow, readable on any picture.
    pub fn caption(&mut self, x: f32, y: f32, px: f32, max: f32, s: &str, alpha: f32) -> f32 {
        if alpha <= 0.003 { return 0.0 }
        // Two lines part where the sentence breathes. Otherwise the narrowest column with as few
        // lines: no word is left alone at the end.
        let mut s = std::borrow::Cow::Borrowed(s);
        if self.lines(&s, px, max) == 2 && !s.contains('\n') {
            let wide = |i: usize| self.width(&s[..i], px).max(self.width(&s[i..], px));
            let best = s.char_indices().filter(|(_, c)| "，。；：、！？".contains(*c)).map(|(i, c)| i + c.len_utf8()).filter(|i| *i < s.len()).map(|i| (wide(i), i)).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((w, i)) = best && w <= max { s = format!("{}\n{}", &s[..i], &s[i..]).into() }
        }
        let s = s.as_ref();
        let k = self.lines(s, px, max);
        let mut max = max;
        while k > 1 && max > px * 6.0 && self.lines(s, px, max - px) == k { max -= px }
        let n = k as f32;
        let w = s.lines().map(|l| self.width(l, px)).fold(0.0, f32::max).min(max);
        let hh = n * px * 1.7;
        self.ui.shade(x - w * 0.5 - px * 1.2, y - px * 1.6, w + px * 2.4, hh + px * 1.2, px * 1.5, px * 2.4, of(INK, 0.60 * alpha));
        self.para(x, y, max, px, 1.7, s, Align::Center, of(IVORY, 0.97 * alpha));
        hh
    }
    // ---- touching --------------------------------------------------------------------------------
    pub fn press(&mut self, id: u64, x: f32, y: f32, w: f32, h: f32) -> Press {
        let least = 40.0 * self.u.min(1.1);
        let (gx, gy) = (((least - w) * 0.5).max(0.0), ((least - h) * 0.5).max(0.0));
        self.touch.area(id, x - gx, y - gy, w + 2.0 * gx, h + 2.0 * gy);
        let mut p = Press { clicked: self.touch.clicked(id), hover: self.touch.hover(x, y, w, h), ..Press::default() };
        if let Some(f) = self.touch.on(id) { p.down = !f.up; p.by = f.by(); p.at = f.pos; p.fresh = f.fresh; p.age = f.age }
        p
    }
    fn warm(&mut self, id: u64, p: &Press) -> f32 { let dt = self.dt; self.touch.ease(nth(id, 77), if p.down { 1.0 } else if p.hover { 0.45 } else { 0.0 }, 14.0, dt) }
    /// Takes every touch that nothing drawn later wants.
    pub fn block(&mut self, id: u64) { self.touch.area(id, 0.0, 0.0, self.w, self.h) }
    // ---- widgets ---------------------------------------------------------------------------------
    /// A round button with a drawn sign.
    pub fn orb(&mut self, id: u64, x: f32, y: f32, r: f32, icon: Icon, on: f32) -> Press {
        let p = self.press(id, x - r, y - r, 2.0 * r, 2.0 * r);
        let k = self.warm(id, &p);
        let c = mix(IVORY, BRASS, on.max(k));
        self.ui.disc(x, y, r, of(INK, 0.42 + 0.2 * k + 0.12 * on));
        self.ui.ring(x, y, r, 1.0, of(c, 0.30 + 0.45 * on.max(k)));
        if on > 0.01 { self.ui.arc(x, y, r + 3.0 + 1.5 * k, 1.2, -1.2, -1.2 + 2.4 * on, of(BRASS, 0.8)); }
        self.icon(icon, x, y, r * 0.44, of(c, 0.92));
        if p.clicked { self.play(Kind::Tick, 1.0, 1.0) }
        p
    }
    /// A round button with a character on it.
    pub fn sign(&mut self, id: u64, x: f32, y: f32, r: f32, s: &str, on: f32) -> Press {
        let p = self.press(id, x - r, y - r, 2.0 * r, 2.0 * r);
        let k = self.warm(id, &p);
        let c = mix(IVORY, BRASS, on.max(k));
        self.ui.disc(x, y, r, of(INK, 0.45 + 0.2 * k + 0.12 * on));
        self.ui.ring(x, y, r * (1.0 - 0.05 * k), 1.1, of(c, 0.40 + 0.45 * on.max(k)));
        self.text(x, y + r * 0.30, r * 0.86, s, Align::Center, of(c, 0.96));
        if p.fresh { self.play(Kind::Tick, 1.0, 0.9) }
        p
    }
    /// A framed word.
    pub fn pill(&mut self, id: u64, x: f32, y: f32, w: f32, h: f32, s: &str, on: bool) -> bool {
        let p = self.press(id, x, y, w, h);
        let k = self.warm(id, &p);
        let e = if on { 1.0 } else { 0.0 };
        self.ui.rect(x, y, w, h, h * 0.5, of(mix(INK, BRASS, 0.16 * k + 0.20 * e), 0.62));
        self.ui.stroke(x, y, w, h, h * 0.5, 1.0, of(mix(IVORY, BRASS, k.max(e)), 0.28 + 0.5 * k.max(e)));
        let px = (h * 0.42).min(w / (s.chars().count() as f32 + 1.2));
        self.spaced(x + w * 0.5, y + h * 0.5 + px * 0.36, px, 0.06, s, Align::Center, of(mix(IVORY, BRASS, 0.35 * e), 0.95));
        if p.clicked { self.play(Kind::Tick, 1.0, 1.0) }
        p.clicked
    }
    /// A word that can be touched; a thin line grows under it.
    pub fn word(&mut self, id: u64, x: f32, y: f32, px: f32, track: f32, s: &str, c: Rgba) -> bool {
        let w = self.width(s, px) + track * px * (s.chars().count() as f32 - 1.0);
        let p = self.press(id, x - w * 0.5 - px * 0.6, y - px * 1.25, w + px * 1.2, px * 1.9);
        let k = self.warm(id, &p);
        self.spaced(x, y, px, track, s, Align::Center, of(mix([c[0], c[1], c[2]], BRASS, k), c[3]));
        let l = w * (0.12 + 0.44 * k);
        self.ui.line(x - l, y + px * 0.52, x + l, y + px * 0.52, 1.0, of(BRASS, c[3] * (0.25 + 0.65 * k)));
        if p.clicked { self.play(Kind::Choose, 1.0, 1.0) }
        p.clicked
    }
    /// A line with a bead on it. Returns whether the value changed.
    pub fn slider(&mut self, id: u64, x: f32, y: f32, w: f32, v: &mut f64, lo: f64, hi: f64, rest: Option<f64>) -> bool {
        let p = self.press(id, x - 6.0, y - 18.0 * self.u, w + 12.0, 36.0 * self.u);
        let k = self.warm(id, &p);
        let at = |v: f64| x + w * ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
        let old = *v;
        // Both edges can arrive before a slow frame. Apply that tap once,
        // without replaying the release of an already sampled drag.
        if p.down || (p.fresh && p.clicked) {
            let mut q = lo + ((p.at[0] - x) / w).clamp(0.0, 1.0) as f64 * (hi - lo);
            // The resting value is easy to find again.
            if let Some(r) = rest && (at(q) - at(r)).abs() < 7.0 { q = r }
            *v = q;
        }
        let zero = rest.map_or(x, at);
        self.ui.line(x, y, x + w, y, 1.0, of(IVORY, 0.25));
        if let Some(r) = rest { self.ui.line(at(r), y - 4.0, at(r), y + 4.0, 1.0, of(IVORY, 0.5)) }
        self.ui.line(zero, y, at(*v), y, 2.0, of(BRASS, 0.9));
        self.ui.disc(at(*v), y, 5.5 + 2.0 * k, of(mix(IVORY, BRASS, 0.5 + 0.5 * k), 1.0));
        self.ui.ring(at(*v), y, 10.0 + 3.0 * k, 1.0, of(BRASS, 0.35 + 0.4 * k));
        *v != old
    }
    /// Horizontal choice among a few words.
    pub fn choice(&mut self, id: u64, x: f32, y: f32, w: f32, h: f32, names: &[&str], cur: usize) -> Option<usize> {
        let n = names.len() as f32;
        let step = w / n;
        let dt = self.dt;
        let at = self.touch.ease(nth(id, 90), cur as f32, 14.0, dt);
        self.ui.rect(x, y, w, h, h * 0.5, of(INK, 0.55));
        self.ui.stroke(x, y, w, h, h * 0.5, 1.0, of(IVORY, 0.2));
        self.ui.rect(x + at * step + 2.0, y + 2.0, step - 4.0, h - 4.0, h * 0.5 - 2.0, of(BRASS, 0.24));
        let mut out = None;
        for (i, s) in names.iter().enumerate() {
            let p = self.press(nth(id, i), x + i as f32 * step, y, step, h);
            let px = (h * 0.40).min(step / (s.chars().count() as f32 + 0.9));
            self.text(x + (i as f32 + 0.5) * step, y + h * 0.5 + px * 0.36, px, s, Align::Center, of(if i == cur { BRASS } else { IVORY }, if i == cur { 1.0 } else { 0.7 }));
            if p.clicked && i != cur { out = Some(i); self.play(Kind::Tick, 1.0, 1.0 + 0.06 * i as f32) }
        }
        out
    }
    /// A dark sheet behind a panel, which swallows touches.
    pub fn dim(&mut self, id: u64, a: f32) { self.block(id); let (w, h) = (self.w, self.h); self.ui.rect(-4.0, -4.0, w + 8.0, h + 8.0, 0.0, of(INK, a)) }
    pub fn panel(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.ui.shade(x - 8.0, y - 4.0, w + 16.0, h + 20.0, 18.0, 16.0, [0.0, 0.0, 0.0, 0.45]);
        self.ui.grad(x, y, w, h, 14.0, of([0.052, 0.060, 0.092], 0.94), of([0.030, 0.034, 0.055], 0.96));
        self.ui.stroke(x, y, w, h, 14.0, 1.0, of(BRASS, 0.30));
        self.ui.stroke(x + 5.0, y + 5.0, w - 10.0, h - 10.0, 10.0, 0.6, of(BRASS, 0.14));
    }
    /// A column that can be dragged. Returns how far it is scrolled.
    pub fn scroll(&mut self, id: u64, x: f32, y: f32, w: f32, h: f32, tall: f32) -> f32 {
        // The list itself is the lowest layer; what lies on it forwards drags through `drag`.
        self.touch.area(id, x, y, w, h);
        let max = (tall - h).max(0.0);
        let mut by = self.touch.on(id).map_or(0.0, |p| if p.up { 0.0 } else { -p.by()[1] });
        if self.touch.hover(x, y, w, h) { by += self.touch.wheel[1] }
        let dt = self.dt;
        let speed = self.touch.ease(nth(id, 1), if self.touch.held(id) { by / dt.max(1e-3) } else { 0.0 }, if self.touch.held(id) { 30.0 } else { 3.5 }, dt);
        let mut at = self.touch.ease(nth(id, 2), 0.0, 0.0, dt);
        at += if self.touch.held(id) { by } else { speed * dt + by };
        let to = at.clamp(0.0, max);
        at = if self.touch.held(id) { at.clamp(-60.0, max + 60.0) } else { at + (to - at) * (1.0 - (-14.0 * dt).exp()) };
        self.touch.forget(nth(id, 2));
        self.touch.ease(nth(id, 2), at, 0.0, dt);
        if max > 0.0 { let k = h / tall; self.ui.rect(x + w - 3.0, y + at.clamp(0.0, max) / tall * h, 2.0, h * k, 1.0, of(BRASS, 0.35)) }
        at
    }
    /// The turning rings of the instrument, for titles and waiting.
    pub fn sphere(&mut self, x: f32, y: f32, r: f32, a: f32, turn: f32) {
        for i in 0..4 {
            let t = turn * (0.31 + 0.13 * i as f32) + i as f32 * 0.9;
            let flat = (t.sin() * 0.95).abs().max(0.04);
            self.ui.arc_tilt(x, y, r * (1.0 - 0.09 * i as f32), 1.0, 0.0, std::f32::consts::TAU, flat, i as f32 * 0.75 + turn * 0.12, of(if i & 1 == 0 { BRASS } else { IVORY }, a * (0.75 - 0.12 * i as f32)));
        }
        self.ui.disc(x, y, r * 0.055, of(BRASS, a));
    }
    /// The same instrument as a thing in the world, bright enough for daylight.
    pub fn core(&mut self, x: f32, y: f32, r: f32, a: f32, turn: f32) {
        self.ui.glow(x, y, r * 2.6, of([1.0, 0.80, 0.46], 0.55 * a));
        self.ui.glow(x, y, r * 0.9, of([1.0, 0.92, 0.74], 0.8 * a));
        let w = (r * 0.034).clamp(1.2, 3.2);
        for i in 0..5 {
            let t = turn * (0.31 + 0.13 * i as f32) + i as f32 * 0.9;
            let flat = (t.sin() * 0.95).abs().max(0.04);
            let (q, k) = (r * (1.0 - 0.10 * i as f32), i as f32 * 0.75 + turn * 0.12);
            self.ui.arc_tilt(x, y + w * 0.5, q, w * 1.7, 0.0, std::f32::consts::TAU, flat, k, of([0.10, 0.07, 0.03], 0.32 * a));
            self.ui.arc_tilt(x, y, q, w, 0.0, std::f32::consts::TAU, flat, k, of(if i & 1 == 0 { [0.98, 0.78, 0.42] } else { [1.0, 0.95, 0.84] }, a));
        }
        self.ui.disc(x, y, r * 0.10, of([1.0, 0.97, 0.90], a));
    }
    pub fn icon(&mut self, i: Icon, x: f32, y: f32, r: f32, c: Rgba) {
        let t = (r * 0.17).clamp(1.2, 3.0);
        let mut l = |a: f32, b: f32, d: f32, e: f32| self.ui.line(x + a * r, y + b * r, x + d * r, y + e * r, t, c);
        match i {
            Icon::Back => { l(0.35, -0.8, -0.5, 0.0); l(-0.5, 0.0, 0.35, 0.8) }
            Icon::Next => { l(-0.35, -0.8, 0.5, 0.0); l(0.5, 0.0, -0.35, 0.8) }
            Icon::Close => { l(-0.7, -0.7, 0.7, 0.7); l(0.7, -0.7, -0.7, 0.7) }
            Icon::Check => { l(-0.8, 0.05, -0.2, 0.65); l(-0.2, 0.65, 0.85, -0.6) }
            Icon::Pause => { l(-0.35, -0.7, -0.35, 0.7); l(0.35, -0.7, 0.35, 0.7) }
            Icon::Play => { l(-0.45, -0.8, 0.75, 0.0); l(0.75, 0.0, -0.45, 0.8); l(-0.45, 0.8, -0.45, -0.8) }
            Icon::Hourglass => { l(-0.65, -0.95, 0.65, -0.95); l(-0.65, 0.95, 0.65, 0.95); l(-0.55, -0.95, 0.55, 0.95); l(0.55, -0.95, -0.55, 0.95); l(-0.2, 0.75, 0.2, 0.75) }
            Icon::Down => { l(0.0, -0.9, 0.0, 0.5); l(-0.5, 0.05, 0.0, 0.55); l(0.5, 0.05, 0.0, 0.55); l(-0.8, 0.95, 0.8, 0.95) }
            Icon::Throw => { l(-0.8, 0.8, 0.7, -0.7); l(0.7, -0.7, 0.0, -0.75); l(0.7, -0.7, 0.75, 0.0) }
            Icon::Plus => { l(-0.8, 0.0, 0.8, 0.0); l(0.0, -0.8, 0.0, 0.8) }
            Icon::Minus => l(-0.8, 0.0, 0.8, 0.0),
            Icon::Trash => { l(-0.8, -0.6, 0.8, -0.6); l(-0.3, -0.9, 0.3, -0.9); l(-0.6, -0.6, -0.45, 0.9); l(0.6, -0.6, 0.45, 0.9); l(-0.45, 0.9, 0.45, 0.9) }
            Icon::Share => { l(0.0, -1.0, 0.0, 0.35); l(-0.4, -0.6, 0.0, -1.0); l(0.4, -0.6, 0.0, -1.0); l(-0.75, -0.1, -0.75, 0.9); l(0.75, -0.1, 0.75, 0.9); l(-0.75, 0.9, 0.75, 0.9) }
            Icon::Undo => { l(-0.9, -0.1, -0.3, -0.7); l(-0.9, -0.1, -0.3, 0.45); l(-0.9, -0.1, 0.3, -0.1); let (px, py) = (x + 0.3 * r, y + 0.35 * r); self.ui.arc(px, py, 0.45 * r, t, -1.57, 1.57, c) }
            Icon::Reset => { self.ui.arc(x, y, 0.8 * r, t, -0.6, 4.2, c); let mut l = |a: f32, b: f32, d: f32, e: f32| self.ui.line(x + a * r, y + b * r, x + d * r, y + e * r, t, c); l(0.68, -0.45, 0.95, -0.95); l(0.68, -0.45, 0.15, -0.6) }
            Icon::Fork => { l(-0.45, 0.95, -0.45, -0.95); l(-0.45, 0.35, 0.45, -0.25); l(0.45, -0.25, 0.45, -0.95) }
            Icon::Code => { l(-0.35, -0.6, -0.95, 0.0); l(-0.95, 0.0, -0.35, 0.6); l(0.35, -0.6, 0.95, 0.0); l(0.95, 0.0, 0.35, 0.6) }
            Icon::List => { for k in [-0.6, 0.0, 0.6] { l(-0.35, k, 0.9, k) } for k in [-0.6, 0.0, 0.6] { l(-0.85, k, -0.75, k) } }
            Icon::Save => { l(-0.8, -0.8, 0.5, -0.8); l(0.5, -0.8, 0.8, -0.5); l(0.8, -0.5, 0.8, 0.8); l(0.8, 0.8, -0.8, 0.8); l(-0.8, 0.8, -0.8, -0.8); l(-0.4, 0.8, -0.4, 0.15); l(-0.4, 0.15, 0.4, 0.15); l(0.4, 0.15, 0.4, 0.8) }
            Icon::Open => { l(-0.9, 0.7, -0.9, -0.6); l(-0.9, -0.6, -0.3, -0.6); l(-0.3, -0.6, 0.0, -0.3); l(0.0, -0.3, 0.8, -0.3); l(0.8, -0.3, 0.8, 0.7); l(0.8, 0.7, -0.9, 0.7) }
            Icon::Move => { l(-0.95, 0.0, 0.95, 0.0); l(0.0, -0.95, 0.0, 0.95); for (a, b) in [(-1.0, 0.0), (1.0, 0.0)] { l(a, b, a * 0.65, 0.3); l(a, b, a * 0.65, -0.3) } for (a, b) in [(0.0, -1.0), (0.0, 1.0)] { l(a, b, 0.3, b * 0.65); l(a, b, -0.3, b * 0.65) } }
            Icon::Copy => { l(-0.8, -0.4, 0.3, -0.4); l(0.3, -0.4, 0.3, 0.9); l(0.3, 0.9, -0.8, 0.9); l(-0.8, 0.9, -0.8, -0.4); l(-0.3, -0.9, 0.8, -0.9); l(0.8, -0.9, 0.8, 0.4) }
            Icon::Gate => { l(-0.55, 0.95, -0.55, -0.2); l(0.55, 0.95, 0.55, -0.2); l(-0.9, 0.95, 0.9, 0.95); self.ui.arc(x, y - 0.2 * r, 0.55 * r, t, -std::f32::consts::PI, 0.0, c) }
            Icon::Cube => { l(0.0, -0.95, 0.85, -0.5); l(0.85, -0.5, 0.85, 0.5); l(0.85, 0.5, 0.0, 0.95); l(0.0, 0.95, -0.85, 0.5); l(-0.85, 0.5, -0.85, -0.5); l(-0.85, -0.5, 0.0, -0.95); l(0.0, 0.0, 0.0, 0.95); l(0.0, 0.0, 0.85, -0.5); l(0.0, 0.0, -0.85, -0.5) }
            Icon::Link => { l(-0.3, 0.3, 0.3, -0.3); self.ui.ring(x - 0.5 * r, y + 0.5 * r, 0.45 * r, t, c); self.ui.ring(x + 0.5 * r, y - 0.5 * r, 0.45 * r, t, c) }
            Icon::Phone => { self.ui.stroke(x - 0.5 * r, y - 0.95 * r, r, 1.9 * r, 0.2 * r, t, c); self.ui.line(x - 0.15 * r, y + 0.7 * r, x + 0.15 * r, y + 0.7 * r, t, c) }
            Icon::Tilt => { l(-0.95, 0.35, 0.95, -0.35); self.ui.disc(x + 0.25 * r, y - 0.38 * r, 0.26 * r, c) }
            Icon::Turn => { self.ui.arc_tilt(x, y, 0.95 * r, t, 0.0, std::f32::consts::TAU, 0.38, 0.5, c); self.ui.arc_tilt(x, y, 0.95 * r, t, 0.0, std::f32::consts::TAU, 0.38, -1.05, c); self.ui.disc(x, y, 0.13 * r, c) }
            Icon::Rings => { for (f, a) in [(0.35, 0.3), (0.8, 1.2), (0.3, 1.9)] { self.ui.arc_tilt(x, y, 0.95 * r, t, 0.0, std::f32::consts::TAU, f, a, c) } }
            Icon::Eye => { self.ui.arc_tilt(x, y, 0.95 * r, t, 0.0, std::f32::consts::TAU, 0.55, 0.0, c); self.ui.disc(x, y, 0.26 * r, c) }
            Icon::Gear => { self.ui.ring(x, y, 0.62 * r, t, c); for k in 0..8 { let a = k as f32 * 0.785; self.ui.line(x + a.cos() * 0.62 * r, y + a.sin() * 0.62 * r, x + a.cos() * 0.95 * r, y + a.sin() * 0.95 * r, t, c) } }
            Icon::Star => { self.ui.disc(x, y, 0.32 * r, c); for k in 0..8 { let a = k as f32 * 0.785; let q = if k & 1 == 0 { 1.0 } else { 0.7 }; self.ui.line(x + a.cos() * 0.5 * r, y + a.sin() * 0.5 * r, x + a.cos() * q * r, y + a.sin() * q * r, t, c) } }
            Icon::Planet => { self.ui.ring(x, y, 0.58 * r, t, c); self.ui.arc_tilt(x, y, 1.05 * r, t, 0.35, std::f32::consts::PI - 0.35, 0.28, -0.35, c) }
            Icon::Hole => { self.ui.disc(x, y, 0.4 * r, c); self.ui.arc_tilt(x, y, 0.95 * r, t, 0.0, std::f32::consts::TAU, 0.32, 0.0, c); self.ui.ring(x, y, 0.62 * r, t, c) }
            Icon::Spark => { for k in 0..4 { let a = k as f32 * 1.571; let (s, q) = a.sin_cos(); self.ui.line2(x, y, x + q * r, y + s * r, t * 1.3, c, [c[0], c[1], c[2], 0.0]) } self.ui.glow(x, y, 0.6 * r, c) }
            Icon::Paint => { self.ui.ring(x, y, 0.8 * r, t, c); for k in 0..3 { let a = k as f32 * 2.09 - 1.57; self.ui.disc(x + a.cos() * 0.38 * r, y + a.sin() * 0.38 * r, 0.16 * r, c) } }
            Icon::Sound => { l(-0.9, -0.3, -0.45, -0.3); l(-0.45, -0.3, 0.05, -0.8); l(0.05, -0.8, 0.05, 0.8); l(0.05, 0.8, -0.45, 0.3); l(-0.45, 0.3, -0.9, 0.3); l(-0.9, 0.3, -0.9, -0.3); self.ui.arc(x + 0.1 * r, y, 0.5 * r, t, -0.8, 0.8, c); self.ui.arc(x + 0.1 * r, y, 0.85 * r, t, -0.8, 0.8, c) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_renderer::{Display, Quality};

    #[test]
    fn slider_accepts_a_whole_tap_between_frames_but_not_a_cancel() {
        let font = include_bytes!("../../../assets/fonts/opening.otf");
        let mut display = Display::paper(240, 100, font, Quality::NORMAL).unwrap();
        let (ui, glyphs) = display.tools();
        let mut p = Pen {
            ui, glyphs, touch: &mut Touch::default(), sound: &mut vec![],
            dt: 0.1, time: 0., w: 240., h: 100., safe: [0.; 4], u: 1.,
        };
        let draw = |p: &mut Pen, v: &mut f64| {
            let changed = p.slider(23, 20., 40., 200., v, 0., 100., None);
            p.touch.end();
            changed
        };
        let mut v = 0.;
        assert!(!draw(&mut p, &mut v));
        for (mouse, x) in [(true, 70.), (false, 120.)] {
            let tap = Event::Down { id: 11, x, y: 40., mouse, button: 0 };
            p.touch.event(&tap);
            p.touch.event(&Event::Cancel { id: 11 });
            assert!(!draw(&mut p, &mut v));
            p.touch.event(&tap);
            p.touch.event(&Event::Up { id: 11, x, y: 40. });
            assert!(draw(&mut p, &mut v));
            assert_eq!(v, f64::from(x - 20.) * 0.5);
            assert!(!draw(&mut p, &mut v));
        }
    }
}
