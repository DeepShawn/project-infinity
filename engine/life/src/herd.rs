//! Animals that live on the ground around the traveller.
//!
//! Each of them knows only what it sees: grass before its feet, others of its kind, something with
//! teeth, somebody who came too close. It moves as fast as its legs allow and no faster; it gets
//! tired and hungry. Herds, stampedes and hunts are written nowhere, they happen.
//!
//! The map is flat, some hundred metres of tangent plane, and moves along with the traveller.

use crate::{body::{Act, gait}, fauna::{Fauna, Form, Role, prey}, grove::{self, Soil}};
use inf_core::{Rng, V3, clamp01, damp, hash::seed, lerp, m, smoothstep};
use inf_universe::planet::{Land, TileId};
use std::collections::{HashMap, HashSet, VecDeque};

/// Edge of a territory in metres, how near one comes to life, and how far off animals are forgotten.
pub const CELL: f64 = 260.0; pub const NEAR: f64 = 400.0; const GONE: f64 = 620.0;
/// Edge of a square of grass.
const TUFT: f64 = 6.0;
/// Seconds between two pictures of the past, and how many are kept.
const BEAT: f64 = 0.25; const PAST: usize = 280;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood { Graze, Walk, Look, Flee, Rest, Stalk, Chase, Eat, Fly, Dead }
impl Mood { pub fn name(self) -> &'static str { ["觅食", "行走", "张望", "奔逃", "休息", "潜近", "追猎", "进食", "飞翔", "死去"][self as usize] } }

/// What the body of a kind makes of its days.
#[derive(Clone, Copy, Debug)]
pub struct Habit { pub form: Form, pub role: Role, /** Metres per second. */ pub walk: f64, pub run: f64, /** Radians per second. */ pub turn: f64, /** Room it wants for itself, metres. */ pub space: f64, /** How near a stranger may come, and how far it sees. */ pub alarm: f64, pub sees: f64, /** Seconds it can run flat out. */ pub breath: f64, /** Wing beats per second. */ pub flap: f64, pub horn: f64, /** Whether its mouth reaches the ground, and how high it reaches. */ pub low: bool, pub high: f64, pub g: f64 }
impl Habit {
    pub fn of(f: &Form, role: Role, speed: f64, g: f64) -> Habit {
        let size = m::pow(f.mass, 1.0 / 3.0);
        let (low, high) = f.reach();
        let fly = role == Role::Flyer;
        Habit {
            form: *f, role, walk: (0.17 * 9.81 * g * f.leg).sqrt(), run: if fly { (speed / 1.3).clamp(4.0, 30.0) } else { speed.max(0.5) }, turn: (3.4 * m::pow(f.mass.max(0.05), -0.16)).clamp(0.5, 4.5),
            space: 0.75 * f.trunk + 0.9 * f.girth + 0.25, alarm: (4.0 + 5.5 * m::pow(size, 0.5)) * (1.0 - 0.65 * smoothstep(1500.0, 9000.0, f.mass)), sees: 45.0 + 16.0 * m::pow(size, 0.6),
            breath: match role { Role::Hunter => 11.0, Role::Flyer => 400.0, _ => 32.0 }, flap: (3.9 * m::pow(f.mass, -0.33) * m::sqrt(g)).clamp(0.7, 9.0), horn: f.horn / f.head, low: low < 0.25 * f.leg, high, g,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beast {
    pub id: u32, pub kind: u8, pub group: u16, pub mood: Mood, /** Seconds in this mood, and how many it is to last. */ pub since: f64, span: f64,
    /// Metres east and north on the map, and the angle it faces, from east towards north.
    pub at: [f64; 2], pub face: f64, pub speed: f64, /** Radians per second towards north. */ pub turn: f64,
    want: f64, to: f64,
    /// Strides it has made; its size, a grown one being 1; how full and how fresh it is.
    pub phase: f64, pub grown: f64, pub belly: f64, pub fresh: f64,
    pub bow: f64, pub gaze: [f64; 2], gaze_to: [f64; 2], pub rest: f64, pub fall: f64, pub air: f64, /** Metres above the ground. */ pub high: f64, pub climb: f64, pub flap: f64, pub beat: f64,
    /// The ground where it last looked: place, height, and how it rises to the east and north.
    base: [f64; 2], pub floor: f64, pub slope: [f64; 2],
    /// Whom it hunts or feeds on, or runs from; 0 for nobody.
    pub foe: u32, bite: f64, next: f64,
}
#[derive(Clone, Copy, Debug)]
struct Group { kind: u8, goal: [f64; 2], until: f64, heart: [f64; 2], many: u16, /** Height at which it circles. */ high: f64, spin: f64 }
/// Something to be heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Voice { Call, Alarm, Roar, Wings }
#[derive(Clone, Copy, Debug)]
pub struct Cry { pub dir: V3, pub high: f64, pub kind: u8, pub grown: f64, pub voice: Voice }
/// Somebody else decides for one of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rein { pub id: u32, /** Where to, from east towards north. */ pub to: f64, /** 0 stand, 0.5 walk briskly, 1 run as fast as it can. */ pub go: f64, /** For those with wings: 1 up, −1 down. */ pub rise: f64, /** Eat what is there, or strike. */ pub act: bool }
/// Trunks and rocks, by squares of four metres: place, radius, height of the crown.
#[derive(Clone, Debug, Default)]
pub struct Posts(HashMap<(i32, i32), Vec<[f32; 4]>>);
impl Posts {
    pub fn put(&mut self, p: [f64; 2], r: f64, h: f64) { self.0.entry(Self::cell(p)).or_default().push([p[0] as f32, p[1] as f32, r as f32, h as f32]) }
    fn cell(p: [f64; 2]) -> (i32, i32) { ((p[0] / 4.0).floor() as i32, (p[1] / 4.0).floor() as i32) }
    fn near(&self, p: [f64; 2], r: f64, mut f: impl FnMut([f64; 4])) {
        let ((a, b), (c, d)) = (Self::cell([p[0] - r, p[1] - r]), Self::cell([p[0] + r, p[1] + r]));
        for x in a..=c { for y in b..=d { if let Some(v) = self.0.get(&(x, y)) { for q in v { f(q.map(|v| v as f64)) } } } }
    }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    /// What stands on the line between two points: how far along it, 0 to 1, and how high.
    pub fn between(&self, a: [f64; 2], b: [f64; 2], mut f: impl FnMut(f64, f64)) {
        let d = [b[0] - a[0], b[1] - a[1]];
        let l2 = (d[0] * d[0] + d[1] * d[1]).max(1e-9);
        let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
        self.near(mid, 0.5 * l2.sqrt() + 1.0, |q| {
            let t = ((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / l2;
            if (0.0..=1.0).contains(&t) && (a[0] + d[0] * t - q[0]).hypot(a[1] + d[1] * t - q[1]) < q[2] + 0.12 { f(t, q[3]) }
        });
    }
}
/// The traveller, as animals see them.
#[derive(Clone, Copy, Debug)]
pub struct Guest { pub dir: V3, /** Of the eyes above the ground, metres. */ pub high: f64, pub speed: f64 }
/// Everything around that matters.
pub struct Scene<'a> { pub land: &'a Land, pub fauna: &'a Fauna, pub posts: &'a Posts, /** Sine of the sun's height. */ pub sun: f64, pub guest: Option<Guest> }

pub struct Herd {
    /// The middle of the map; east and north there.
    pub dir: V3, pub east: V3, pub north: V3, pub radius: f64,
    pub habits: Vec<Habit>, pub beasts: Vec<Beast>, groups: Vec<Group>, cells: HashSet<TileId>, grass: HashMap<(i32, i32, i32), (f32, f64)>,
    pub time: f64, rng: Rng, last: u32, /** 0: a stranger is a danger, 1: nobody minds them any more. */ pub trust: f64,
    pub cries: Vec<Cry>, past: VecDeque<(f64, Vec<Beast>)>, /** Counts how often the map was moved. */ pub moved: u32, greeted: bool, pub rein: Option<Rein>,
}

type P = [f64; 2];
fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1]] }
fn len(a: P) -> f64 { a[0].hypot(a[1]) }
fn ang(a: P) -> f64 { m::atan2(a[1], a[0]) }
fn wrap(a: f64) -> f64 { let a = (a + m::PI).rem_euclid(m::TAU); a - m::PI }
fn off(a: P, h: f64, d: f64) -> P { let (s, c) = m::sincos(h); [a[0] + c * d, a[1] + s * d] }

impl Herd {
    pub fn new(l: &Land, fauna: &Fauna, dir: V3) -> Herd {
        let north = V3::Y - dir * dir.y;
        let north = if north.len2() > 1e-6 { north.norm() } else { dir.any_perp() };
        Herd {
            dir, north, east: north.cross(dir), radius: l.radius, habits: fauna.kinds.iter().map(|k| Habit::of(&k.form, k.role, k.worth.speed, fauna.world.g)).collect(),
            beasts: vec![], groups: vec![], cells: HashSet::new(), grass: HashMap::new(), time: 0.0, rng: Rng::new(l.seed ^ 0x4e2d), last: 0, trust: 0.0, cries: vec![], past: VecDeque::new(), moved: 0, greeted: false, rein: None,
        }
    }
    /// From the map to a direction from the planet's centre, and back.
    pub fn place(&self, p: P) -> V3 { (self.dir * self.radius + self.east * p[0] + self.north * p[1]).norm() }
    pub fn map(&self, d: V3) -> P { let q = d * (self.radius / d.dot(self.dir).max(0.1)); [q.dot(self.east), q.dot(self.north)] }
    /// Ahead, up and right of a beast, seen from the planet's centre.
    pub fn axes(&self, b: &Beast) -> [V3; 3] {
        let up = self.place(b.at);
        let (s, c) = m::sincos(b.face);
        let f = self.east * c + self.north * s;
        let f = (f - up * f.dot(up)).norm();
        [f, up, f.cross(up)]
    }
    pub fn floor(&self, b: &Beast) -> f64 { b.floor + (b.at[0] - b.base[0]) * b.slope[0] + (b.at[1] - b.base[1]) * b.slope[1] }
    /// What its body does just now, in the measures of a grown one.
    pub fn act(&self, b: &Beast) -> Act {
        let (s, c) = m::sincos(b.face);
        let k = b.grown.sqrt();
        let h = &self.habits[b.kind as usize];
        Act {
            speed: b.speed / k, turn: -b.turn, phase: b.phase, bow: b.bow, gaze: b.gaze, rest: b.rest, fall: b.fall, air: b.air, flap: b.flap, beat: b.beat,
            bank: b.air * m::atan2(-b.speed * b.turn, 9.81 * h.g).clamp(-0.9, 0.9), climb: b.air * m::atan2(b.climb, b.speed.max(1.0)).clamp(-0.6, 0.7),
            tilt: [(b.slope[0] * c + b.slope[1] * s).clamp(-0.8, 0.8), (b.slope[0] * s - b.slope[1] * c).clamp(-0.8, 0.8)], time: self.time + b.id as f64 * 7.3,
        }
    }
    pub fn count(&self, r: Role) -> usize { self.beasts.iter().filter(|b| self.habits[b.kind as usize].role == r && b.mood != Mood::Dead).count() }

    // ---- who lives here ----------------------------------------------------------------------------
    /// Moves the map along and settles the land around the traveller, one territory at a time.
    pub fn tend(&mut self, s: &Scene, at: V3, ahead: V3) {
        let q = self.map(at);
        if len(q) > 180.0 { self.shift(at) }
        let here = self.map(at);
        self.beasts.retain(|b| len(sub(b.at, here)) < GONE);
        let level = grove::level(self.radius, CELL);
        let mut around = grove::around(self.radius, level, at, NEAR);
        let from = |t: &TileId| (t.dir(0.5, 0.5) - at).len2();
        around.sort_by(|a, b| from(a).total_cmp(&from(b)).then(a.cmp(b)));
        let Some(t) = around.into_iter().find(|t| !self.cells.contains(t)) else {
            // Territories left far behind may be settled again.
            if self.cells.len() > 40 { let r = self.radius; self.cells.retain(|t| (t.dir(0.5, 0.5) - at).len() * r < GONE + 0.8 * CELL) }
            if !self.greeted { self.greeted = true; self.greet(s, here, ahead) }
            return
        };
        self.cells.insert(t);
        self.settle(s, t);
    }
    fn soil(&self, s: &Scene, p: P) -> Option<Soil> { grove::soil(s.land, self.place(p), 4.0) }
    fn settle(&mut self, s: &Scene, t: TileId) {
        let mut r = Rng::new(seed(s.land.seed ^ 0xbea5, (t.face as u64) << 56 | (t.x as u64) << 28 | t.y as u64));
        for (i, k) in s.fauna.kinds.iter().enumerate() {
            if !k.lives() { continue }
            let often = match k.role { Role::Herd => 0.85, Role::Tall => 0.34, Role::Small => 0.9, Role::Hunter => 0.26, Role::Flyer => 0.55 };
            for _ in 0..r.poisson(often).min(3) {
                let d = t.dir(r.f64(), r.f64());
                let p = self.map(d);
                self.found(s, i, p, &mut r);
            }
        }
    }
    /// A group settles somewhere near a place, if anything can live there.
    fn found(&mut self, s: &Scene, kind: usize, p: P, r: &mut Rng) -> bool {
        let h = self.habits[kind];
        for _ in 0..5 {
            let p = [p[0] + 14.0 * r.gauss(), p[1] + 14.0 * r.gauss()];
            let Some(q) = self.soil(s, p) else { continue };
            let good = match h.role { Role::Herd => q.green * (1.15 - 0.95 * q.trees), Role::Tall => q.trees.max(0.6 * q.green), Role::Small | Role::Flyer => q.green.max(0.8 * q.trees), Role::Hunter => q.green.max(q.trees) };
            if !r.chance(1.3 * good) { continue }
            let e = 3.0;
            let steep = [[e, 0.0], [0.0, e]].map(|d| self.soil(s, [p[0] + d[0], p[1] + d[1]]).map_or(9.0, |z| (z.height - q.height).abs() / e)).iter().cloned().fold(0.0, f64::max);
            if steep > 0.6 { continue }
            let many = match h.role { Role::Herd => 13.0, Role::Tall => 3.2, Role::Small => 5.0, Role::Hunter => 2.6, Role::Flyer => 9.0 } * m::pow(h.form.mass / match h.role { Role::Herd => 150.0, Role::Tall => 1500.0, Role::Small => 0.6, Role::Hunter => 80.0, Role::Flyer => 3.0 }, -0.16);
            let many = (many * r.range(0.6, 1.35)).round().clamp(1.0, 18.0) as u16;
            let g = self.groups.len() as u16;
            let fly = h.role == Role::Flyer && r.chance(0.6);
            self.groups.push(Group { kind: kind as u8, goal: p, until: self.time + r.range(5.0, 60.0), heart: p, many, high: r.range(14.0, 60.0), spin: if r.chance(0.5) { 1.0 } else { -1.0 } });
            let wide = h.space * (many as f64).sqrt() * if fly { 5.0 } else { 1.9 };
            let ahead = r.range(-m::PI, m::PI);
            for _ in 0..many {
                let a = [p[0] + wide * 0.6 * r.gauss(), p[1] + wide * 0.6 * r.gauss()];
                if self.soil(s, a).is_none() { continue }
                self.last += 1;
                let mut b = Beast {
                    id: self.last, kind: kind as u8, group: g, mood: if fly { Mood::Fly } else { Mood::Graze }, since: r.range(0.0, 8.0), span: r.range(4.0, 20.0), at: a, face: wrap(ahead + 0.9 * r.gauss()), speed: 0.0, turn: 0.0, want: 0.0, to: ahead, phase: r.f64(),
                    grown: if many > 2 && r.chance(0.18) { r.range(0.42, 0.72) } else { r.range(0.90, 1.08) }, belly: r.range(0.35, 0.9), fresh: 1.0, bow: 0.0, gaze: [0.0; 2], gaze_to: [0.0; 2], rest: 0.0, fall: 0.0, air: 0.0, high: 0.0, climb: 0.0, flap: r.f64(), beat: 0.0,
                    base: a, floor: 0.0, slope: [0.0; 2], foe: 0, bite: r.range(0.0, 5.0), next: self.time + r.range(0.0, 0.4),
                };
                if fly { b.air = 1.0; b.high = self.groups[g as usize].high + 3.0 * r.gauss(); b.speed = h.run; b.beat = 0.7 }
                if h.role == Role::Hunter { b.mood = if r.chance(0.5) { Mood::Rest } else { Mood::Walk }; b.belly = r.range(0.25, 0.8) }
                self.look_down(s, &mut b);
                self.beasts.push(b);
            }
            return true;
        }
        false
    }
    /// Nobody should come to a living world and find it empty.
    fn greet(&mut self, s: &Scene, here: P, ahead: V3) {
        let h = ang([ahead.dot(self.east), ahead.dot(self.north)]);
        let mut r = Rng::new(self.rng.next_u64());
        for (role, side) in [(Role::Herd, 0.07), (Role::Tall, -0.24), (Role::Flyer, 0.1), (Role::Small, -0.12)] {
            let Some(kind) = s.fauna.kinds.iter().position(|k| k.role == role && k.lives()) else { continue };
            let q = self.habits[kind];
            // Near enough to see the pattern of its hide, and just too far to frighten it.
            let spread = q.space * 3.4;
            let near = match role { Role::Flyer => 26.0, _ => (7.5 * q.form.shoulder() + 4.0).max(0.72 * q.alarm) + spread }.min(75.0);
            let seen = |b: &Beast| b.kind as usize == kind && len(sub(b.at, here)) < 1.6 * near + 8.0 && wrap(ang(sub(b.at, here)) - h).abs() < 0.7;
            if self.beasts.iter().any(seen) { continue }
            let turn = if r.chance(0.5) { 1.0 } else { -1.0 };
            for i in 0..14 { let d = near * (1.0 + 0.09 * i as f64); let a = h + turn * side + r.range(-0.1, 0.1); if self.found(s, kind, off(here, a, d), &mut r) { break } }
        }
    }
    /// Puts the middle of the map somewhere else.
    fn shift(&mut self, to: V3) {
        let north = V3::Y - to * to.y;
        let north = if north.len2() > 1e-6 { north.norm() } else { to.any_perp() };
        let east = north.cross(to);
        let turn = { let e = self.east; m::atan2(e.dot(north), e.dot(east)) };
        let new = Herd { dir: to, east, north, radius: self.radius, habits: vec![], beasts: vec![], groups: vec![], cells: HashSet::new(), grass: HashMap::new(), time: 0.0, rng: self.rng, last: 0, trust: 0.0, cries: vec![], past: VecDeque::new(), moved: 0, rein: None, greeted: true };
        let f = |p: P| new.map(self.place(p));
        let (s, c) = m::sincos(turn);
        let g = |v: P| [v[0] * c - v[1] * s, v[0] * s + v[1] * c];
        let one = |b: &Beast| Beast { at: f(b.at), base: f(b.base), face: wrap(b.face + turn), to: wrap(b.to + turn), slope: g(b.slope), ..*b };
        let beasts = self.beasts.iter().map(one).collect();
        let past = self.past.iter().map(|(t, v)| (*t, v.iter().map(one).collect())).collect();
        let groups = self.groups.iter().map(|q| Group { goal: f(q.goal), heart: f(q.heart), ..*q }).collect();
        (self.beasts, self.past, self.groups) = (beasts, past, groups);
        (self.dir, self.east, self.north) = (to, east, north);
        self.moved += 1;
    }

    // ---- living ------------------------------------------------------------------------------------
    fn tuft(&self, p: P) -> (i32, i32, i32) { let q = self.place(p) * (self.radius / TUFT); (q.x.floor() as i32, q.y.floor() as i32, q.z.floor() as i32) }
    /// How much there is to graze at a place, 0 to 1. It grows back within minutes, not weeks.
    pub fn grass(&self, p: P) -> f64 { self.grass.get(&self.tuft(p)).map_or(1.0, |(g, t)| 1.0 - (1.0 - *g as f64) * m::exp(-(self.time - t).max(0.0) / 420.0)) }
    fn look_down(&self, s: &Scene, b: &mut Beast) {
        let e = 0.8 + 0.4 * self.habits[b.kind as usize].form.trunk;
        let f = |p: P| grove_level(s.land, self.place(p));
        // Where it will be in a moment.
        let p = off(b.at, b.face, 0.12 * b.speed);
        let h = f(p);
        let old = self.floor(b);
        (b.slope, b.base, b.floor) = ([(f([p[0] + e, p[1]]) - h) / e, (f([p[0], p[1] + e]) - h) / e], p, h);
        if b.floor != 0.0 && old != 0.0 && b.air < 0.5 { let new = self.floor(b); b.high = (b.high + (old - new) * (1.0 - b.air)).clamp(-1.5, 60.0) }
    }
    /// Lets time pass. Steps should not be longer than a tenth of a second.
    pub fn step(&mut self, s: &Scene, dt: f64) {
        if dt <= 0.0 { return }
        self.time += dt;
        let guest = s.guest.map(|g| (self.map(g.dir), g));
        if let Some((_, g)) = guest { let calm = 1.0 - smoothstep(0.4, 2.2, g.speed); self.trust += (calm - self.trust) * damp(if calm > self.trust { 0.030 } else { 0.55 }, dt) }
        self.gather();
        let v = self.beasts.clone();
        for i in 0..v.len() { if self.beasts[i].next <= self.time { self.think(s, &v, i, guest) } }
        if let Some(r) = self.rein { self.lead(r) }
        self.crowd(s, dt);
        for i in 0..self.beasts.len() { let mut b = self.beasts[i]; self.go(s, &mut b, dt, guest); self.beasts[i] = b }
        self.beasts.retain(|b| b.mood != Mood::Dead || b.since < 240.0);
        if self.past.back().is_none_or(|p| self.time - p.0 >= BEAT) { self.past.push_back((self.time, self.beasts.clone())); if self.past.len() > PAST { self.past.pop_front(); } }
    }
    /// Seconds that can be undone.
    pub fn memory(&self) -> f64 { self.past.front().map_or(0.0, |p| self.time - p.0) }
    /// Takes time back: everything returns to where it was. What happens then is open again.
    pub fn rewind(&mut self, dt: f64) {
        let Some(first) = self.past.front().map(|p| p.0) else { return };
        let t = (self.time - dt).max(first);
        let mut later = (self.time, std::mem::take(&mut self.beasts));
        while self.past.len() > 1 && self.past.back().is_some_and(|p| p.0 > t) { later = self.past.pop_back().unwrap() }
        let old = self.past.back().unwrap();
        let k = if later.0 > old.0 { clamp01((t - old.0) / (later.0 - old.0)) } else { 0.0 };
        let next: HashMap<u32, &Beast> = later.1.iter().map(|b| (b.id, b)).collect();
        self.beasts = old.1.iter().map(|a| { let Some(b) = next.get(&a.id) else { return *a }; let f = |x: f64, y: f64| lerp(x, y, k); let g = |x: f64, y: f64| x + wrap(y - x) * k;
            Beast { at: [f(a.at[0], b.at[0]), f(a.at[1], b.at[1])], face: g(a.face, b.face), speed: f(a.speed, b.speed), turn: f(a.turn, b.turn), phase: f(a.phase, b.phase), bow: f(a.bow, b.bow), gaze: [f(a.gaze[0], b.gaze[0]), f(a.gaze[1], b.gaze[1])], rest: f(a.rest, b.rest), fall: f(a.fall, b.fall), air: f(a.air, b.air), high: f(a.high, b.high), climb: f(a.climb, b.climb), flap: f(a.flap, b.flap), beat: f(a.beat, b.beat), ..if k > 0.5 { **b } else { *a } } }).collect();
        // The ground under them is the one they looked at then.
        self.time = t;
        self.cries.clear();
    }
    /// What groups are up to: where their middle is, and where they want to go.
    fn gather(&mut self) {
        let mut sum = vec![([0.0, 0.0], 0u16); self.groups.len()];
        for b in &self.beasts { if b.mood != Mood::Dead { let q = &mut sum[b.group as usize]; q.0[0] += b.at[0]; q.0[1] += b.at[1]; q.1 += 1 } }
        for (g, (p, n)) in self.groups.iter_mut().zip(&sum) { g.many = *n; if *n > 0 { g.heart = [p[0] / *n as f64, p[1] / *n as f64] } }
        for i in 0..self.groups.len() {
            let g = self.groups[i];
            if g.many == 0 || self.time < g.until { continue }
            let h = &self.habits[g.kind as usize];
            let far = match h.role { Role::Herd => 60.0, Role::Tall => 45.0, Role::Small => 14.0, Role::Hunter => 110.0, Role::Flyer => 130.0 };
            // Of some places the greenest.
            let mut best = (f64::MIN, g.heart);
            for _ in 0..5 { let p = off(g.heart, self.rng.range(-m::PI, m::PI), far * self.rng.range(0.4, 1.3)); let q = self.grass(p) + self.rng.range(0.0, 0.3) - 0.4 * (len(p) / NEAR).powi(2); if q > best.0 { best = (q, p) } }
            let span = match h.role { Role::Hunter => self.rng.range(25.0, 70.0), Role::Flyer => self.rng.range(25.0, 60.0), _ => self.rng.range(35.0, 110.0) };
            let high = self.rng.range(12.0, 65.0);
            let q = &mut self.groups[i];
            (q.goal, q.until, q.high) = (best.1, self.time + span, high);
        }
    }
    fn think(&mut self, s: &Scene, all: &[Beast], i: usize, guest: Option<(P, Guest)>) {
        let mut b = all[i];
        let h = self.habits[b.kind as usize];
        let near = guest.map_or(200.0, |g| len(sub(b.at, g.0)));
        b.next = self.time + if b.mood == Mood::Flee || b.mood == Mood::Chase { 0.14 } else { self.rng.range(0.22, 0.38) } * if near > 160.0 { 1.8 } else { 1.0 };
        self.look_down(s, &mut b);
        if b.mood == Mood::Dead || self.rein.is_some_and(|r| r.id == b.id) { self.beasts[i] = b; return }
        let g = self.groups[b.group as usize];
        let old = b.mood;
        let hunter = h.role == Role::Hunter;
        let set = |b: &mut Beast, m: Mood, span: f64| if b.mood != m { (b.mood, b.since, b.span) = (m, 0.0, span) } else { b.span = b.since + span };

        // ---- danger ----
        let mut fear: Option<(P, f64, u32)> = None;
        if !hunter {
            for c in all { if self.habits[c.kind as usize].role != Role::Hunter || c.mood == Mood::Dead { continue }
                let d = len(sub(c.at, b.at));
                let far = h.sees * match c.mood { Mood::Chase => 0.8, Mood::Stalk => 0.22, Mood::Eat | Mood::Rest => 0.16, _ => 0.42 } * if b.rest > 0.5 { 0.6 } else { 1.0 };
                let meal = prey(h.form.mass * b.grown.powi(3), self.habits[c.kind as usize].form.mass);
                if d < far && (meal > 0.12 || h.role == Role::Flyer) && b.air < 0.3 && fear.is_none_or(|f| d < f.1) { fear = Some((c.at, d, c.id)) } }
        }
        let mut stare: Option<P> = fear.map(|f| f.0);
        if let Some((p, q)) = guest {
            let d = near.hypot(q.high);
            let a = h.alarm * (1.0 - 0.86 * self.trust) * (0.62 + 0.38 * (q.speed / 3.0).min(1.6));
            if d < a && b.air < 0.3 && fear.is_none_or(|f| d < f.1) { fear = Some((p, d, 0)) } else if d < 2.4 * a + 3.0 && self.rng.chance(0.25) && !matches!(b.mood, Mood::Chase | Mood::Stalk) { stare = stare.or(Some(p)) }
        }
        // Fear spreads.
        if fear.is_none() && !hunter { for c in all { if c.group == b.group && c.mood == Mood::Flee && c.since < 2.5 && c.id != b.id && len(sub(c.at, b.at)) < 22.0 + 4.0 * h.space { let from = off(c.at, c.to + m::PI, 20.0); fear = Some((from, len(sub(from, b.at)), c.foe)); break } } }
        if let Some((p, _, who)) = fear {
            if b.mood != Mood::Flee { if !all.iter().any(|c| c.group == b.group && c.mood == Mood::Flee) { self.cry(&b, Voice::Alarm) }
                if h.role == Role::Flyer { self.cry(&b, Voice::Wings) } }
            b.foe = who;
            if h.role == Role::Flyer { set(&mut b, Mood::Fly, self.rng.range(14.0, 50.0)) } else { set(&mut b, Mood::Flee, self.rng.range(2.5, 5.0)) }
            // Away from it, and with the others.
            let mut v = sub(b.at, p); let l = len(v).max(0.1); v = [v[0] / l, v[1] / l];
            for c in all { if c.group == b.group && c.id != b.id && c.mood == Mood::Flee { let (sn, cs) = m::sincos(c.face); v[0] += 0.10 * cs; v[1] += 0.10 * sn } }
            let q = sub(g.heart, b.at); let k = 0.012 * len(q).min(30.0) / len(q).max(1.0); v = [v[0] + q[0] * k, v[1] + q[1] * k];
            b.to = ang(v);
        } else {
            // ---- what one does when all is well ----
            let night = s.sun < -0.06;
            match b.mood {
                Mood::Flee if b.since > b.span => { set(&mut b, Mood::Look, self.rng.range(1.5, 5.0)); b.foe = 0 }
                Mood::Look if b.since > b.span => set(&mut b, Mood::Graze, self.rng.range(8.0, 25.0)),
                Mood::Rest if b.since > b.span && !(night && self.rng.chance(0.9)) => set(&mut b, if hunter { Mood::Walk } else { Mood::Graze }, self.rng.range(10.0, 30.0)),
                Mood::Graze | Mood::Walk if !hunter && h.role != Role::Flyer => {
                    let far = len(sub(g.goal, b.at));
                    let room = h.space * (g.many as f64).sqrt() * 1.5 + 3.0;
                    if stare.is_some() && b.mood == Mood::Graze && self.rng.chance(0.35) { set(&mut b, Mood::Look, self.rng.range(1.2, 4.0)) }
                    else if b.since > b.span {
                        if (night || b.belly > 0.92) && self.rng.chance(if night { 0.5 } else { 0.22 }) { set(&mut b, Mood::Rest, self.rng.range(25.0, 90.0)) }
                        else if far > room && self.rng.chance(0.7) { set(&mut b, Mood::Walk, self.rng.range(6.0, 16.0)) }
                        else { set(&mut b, Mood::Graze, self.rng.range(8.0, 25.0)) }
                    } else if b.mood == Mood::Walk && far < 0.6 * room { set(&mut b, Mood::Graze, self.rng.range(8.0, 25.0)) }
                }
                Mood::Graze | Mood::Walk if h.role == Role::Flyer => if b.since > b.span && !night { if self.rng.chance(0.35) { set(&mut b, Mood::Fly, self.rng.range(30.0, 90.0)); self.cry(&b, Voice::Wings) } else { set(&mut b, Mood::Graze, self.rng.range(8.0, 20.0)) } },
                Mood::Fly if b.since > b.span && (night || self.rng.chance(0.06)) && b.high < 1.0 && b.air < 0.5 => set(&mut b, Mood::Graze, self.rng.range(12.0, 40.0)),
                _ => {}
            }
            if hunter { self.hunt(&mut b, &h, all, &g, stare) }
            else if stare.is_none() && b.mood == Mood::Look { stare = guest.map(|q| q.0) }
        }
        // ---- where to, and how fast ----
        match b.mood {
            Mood::Graze => if b.since > b.bite {
                // Some bites, some steps.
                if b.want > 0.0 { b.want = 0.0; b.bite = b.since + self.rng.range(2.5, 8.0) }
                else { b.want = h.walk * self.rng.range(0.25, 0.5); b.bite = b.since + self.rng.range(0.8, 2.4); let q = sub(g.goal, b.at); let home = clamp01(len(q) / 40.0); b.to = if self.grass(off(b.at, b.face, h.space)) < 0.35 || self.rng.chance(0.3) { wrap(ang(q) + (1.6 - home) * self.rng.gauss()) } else { wrap(b.face + 0.5 * self.rng.gauss()) }; b.to = self.crown(s, &h, &b).unwrap_or(b.to) }
            },
            Mood::Walk => { b.want = h.walk * if hunter { 0.9 } else { 1.0 }; let q = sub(g.goal, b.at); let mut v = [q[0] / len(q).max(1.0), q[1] / len(q).max(1.0)]; for c in all { if c.group == b.group && c.id != b.id && len(sub(c.at, b.at)) < 25.0 { let (sn, cs) = m::sincos(c.face); v[0] += 0.06 * cs; v[1] += 0.06 * sn } } b.to = ang(v) }
            Mood::Flee => b.want = h.run * lerp(0.45, 1.0, b.fresh),
            Mood::Fly => {
                let q = sub(b.at, g.goal);
                let l = len(q).max(1.0);
                let ring = 16.0 + 1.9 * h.run * h.run / (9.81 * h.g) + 1.5 * h.space * (g.many as f64).sqrt();
                // Round the goal, always at the same distance from it.
                b.to = wrap(ang(q) + g.spin * (0.5 * m::PI + 1.1 * ((l - ring) / ring).clamp(-1.0, 1.0)));
                for c in all { if c.group == b.group && c.id != b.id { let e = sub(b.at, c.at); let l = len(e).max(0.2); if l < 2.6 * h.form.wing + 1.0 { b.to = wrap(b.to + 0.35 * wrap(ang(e) - b.to).clamp(-1.0, 1.0)) } } }
                b.want = h.run;
            }
            Mood::Chase | Mood::Stalk => {}
            _ => b.want = 0.0,
        }
        // ---- what is in the way ----
        if b.want > 0.0 && b.air < 0.5 {
            let ahead = 1.2 * h.space + 0.9 * b.speed;
            let k = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            let wet = |t: f64| self.soil(s, off(b.at, t, ahead)).is_none();
            if wet(b.to) { if let Some(t) = [0.7, -0.7, 1.4, -1.4, 2.2, -2.2, 3.1].into_iter().map(|d| wrap(b.to + k * d)).find(|t| !wet(*t)) { b.to = t } else { b.want = 0.0 }; if b.mood == Mood::Walk { self.groups[b.group as usize].until = self.time } }
            let mut near = f64::MAX;
            let (sn, cs) = m::sincos(b.to);
            let mut to = b.to;
            s.posts.near(b.at, ahead.min(14.0), |p| { let q = [p[0] - b.at[0], p[1] - b.at[1]]; let (x, y) = (q[0] * cs + q[1] * sn, q[1] * cs - q[0] * sn); let w = p[2] + 0.9 * h.form.girth + 0.25; if x > 0.0 && x < near && y.abs() < w { near = x; to = wrap(b.to - m::atan2(w - y.abs(), x.max(0.6)) * if y > 0.0 { 1.0 } else { -1.0 } * 1.25) } });
            b.to = to;
        }
        // ---- where to look ----
        let look = match b.mood { Mood::Look => stare.or(guest.map(|q| q.0)), Mood::Chase | Mood::Stalk => all.iter().find(|c| c.id == b.foe).map(|c| c.at), _ => stare.filter(|_| b.bow < 0.4 && b.mood != Mood::Flee) };
        let (gx, gy) = match look { Some(p) => { let q = sub(p, b.at); let to = -wrap(ang(q) - b.face); let up = guest.filter(|g| g.0 == p).map_or(0.0, |g| m::atan2(g.1.high - 0.8 * h.form.shoulder(), len(q).max(1.0))); if to.abs() < 2.4 { (to.clamp(-1.25, 1.25), up.clamp(-0.5, 0.7)) } else { (0.0, 0.0) } } None => if self.rng.chance(0.12) { (0.5 * self.rng.gauss(), 0.1 * self.rng.gauss()) } else { (b.want_gaze()[0], b.want_gaze()[1]) } };
        b.aim(gx, gy);
        if b.mood != old && b.mood == Mood::Walk && self.rng.chance(0.25) || self.rng.chance(0.004) { self.cry(&b, Voice::Call) }
        self.beasts[i] = b;
    }
    /// One of them calls the others of its group, and they come.
    pub fn summon(&mut self, id: u32) {
        let Some(b) = self.beasts.iter().find(|b| b.id == id && b.mood != Mood::Dead).copied() else { return };
        self.cry(&b, Voice::Call);
        for c in &mut self.beasts {
            if c.group != b.group || c.id == id || matches!(c.mood, Mood::Dead | Mood::Fly | Mood::Chase | Mood::Eat) || len(sub(c.at, b.at)) > 150.0 { continue }
            (c.mood, c.since, c.span, c.to) = (Mood::Walk, 0.0, 12.0, ang(sub(b.at, c.at)));
        }
        let t = self.time;
        let g = &mut self.groups[b.group as usize];
        (g.goal, g.until) = (b.at, t + 18.0);
    }
    /// Does with one of them what somebody else wants. For all the others it is one of its kind:
    /// they flee when it hunts, and run when it runs.
    fn lead(&mut self, r: Rein) {
        let Some(i) = self.beasts.iter().position(|b| b.id == r.id) else { return };
        let mut b = self.beasts[i];
        if b.mood == Mood::Dead { return }
        let h = self.habits[b.kind as usize];
        let set = |b: &mut Beast, m: Mood| if b.mood != m { (b.mood, b.since) = (m, 0.0) };
        b.span = f64::MAX;
        b.next = self.time + 0.2;
        if r.go > 0.02 { b.to = r.to }
        if h.role == Role::Flyer && (b.mood == Mood::Fly || r.rise > 0.0) {
            if b.mood != Mood::Fly { self.cry(&b, Voice::Wings) }
            set(&mut b, Mood::Fly);
            b.want = h.run * lerp(0.62, 1.35, clamp01(r.go));
            if b.high < 0.25 && r.rise < 0.0 { set(&mut b, Mood::Graze); b.want = 0.0 }
        } else {
            let brisk = (2.2 * h.walk).min(h.run);
            b.want = if r.go <= 0.5 { brisk * clamp01(2.0 * r.go) } else { lerp(brisk, h.run * lerp(0.45, 1.0, smoothstep(0.0, 0.3, b.fresh)), clamp01(2.0 * r.go - 1.0)) };
            let fast = b.want > 1.05 * brisk;
            if h.role == Role::Hunter {
                // Whatever it could eat and has before it knows at once what is meant.
                let own = h.form.mass;
                let meal = |c: &Beast| { let q = &self.habits[c.kind as usize]; if q.role == Role::Hunter || c.air > 0.2 { 0.0 } else if c.mood == Mood::Dead { if c.belly > 0.05 { 1.0 } else { 0.0 } } else { prey(q.form.mass * c.grown.powi(3), own) } };
                let best = self.beasts.iter().filter(|c| c.id != b.id && meal(c) > 0.10).map(|c| { let q = sub(c.at, b.at); (len(q) * (1.0 + 1.6 * wrap(ang(q) - b.face).abs()), c) }).filter(|q| q.0 < 1.4 * h.sees).min_by(|p, q| p.0.total_cmp(&q.0)).map(|q| *q.1);
                b.foe = best.map_or(0, |c| c.id);
                if let Some(c) = best {
                    let o = self.habits[c.kind as usize];
                    let near = len(sub(c.at, b.at)) < 0.55 * (h.form.trunk + o.form.trunk) + 0.7 + 0.05 * b.speed;
                    if near && c.mood == Mood::Dead { if r.act { set(&mut b, Mood::Eat); b.want = 0.0 } else if b.mood == Mood::Eat && r.go < 0.02 { b.want = 0.0 } else { set(&mut b, Mood::Walk) } self.beasts[i] = b; return }
                    if near && r.act && b.fresh > 0.1 {
                        let win = clamp01(0.85 * m::pow(own / (o.form.mass * c.grown.powi(3)), 0.35) / (1.0 + 0.6 * o.horn));
                        if self.rng.chance(win) { if let Some(v) = self.beasts.iter_mut().find(|v| v.id == c.id) { (v.mood, v.since, v.want, v.belly, v.foe) = (Mood::Dead, 0.0, 0.0, 1.0, 0) } self.cry(&b, Voice::Roar); set(&mut b, Mood::Eat); b.want = 0.0; self.beasts[i] = b; return }
                        b.fresh = (b.fresh - 0.30).max(0.0);
                    }
                }
                let m = if fast { Mood::Chase } else if b.want > 0.0 { if b.want < 0.8 * h.walk { Mood::Stalk } else { Mood::Walk } } else { Mood::Look };
                set(&mut b, m);
            } else {
                let m = if fast { Mood::Flee } else if r.act && b.want < 0.1 { Mood::Graze } else if b.want > 0.0 { Mood::Walk } else { Mood::Look };
                set(&mut b, m);
                if fast { b.foe = 0 }
                if b.mood == Mood::Graze { b.bite = f64::MAX }
            }
        }
        self.beasts[i] = b;
    }
    /// Those who eat leaves go to the nearest tree they can reach.
    fn crown(&self, s: &Scene, h: &Habit, b: &Beast) -> Option<f64> {
        if h.role != Role::Tall && h.low { return None }
        let mut best = (30.0, None);
        s.posts.near(b.at, 30.0, |p| { let q = [p[0] - b.at[0], p[1] - b.at[1]]; let d = len(q); if d < best.0 && d > 0.9 * h.space && p[3] > 1.2 { best = (d, Some(ang(q))) } });
        best.1
    }
    /// The days of a hunter.
    fn hunt(&mut self, b: &mut Beast, h: &Habit, all: &[Beast], g: &Group, stare: Option<P>) {
        let own = h.form.mass;
        let good = |c: &Beast| { let q = &self.habits[c.kind as usize]; if c.mood == Mood::Dead || q.role == Role::Hunter || c.air > 0.2 { 0.0 } else { prey(q.form.mass * c.grown.powi(3), own) * (1.0 + 0.8 * (1.0 - c.grown).max(0.0)) } };
        let foe = all.iter().find(|c| c.id == b.foe);
        match b.mood {
            Mood::Rest | Mood::Walk | Mood::Look | Mood::Graze => {
                if b.mood != Mood::Rest || b.since > b.span {
                    // Something to eat lies there already.
                    if b.belly < 0.75 && let Some(c) = all.iter().filter(|c| c.mood == Mood::Dead && c.belly > 0.05 && len(sub(c.at, b.at)) < 0.8 * h.sees).min_by(|p, q| len(sub(p.at, b.at)).total_cmp(&len(sub(q.at, b.at)))) { (b.mood, b.since, b.foe) = (Mood::Stalk, 0.0, c.id); return }
                    if b.belly < 0.62 { let best = all.iter().map(|c| (good(c) * (1.0 - len(sub(c.at, b.at)) / (1.6 * h.sees)), c)).filter(|c| c.0 > 0.10).max_by(|p, q| p.0.total_cmp(&q.0)); if let Some((_, c)) = best { (b.mood, b.since, b.foe) = (Mood::Stalk, 0.0, c.id); return } }
                }
                if b.mood == Mood::Graze { (b.mood, b.since, b.span) = (Mood::Walk, 0.0, 20.0) }
                if b.mood == Mood::Walk && b.since > b.span { if b.belly > 0.5 && self.rng.chance(0.5) { (b.mood, b.since, b.span) = (Mood::Rest, 0.0, self.rng.range(20.0, 70.0)) } else { b.span = b.since + self.rng.range(8.0, 25.0) } }
                if b.mood == Mood::Walk && len(sub(g.goal, b.at)) < 4.0 { (b.mood, b.since, b.span) = (Mood::Look, 0.0, self.rng.range(3.0, 9.0)) }
                if b.mood == Mood::Look && b.since > b.span { (b.mood, b.since, b.span) = (Mood::Walk, 0.0, self.rng.range(10.0, 30.0)) }
                let _ = stare;
            }
            Mood::Stalk | Mood::Chase => {
                let Some(c) = foe else { (b.mood, b.since, b.span, b.foe) = (Mood::Walk, 0.0, 15.0, 0); return };
                let q = sub(c.at, b.at);
                let d = len(q);
                let o = self.habits[c.kind as usize];
                let reach = 0.55 * (h.form.trunk + o.form.trunk) + 0.4;
                if c.mood == Mood::Dead {
                    b.to = ang(q); b.want = h.walk * if d > 8.0 { 1.6 } else { 0.8 };
                    if d < reach { (b.mood, b.since, b.span, b.want) = (Mood::Eat, 0.0, self.rng.range(35.0, 80.0), 0.0) }
                    return;
                }
                if b.mood == Mood::Stalk {
                    b.to = ang(q);
                    b.want = h.walk * if d > 0.6 * h.sees { 1.3 } else { 0.65 };
                    let go = (1.7 * h.run).clamp(7.0, 42.0);
                    if d < go || c.mood == Mood::Flee && d < 2.0 * go && c.foe == b.id { (b.mood, b.since) = (Mood::Chase, 0.0) }
                    if b.since > 90.0 { (b.mood, b.since, b.span, b.foe) = (Mood::Walk, 0.0, 20.0, 0) }
                } else {
                    // To where it will be.
                    let t = (d / (h.run + 0.5)).min(2.0);
                    let p = off(c.at, c.face, c.speed * t * 0.8);
                    b.to = ang(sub(p, b.at));
                    b.want = h.run * lerp(0.5, 1.0, smoothstep(0.0, 0.35, b.fresh));
                    if d < reach + 0.05 * b.speed {
                        // Whoever is large and armed gets away more often.
                        let win = clamp01(0.85 * m::pow(own / (o.form.mass * c.grown.powi(3)), 0.35) / (1.0 + 0.6 * o.horn)) * 0.7;
                        if self.rng.chance(win) {
                            if let Some(v) = self.beasts.iter_mut().find(|v| v.id == c.id) { (v.mood, v.since, v.want, v.belly, v.foe) = (Mood::Dead, 0.0, 0.0, 1.0, 0) }
                            (b.mood, b.since, b.span, b.want) = (Mood::Eat, 0.0, self.rng.range(35.0, 80.0), 0.0);
                            self.cry(b, Voice::Roar);
                        } else { b.fresh -= 0.22 }
                    }
                    if b.fresh < 0.12 || d > 2.2 * h.sees { (b.mood, b.since, b.span, b.foe) = (Mood::Rest, 0.0, self.rng.range(15.0, 40.0), 0) }
                }
            }
            Mood::Eat => if b.since > b.span || b.belly > 0.98 || foe.is_none() { (b.mood, b.since, b.span, b.foe) = (Mood::Rest, 0.0, self.rng.range(40.0, 120.0), 0) },
            _ => if b.since > b.span { (b.mood, b.since, b.span) = (Mood::Walk, 0.0, 20.0) },
        }
    }
    fn cry(&mut self, b: &Beast, voice: Voice) { if self.cries.len() < 12 { let c = Cry { dir: self.place(b.at), high: self.floor(b) + b.high + 0.8 * self.habits[b.kind as usize].form.shoulder(), kind: b.kind, grown: b.grown, voice }; self.cries.push(c) } }
    /// Bodies are solid: nobody stands in anybody, nor in a tree.
    fn crowd(&mut self, s: &Scene, dt: f64) {
        let n = self.beasts.len();
        for i in 0..n {
            let a = self.beasts[i];
            let ha = &self.habits[a.kind as usize];
            let ra = 0.5 * ha.space * a.grown;
            for j in i + 1..n {
                let b = &self.beasts[j];
                let q = [a.at[0] - b.at[0], a.at[1] - b.at[1]];
                if q[0].abs() > 9.0 || q[1].abs() > 9.0 || a.mood == Mood::Dead || b.mood == Mood::Dead { continue }
                let hb = &self.habits[b.kind as usize];
                let r = ra + 0.5 * hb.space * b.grown;
                let d2 = q[0] * q[0] + q[1] * q[1];
                if d2 > r * r || (a.floor + a.high - b.floor - b.high).abs() > r { continue }
                let d = d2.sqrt().max(1e-3);
                // The heavier one gives way less.
                let (ma, mb) = (ha.form.mass * a.grown, hb.form.mass * b.grown);
                let k = (r - d) / d * (3.0 * dt).min(0.5);
                let (wa, wb) = (mb / (ma + mb), ma / (ma + mb));
                self.beasts[i].at = [self.beasts[i].at[0] + q[0] * k * wa, self.beasts[i].at[1] + q[1] * k * wa];
                self.beasts[j].at = [self.beasts[j].at[0] - q[0] * k * wb, self.beasts[j].at[1] - q[1] * k * wb];
            }
            if a.air < 0.5 && a.speed > 0.01 && !s.posts.is_empty() {
                let mut p = self.beasts[i].at;
                let r = 0.5 * ha.form.girth * a.grown;
                s.posts.near(p, r + 1.5, |q| { let e = [p[0] - q[0], p[1] - q[1]]; let d = len(e).max(1e-3); let w = q[2] + r; if d < w { p = [q[0] + e[0] * w / d, q[1] + e[1] * w / d] } });
                self.beasts[i].at = p;
            }
        }
    }
    fn go(&mut self, s: &Scene, b: &mut Beast, dt: f64, guest: Option<(P, Guest)>) {
        let h = self.habits[b.kind as usize];
        b.since += dt;
        let dead = b.mood == Mood::Dead;
        let quick = m::pow(h.form.mass.max(0.05), -0.08);
        // ---- running ----
        let young = m::pow(b.grown, 0.5);
        let want = if dead { 0.0 } else { (b.want * if b.mood == Mood::Flee || b.mood == Mood::Chase { lerp(0.85, 1.0, young) } else { young }).min(h.run) };
        let d = wrap(b.to - b.face);
        let aloft = b.air > 0.5;
        // One slows down for a sharp bend, and takes a few steps to turn on the spot.
        let want = if aloft { want } else if want > 0.0 { want * lerp(1.0, 0.35, smoothstep(0.5, 2.2, d.abs())) } else { 0.0 };
        let grip = 0.65 * 9.81 * h.g;
        let acc = (grip * 0.55 * if b.mood == Mood::Chase { 1.3 } else { 1.0 }).min(7.0) * if want > 1.6 * h.walk { 1.0 } else { 0.35 };
        b.speed += (want - b.speed).clamp(-1.4 * acc * dt, acc * dt);
        if dead { b.speed *= 1.0 - damp(3.0, dt) }
        let most = if aloft { m::tan(0.62) * 9.81 * h.g / b.speed.max(3.0) } else { h.turn.min(grip / b.speed.max(0.1)) * (b.speed / (0.25 * h.walk)).min(1.0) };
        let aim = if dead { 0.0 } else { (2.6 * d).clamp(-most, most) };
        b.turn += (aim - b.turn) * damp(if aloft { 2.2 } else { 7.0 }, dt);
        b.face = wrap(b.face + b.turn * dt);
        b.at = off(b.at, b.face, b.speed * dt);
        let v = b.speed / young;
        let stride = gait(&h.form, v, h.g).stride * b.grown;
        if !aloft { b.phase += b.speed * dt / stride }
        b.fresh = (b.fresh + dt * if b.speed > 0.55 * h.run && !aloft { -1.0 / h.breath } else { 1.0 / 28.0 }).clamp(0.0, 1.0);
        // ---- eating ----
        b.belly = (b.belly - dt / if h.role == Role::Hunter { 420.0 } else { 600.0 }).max(0.0);
        let leaves = h.role == Role::Tall || !h.low;
        let mouth = match b.mood { Mood::Graze if b.want == 0.0 => if leaves { let mut up = false; if h.high > 1.2 { s.posts.near(b.at, h.form.neck + h.form.trunk + 2.5, |p| up |= p[3] > 1.2) }; if up { -0.75 } else if h.low { 1.0 } else { 0.35 } } else { 1.0 }, Mood::Graze => 0.55, Mood::Eat => 0.92, Mood::Stalk => 0.30, Mood::Dead => 0.1, _ => 0.0 };
        if b.mood == Mood::Graze && b.want == 0.0 && b.bow.abs() > 0.6 && mouth > 0.9 {
            let p = off(b.at, b.face, 0.6 * h.form.trunk);
            let left = self.grass(p);
            let take = (dt * 0.010 * m::pow(h.form.mass / 100.0, 0.5).clamp(0.05, 6.0)).min(left);
            self.grass.insert(self.tuft(p), ((left - take) as f32, self.time));
            b.belly = (b.belly + dt * 0.012 * left).min(1.0);
        } else if b.mood == Mood::Graze { b.belly = (b.belly + dt * 0.008).min(1.0) }
        if b.mood == Mood::Eat && let Some(c) = self.beasts.iter_mut().find(|c| c.id == b.foe) { c.belly = (c.belly - dt / 160.0).max(0.0); b.belly = (b.belly + dt / 70.0).min(1.0); b.to = ang(sub(c.at, b.at)); if wrap(b.to - b.face).abs() > 0.4 { b.face = wrap(b.face + wrap(b.to - b.face) * damp(2.0, dt)) } }
        // ---- posture ----
        let ease = |x: &mut f64, to: f64, k: f64| *x += (to - *x) * damp(k * quick, dt);
        ease(&mut b.bow, mouth, 2.6);
        ease(&mut b.rest, if b.mood == Mood::Rest && b.speed < 0.1 { 1.0 } else if b.mood == Mood::Stalk { 0.12 } else { 0.0 }, if b.mood == Mood::Flee { 6.0 } else { 1.5 });
        ease(&mut b.fall, dead as u8 as f64, 5.0);
        b.follow_gaze(damp(5.0 * quick, dt));
        // ---- flying ----
        if h.role == Role::Flyer && !dead {
            let up = b.mood == Mood::Fly && b.since <= b.span;
            let goal = if up { self.groups[b.group as usize].high * (0.85 + 0.3 * ((b.id * 37 % 100) as f64 / 100.0)) } else { -1.0 };
            let own = self.rein.filter(|r| r.id == b.id);
            let lift = if let Some(r) = own { r.rise * h.run * if r.rise > 0.0 { 0.30 } else { 0.45 } } else if b.mood == Mood::Fly { ((goal - b.high) * 0.4).clamp(-0.16 * h.run, 0.24 * h.run) } else { -0.12 * h.run };
            b.climb += (lift - b.climb) * damp(1.6, dt);
            if b.mood == Mood::Fly || b.high > 0.05 { ease(&mut b.air, if up || b.high > 0.9 * h.form.leg { 1.0 } else { 0.0 }, 5.0) } else { ease(&mut b.air, 0.0, 6.0) }
            b.high = (b.high + b.climb * dt * b.air).max(0.0);
            if b.high <= 0.0 && !up && b.mood == Mood::Fly { (b.mood, b.since, b.span, b.climb) = (Mood::Graze, 0.0, 12.0 + (b.id % 20) as f64, 0.0) }
            // It beats its wings when it has to climb, and otherwise now and then.
            let work = clamp01(if own.is_some() { 0.15 } else { 0.35 } + b.climb / (0.10 * h.run) + 0.6 * m::sin(self.time * 0.6 + b.id as f64 * 2.4)) * if b.high < 4.0 && up { 1.3 } else { 1.0 };
            ease(&mut b.beat, work.min(1.2) * b.air, 3.0);
            b.flap += dt * h.flap * lerp(0.75, 1.25, clamp01(b.beat)) * smoothstep(0.02, 0.2, b.beat);
        } else { b.high += (0.0 - b.high) * damp(9.0, dt) }
        let _ = guest;
    }
}
fn grove_level(l: &Land, d: V3) -> f64 { let (h, w) = l.shape(d, 0.6); h.max(w - 0.4) }
impl Beast {
    fn want_gaze(&self) -> [f64; 2] { [self.gaze[0] * 0.96, self.gaze[1] * 0.96] }
    fn aim(&mut self, x: f64, y: f64) { self.gaze_to = [x, y] }
    fn follow_gaze(&mut self, k: f64) { for i in 0..2 { self.gaze[i] += (self.gaze_to[i] - self.gaze[i]) * k } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::hash::StateHasher;
    use inf_universe::{rules::Rules, system::System};
    /// Some living worlds with animals on them, each with a green place to stand.
    fn worlds(n: usize) -> Vec<(Land, Fauna, V3)> {
        let rules = Rules::home();
        (1..400).filter_map(|s| { let s = System::new(s, &rules); let g = s.garden()?; let l = s.planets[g].land.clone(); let at = l.spot(3); (grove::soil(&l, at, 4.0)?.green > 0.5).then_some(())?; let f = Fauna::of(&l, 1.0, &[]); Some((l, f, at)) }).take(n).collect()
    }
    fn live(l: &Land, f: &Fauna, at: V3, seconds: f64, guest: impl Fn(f64) -> Option<Guest>, mut each: impl FnMut(&Herd)) -> Herd {
        let mut h = Herd::new(l, f, at);
        let posts = Posts::default();
        let n = (seconds / 0.05) as usize;
        for i in 0..n { let s = Scene { land: l, fauna: f, posts: &posts, sun: 0.6, guest: guest(i as f64 * 0.05) }; if i < 40 || i % 20 == 0 { h.tend(&s, at, h.east) } h.step(&s, 0.05); each(&h) }
        h
    }
    #[test] fn a_living_world_is_inhabited_and_repeats_itself() {
        for (l, f, at) in worlds(4) {
            let print = |h: &Herd| { let mut k = StateHasher::new(); for b in &h.beasts { k.u64(b.id as u64).f64s(&[b.at[0], b.at[1], b.face, b.speed, b.belly]); } k.finish() };
            let a = live(&l, &f, at, 20.0, |_| None, |_| {});
            assert!(a.beasts.len() > 12, "{} animals", a.beasts.len());
            assert!(a.count(Role::Herd) + a.count(Role::Flyer) > 3);
            assert_eq!(print(&a), print(&live(&l, &f, at, 20.0, |_| None, |_| {})));
        }
    }
    #[test] fn nobody_is_faster_than_its_legs_or_walks_on_water() {
        for (l, f, at) in worlds(3) {
            let mut wet = 0;
            let mut all = 0;
            live(&l, &f, at, 60.0, |_| None, |h| for b in &h.beasts {
                assert!(b.speed <= h.habits[b.kind as usize].run * 1.001 && b.at[0].is_finite() && b.face.abs() <= 3.2);
                if b.air < 0.5 && h.time > 3.0 { all += 1; let (g, w) = l.shape(h.place(b.at), 4.0); wet += (g < w - 0.3) as u32 }
            });
            assert!(wet * 100 <= all, "{wet} of {all} in the water");
        }
    }
    #[test] fn who_runs_at_them_is_feared_and_who_stands_still_is_not() {
        let mut done = 0;
        for (l, f, at) in worlds(8) {
            let Some(k) = f.kinds.iter().position(|k| k.role == Role::Herd && k.lives() && k.form.mass < 1200.0) else { continue };
            let mut h = Herd::new(&l, &f, at);
            let posts = Posts::default();
            let mut r = Rng::new(5);
            let quiet = Scene { land: &l, fauna: &f, posts: &posts, sun: 0.6, guest: None };
            if !h.found(&quiet, k, [0.0, 0.0], &mut r) { continue }
            for _ in 0..60 { h.step(&quiet, 0.05) }
            let heart = |h: &Herd| { let n = h.beasts.len() as f64; let p = h.beasts.iter().fold([0.0, 0.0], |a, b| [a[0] + b.at[0] / n, a[1] + b.at[1] / n]); (p, h.beasts.iter().filter(|b| b.mood == Mood::Flee).count()) };
            let from = heart(&h).0;
            let mut fled = 0;
            let mut p = [from[0] + 60.0, from[1]];
            for _ in 0..200 { p[0] -= 0.3; let g = Guest { dir: h.place(p), high: 1.7, speed: 6.0 }; h.step(&Scene { guest: Some(g), ..quiet }, 0.05); fled = fled.max(heart(&h).1) }
            assert!(fled * 2 > h.beasts.len(), "only {fled} of {} fled", h.beasts.len());
            // Then the stranger sits down among them and waits.
            let g = Guest { dir: h.place(heart(&h).0), high: 1.0, speed: 0.0 };
            for _ in 0..6000 { h.step(&Scene { guest: Some(g), ..quiet }, 0.05) }
            assert!(h.trust > 0.95 && heart(&h).1 == 0, "trust {}, {} in flight", h.trust, heart(&h).1);
            done += 1;
        }
        assert!(done >= 2, "{done} worlds");
    }
    #[test] fn one_of_them_can_be_led() {
        let (l, f, at) = worlds(1).into_iter().next().unwrap();
        let posts = Posts::default();
        let s = Scene { land: &l, fauna: &f, posts: &posts, sun: 0.6, guest: None };
        let h = live(&l, &f, at, 3.0, |_| None, |_| ());
        // It goes where it is told to, as fast as it can.
        let mut a = Herd { past: VecDeque::new(), ..h };
        let i = a.beasts.iter().position(|b| a.habits[b.kind as usize].role == Role::Herd && b.grown > 0.9).unwrap();
        let (b, run) = (a.beasts[i], a.habits[a.beasts[i].kind as usize].run);
        a.rein = Some(Rein { id: b.id, to: 0.0, go: 1.0, ..Rein::default() });
        for _ in 0..120 { a.step(&s, 0.05) }
        let c = *a.beasts.iter().find(|c| c.id == b.id).unwrap();
        assert!(c.at[0] - b.at[0] > 2.0 * run && c.speed > 0.5 * run && c.mood == Mood::Flee, "{:?} {} {run}", c.mood, c.speed);
        // Its kin run with it.
        assert!(a.beasts.iter().any(|q| q.group == b.group && q.id != b.id && q.mood == Mood::Flee) || !a.beasts.iter().any(|q| q.group == b.group && q.id != b.id));
        // One with wings climbs, turns and comes down again.
        if let Some(b) = a.beasts.iter().find(|b| a.habits[b.kind as usize].role == Role::Flyer).copied() {
            a.rein = Some(Rein { id: b.id, to: 1.0, go: 0.5, rise: 1.0, act: false });
            for _ in 0..200 { a.step(&s, 0.05) }
            let up = a.beasts.iter().find(|c| c.id == b.id).unwrap().high;
            assert!(up > b.high + 8.0, "{} {up}", b.high);
            a.rein = Some(Rein { id: b.id, to: 1.0, go: 0.5, rise: -1.0, act: false });
            for _ in 0..1200 { a.step(&s, 0.05) }
            let c = a.beasts.iter().find(|c| c.id == b.id).unwrap();
            assert!(c.high < 0.3 && c.mood != Mood::Fly, "{} {:?}", c.high, c.mood);
        }
    }
    #[test] fn hunters_hunt_and_eat() {
        let (mut chases, mut kills) = (0, 0);
        for (l, f, at) in worlds(10) {
            let (Some(a), Some(b)) = (f.kinds.iter().position(|k| k.role == Role::Hunter && k.lives()), f.kinds.iter().position(|k| k.role == Role::Herd && k.lives())) else { continue };
            let mut h = Herd::new(&l, &f, at);
            let posts = Posts::default();
            let s = Scene { land: &l, fauna: &f, posts: &posts, sun: 0.6, guest: None };
            let mut r = Rng::new(8);
            if !h.found(&s, b, [0.0, 0.0], &mut r) || !h.found(&s, a, [55.0, 10.0], &mut r) { continue }
            for b in &mut h.beasts { b.belly = 0.4 }
            let (mut c, mut k) = (false, false);
            for _ in 0..6000 { h.step(&s, 0.05); c |= h.beasts.iter().any(|b| b.mood == Mood::Chase); k |= h.beasts.iter().any(|b| b.mood == Mood::Eat) }
            chases += c as u32;
            kills += k as u32;
        }
        assert!(chases >= 3 && kills >= 1, "{chases} chases, {kills} kills");
    }
    #[test] fn time_can_be_taken_back() {
        let (l, f, at) = worlds(1).remove(0);
        let mut h = live(&l, &f, at, 30.0, |_| None, |_| {});
        let (t, then) = (h.time, h.beasts.clone());
        let posts = Posts::default();
        let s = Scene { land: &l, fauna: &f, posts: &posts, sun: 0.6, guest: None };
        for _ in 0..200 { h.step(&s, 0.05) }
        for _ in 0..200 { h.rewind(0.05) }
        assert!((h.time - t).abs() < 1e-6);
        assert_eq!(h.beasts.len(), then.len());
        for (a, b) in h.beasts.iter().zip(&then) { assert_eq!(a.id, b.id); assert!(len(sub(a.at, b.at)) < 0.35 + 0.1 * b.speed, "{:?} {:?}", a.at, b.at) }
        // It does not go back farther than anyone remembers.
        h.rewind(1e6);
        assert!(h.time >= 0.0 && !h.beasts.is_empty());
        h.step(&s, 0.05);
    }
    #[test] fn the_map_moves_and_the_animals_stay_where_they_are() {
        let (l, f, at) = worlds(1).remove(0);
        let mut h = live(&l, &f, at, 5.0, |_| None, |_| {});
        let old: Vec<(V3, V3)> = h.beasts.iter().map(|b| (h.place(b.at), h.axes(b)[0])).collect();
        let to = (at + h.east * (300.0 / l.radius) + h.north * (170.0 / l.radius)).norm();
        h.shift(to);
        for (b, (p, d)) in h.beasts.iter().zip(&old) { assert!((h.place(b.at) - *p).len() * l.radius < 0.01); assert!(h.axes(b)[0].dot(*d) > 0.9999) }
    }
}
