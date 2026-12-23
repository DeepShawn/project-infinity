//! What a level is made of. Everything here is plain data with a binary form, so handmade
//! levels, generated mazes and levels shared by players are the same kind of thing.

use inf_core::{M4, V3, V4, codec_enum, codec_struct, v3, v4};
use inf_dimension::Kind;
use inf_physics::rigid::Solid;
use inf_spacetime::Gate;

/// Height of the eyes of someone of size 1.
pub const EYE: f64 = 1.62;
/// Half of an extent that counts as endless along the fourth axis.
pub const FAR: f64 = 64.0;

/// One space: its own gravity, light and air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place { /** Against gravity. */ pub up: V4, pub g: f64, pub mood: Mood }
codec_struct!(Place { up, g, mood });
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mood { #[default] Day, Night, Dusk, Dawn, Void, Deep, Mist, Ember }
impl Mood { pub const ALL: &'static [Mood] = &[Mood::Day, Mood::Night, Mood::Dusk, Mood::Dawn, Mood::Void, Mood::Deep, Mood::Mist, Mood::Ember]; }
codec_enum!(Mood);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Stuff { #[default] Ivory, Ink, Brass, Light, Glass, Screen, Moss }
impl Stuff { pub const ALL: &'static [Stuff] = &[Stuff::Ivory, Stuff::Ink, Stuff::Brass, Stuff::Light, Stuff::Glass, Stuff::Screen, Stuff::Moss]; }
codec_enum!(Stuff);

/// A box that never moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block { pub space: u16, pub center: V4, pub half: V4, pub rot: Option<M4>, pub stuff: Stuff }
codec_struct!(Block { space, center, half, rot, stuff });
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Portal { pub gate: Gate, /** Players may sew it to another free gate. */ pub free: bool, pub hue: u8, /** The back of this gate, if it is one half of a rift between timelines. */ pub rift: Option<u16>, /** Open only while this holds. */ pub logic: Logic }
codec_struct!(Portal { gate, free, hue, rift, logic });

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form { Cube, Ball, Cell5, Cell16, Cell24, Cell120 }
impl Form {
    pub const ALL: &'static [Form] = &[Form::Cube, Form::Ball, Form::Cell5, Form::Cell16, Form::Cell24, Form::Cell120];
    pub fn polytope(self) -> Option<Kind> { match self { Form::Cell5 => Some(Kind::Cell5), Form::Cell16 => Some(Kind::Cell16), Form::Cell24 => Some(Kind::Cell24), Form::Cell120 => Some(Kind::Cell120), _ => None } }
}
codec_enum!(Form);
/// Something that moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing { pub space: u16, pub pos: V4, pub half: V4, pub rot: Option<M4>, pub form: Form, pub mass: f64, pub hue: u8, pub friction: f64, pub bounce: f64, pub carry: bool }
codec_struct!(Thing { space, pos, half, rot, form, mass, hue, friction, bounce, carry });

/// Which signals must be on and which off. `any` asks for one of `on` instead of all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Logic { pub on: u64, pub off: u64, pub any: bool }
codec_struct!(Logic { on, off, any });
impl Logic {
    pub const ALWAYS: Logic = Logic { on: 0, off: 0, any: false };
    pub const fn all(on: u64) -> Logic { Logic { on, off: 0, any: false } }
    pub const fn none(off: u64) -> Logic { Logic { on: 0, off, any: false } }
    pub fn holds(&self, s: u64) -> bool { s & self.off == 0 && if self.any { s & self.on != 0 } else { s & self.on == self.on } }
}
/// A plate that feels weight. `needs` is the least mass in kilograms; a person of size 1 is 70.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate { pub space: u16, pub center: V4, pub half: V4, pub signal: u8, pub needs: f64, /** Stays on once pressed. */ pub keep: bool, /** Does not feel people. */ pub things: bool }
codec_struct!(Plate { space, center, half, signal, needs, keep, things });
/// A slab that slides by `slide` when its logic holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door { pub space: u16, pub center: V4, pub half: V4, pub slide: V4, pub logic: Logic, pub speed: f64, /** Stays open once it has begun to open. */ pub keep: bool }
codec_struct!(Door { space, center, half, slide, logic, speed, keep });
/// A switch that is touched. `once` can never be turned back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lever { pub space: u16, pub center: V4, pub half: V4, pub signal: u8, pub once: bool, /** Cannot be used any more while this signal is on. */ pub lock: Option<u8> }
codec_struct!(Lever { space, center, half, signal, once, lock });
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laser { pub space: u16, pub pos: V4, pub dir: V4, pub logic: Logic }
codec_struct!(Laser { space, pos, dir, logic });
/// Turns its signal on while light falls on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sensor { pub space: u16, pub center: V4, pub half: V4, pub signal: u8 }
codec_struct!(Sensor { space, center, half, signal });
/// A signal that comes and goes by itself: on for `on` seconds out of every `every`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulse { pub signal: u8, pub every: f64, pub on: f64, pub shift: f64 }
codec_struct!(Pulse { signal, every, on, shift });
/// Words that appear near a place. `size` > 0 carves them into the wall instead.
#[derive(Clone, Debug, PartialEq)]
pub struct Note { pub space: u16, pub pos: V4, pub reach: f64, pub text: String }
codec_struct!(Note { space, pos, reach, text });

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start { pub space: u16, /** Where the feet are. */ pub pos: V4, pub yaw: f64, pub size: f64 }
codec_struct!(Start { space, pos, yaw, size });
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal { pub space: u16, pub pos: V4, pub reach: f64, pub logic: Logic }
codec_struct!(Goal { space, pos, reach, logic });

/// The numbers a law-giver can change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laws { pub g: f64, pub grip: f64, pub air: f64, /** Speed of light in metres per second; infinite when 0. */ pub light: f64, /** How fast the world's time runs beside yours. */ pub pace: f64, pub bounce: f64 }
codec_struct!(Laws { g, grip, air, light, pace, bounce });
impl Default for Laws { fn default() -> Self { Laws { g: 1.0, grip: 1.0, air: 0.02, light: 0.0, pace: 1.0, bounce: 0.0 } } }

/// What the traveller is able to do in a level.
pub mod power {
    pub const FOLD: u32 = 1;
    pub const TURN: u32 = 2;
    pub const REWIND: u32 = 4;
    /// What is held comes along when the world is rewound.
    pub const CARRY: u32 = 8;
    pub const FORK: u32 = 16;
    pub const PAUSE: u32 = 32;
    pub const TILT: u32 = 64;
    pub const LAWS: u32 = 128;
    pub const SCRIPT: u32 = 256;
    pub const GRAB: u32 = 512;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub name: String, pub intro: String, /** Whether matter can move along the fourth axis. */ pub four: bool,
    pub places: Vec<Place>, pub blocks: Vec<Block>, pub portals: Vec<Portal>, pub things: Vec<Thing>,
    pub plates: Vec<Plate>, pub doors: Vec<Door>, pub levers: Vec<Lever>, pub lasers: Vec<Laser>, pub sensors: Vec<Sensor>, pub pulses: Vec<Pulse>, pub panes: Vec<Block>,
    pub notes: Vec<Note>, pub start: Start, pub goal: Goal, pub powers: u32, /** How many lives may exist side by side. */ pub lives: u8, pub laws: Laws, pub script: String,
}
codec_struct!(Level { name, intro, four, places, blocks, portals, things, plates, doors, levers, lasers, sensors, pulses, panes, notes, start, goal, powers, lives, laws, script });

impl Level {
    pub fn new(name: &str) -> Level {
        Level { name: name.into(), intro: String::new(), four: false, places: vec![Place { up: V4::Y, g: 9.81, mood: Mood::Day }], blocks: vec![], portals: vec![], things: vec![], plates: vec![], doors: vec![], levers: vec![], lasers: vec![], sensors: vec![], pulses: vec![], panes: vec![], notes: vec![], start: Start { space: 0, pos: V4::ZERO, yaw: 0.0, size: 1.0 }, goal: Goal { space: 0, pos: V4::ZERO, reach: 0.9, logic: Logic::ALWAYS }, powers: power::GRAB, lives: 6, laws: Laws::default(), script: String::new() }
    }
    /// Why a level made elsewhere cannot be played, or `None` if it can.
    pub fn fault(&self) -> Option<&'static str> {
        let n = self.places.len();
        let ok = |s: u16| (s as usize) < n;
        if n == 0 || n > 64 { return Some("空间数量不对") }
        if self.blocks.len() > 2000 || self.things.len() > 200 || self.portals.len() > 64 || self.doors.len() > 64 || self.plates.len() > 64 || self.levers.len() > 64 || self.panes.len() > 64 || self.lasers.len() > 16 || self.sensors.len() > 32 || self.pulses.len() > 32 || self.notes.len() > 200 || self.script.len() > 20_000 { return Some("内容太多") }
        let boxes = self.blocks.iter().chain(&self.panes).all(|b| ok(b.space) && b.center.len() < 1e4 && (0..4).all(|k| b.half[k] > 1e-3 && b.half[k] < 1e3));
        if !boxes { return Some("方块超出范围") }
        if !self.things.iter().all(|t| ok(t.space) && t.pos.len() < 1e4 && (0..4).all(|k| t.half[k] > 0.01 && t.half[k] < 20.0) && t.mass > 0.01 && t.mass < 1e5) { return Some("物体不合法") }
        let g = self.portals.len() as u16;
        let square = |m: &M4| (0..4).all(|i| (0..4).all(|j| (m.c[i].dot(m.c[j]) - if i == j { 1.0 } else { 0.0 }).abs() < 1e-3)) && m.det() > 0.0;
        if !self.portals.iter().enumerate().all(|(i, p)| ok(p.gate.space) && square(&p.gate.rot) && p.gate.half.x > 0.05 && p.gate.half.y > 0.05 && p.gate.link.is_none_or(|l| l < g && l as usize != i && self.portals[l as usize].gate.link == Some(i as u16)) && p.rift.is_none_or(|l| l < g)) { return Some("传送门不合法") }
        if !ok(self.start.space) || !ok(self.goal.space) || !(self.start.size > 0.02 && self.start.size < 50.0) { return Some("起点或终点不合法") }
        let sig = self.plates.iter().map(|p| p.signal).chain(self.levers.iter().map(|p| p.signal)).chain(self.sensors.iter().map(|p| p.signal)).chain(self.pulses.iter().map(|p| p.signal));
        if sig.into_iter().any(|s| s >= 64) { return Some("信号编号超出范围") }
        if !self.places.iter().all(|p| (p.up.len() - 1.0).abs() < 1e-3 && p.g.abs() < 200.0) { return Some("重力不合法") }
        None
    }
}

/// Everything solid in one timeline, with holes cut behind gates so that one can step through.
#[derive(Clone, Debug, PartialEq)]
pub struct Built { pub solids: Vec<Solid>, /** Index of the first plug, door, pane, lever, sensor. */ pub plug: usize, pub door: usize, pub pane: usize, pub lever: usize, pub sensor: usize, /** The pieces to draw, with their material. */ pub shown: Vec<Block> }

/// How deep the hole behind a gate is, in half-heights.
const TUNNEL: f64 = 0.9;
/// Cuts the axis-aligned box `(lo, hi)` out of `b`, leaving up to eight boxes.
fn carve(b: &Block, lo: V4, hi: V4, out: &mut Vec<Block>) {
    let (mut a, mut z) = (b.center - b.half, b.center + b.half);
    if b.rot.is_some() || (0..4).any(|k| a[k] >= hi[k] - 1e-9 || z[k] <= lo[k] + 1e-9) { out.push(*b); return }
    for k in [1, 0, 2, 3] {
        let mut put = |p: V4, q: V4| if q[k] - p[k] > 1e-3 { out.push(Block { center: (p + q) * 0.5, half: (q - p) * 0.5, ..*b }) };
        if a[k] < lo[k] { let mut q = z; q[k] = lo[k]; put(a, q); a[k] = lo[k] }
        if z[k] > hi[k] { let mut p = a; p[k] = hi[k]; put(p, z); z[k] = hi[k] }
    }
}
impl Built {
    pub fn new(l: &Level) -> Built {
        let mut shown = l.blocks.clone();
        for p in &l.portals {
            let g = &p.gate;
            // Only holes along the axes can be cut out of boxes along the axes.
            if !(0..4).all(|i| (0..4).any(|k| g.rot.c[i][k].abs() > 1.0 - 1e-6)) { continue }
            let d = TUNNEL * g.half.y.max(g.half.x);
            let c = g.pos - g.rot.c[2] * (0.5 * d);
            let mut h = V4::ZERO;
            for (i, s) in [g.half.x, g.half.y, 0.5 * d, g.half.z].iter().enumerate() { h += g.rot.c[i].abs() * *s }
            let mut next = Vec::with_capacity(shown.len() + 4);
            for b in &shown { if b.space == g.space { carve(b, c - h, c + h, &mut next) } else { next.push(*b) } }
            shown = next;
        }
        let mut solids: Vec<Solid> = shown.iter().map(|b| Solid { rot: b.rot.unwrap_or(M4::ID), friction: if b.stuff == Stuff::Glass { 0.3 } else { 0.7 }, ..Solid::new(b.space, b.center, b.half) }).collect();
        let plug = solids.len();
        for p in &l.portals { let g = &p.gate; solids.push(Solid { rot: g.rot, on: g.link.is_none(), ..Solid::new(g.space, g.pos - g.rot.c[2] * 0.06, v4(g.half.x, g.half.y, 0.06, g.half.z)) }) }
        let door = solids.len();
        for d in &l.doors { solids.push(Solid::new(d.space, d.center, d.half)) }
        let pane = solids.len();
        for b in &l.panes { solids.push(Solid { rot: b.rot.unwrap_or(M4::ID), friction: 0.3, ..Solid::new(b.space, b.center, b.half) }) }
        let lever = solids.len();
        for b in &l.levers { solids.push(Solid::new(b.space, b.center, b.half)) }
        let sensor = solids.len();
        for b in &l.sensors { solids.push(Solid::new(b.space, b.center, b.half)) }
        Built { solids, plug, door, pane, lever, sensor, shown }
    }
}

// ---- helpers for writing levels by hand ------------------------------------------------------------

/// A point in ordinary space.
pub fn at(x: f64, y: f64, z: f64) -> V4 { v4(x, y, z, 0.0) }
impl Level {
    /// A box from its lowest to its highest corner, endless along w.
    pub fn block(&mut self, space: u16, lo: (f64, f64, f64), hi: (f64, f64, f64), stuff: Stuff) -> &mut Block {
        let (a, b) = (at(lo.0, lo.1, lo.2), at(hi.0, hi.1, hi.2));
        let mut h = (b - a) * 0.5;
        h.w = FAR;
        self.blocks.push(Block { space, center: (a + b) * 0.5, half: h, rot: None, stuff });
        self.blocks.last_mut().unwrap()
    }
    /// The same with limits along w.
    pub fn block4(&mut self, space: u16, lo: V4, hi: V4, stuff: Stuff) -> &mut Block {
        self.blocks.push(Block { space, center: (lo + hi) * 0.5, half: (hi - lo) * 0.5, rot: None, stuff });
        self.blocks.last_mut().unwrap()
    }
    /// Floor, four walls and optionally a ceiling around the inside `lo..hi`.
    pub fn room(&mut self, space: u16, lo: (f64, f64, f64), hi: (f64, f64, f64), floor: Stuff, wall: Stuff, roof: bool) {
        let t = 0.6;
        self.block(space, (lo.0 - t, lo.1 - t, lo.2 - t), (hi.0 + t, lo.1, hi.2 + t), floor);
        self.block(space, (lo.0 - t, lo.1, lo.2 - t), (lo.0, hi.1, hi.2 + t), wall);
        self.block(space, (hi.0, lo.1, lo.2 - t), (hi.0 + t, hi.1, hi.2 + t), wall);
        self.block(space, (lo.0, lo.1, lo.2 - t), (hi.0, hi.1, lo.2), wall);
        self.block(space, (lo.0, lo.1, hi.2), (hi.0, hi.1, hi.2 + t), wall);
        if roof { self.block(space, (lo.0 - t, hi.1, lo.2 - t), (hi.0 + t, hi.1 + t, hi.2 + t), wall); }
    }
    pub fn space(&mut self, up: V4, mood: Mood) -> u16 { self.places.push(Place { up, g: 9.81, mood }); self.places.len() as u16 - 1 }
    /// An upright gate standing on the ground at `foot`, facing `out`.
    pub fn gate(&mut self, space: u16, foot: V4, out: V4, w: f64, h: f64, hue: u8, free: bool) -> u16 {
        self.portals.push(Portal { gate: Gate::upright(space, foot + V4::Y * (0.5 * h), out, v3(0.5 * w, 0.5 * h, FAR)), free, hue, rift: None, logic: Logic::ALWAYS });
        self.portals.len() as u16 - 1
    }
    /// A gate with any frame: `right`, `up` and `out` are its own axes.
    pub fn gate_in(&mut self, space: u16, pos: V4, up: V4, out: V4, w: f64, h: f64, hue: u8, free: bool) -> u16 {
        let ana = if out.w.abs() > 0.5 || up.w.abs() > 0.5 { V4::X } else { V4::W };
        self.portals.push(Portal { gate: Gate { space, pos, rot: M4 { c: [V4::cross3(ana, up, out), up, out, ana] }, half: v3(0.5 * w, 0.5 * h, FAR), link: None }, free, hue, rift: None, logic: Logic::ALWAYS });
        self.portals.len() as u16 - 1
    }
    pub fn link(&mut self, a: u16, b: u16) { self.portals[a as usize].gate.link = Some(b); self.portals[b as usize].gate.link = Some(a); }
    /// A doorway between timelines: two gates back to back.
    pub fn rift(&mut self, space: u16, foot: V4, out: V4, w: f64, h: f64, hue: u8) -> (u16, u16) {
        let a = self.gate(space, foot, out, w, h, hue, false);
        let b = self.gate(space, foot, out * -1.0, w, h, hue, false);
        self.portals[a as usize].rift = Some(b);
        self.portals[b as usize].rift = Some(a);
        self.link(a, b);
        (a, b)
    }
    /// Brass posts and a lintel around a gate.
    pub fn frame(&mut self, g: u16) {
        let p = self.portals[g as usize].gate;
        let (r, u, o) = (p.rot.c[0], p.rot.c[1], p.rot.c[2]);
        let t = 0.09;
        let mut put = |c: V4, h: V3| {
            let mut e = V4::ZERO;
            for (a, s) in [(r, h.x), (u, h.y), (o, h.z), (p.rot.c[3], p.half.z)] { e += a.abs() * s }
            self.blocks.push(Block { space: p.space, center: c, half: e, rot: None, stuff: Stuff::Brass });
        };
        let mid = p.pos - o * 0.02;
        put(mid + r * (p.half.x + t), v3(t, p.half.y + 2.0 * t, 0.14));
        put(mid - r * (p.half.x + t), v3(t, p.half.y + 2.0 * t, 0.14));
        put(mid + u * (p.half.y + t), v3(p.half.x, t, 0.14));
    }
    pub fn cube(&mut self, space: u16, pos: V4, half: f64, hue: u8) -> usize { self.thing(space, pos, V4::splat(half), Form::Cube, 60.0 * (half / 0.35).powi(3), hue) }
    pub fn thing(&mut self, space: u16, pos: V4, half: V4, form: Form, mass: f64, hue: u8) -> usize {
        self.things.push(Thing { space, pos, half, rot: None, form, mass, hue, friction: 0.6, bounce: 0.0, carry: true });
        self.things.len() - 1
    }
    pub fn plate(&mut self, space: u16, center: V4, half: f64, signal: u8) -> &mut Plate { self.plates.push(Plate { space, center, half: v4(half, 0.05, half, FAR), signal, needs: 20.0, keep: false, things: false }); self.plates.last_mut().unwrap() }
    pub fn door(&mut self, space: u16, lo: (f64, f64, f64), hi: (f64, f64, f64), slide: V4, logic: Logic) -> &mut Door {
        let (a, b) = (at(lo.0, lo.1, lo.2), at(hi.0, hi.1, hi.2));
        let mut h = (b - a) * 0.5;
        h.w = FAR;
        self.doors.push(Door { space, center: (a + b) * 0.5, half: h, slide, logic, speed: 1.4, keep: false });
        self.doors.last_mut().unwrap()
    }
    /// A row of columns along z, each with a foot and a head.
    pub fn columns(&mut self, space: u16, x: f64, z0: f64, z1: f64, n: usize, y: f64, h: f64, r: f64) {
        for i in 0..n {
            let z = if n > 1 { z0 + (z1 - z0) * i as f64 / (n - 1) as f64 } else { z0 };
            self.block(space, (x - r, y, z - r), (x + r, y + h, z + r), Stuff::Ivory);
            self.block(space, (x - 1.35 * r, y, z - 1.35 * r), (x + 1.35 * r, y + 0.7 * r, z + 1.35 * r), Stuff::Ivory);
            self.block(space, (x - 1.2 * r, y + h - 0.5 * r, z - 1.2 * r), (x + 1.2 * r, y + h, z + 1.2 * r), Stuff::Brass);
        }
    }
    /// Steps that rise by `rise` every `run`, starting at `from` and going along `dir` (±x or ±z).
    pub fn stairs(&mut self, space: u16, from: V4, dir: V4, wide: f64, n: usize, rise: f64, run: f64, deep: f64, stuff: Stuff) {
        let side = v4(dir.z.abs(), 0.0, dir.x.abs(), 0.0) * (0.5 * wide);
        for i in 0..n {
            let (a, b) = (from + dir * (run * i as f64), from + dir * (run * (i + 1) as f64));
            let y = from.y + rise * (i + 1) as f64;
            let (lo, hi) = (a.min_v(b) - side, a.max_v(b) + side);
            self.block(space, (lo.x, y - deep, lo.z), (hi.x, y, hi.z), stuff);
        }
    }
    /// A wall across z with a doorway `(x0, x1)` of height `h` in it.
    pub fn wall_with_door(&mut self, space: u16, x: (f64, f64), z: (f64, f64), y: (f64, f64), door: (f64, f64), h: f64, stuff: Stuff) {
        self.block(space, (x.0, y.0, z.0), (door.0, y.1, z.1), stuff);
        self.block(space, (door.1, y.0, z.0), (x.1, y.1, z.1), stuff);
        self.block(space, (door.0, y.0 + h, z.0), (door.1, y.1, z.1), stuff);
    }
    pub fn note(&mut self, space: u16, pos: V4, reach: f64, text: &str) { self.notes.push(Note { space, pos, reach, text: text.into() }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn volume(v: &[Block]) -> f64 { v.iter().map(|b| b.half.x * b.half.y * b.half.z * b.half.w * 16.0).sum() }
    #[test] fn carving_removes_exactly_the_hole() {
        let b = Block { space: 0, center: V4::ZERO, half: v4(2.0, 2.0, 2.0, 2.0), rot: None, stuff: Stuff::Ivory };
        let mut o = vec![];
        carve(&b, v4(-1.0, -1.0, -1.0, -1.0), v4(1.0, 1.0, 1.0, 1.0), &mut o);
        assert_eq!(o.len(), 8);
        assert!((volume(&o) - (256.0 - 16.0)).abs() < 1e-9);
        o.clear();
        carve(&b, v4(-9.0, 0.0, 1.0, -9.0), v4(9.0, 9.0, 9.0, 9.0), &mut o);
        assert!((volume(&o) - (256.0 - 4.0 * 2.0 * 1.0 * 4.0)).abs() < 1e-9);
        o.clear();
        carve(&b, v4(3.0, 0.0, 0.0, 0.0), v4(4.0, 1.0, 1.0, 1.0), &mut o);
        assert_eq!(o, vec![b]);
    }
    #[test] fn levels_survive_a_round_trip_and_nonsense_is_refused() {
        use inf_core::Codec;
        let mut l = Level::new("试");
        l.room(0, (-3.0, 0.0, -3.0), (3.0, 3.0, 3.0), Stuff::Ivory, Stuff::Ink, true);
        let a = l.gate(0, at(0.0, 0.0, -3.0), V4::Z, 1.2, 2.2, 1, true);
        let b = l.gate(0, at(3.0, 0.0, 0.0), V4::X * -1.0, 1.2, 2.2, 1, true);
        l.link(a, b);
        assert_eq!(l.fault(), None);
        assert_eq!(Level::from_bytes(&l.to_bytes()).unwrap(), l);
        let built = Built::new(&l);
        assert!(built.solids.len() > l.blocks.len() + 2);
        l.portals[0].gate.link = Some(9);
        assert!(l.fault().is_some());
        l.portals[0].gate.link = None;
        assert!(l.fault().is_some(), "links must be mutual");
    }
}
