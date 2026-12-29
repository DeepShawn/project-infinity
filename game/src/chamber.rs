//! A chamber: people, things and mechanisms in folded four-dimensional space.
//!
//! [`Chamber`] is a deterministic [`World`]. Whoever moves in it is an [`Actor`] that belongs to a
//! [`Life`]. A life is a recording: where it began, and what was done every tick. Travelling back
//! in time closes the current life and starts another one earlier; the closed life is then lived
//! again by an echo, tick by tick, in whatever the world has become. The table of lives is shared
//! by all moments of a session, so a state only has to remember which lives are present.

use crate::level::*;
use inf_core::{Biv4, Codec, DecodeError, M4, Reader, Rng, Rot4, Sim4, StateHasher, V4, Writer, codec_enum, codec_struct, m};
#[cfg(test)] use inf_core::v4;
use inf_physics::rigid::{self, Arena, Rigid, Shape, What};
use inf_spacetime::{GateNet, World, time::Log};
use std::sync::Arc;

pub const DT: f64 = 1.0 / 60.0;
/// Reach of an arm, for someone of size 1.
pub const REACH: f64 = 3.4;
/// How far away gates can be sewn.
pub const SEW: f64 = 60.0;
/// The tangent that `tap` counts as `4096`.
pub const TAP: f64 = 4096.0;
/// Look and turn angles are counted in these.
pub const ANGLE: f64 = 1.0 / 4096.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Act { #[default] None, /** Take, press or sew what lies in the direction of `tap`. */ Tap, /** Put down what is held. */ Drop, Throw, /** Step into the neighbouring timeline. */ Hop }
impl Act { pub const ALL: &'static [Act] = &[Act::None, Act::Tap, Act::Drop, Act::Throw, Act::Hop]; }
codec_enum!(Act);

/// What someone does in one tick. Quantised, so that recordings are small and exact.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Input { /** Right, forward. */ pub walk: [i8; 2], /** Right, up. */ pub look: [i16; 2], /** From the visible towards the unseen direction. */ pub turn: i16, /** How gravity leans: right, forward. */ pub tilt: [i8; 2], pub act: Act, pub tap: [i16; 2], pub cmds: Vec<Cmd> }
codec_struct!(Input { walk, look, turn, tilt, act, tap, cmds });
/// Changes that do not come from a body in the room.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd { /** Rewrites a law: which one, and its value. */ Law(u8, f64), Sew(u16, u16), Unsew(u16), Survey(u8), Strike(u8) }
impl Codec for Cmd {
    fn enc(&self, w: &mut Writer) { match self { Cmd::Law(k, v) => { w.u8(0); w.u8(*k); w.f64(*v) } Cmd::Sew(a, b) => { w.u8(1); a.enc(w); b.enc(w) } Cmd::Unsew(a) => { w.u8(2); a.enc(w) } Cmd::Survey(i) => { w.u8(3); w.u8(*i) } Cmd::Strike(i) => { w.u8(4); w.u8(*i) } } }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> { Ok(match r.u8()? { 0 => Cmd::Law(r.u8()?, r.finite()?), 1 => Cmd::Sew(Codec::dec(r)?, Codec::dec(r)?), 2 => Cmd::Unsew(Codec::dec(r)?), 3 => Cmd::Survey(r.u8()?), 4 => Cmd::Strike(r.u8()?), _ => return Err(DecodeError::BadValue("指令")) }) }
}

/// Something that happened this tick, for sound, light and messages.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event { pub kind: What2, pub space: u16, pub pos: V4, pub force: f64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What2 { Step, Land, Grab, Drop, Throw, Hit, Press, Release, Door, Lever, Sew, Unsew, Cross, Break, Arrive, Vanish, Paradox, Fall, Goal, Deny, Pick, Hop }

/// What can be touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target { Lever(usize), Thing(u16), Gate(u16) }

/// Someone in the room.
#[derive(Clone, Debug, PartialEq)]
pub struct Actor {
    pub life: u32, pub space: u16, pub feet: V4, pub vel: V4,
    /// Right, up, back and the unseen direction.
    pub frame: M4, pub pitch: f64, pub size: f64,
    pub ground: bool, pub air: u16, pub walked: f64,
    pub held: Option<u16>, pub grip: f64, pub hold: M4, /** From the holder's space to the space the thing is in, along the way the arm goes. */ pub reach: Sim4, pub lost: u8,
    /// The gate picked for sewing.
    pub thread: Option<u16>,
    /// The last safe place: where someone who falls out of the world wakes up.
    pub safe: Safe,
}
codec_struct!(Actor { life, space, feet, vel, frame, pitch, size, ground, air, walked, held, grip, hold, reach, lost, thread, safe });
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Safe { pub space: u16, pub feet: V4, pub frame: M4, pub size: f64 }
codec_struct!(Safe { space, feet, frame, size });
impl Actor {
    pub fn up(&self) -> V4 { self.frame.c[1] }
    pub fn eye(&self) -> V4 { self.feet + self.frame.c[1] * (EYE * self.size) }
    /// Axes of the view: the body's frame with the head tilted.
    pub fn view(&self) -> M4 {
        let (s, c) = m::sincos(self.pitch);
        let f = &self.frame.c;
        M4 { c: [f[0], f[1] * c + f[2] * s, f[2] * c - f[1] * s, f[3]] }
    }
    pub fn forward(&self) -> V4 { self.view().c[2] * -1.0 }
    fn map(&mut self, t: &Sim4, space: u16) {
        self.feet = t.point(self.feet);
        self.vel = t.vector(self.vel);
        self.frame = M4 { c: self.frame.c.map(|c| t.dir(c)) };
        self.size *= t.s;
        self.grip *= t.s;
        self.reach = self.reach.then_after(&t.inv());
        self.space = space;
    }
}

/// A stretch of someone's time, from arriving to leaving through time again.
#[derive(Clone, Debug)]
pub struct Life { pub start: u64, pub actor: Actor, /** What was brought along. */ pub cargo: Option<(Rigid, Tag)>, /** A whole present that was kept as a second timeline. */ pub branch: Option<Arc<Branch>>, /** What was done, once the life is over. */ pub track: Option<Arc<Log<Input>>>, /** Whether it left holding something. */ pub took: bool }
/// A copy of one timeline's contents.
#[derive(Clone, Debug, PartialEq)]
pub struct Branch { pub sheet: Sheet, pub bodies: Vec<(Rigid, Tag)> }
codec_struct!(Branch { sheet, bodies });
/// What a body is, besides being a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tag { /** Index into the level's things, or [`SHARD`]. */ pub thing: u16, /** The life whose departure this thing depends on. */ pub debt: Option<u32> }
codec_struct!(Tag { thing, debt });
pub const SHARD: u16 = u16::MAX;

/// The mechanisms of one timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet { pub signals: u64, pub levers: u64, pub kept: u64, pub broken: u64, pub pressed: u64, /** Gates whose logic holds. */ pub open: u64, pub doors: Vec<f64>, /** Seams, by local gate number. */ pub links: Vec<Option<u16>>, /** For every laser, whether it shone 0, 1, 2… ticks ago. */ pub trails: Vec<Trail> }
codec_struct!(Sheet { signals, levers, kept, broken, pressed, open, doors, links, trails });
/// One bit per tick, the newest in bit 0: eight and a half seconds of light under way.
pub type Trail = [u64; 8];

#[derive(Clone)]
pub struct Chamber {
    pub level: Arc<Level>, pub built: Arc<Built>,
    pub lives: Arc<Vec<Life>>,
    pub tick: u64, /** Seconds of the room's own time. */ pub clock: f64,
    pub laws: Laws, pub lean: V4, pub done: bool,
    pub sheets: Vec<Sheet>, pub bodies: Vec<Rigid>, pub tags: Vec<Tag>, pub actors: Vec<Actor>,
    pub rng: Rng, pub next: u16,
    pub ar: Arc<Arena>,
    pub events: Vec<Event>,
}

/// Rotates `v` by `a` in the plane of the orthonormal pair `(p, q)`, from `p` towards `q`.
fn swing(p: V4, q: V4, a: f64, v: V4) -> V4 {
    let (s, c) = m::sincos(a);
    let (x, y) = (v.dot(p), v.dot(q));
    v + p * (x * (c - 1.0) - y * s) + q * (y * (c - 1.0) + x * s)
}
/// The smallest rotation towards `to`, at most `max` radians.
fn align(f: &mut M4, from: V4, to: V4, spare: V4, max: f64) -> bool {
    let c = from.dot(to);
    if c > 1.0 - 1e-12 { return false }
    let q = if c < -0.9999 { spare } else { (to - from * c).norm() };
    let a = m::acos(c);
    for v in &mut f.c { *v = swing(from, q, a.min(max), *v) }
    true
}
fn sheet_new(l: &Level) -> Sheet { Sheet { signals: 0, levers: 0, kept: 0, broken: 0, pressed: 0, open: 0, doors: vec![0.0; l.doors.len()], links: l.portals.iter().map(|p| p.gate.link).collect(), trails: vec![[0; 8]; l.lasers.len()] } }

const DOLL: [(f64, f64); 3] = [(0.62, 0.27), (1.05, 0.27), (1.48, 0.24)];

impl Chamber {
    pub fn new(level: Arc<Level>) -> Chamber {
        let built = Arc::new(Built::new(&level));
        let l = &level;
        let up = l.places[l.start.space as usize].up;
        let mut frame = M4::ID;
        align(&mut frame, V4::Y, up, V4::X, 10.0);
        let (s, c) = m::sincos(l.start.yaw);
        let (r, b) = (frame.c[0], frame.c[2]);
        frame.c[0] = r * c + b * s;
        frame.c[2] = b * c - r * s;
        let safe = Safe { space: l.start.space, feet: l.start.pos, frame, size: l.start.size };
        let actor = Actor { life: 0, space: safe.space, feet: safe.feet, vel: V4::ZERO, frame, pitch: 0.0, size: safe.size, ground: true, air: 0, walked: 0.0, held: None, grip: 0.0, hold: M4::ID, reach: Sim4::ID, lost: 0, thread: None, safe };
        let mut bodies = vec![];
        let mut tags = vec![];
        for (i, t) in l.things.iter().enumerate() {
            let shape = match t.form { Form::Cube => Shape::Box(t.half), _ => Shape::Ball(t.half.x) };
            bodies.push(Rigid { rot: t.rot.map_or(Rot4::ID, |r| Rot4::from_mat(&r)), friction: t.friction, bounce: t.bounce, ..Rigid::new(i as u16, t.space, t.pos, shape, t.mass) });
            tags.push(Tag { thing: i as u16, debt: None });
        }
        let mut sheet = sheet_new(l);
        if built.chime.active() { sheet.trails.push([0; 8]); }
        let sheets = vec![sheet];
        let mut c = Chamber {
            lives: Arc::new(vec![Life { start: 0, actor: actor.clone(), cargo: None, branch: None, track: None, took: false }]),
            tick: 0, clock: 0.0, laws: l.laws, lean: V4::ZERO, done: false, sheets, next: bodies.len() as u16, bodies, tags, actors: vec![actor],
            rng: Rng::new(l.name.bytes().fold(7u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64))), ar: Arc::new(Arena { solids: vec![], net: GateNet::default(), gravity: vec![], four: l.four, air: 0.0, spin: 0.15, grip: 1.0 }), events: vec![],
            level, built,
        };
        c.logic();
        c.rebuild();
        c
    }
    pub fn places(&self) -> usize { self.level.places.len() }
    /// The place of the level that a space is a copy of.
    pub fn local(&self, s: u16) -> usize { s as usize % self.places() }
    pub fn sheet_of(&self, s: u16) -> usize { s as usize / self.places() }
    pub fn gate_id(&self, g: u16) -> usize { g as usize % self.level.portals.len().max(1) }
    /// The one the player is living now.
    pub fn me(&self) -> Option<&Actor> { self.actors.iter().find(|a| self.lives[a.life as usize].track.is_none()) }
    pub fn body(&self, id: u16) -> Option<&Rigid> { self.bodies.iter().find(|b| b.id == id) }
    /// Against gravity, whichever way the law has turned it.
    pub fn up(&self, s: u16) -> V4 { let p = &self.level.places[self.local(s)]; if p.g * self.laws.g < 0.0 { p.up * -1.0 } else { p.up } }

    /// Derives everything the solver needs from the state.
    fn rebuild(&mut self) {
        let (n, per, gates) = (self.places() as u16, self.built.solids.len(), self.level.portals.len() as u16);
        let mut ar = Arena { solids: Vec::with_capacity(per * self.sheets.len()), net: GateNet::default(), gravity: vec![], four: self.level.four, air: self.laws.air, spin: 0.15, grip: self.laws.grip };
        for (k, sh) in self.sheets.iter().enumerate() {
            let k = k as u16;
            ar.solids.extend(self.built.solids.iter().map(|s| rigid::Solid { space: s.space + k * n, ..*s }));
            for (i, p) in self.level.portals.iter().enumerate() {
                let link = sh.links[i].filter(|j| sh.open >> i & 1 == 1 && sh.open >> j & 1 == 1).map(|j| {
                    // With a second timeline, a rift leads across instead of straight through.
                    if p.rift == Some(j) && self.sheets.len() > 1 { j + (1 - k.min(1)) * gates } else { j + k * gates }
                });
                ar.net.gates.push(inf_spacetime::Gate { space: p.gate.space + k * n, link, ..p.gate });
            }
            for p in &self.level.places { ar.gravity.push((self.lean - p.up) * (p.g * self.laws.g)) }
        }
        self.ar = Arc::new(ar);
        self.settle(false);
    }
    /// Carries the state of the mechanisms over to the solids.
    fn settle(&mut self, moving: bool) {
        let per = self.built.solids.len();
        let mut change: Vec<(usize, V4, V4, bool)> = vec![];
        for (k, sh) in self.sheets.iter().enumerate() {
            let at = k * per;
            for (i, _) in self.level.portals.iter().enumerate() {
                let j = at + self.built.plug + i;
                let on = self.ar.net.gates[k * self.level.portals.len() + i].link.is_none();
                if self.ar.solids[j].on != on { change.push((j, self.ar.solids[j].center, V4::ZERO, on)) }
            }
            for (i, d) in self.level.doors.iter().enumerate() {
                let j = at + self.built.door + i;
                let c = d.center + d.slide * inf_core::smoothstep(0.0, 1.0, sh.doors[i]);
                let old = self.ar.solids[j].center;
                if c != old || self.ar.solids[j].vel != V4::ZERO { change.push((j, c, if moving { (c - old) / DT } else { V4::ZERO }, true)) }
            }
            for i in 0..self.level.panes.len() {
                let j = at + self.built.pane + i;
                let on = sh.broken >> i & 1 == 0;
                if self.ar.solids[j].on != on { change.push((j, self.ar.solids[j].center, V4::ZERO, on)) }
            }
        }
        if change.is_empty() { return }
        let ar = Arc::make_mut(&mut self.ar);
        for (j, c, v, on) in change { let s = &mut ar.solids[j]; s.center = c; s.vel = v; s.on = on }
    }

    fn emit(&mut self, kind: What2, space: u16, pos: V4, force: f64) { self.events.push(Event { kind, space, pos, force }) }

    // ---- time travellers -------------------------------------------------------------------------

    fn arrivals(&mut self) {
        let lives = self.lives.clone();
        for (i, l) in lives.iter().enumerate() {
            if l.start != self.tick || self.actors.iter().any(|a| a.life == i as u32) { continue }
            if let Some(b) = &l.branch { self.graft(b) }
            let mut a = l.actor.clone();
            a.life = i as u32;
            if let Some((b, tag)) = &l.cargo {
                let id = self.spare();
                a.held = Some(id);
                self.bodies.push(Rigid { id, ..b.clone() });
                self.tags.push(*tag);
            }
            if i > 0 { self.emit(What2::Arrive, a.space, a.eye(), a.size) }
            self.actors.push(a);
        }
    }
    fn spare(&mut self) -> u16 { let id = self.next; self.next = self.next.wrapping_add(1); id }
    /// Adds a kept present as the second timeline.
    fn graft(&mut self, b: &Branch) {
        let n = self.places() as u16;
        self.cut(1);
        self.sheets.push(b.sheet.clone());
        for (r, t) in &b.bodies { let id = self.spare(); self.bodies.push(Rigid { id, space: r.space % n + n, ..r.clone() }); self.tags.push(*t) }
        self.rebuild();
    }
    /// Forgets every timeline from `k` on.
    fn cut(&mut self, k: usize) {
        if self.sheets.len() <= k { return }
        self.sheets.truncate(k);
        let lim = (k * self.places()) as u16;
        let keep: Vec<bool> = self.bodies.iter().map(|b| b.space < lim).collect();
        let mut i = keep.iter();
        self.bodies.retain(|_| *i.next().unwrap());
        let mut i = keep.iter();
        self.tags.retain(|_| *i.next().unwrap());
        self.actors.retain(|a| a.space < lim);
    }
    /// A copy of the timeline that `space` belongs to, for keeping it.
    pub fn branch(&self, sheet: usize) -> Branch {
        let n = self.places();
        Branch { sheet: self.sheets[sheet].clone(), bodies: self.bodies.iter().zip(&self.tags).filter(|(b, _)| b.space as usize / n == sheet).map(|(b, t)| (Rigid { space: (b.space as usize % n) as u16, ..b.clone() }, *t)).collect() }
    }
    /// Someone whose recording has run out leaves for the past, and takes along what was taken.
    fn departures(&mut self) {
        let lives = self.lives.clone();
        let mut i = 0;
        while i < self.actors.len() {
            let a = &self.actors[i];
            let l = &lives[a.life as usize];
            let over = l.track.as_ref().is_some_and(|t| self.tick >= t.range().end);
            if !over { i += 1; continue }
            let a = self.actors.remove(i);
            let got = a.held.filter(|h| self.bodies.iter().any(|b| b.id == *h));
            self.emit(What2::Vanish, a.space, a.eye(), a.size);
            if let Some(h) = got { let k = self.bodies.iter().position(|b| b.id == h).unwrap(); self.bodies.remove(k); self.tags.remove(k); }
            if l.took && got.is_none() {
                // The loan was never taken out, so what was bought with it cannot exist.
                for k in (0..self.bodies.len()).rev() {
                    if self.tags[k].debt != Some(a.life) { continue }
                    let b = self.bodies.remove(k);
                    self.tags.remove(k);
                    self.emit(What2::Paradox, b.space, b.pos, b.shape.bound());
                    for x in &mut self.actors { if x.held == Some(b.id) { x.held = None } }
                }
            }
        }
    }

    // ---- people ----------------------------------------------------------------------------------

    fn act(&mut self, i: usize, inp: &Input) {
        let mut a = self.actors[i].clone();
        let p = self.level.powers;
        let mine = self.lives[a.life as usize].track.is_none();
        // Looking.
        let yaw = inp.look[0] as f64 * ANGLE;
        if yaw != 0.0 { let f = &mut a.frame.c; (f[0], f[2]) = (swing(f[2], f[0], -yaw, f[0]), swing(f[2], f[0], -yaw, f[2])) }
        a.pitch = (a.pitch + inp.look[1] as f64 * ANGLE).clamp(-1.45, 1.45);
        // Turning towards the unseen direction; letting go settles on the nearest axis.
        if p & power::TURN != 0 {
            let w = a.frame.c[3];
            if inp.turn != 0 {
                // Right and unseen change places; ahead stays ahead.
                let (r, t) = (a.frame.c[0], inp.turn as f64 * ANGLE);
                for k in [0, 3] { a.frame.c[k] = swing(r, w, t, a.frame.c[k]) }
            } else {
                let mut best = V4::W;
                for k in 0..4 { let e = V4::AXES[k]; if w.dot(e).abs() > w.dot(best).abs() + 1e-9 { best = e } }
                let to = best * w.dot(best).signum();
                let spare = a.frame.c[0];
                align(&mut a.frame, w, to, spare, 4.5 * DT);
            }
        }
        // Standing up straight in the local gravity.
        let up = self.up(a.space);
        if a.up().dot(up) < 1.0 - 1e-12 {
            let mid = a.feet + a.up() * (0.95 * a.size);
            let (u, b) = (a.up(), a.frame.c[2]);
            align(&mut a.frame, u, up, b, 5.0 * DT);
            a.feet = mid - a.up() * (0.95 * a.size);
        }
        a.frame = { let f = a.frame.c; let o = M4 { c: [f[1], f[0], f[2], f[3]] }.ortho().c; M4 { c: [o[1], o[0], o[2], o[3]] } };
        if mine && p & power::TILT != 0 {
            let lean = a.frame.c[0] * (inp.tilt[0] as f64 / 127.0) - a.frame.c[2] * (inp.tilt[1] as f64 / 127.0);
            if (lean - self.lean).len() > 0.004 {
                self.lean = lean;
                let (g, n) = (self.laws.g, self.places());
                let ar = Arc::make_mut(&mut self.ar);
                for (k, v) in ar.gravity.iter_mut().enumerate() { let q = &self.level.places[k % n]; *v = (lean - q.up) * (q.g * g) }
                for b in &mut self.bodies { b.wake() }
            }
        }
        self.walk(&mut a, inp);
        self.actors[i] = a;
        match inp.act { Act::None => {} Act::Tap => self.tap(i, inp.tap), Act::Drop => self.release(i, 0.0), Act::Throw => self.release(i, 7.0), Act::Hop => self.hop(i) }
        for c in &inp.cmds {
            match c {
                Cmd::Law(k, v) if p & power::LAWS != 0 => { set_law(&mut self.laws, *k, *v); self.rebuild(); for (b, t) in self.bodies.iter_mut().zip(&self.tags) { b.wake(); if t.thing != SHARD { b.bounce = self.level.things[t.thing as usize].bounce.max(self.laws.bounce) } } }
                Cmd::Sew(x, y) if p & power::FOLD != 0 => { let n = self.level.portals.len(); if (*x as usize) < n && (*y as usize) < n && x != y && self.level.portals[*x as usize].free && self.level.portals[*y as usize].free { let s = self.sheet_of(self.actors[i].space); self.sew(s, *x, *y) } }
                Cmd::Strike(index) if self.built.chime.accepts(*index) => {
                    let sheet = self.sheet_of(self.actors[i].space);
                    if *index == crate::chime::REST {
                        self.built.chime.strike(&mut self.sheets[sheet], *index);
                    } else {
                        let k = *index as usize;
                        self.lever(sheet, k, self.level.levers[k].center);
                    }
                }
                Cmd::Survey(index) if p & power::SURVEY != 0 => {
                    if let Some(station) = self.built.stations.get(*index as usize).copied() {
                        let s = self.sheet_of(self.actors[i].space);
                        if self.sheets[s].levers & station.bit == 0 {
                            let met = station.read(self, s).is_some_and(|r| station.goal.holds(&r));
                            if met { self.sheets[s].levers |= station.bit }
                            let space = station.space + (s * self.places()) as u16;
                            self.emit(if met { What2::Lever } else { What2::Deny }, space, station.origin, 1.0);
                        }
                    }
                }
                Cmd::Unsew(x) if p & power::FOLD != 0 && self.level.portals.get(*x as usize).is_some_and(|p| p.free) => { let s = self.sheet_of(self.actors[i].space); self.unsew(s, *x) }
                _ => {}
            }
        }
    }

    fn walk(&mut self, a: &mut Actor, inp: &Input) {
        let s = a.size;
        let g = (self.level.places[self.local(a.space)].g * self.laws.g).abs();
        let want = (a.frame.c[0] * (inp.walk[0] as f64 / 127.0) - a.frame.c[2] * (inp.walk[1] as f64 / 127.0)) * (3.6 * s);
        let up = a.up();
        let mut vy = a.vel.dot(up);
        let flat = a.vel - up * vy;
        let k = if a.ground { 34.0 * self.laws.grip.clamp(0.02, 1.0) } else { 6.0 } * s * DT;
        let dv = want - flat;
        let flat = flat + if dv.len() > k { dv.norm() * k } else { dv };
        if !a.ground { vy = (vy - g * DT).max(-32.0 * s.max(1.0)) }
        a.vel = flat + up * vy;
        let steps = ((a.vel.len() * DT / (0.1 * s)).ceil() as usize).clamp(1, 8);
        let mut pushed = 0.0;
        let h = DT / steps as f64;
        for _ in 0..steps {
            let ar = self.ar.clone();
            let eye = a.eye();
            a.feet += a.vel * h;
            // A body is three balls, one above the other.
            for (y, r) in DOLL {
                let up = a.up();
                let c0 = a.feet + up * (y * s);
                let mut c = c0;
                let mut hits = vec![];
                let vel = a.vel;
                rigid::resolve_ball(&ar, &self.bodies, a.space, &mut c, r * s, a.held, |w, p, n, v| hits.push((w, p, n, v)));
                a.feet += c - c0;
                pushed += (c - c0).len();
                for (w, _, n, v) in hits {
                    let into = (a.vel - v).dot(n);
                    if into < 0.0 { a.vel -= n * into }
                    if let What::Body(id) = w && n.dot(up).abs() < 0.6 && let Some(b) = self.bodies.iter_mut().find(|b| b.id == id) {
                        let push = -(vel - b.vel).dot(n);
                        if push > 0.0 { let me = 70.0 * s * s * s; b.vel -= n * (push * me / (me + b.mass) * 0.7); b.wake() }
                    }
                }
            }
            if let Some(c) = ar.net.first_crossing(a.space, eye, a.eye()) {
                a.map(&c.map, c.space);
                a.air = 0;
                self.emit(What2::Cross, a.space, a.eye(), c.map.s);
            }
            self.stand(a, &ar);
        }
        if a.ground {
            let l = flat.len() * DT / s;
            if (a.walked % 0.75) + l >= 0.75 { self.emit(What2::Step, a.space, a.feet, s) }
            a.walked += l;
            if a.air == 0 && a.up().dot(self.up(a.space)) > 0.999 && self.tick % 20 == 0 { a.safe = Safe { space: a.space, feet: a.feet, frame: a.frame, size: a.size } }
        } else {
            a.air = a.air.saturating_add(1);
            if a.air > 260 || a.feet.len() > 3000.0 || pushed > 1.2 * s {
                let (q, f) = (a.safe, a.feet);
                self.emit(What2::Fall, a.space, f, 1.0);
                (a.space, a.feet, a.frame, a.size, a.vel, a.air) = (q.space, q.feet, q.frame, q.size, V4::ZERO, 0);
            }
        }
    }
    /// Finds the ground with rays from the hips, so that steps and slopes are walked, not hit.
    fn stand(&mut self, a: &mut Actor, ar: &Arena) {
        let s = a.size;
        let up = a.up();
        let hip = a.feet + up * (0.62 * s);
        let snap = if a.ground { 0.30 } else { 0.03 };
        let mut best: Option<(f64, f64)> = None;
        let r = 0.17 * s;
        for o in [V4::ZERO, a.frame.c[0] * r, a.frame.c[0] * -r, a.frame.c[2] * r, a.frame.c[2] * -r] {
            let Some(h) = rigid::raycast(ar, &self.bodies, a.space, hip + o, up * -1.0, (0.62 + snap) * s, a.held) else { continue };
            if h.normal.dot(h.map.dir(up)) < 0.6 { continue }
            let lift = match h.what { What::Solid(k) => h.map.r.tmul_v(ar.solids[k as usize].vel).dot(up) / h.map.s, What::Body(_) => 0.0 };
            if best.is_none_or(|b| h.dist < b.0) { best = Some((h.dist, lift)) }
        }
        let vy = a.vel.dot(up);
        match best {
            Some((d, lift)) if vy <= lift + 0.5 * s => {
                if !a.ground && vy < -2.0 * s { self.emit(What2::Land, a.space, a.feet, -vy / s) }
                a.feet += up * ((0.62 * s - d) * if a.ground { 0.4 } else { 1.0 });
                a.vel += up * (lift - vy);
                a.ground = true;
                a.air = 0;
            }
            _ => a.ground = false,
        }
    }
    /// What a tap in this direction would touch.
    pub fn target(&self, a: &Actor, d: V4) -> Option<Target> {
        let per = self.built.solids.len();
        let hit = rigid::raycast(&self.ar, &self.bodies, a.space, a.eye(), d, REACH * a.size, a.held);
        if let Some(h) = &hit {
            if let What::Solid(k) = h.what && let k = k as usize % per && (self.built.lever..self.built.sensor).contains(&k) { return Some(Target::Lever(k - self.built.lever)) }
            if let What::Body(id) = h.what && a.held.is_none() && self.level.powers & power::GRAB != 0 && self.can_lift(a, id) { return Some(Target::Thing(id)) }
        }
        if a.held.is_none() && self.level.powers & power::FOLD != 0 { return self.gate_at(a, d).map(Target::Gate) }
        None
    }
    fn can_lift(&self, a: &Actor, id: u16) -> bool {
        let Some(k) = self.bodies.iter().position(|b| b.id == id) else { return false };
        let (t, s) = (self.tags[k].thing, a.size);
        t != SHARD && self.level.things[t as usize].carry && self.bodies[k].mass <= 110.0 * s * s * s && !self.actors.iter().any(|a| a.held == Some(id))
    }
    pub(crate) fn aim(a: &Actor, tap: [i16; 2]) -> V4 { let v = a.view(); (v.c[0] * (tap[0] as f64 / TAP) + v.c[1] * (tap[1] as f64 / TAP) - v.c[2]).norm() }
    fn tap(&mut self, i: usize, tap: [i16; 2]) {
        let a = self.actors[i].clone();
        let (d, s) = (Self::aim(&a, tap), a.size);
        let per = self.built.solids.len();
        let ar = self.ar.clone();
        let hit = rigid::raycast(&ar, &self.bodies, a.space, a.eye(), d, REACH * s, a.held);
        if let Some(h) = &hit {
            if let What::Solid(k) = h.what && let k = k as usize % per && (self.built.lever..self.built.sensor).contains(&k) { let sh = self.sheet_of(h.space); return self.lever(sh, k - self.built.lever, h.point) }
            if let What::Body(id) = h.what && a.held.is_none() && self.level.powers & power::GRAB != 0 && self.grab(i, id, h.dist, &h.map) { return }
        }
        if a.held.is_some() { return self.release(i, 0.0) }
        if self.level.powers & power::FOLD != 0 && let Some(g) = self.gate_at(&a, d) {
            match a.thread {
                None => { self.actors[i].thread = Some(g); self.emit(What2::Pick, a.space, ar.net.gates[g as usize].pos, 1.0) }
                Some(t) if t == g => {
                    self.actors[i].thread = None;
                    let n = self.level.portals.len() as u16;
                    if ar.net.gates[g as usize].link.is_some() { self.unsew((g / n) as usize, g % n) }
                }
                Some(t) => {
                    self.actors[i].thread = None;
                    let n = self.level.portals.len() as u16;
                    if t / n == g / n { self.sew((g / n) as usize, t % n, g % n) } else { self.emit(What2::Deny, a.space, a.eye(), 1.0) }
                }
            }
        }
    }
    /// The free gate in a direction, seen through any other gates in between.
    pub fn gate_at(&self, a: &Actor, dir: V4) -> Option<u16> {
        let (mut space, mut o, mut d, mut left) = (a.space, a.eye(), dir, SEW * a.size);
        let n = self.level.portals.len();
        for _ in 0..6 {
            // The nearest opening, connected or not.
            let mut best: Option<(f64, usize)> = None;
            for (k, g) in self.ar.net.gates.iter().enumerate() {
                if g.space != space { continue }
                if let Some(t) = g.enter(o, o + d * left) && best.is_none_or(|b| t < b.0) { best = Some((t, k)) }
            }
            let (t, k) = best?;
            if rigid::raycast(&self.ar, &self.bodies, space, o, d, (t * left - 0.08 * a.size).max(0.0), a.held).is_some_and(|h| h.gates == 0) { return None }
            if self.level.portals[k % n].free { return Some(k as u16) }
            let (map, sp) = self.ar.net.map(k as u16)?;
            o = map.point(o + d * (t * left));
            d = map.dir(d);
            o += d * 1e-6;
            left = left * (1.0 - t) * map.s;
            space = sp;
        }
        None
    }
    fn sew(&mut self, sheet: usize, a: u16, b: u16) {
        self.unlink(sheet, a);
        self.unlink(sheet, b);
        let l = &mut self.sheets[sheet].links;
        l[a as usize] = Some(b);
        l[b as usize] = Some(a);
        let (ga, gb) = (self.level.portals[a as usize].gate, self.level.portals[b as usize].gate);
        let n = (sheet * self.places()) as u16;
        self.emit(What2::Sew, ga.space + n, ga.pos, 1.0);
        self.emit(What2::Sew, gb.space + n, gb.pos, 1.0);
        self.rebuild();
    }
    fn unlink(&mut self, sheet: usize, a: u16) { let l = &mut self.sheets[sheet].links; if let Some(b) = l[a as usize].take() { l[b as usize] = None } }
    fn unsew(&mut self, sheet: usize, a: u16) {
        self.unlink(sheet, a);
        let g = self.level.portals[a as usize].gate;
        self.emit(What2::Unsew, g.space + (sheet * self.places()) as u16, g.pos, 1.0);
        self.rebuild();
        // Nothing is left half inside a seam that has closed.
        for b in &mut self.bodies { b.wake() }
    }
    fn lever(&mut self, sheet: usize, k: usize, p: V4) {
        let l = self.level.levers[k];
        let sp = l.space + (sheet * self.places()) as u16;
        let sh = &mut self.sheets[sheet];
        if self.built.chime.active() {
            let ok = self.built.chime.strike(sh,k as u8);
            return self.emit(if ok { What2::Lever } else { What2::Deny }, sp, p, 1.0)
        }
        let on = sh.levers >> k & 1 == 1;
        if (l.once && on) || l.lock.is_some_and(|s| sh.signals >> s & 1 == 1) { return self.emit(What2::Deny, sp, p, 1.0) }
        sh.levers ^= 1 << k;
        self.emit(What2::Lever, sp, p, if on { 0.0 } else { 1.0 });
    }
    fn grab(&mut self, i: usize, id: u16, dist: f64, map: &Sim4) -> bool {
        if !self.can_lift(&self.actors[i], id) { return false }
        let k = self.bodies.iter().position(|b| b.id == id).unwrap();
        let s = self.actors[i].size;
        let b = &mut self.bodies[k];
        b.wake();
        let r = b.rot.mat();
        let a = &mut self.actors[i];
        a.held = Some(id);
        a.lost = 0;
        a.grip = (dist + b.shape.bound() / map.s * 0.6).clamp(1.15 * s, 2.3 * s).max(b.shape.bound() / map.s + 0.55 * s);
        // Remember how it was turned, seen from the holder.
        let local = M4 { c: r.c.map(|c| map.r.tmul_v(c)) };
        a.hold = a.frame.t().mul_m(&local);
        a.reach = *map;
        let (sp, p) = (b.space, b.pos);
        self.emit(What2::Grab, sp, p, 1.0);
        true
    }
    fn release(&mut self, i: usize, speed: f64) {
        let a = &mut self.actors[i];
        let Some(id) = a.held.take() else { return };
        let (d, s, sp) = (a.forward(), a.size, a.space);
        if let Some(b) = self.bodies.iter_mut().find(|b| b.id == id) {
            b.vel = b.vel * 0.35;
            if speed > 0.0 && b.space == sp { b.vel += d * (speed * s * (40.0 / (b.mass / (s * s * s)).max(20.0)).min(1.5)) }
            b.wake();
            let (sp, p) = (b.space, b.pos);
            self.emit(if speed > 0.0 { What2::Throw } else { What2::Drop }, sp, p, 1.0);
        }
    }
    fn hop(&mut self, i: usize) {
        let n = self.places() as u16;
        let a = &self.actors[i];
        let to = a.space % n + if a.space < n { n } else { 0 };
        let free = self.sheets.len() > 1 && self.level.powers & power::FORK != 0 && DOLL.iter().all(|(y, r)| { let mut c = a.feet + a.up() * (y * a.size); let c0 = c; rigid::resolve_ball(&self.ar, &self.bodies, to, &mut c, r * a.size, a.held, |_, _, _, _| {}); (c - c0).len() < 0.05 * a.size });
        let (sp, e) = (a.space, a.eye());
        if !free { return self.emit(What2::Deny, sp, e, 1.0) }
        let held = a.held;
        self.actors[i].space = to;
        if let Some(b) = held.and_then(|h| self.bodies.iter_mut().find(|b| b.id == h)) { b.space = b.space % n + to / n * n }
        self.emit(What2::Hop, to, e, 1.0);
    }
    /// Where a held thing should be and how it should be turned, in the space it is in.
    fn hand(&self, a: &Actor, b: &Rigid) -> (V4, M4, f64) {
        let (f, r) = (a.forward(), b.shape.bound() / a.reach.s);
        // An arm does not reach into walls, nor does it push things through the floor.
        let wall = rigid::raycast(&self.ar, &[], a.space, a.eye(), f, a.grip + 0.6 * r, None).map_or(a.grip, |h| (h.dist - 0.6 * r).max(0.8 * a.size).min(a.grip));
        let mut p = a.eye() - a.up() * (0.22 * a.size) + f * wall;
        let low = (p - a.feet).dot(a.up()) - 0.75 * r;
        if low < 0.0 && a.ground { p -= a.up() * low }
        (a.reach.point(p), M4 { c: a.frame.mul_m(&a.hold).c.map(|c| a.reach.dir(c)) }, a.reach.s)
    }
    fn carry(&mut self, dt: f64) {
        for i in 0..self.actors.len() {
            let Some(id) = self.actors[i].held else { continue };
            let Some(k) = self.bodies.iter().position(|b| b.id == id) else { self.actors[i].held = None; continue };
            let (p, r, s) = self.hand(&self.actors[i], &self.bodies[k]);
            let far = (p - self.bodies[k].pos).len() > 1.7 * self.actors[i].size * s;
            let a = &mut self.actors[i];
            a.lost = if far { a.lost + 1 } else { 0 };
            if a.lost == 25 {
                // Stuck behind a corner: bring it back to the hand, if the hand is in the open.
                let a = &self.actors[i];
                let q = a.reach.inv().point(p);
                let (sp, end, map, _) = self.ar.net.travel(a.space, a.eye(), q);
                let r = 0.6 * self.bodies[k].shape.bound();
                let clear = rigid::raycast(&self.ar, &[], a.space, a.eye(), q - a.eye(), (q - a.eye()).len() + r / map.s, None).is_none() && (map.s / a.reach.s - 1.0).abs() < 1e-9;
                let mut c = end;
                rigid::resolve_ball(&self.ar, &[], sp, &mut c, r, None, |_, _, _, _| {});
                if clear && (c - end).len() < 0.2 * r {
                    self.actors[i].reach = map;
                    self.actors[i].lost = 0;
                    let b = &mut self.bodies[k];
                    (b.pos, b.space, b.vel) = (end, sp, V4::ZERO);
                }
            }
            if self.actors[i].lost > 50 { self.release(i, 0.0); continue }
            let g = self.ar.gravity[self.bodies[k].space as usize];
            let b = &mut self.bodies[k];
            let mut v = (p - b.pos) * 14.0;
            let lim = 11.0 * self.actors[i].size * s;
            if v.len() > lim { v = v.norm() * lim }
            b.vel = b.vel.lerp(v, 0.55) - g * dt;
            if !self.level.four { b.vel.w = 0.0 }
            let now = b.rot.mat();
            let e = r.mul_m(&now.t());
            let w = |i: usize, j: usize| 0.5 * (e.c[i][j] - e.c[j][i]) * 11.0;
            let turn = Biv4 { xy: w(0, 1), xz: w(0, 2), xw: w(0, 3), yz: w(1, 2), yw: w(1, 3), zw: w(2, 3) };
            b.ang = b.ang * 0.45 + turn * 0.55;
            b.wake();
        }
    }

    // ---- mechanisms ------------------------------------------------------------------------------

    fn load_on(&self, sheet: usize, p: &Plate) -> f64 {
        let sp = p.space + (sheet * self.places()) as u16;
        let up = self.up(sp);
        let k = (0..4).find(|k| up[*k].abs() > 0.5).unwrap_or(1);
        let over = |c: V4, r: f64, low: f64| {
            let d = c - p.center;
            let h = d.dot(up) - p.half[k];
            h < low && h > -0.2 && (0..4).all(|j| j == k || d[j].abs() < p.half[j] + r)
        };
        let mut sum = 0.0;
        for b in &self.bodies {
            if b.space != sp || (b.pos - p.center).len() > b.shape.bound() + p.half.x + p.half.y + p.half.z + p.half.w { continue }
            let on = match b.shape {
                Shape::Ball(r) => over(b.pos, 0.25 * r, r * 1.05 + 0.05),
                // Somewhere on its underside: long things reach plates far from their middle.
                Shape::Box(h) => {
                    let r = b.rot.mat();
                    let long = (0..4).fold(0, |a, k| if h[k] > h[a] { k } else { a });
                    // Or some of the plate is under it: large things cover small plates.
                    let mut under = false;
                    for i in 0..9 {
                        let mut q = p.center + up * (p.half[k] + 0.06);
                        let ax: [usize; 2] = match k { 0 => [1, 2], 2 => [0, 1], _ => [0, 2] };
                        q[ax[0]] += p.half[ax[0]] * 0.7 * ((i % 3) as f64 - 1.0);
                        q[ax[1]] += p.half[ax[1]] * 0.7 * ((i / 3) as f64 - 1.0);
                        q.w = b.pos.w.clamp(p.center.w - p.half.w, p.center.w + p.half.w);
                        let l = r.tmul_v(q - b.pos);
                        under |= (0..4).all(|j| l[j].abs() < h[j] + 0.05);
                    }
                    under || (0..144).any(|i| {
                        let t = [(i & 1) as f64 * 2.0 - 1.0, (i >> 1 & 1) as f64 * 2.0 - 1.0, (i >> 2 & 1) as f64 * 2.0 - 1.0, (i >> 3 & 1) as f64 * 2.0 - 1.0];
                        let l = (i >> 4) as f64 / 4.0 - 1.0;
                        let c = (0..4).fold(b.pos, |a, k| a + r.c[k] * (h[k] * if k == long { l } else { t[k] * 0.96 }));
                        over(c, 0.0, 0.16)
                    })
                }
            };
            if on { sum += b.mass }
        }
        for a in &self.actors {
            if a.space != sp || !a.ground || p.things { continue }
            let mass = 70.0 * a.size * a.size * a.size;
            // Weight reaches the plate through whatever one stands on.
            if over(a.feet, 0.1 * a.size, 1.6) { sum += mass }
        }
        sum
    }
    /// The light under way from an emitter, and the sensor it falls on.
    pub fn beam(&self, sheet: usize, k: usize) -> (Vec<(u16, V4, V4)>, Option<usize>) {
        let (path, on) = self.path(sheet, k);
        let trail = &self.sheets[sheet].trails[k];
        let shone = |ticks: usize| ticks < 512 && trail[ticks / 64] >> (ticks % 64) & 1 == 1;
        if self.laws.light <= 0.0 { return if shone(0) { (path, on) } else { (vec![], None) } }
        // Light that crawls: every stretch shows what the emitter did when that light left it.
        let step = self.laws.light * DT * self.laws.pace.max(1e-6);
        let (mut gone, mut out) = (0.0, vec![]);
        for (s, a, b) in path {
            let l = (b - a).len();
            let at = |x: f64| a.lerp(b, ((x - gone) / l.max(1e-9)).clamp(0.0, 1.0));
            let (mut i, last) = ((gone / step) as usize, ((gone + l) / step) as usize);
            while i <= last {
                if !shone(i) { i += 1; if i >= 512 { break } continue }
                let from = i;
                while i <= last && shone(i) { i += 1 }
                out.push((s, at(from as f64 * step), at(i as f64 * step)));
            }
            gone += l;
        }
        (out, on.filter(|_| shone((gone / step) as usize)))
    }
    /// Where light from an emitter goes, and the sensor at the end.
    fn path(&self, sheet: usize, k: usize) -> (Vec<(u16, V4, V4)>, Option<usize>) {
        let l = &self.level.lasers[k];
        let mut legs = vec![];
        let hit = rigid::trace(&self.ar, &self.bodies, l.space + (sheet * self.places()) as u16, l.pos, l.dir, 240.0, None, |s, a, b| legs.push((s, a, b)));
        // People cast shadows too.
        for i in 0..legs.len() {
            let (s, a, b) = legs[i];
            let d = b - a;
            let len = d.len();
            if len < 1e-9 { continue }
            let d = d / len;
            let mut cut = len;
            for x in &self.actors {
                if x.space != s { continue }
                for (y, r) in DOLL {
                    let c = x.feet + x.up() * (y * x.size) - a;
                    let t = c.dot(d);
                    let e = (r * x.size).powi(2) - (c.len2() - t * t);
                    if e > 0.0 && t > 0.0 && t - e.sqrt() < cut { cut = (t - e.sqrt()).max(0.0) }
                }
            }
            if cut < len { legs[i].2 = a + d * cut; legs.truncate(i + 1); return (legs, None) }
        }
        let per = self.built.solids.len();
        let on = hit.and_then(|h| match h.what { What::Solid(i) if i as usize % per >= self.built.sensor => Some(i as usize % per - self.built.sensor), _ => None });
        (legs, on)
    }
    fn signals(&mut self, dt: f64) {
        for k in 0..self.sheets.len() {
            let off = (k * self.places()) as u16;
            let mut sig = 0u64;
            let level = self.level.clone();
            let mut pressed = 0u64;
            for (i, p) in level.plates.iter().enumerate() {
                let was = self.sheets[k].pressed >> i & 1 == 1;
                let load = self.load_on(k, p);
                let on = load >= p.needs * if was { 0.9 } else { 1.0 };
                if on { pressed |= 1 << i; if p.keep { self.sheets[k].kept |= 1 << i } }
                if on != was { self.emit(if on { What2::Press } else { What2::Release }, p.space + off, p.center, 1.0) }
                if on || self.sheets[k].kept >> i & 1 == 1 { sig |= 1 << p.signal }
            }
            if self.built.chime.active() {
                let before = self.sheets[k].levers;
                let ring = self.built.chime.update(&mut self.sheets[k], dt > 0.0);
                sig |= ring;
                for (i, l) in level.levers.iter().enumerate() {
                    if ring & !before & (1 << i) != 0 {
                        self.emit(What2::Press, l.space + off, l.center, 1.0);
                    }
                }
            }
            for (i, l) in level.levers.iter().enumerate() { if self.sheets[k].levers >> i & 1 == 1 { sig |= 1 << l.signal } }
            for station in &self.built.stations {
                if self.sheets[k].levers & station.bit != 0 { sig |= 1 << station.signal }
            }
            let pulses = level.pulses.iter().fold(0u64, |a, p| a | 1 << p.signal);
            for p in &level.pulses { if ((self.clock + p.shift) / p.every).rem_euclid(1.0) * p.every < p.on { sig |= 1 << p.signal } }
            for i in 0..level.lasers.len() {
                if dt > 0.0 {
                    let on = level.lasers[i].logic.holds(sig | self.sheets[k].signals & !pulses);
                    let t = &mut self.sheets[k].trails[i];
                    for j in (0..8).rev() { t[j] = t[j] << 1 | if j > 0 { t[j - 1] >> 63 } else { on as u64 } }
                }
                if let Some(h) = self.beam(k, i).1 { sig |= 1 << level.sensors[h].signal }
            }
            let sh = &mut self.sheets[k];
            sh.pressed = pressed;
            sh.signals = sig;
        }
        self.logic();
    }
    /// Opens and closes gates that listen to signals.
    fn logic(&mut self) {
        let mut dirty = false;
        for sh in &mut self.sheets {
            let mut open = 0;
            for (i, p) in self.level.portals.iter().enumerate() { if p.logic.holds(sh.signals) { open |= 1 << i } }
            if open != sh.open { sh.open = open; dirty = true }
        }
        if dirty && !self.ar.gravity.is_empty() { self.rebuild() }
    }
    fn doors(&mut self, dt: f64) {
        let level = self.level.clone();
        for k in 0..self.sheets.len() {
            for (i, d) in level.doors.iter().enumerate() {
                let v = self.sheets[k].doors[i];
                let to = if d.logic.holds(self.sheets[k].signals) || (d.keep && v > 0.0) { 1.0 } else { 0.0 };
                if v == to { continue }
                let s = d.speed * dt;
                self.sheets[k].doors[i] = if (to - v).abs() <= s { to } else { v + s * (to - v).signum() };
                if v == 1.0 - to { self.emit(What2::Door, d.space + (k * self.places()) as u16, d.center, to) }
            }
        }
        self.settle(true);
    }
    fn shatter(&mut self, sheet: usize, i: usize, at: V4, blow: V4) {
        self.sheets[sheet].broken |= 1 << i;
        let p = self.level.panes[i];
        let sp = p.space + (sheet * self.places()) as u16;
        self.emit(What2::Break, sp, p.center, blow.len());
        let rot = p.rot.unwrap_or(M4::ID);
        // The two long directions of the pane, among the visible ones.
        let mut ax = [0, 1, 2];
        ax.sort_by(|a, b| p.half[*b].total_cmp(&p.half[*a]));
        let (n, k) = (3, 4);
        for u in 0..n { for v in 0..k {
            let mut h = p.half;
            h[ax[0]] /= k as f64;
            h[ax[1]] /= n as f64;
            h[ax[2]] = h[ax[2]].max(0.015);
            h.w = h.w.min(0.3);
            let mut c = V4::ZERO;
            c[ax[0]] = p.half[ax[0]] * ((2 * v + 1) as f64 / k as f64 - 1.0);
            c[ax[1]] = p.half[ax[1]] * ((2 * u + 1) as f64 / n as f64 - 1.0);
            let pos = p.center + rot.mul_v(c);
            let id = self.spare();
            let near = 1.0 / (1.0 + (pos - at).len2());
            let e = self.rng.unit3() * 1.2;
            let spin = self.rng.unit3() * 3.0;
            self.bodies.push(Rigid { rot: Rot4::from_mat(&rot), vel: blow * (0.3 + 0.7 * near) + e.ext(0.0), ang: Biv4::from_axis3(spin), friction: 0.4, bounce: 0.1, ..Rigid::new(id, sp, pos, Shape::Box(h * 0.94), 3.0) });
            self.tags.push(Tag { thing: SHARD, debt: None });
        } }
    }
    fn physics(&mut self, dt: f64) {
        if dt <= 0.0 { return }
        self.carry(dt);
        let ar = self.ar.clone();
        let from: Vec<V4> = self.bodies.iter().map(|b| b.pos).collect();
        let touches = rigid::step(&mut self.bodies, &ar, dt, 4);
        for (i, p) in from.iter().enumerate() {
            let b = &self.bodies[i];
            if b.asleep() { continue }
            if let Some(c) = ar.net.first_crossing(b.space, *p, b.pos) {
                self.bodies[i].map(&c.map, c.space);
                self.bodies[i].wake();
                let id = self.bodies[i].id;
                for a in &mut self.actors { if a.held == Some(id) { a.reach = c.map.then_after(&a.reach) } }
                let b = &self.bodies[i];
                let (sp, p) = (b.space, b.pos);
                self.emit(What2::Cross, sp, p, c.map.s * 0.5);
            }
        }
        let per = self.built.solids.len();
        for t in touches {
            if t.speed > if self.actors.iter().any(|a| a.held == Some(t.body)) { 2.5 } else { 0.9 } && t.impulse > 2.0 { self.emit(What2::Hit, t.space, t.point, (t.speed * 0.15).min(1.0)) }
            let Some(s) = t.solid else { continue };
            let (sheet, k) = (s as usize / per, s as usize % per);
            if (self.built.pane..self.built.lever).contains(&k) && t.speed > 3.2 && self.sheets[sheet].broken >> (k - self.built.pane) & 1 == 0 { let v = self.body(t.body).map_or(V4::ZERO, |b| b.vel); self.shatter(sheet, k - self.built.pane, t.point, v * 0.5 - t.normal * t.speed * 0.5) }
        }
        // What falls for ever is forgotten.
        for i in (0..self.bodies.len()).rev() {
            if self.bodies[i].pos.len() < 4000.0 { continue }
            let t = self.tags[i].thing;
            if t != SHARD { let h = &self.level.things[t as usize]; let b = &mut self.bodies[i]; b.pos = h.pos; b.vel = V4::ZERO; b.space = h.space; continue }
            self.bodies.remove(i);
            self.tags.remove(i);
        }
    }
}

/// The laws that can be rewritten from inside a room.
pub const LAWS: [(&str, f64, f64); 6] = [("引力", -2.0, 4.0), ("摩擦", 0.0, 2.0), ("空气", 0.0, 4.0), ("光速", 0.0, 40.0), ("时间", 0.0, 3.0), ("弹性", 0.0, 1.0)];
fn set_law(l: &mut Laws, k: u8, v: f64) {
    let Some((_, lo, hi)) = LAWS.get(k as usize) else { return };
    let v = v.clamp(*lo, *hi);
    match k { 0 => l.g = v, 1 => l.grip = v, 2 => l.air = v, 3 => l.light = v, 4 => l.pace = v, _ => l.bounce = v }
}
pub fn law(l: &Laws, k: u8) -> f64 { match k { 0 => l.g, 1 => l.grip, 2 => l.air, 3 => l.light, 4 => l.pace, _ => l.bounce } }

impl World for Chamber {
    type Input = Input;
    fn tick(&mut self, input: &Input) {
        self.events.clear();
        self.arrivals();
        let lives = self.lives.clone();
        for i in 0..self.actors.len() {
            let l = &lives[self.actors[i].life as usize];
            match &l.track { Some(t) => if let Some(x) = t.at(self.tick) { self.act(i, x) }, None => self.act(i, input) }
        }
        let dt = DT * self.laws.pace;
        self.physics(dt);
        self.clock += dt;
        self.signals(dt);
        self.doors(dt);
        self.tick += 1;
        self.departures();
        let there = self.me().filter(|a| {
            let g = &self.level.goal;
            self.local(a.space) == g.space as usize && (a.feet + a.up() * (0.5 * a.size) - g.pos).len() < g.reach.max(0.7 * a.size) && g.logic.holds(self.sheets[self.sheet_of(a.space)].signals)
        }).map(|a| (a.space, a.eye()));
        if !self.done && let Some((s, e)) = there { self.done = true; self.emit(What2::Goal, s, e, 1.0) }
    }
    fn save(&self, w: &mut Writer) {
        self.tick.enc(w); self.clock.enc(w); self.laws.enc(w); self.lean.enc(w); self.done.enc(w); self.rng.enc(w); self.next.enc(w);
        self.sheets.enc(w); self.actors.enc(w); self.tags.enc(w); self.bodies.enc(w);
    }
    fn load(&self, r: &mut Reader) -> Result<Self, DecodeError> {
        let mut c = Chamber {
            tick: Codec::dec(r)?, clock: r.finite()?, laws: Codec::dec(r)?, lean: Codec::dec(r)?, done: Codec::dec(r)?, rng: Codec::dec(r)?, next: Codec::dec(r)?,
            sheets: Codec::dec(r)?, actors: Codec::dec(r)?, tags: Codec::dec(r)?, bodies: Codec::dec(r)?,
            level: self.level.clone(), built: self.built.clone(), lives: self.lives.clone(), ar: self.ar.clone(), events: vec![],
        };
        let (n, l) = (c.places() * c.sheets.len(), &c.level);
        let fits = c.sheets.iter().all(|s| s.doors.len() == l.doors.len() && s.links.len() == l.portals.len() && c.built.chime.sane(s, l.lasers.len()) && s.links.iter().flatten().all(|k| (*k as usize) < l.portals.len()));
        if c.sheets.is_empty() || !fits || c.tags.len() != c.bodies.len() || c.bodies.iter().any(|b| b.space as usize >= n) || c.actors.iter().any(|a| a.space as usize >= n || a.life as usize >= c.lives.len()) || c.tags.iter().any(|t| t.thing != SHARD && t.thing as usize >= l.things.len()) { return Err(DecodeError::BadValue("房间状态")) }
        // Moments that share their mechanisms with the present share the solids too.
        if c.sheets != self.sheets || c.laws != self.laws || c.lean != self.lean { c.rebuild() }
        Ok(c)
    }
    fn hash(&self) -> u64 { let mut w = Writer::new(); self.save(&mut w); let mut h = StateHasher::new(); h.bytes(&w.buf); h.finish() }
}

/// Where a point one looks at lies in the view of `a`, as a [`Input::tap`].
pub fn tap_at(a: &Actor, p: V4) -> Option<[i16; 2]> {
    let l = a.view().tmul_v(p - a.eye());
    if l.z > -1e-6 { return None }
    let q = |v: f64| { let v = v / -l.z * TAP; (v.abs() < 32000.0).then_some(v.round() as i16) };
    Some([q(l.x)?, q(l.y)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bot::Bot, session::Session};
    use inf_core::v3;

    fn hall(name: &str) -> Level { let mut l = Level::new(name); l.room(0, (-6.0, 0.0, -6.0), (6.0, 4.0, 6.0), Stuff::Ivory, Stuff::Ivory, true); l.goal.pos = at(0.0, -50.0, 0.0); l }
    fn ok<T>(r: Result<T, String>) -> T { r.unwrap_or_else(|e| panic!("{e}")) }

    #[test] fn walking_stops_at_walls_and_climbs_steps() {
        let mut l = hall("步");
        for i in 0..5 { let y = 0.2 * (i + 1) as f64; l.block(0, (-3.0, 0.0, -2.0 - 0.4 * (i + 1) as f64), (-1.0, y, -2.0 - 0.4 * i as f64), Stuff::Ink); }
        let mut b = Bot::new(l);
        b.wait(30);
        assert!(b.me().ground && b.me().feet.y.abs() < 0.01, "{:?}", b.me().feet);
        ok(b.walk(-2.0, 0.0));
        ok(b.walk(-2.0, -3.8));
        b.wait(20);
        assert!((b.me().feet.y - 1.0).abs() < 0.03, "stood at {}", b.me().feet.y);
        b.limit = 200;
        assert!(b.walk(4.0, 9.0).is_err());
        assert!(b.me().feet.z < 5.8 && b.me().feet.z > 5.6, "{:?}", b.me().feet);
        assert!(b.me().feet.y.abs() < 0.02);
    }
    #[test] fn a_gate_can_make_a_giant_and_an_ant() {
        let mut l = hall("大小");
        let s = l.space(V4::Y, Mood::Night);
        l.room(s, (-20.0, 0.0, -20.0), (20.0, 15.0, 20.0), Stuff::Ivory, Stuff::Ink, true);
        let a = l.gate(0, at(0.0, 0.0, -6.0), V4::Z, 1.4, 2.6, 0, false);
        let b = l.gate(s, at(0.0, 0.0, -20.0), V4::Z, 5.6, 10.4, 0, false);
        l.link(a, b);
        l.cube(0, at(1.5, 0.35, 0.0), 0.35, 1);
        assert_eq!(l.fault(), None);
        let mut b = Bot::new(l);
        ok(b.take(0));
        ok(b.enter(0));
        assert_eq!(b.me().space, 1);
        assert!((b.me().size - 4.0).abs() < 1e-9);
        ok(b.walk(0.0, -8.0));
        assert_eq!(b.me().held, Some(0), "it came along");
        let c = b.s.now().body(0).unwrap();
        assert_eq!((c.space, c.shape), (1, Shape::Box(V4::splat(1.4))));
        ok(b.enter(1));
        assert!((b.me().size - 1.0).abs() < 1e-9);
        ok(b.walk(0.0, 0.0));
        assert!((b.s.now().body(0).unwrap().shape.bound() - 0.7).abs() < 1e-9);
        assert!(b.s.tl.verify());
    }
    #[test] fn weight_opens_doors_and_glass_breaks_and_heals() {
        let mut l = hall("板");
        l.plate(0, at(3.0, 0.0, 0.0), 0.6, 0);
        l.door(0, (-6.0, 0.0, -3.2), (6.0, 3.0, -3.0), V4::Y * 3.0, Logic::all(1));
        l.panes.push(Block { space: 0, center: at(0.0, 1.0, 3.0), half: v4(6.0, 1.0, 0.03, FAR), rot: None, stuff: Stuff::Glass });
        l.cube(0, at(-2.0, 0.35, 0.0), 0.35, 1);
        l.powers |= power::REWIND;
        let mut b = Bot::new(l);
        b.wait(5);
        assert_eq!(b.s.now().sheets[0].signals, 0);
        ok(b.take(0));
        ok(b.put(at(3.0, 0.0, 0.0)));
        assert_eq!(b.s.now().sheets[0].signals, 1, "the plate feels the cube at {:?}", b.s.now().body(0).unwrap().pos);
        b.wait(60);
        assert_eq!(b.s.now().sheets[0].doors[0], 1.0);
        let t0 = b.s.tl.tick;
        ok(b.take(0));
        ok(b.walk(0.0, 0.0));
        let mut e = b.me().eye(); e.z += 5.0;
        b.face(e);
        b.act(Act::Throw);
        b.wait(40);
        assert_eq!(b.s.now().sheets[0].broken, 1, "the pane was hit: {:?}", b.s.now().body(0).unwrap().pos);
        assert!(b.s.now().bodies.len() > 8, "shards fly");
        b.s.leave(false);
        b.s.watch(t0);
        assert_eq!((b.s.now().sheets[0].broken, b.s.now().bodies.len()), (0, 1), "whole again");
        b.s.give_up();
        assert_eq!(b.s.now().sheets[0].broken, 1);
        assert!(b.s.tl.verify());
    }
    #[test] fn an_echo_holds_the_door_for_me() {
        let mut l = hall("回声");
        l.plate(0, at(3.0, 0.0, 0.0), 0.6, 0);
        l.door(0, (-6.0, 0.0, -3.2), (6.0, 4.0, -3.0), V4::Y * 4.0, Logic::all(1));
        l.goal.pos = at(0.0, 0.9, -5.0);
        l.powers |= power::REWIND;
        let mut b = Bot::new(l);
        let t0 = b.s.tl.tick;
        ok(b.walk(3.0, 0.0));
        b.wait(400);
        let gone = b.s.tl.tick;
        ok(b.walk(0.0, 1.0));
        let n = b.s.tl.tick - t0;
        ok(b.back(n, false));
        assert_eq!(b.s.now().actors.len(), 2);
        ok(b.finish());
        assert!(b.s.tl.tick < gone);
        // The echo leaves when I left, and the whole thing can be put away and taken out again.
        let kept = Session::restore(&b.s.store()).unwrap();
        assert_eq!(kept.now().hash(), b.s.now().hash());
        let left = gone + 500 - b.s.tl.tick;
        b.wait(left as u32);
        assert_eq!(b.s.now().actors.len(), 1);
        assert!(b.s.tl.verify());
        let mut c = Bot { s: kept, log: vec![], limit: 100 };
        c.wait(left as u32);
        assert_eq!(c.s.now().hash(), b.s.now().hash());
    }
    #[test] fn a_loan_from_the_future_must_be_honoured() {
        let mut l = hall("借");
        l.plate(0, at(3.0, 0.0, 0.0), 0.6, 0);
        l.plate(0, at(-3.0, 0.0, 0.0), 0.6, 1);
        l.cube(0, at(0.0, 0.35, 3.0), 0.35, 1);
        l.powers |= power::REWIND | power::CARRY;
        let mut b = Bot::new(l.clone());
        ok(b.take(0));
        ok(b.walk(0.0, 0.0));
        let t = b.s.tl.tick;
        ok(b.back(t - 1, false));
        assert_eq!(b.s.now().bodies.len(), 2, "one from now, one from later");
        ok(b.put(at(3.0, 0.0, 0.0)));
        // My echo takes the first cube and leaves with it, as I did.
        b.wait(200);
        assert_eq!((b.s.now().bodies.len(), b.s.now().sheets[0].signals), (1, 1));
        assert!(b.s.tl.verify());
        // Had I stopped it, the loan would be void.
        let mut b = Bot::new(l);
        ok(b.take(0));
        ok(b.walk(0.0, 0.0));
        b.wait(300);
        let t = b.s.tl.tick;
        ok(b.back(t - 1, false));
        let id = b.me().held.unwrap();
        ok(b.put(at(3.0, 0.0, 0.0)));
        assert_eq!(b.s.now().sheets[0].signals, 1);
        let echo = b.s.now().actors.iter().position(|a| a.life == 0).unwrap();
        assert_eq!(b.s.now().actors[echo].held, Some(0));
        b.s.tl.now.actors[echo].held = None;
        b.wait(400);
        assert!(b.s.now().body(id).is_none(), "it was never sent back, so it never came");
        assert_eq!(b.s.now().sheets[0].signals, 0);
    }
    #[test] fn a_second_timeline_grows_beside_the_first() {
        let mut l = hall("平行");
        let (a, z) = l.rift(0, at(0.0, 0.0, -2.0), V4::Z, 1.4, 2.4, 0);
        l.cube(0, at(2.0, 0.35, 2.0), 0.35, 1);
        l.powers |= power::REWIND | power::FORK;
        let mut b = Bot::new(l);
        b.wait(10);
        ok(b.enter(a));
        assert_eq!(b.me().space, 0, "with one timeline the frame is an empty doorway");
        ok(b.walk(2.0, 0.2));
        ok(b.take(0));
        ok(b.put(at(-2.0, 0.0, 2.0)));
        let t = b.s.tl.tick;
        ok(b.back(t - 5, true));
        assert_eq!(b.s.now().sheets.len(), 2);
        let place = |b: &Bot, sp: u16| b.s.now().bodies.iter().find(|x| x.space == sp).unwrap().pos.x;
        assert!((place(&b, 0) - 2.0).abs() < 0.1 && (place(&b, 1) + 2.0).abs() < 0.6, "{} {}", place(&b, 0), place(&b, 1));
        ok(b.walk(0.0, 1.0));
        ok(b.enter(a));
        assert_eq!(b.me().space, 1, "the frame now leads into the other timeline");
        ok(b.walk(1.0, -4.0));
        ok(b.walk(0.0, -4.0));
        let n = b.s.now().level.portals.len() as u16;
        ok(b.enter(z + n));
        assert_eq!(b.me().space, 0);
        assert!(b.s.tl.verify());
    }
    #[test] fn turning_the_slice_lets_one_walk_around_a_wall() {
        let mut l = Level::new("四");
        l.four = true;
        l.block4(0, v4(-6.0, -1.0, -6.0, -6.0), v4(6.0, 0.0, 6.0, 6.0), Stuff::Ivory);
        // A wall that fills the slice w = 0 but ends at w = 2.
        l.block4(0, v4(-6.0, 0.0, -1.2, -6.0), v4(6.0, 3.0, -1.0, 2.0), Stuff::Ink);
        l.goal.pos = at(0.0, 0.9, -4.0);
        l.powers |= power::TURN;
        let mut b = Bot::new(l);
        b.limit = 400;
        assert!(b.walk(0.0, -4.0).is_err(), "the wall is closed in three dimensions");
        ok(b.walk(0.0, 1.0));
        // Make z unseen: w becomes the direction one can walk along.
        ok(b.turn(V4::Z * -1.0));
        ok(b.walk4(0.0, 1.0, 3.5));
        ok(b.turn(V4::X));
        ok(b.walk4(0.0, -4.0, 3.5));
        ok(b.turn(V4::Z));
        ok(b.walk4(0.0, -4.0, 0.0));
        ok(b.finish());
        assert!(b.s.tl.verify());
    }
    #[test] fn gravity_belongs_to_the_place() {
        let mut l = hall("墙");
        let s = l.space(V4::X, Mood::Dusk);
        // In the second place "down" is towards -x.
        l.block(s, (-1.0, -8.0, -8.0), (0.0, 8.0, 8.0), Stuff::Ivory);
        let a = l.gate(0, at(0.0, 0.0, -6.0), V4::Z, 1.4, 2.4, 0, false);
        let b = l.gate_in(s, at(3.0, -4.0, 0.0), V4::X, V4::Y, 1.4, 2.4, 0, false);
        l.link(a, b);
        let mut b = Bot::new(l);
        ok(b.enter(0));
        b.wait(120);
        assert_eq!(b.me().space, 1);
        assert!((b.me().up() - V4::X).len() < 1e-9, "stands on the wall");
        assert!(b.me().ground && b.me().feet.x.abs() < 0.02, "{:?}", b.me().feet);
        assert!(b.s.tl.verify());
    }
    #[test] fn sewing_two_openings_together_folds_space() {
        let mut l = hall("缝");
        let s = l.space(V4::Y, Mood::Night);
        l.room(s, (-4.0, 0.0, -4.0), (4.0, 4.0, 4.0), Stuff::Ink, Stuff::Ink, true);
        l.powers |= power::FOLD;
        let a = l.gate(0, at(0.0, 0.0, -6.0), V4::Z, 1.6, 2.4, 1, true);
        let b1 = l.gate(0, at(6.0, 0.0, 0.0), V4::X * -1.0, 1.6, 2.4, 1, true);
        let c = l.gate(s, at(0.0, 0.0, 4.0), V4::Z * -1.0, 1.6, 2.4, 1, true);
        l.goal = Goal { space: s, pos: at(0.0, 0.9, 0.0), reach: 1.0, logic: Logic::ALWAYS };
        let mut b = Bot::new(l);
        let mid = |b: &Bot, g: u16| b.s.now().ar.net.gates[g as usize].pos;
        ok(b.tap(mid(&b, a)));
        assert_eq!(b.me().thread, Some(a));
        ok(b.tap(mid(&b, b1)));
        assert_eq!(b.s.now().sheets[0].links[a as usize], Some(b1));
        b.go(Input { cmds: vec![Cmd::Sew(b1, c)], ..Input::default() });
        assert_eq!(b.s.now().sheets[0].links, vec![None, Some(c), Some(b1)]);
        ok(b.enter(b1));
        ok(b.finish());
        let _ = v3(0.0, 0.0, 0.0);
    }
    #[test] fn light_that_crawls_reaches_the_sensor_late() {
        let mut l = hall("光");
        l.lasers.push(Laser { space: 0, pos: at(-5.0, 1.0, 2.0), dir: V4::X, logic: Logic::ALWAYS });
        l.sensors.push(Sensor { space: 0, center: at(5.0, 1.0, 2.0), half: v4(0.2, 0.2, 0.2, FAR), signal: 3 });
        let mut fast = Bot::new(l.clone());
        fast.wait(2);
        assert_eq!(fast.s.now().sheets[0].signals, 8);
        ok(fast.walk(0.0, 2.0));
        assert_eq!(fast.s.now().sheets[0].signals, 0, "standing in the way");
        l.laws.light = 5.0;
        let mut slow = Bot::new(l);
        slow.wait(100);
        assert_eq!(slow.s.now().sheets[0].signals, 0);
        slow.wait(30);
        assert_eq!(slow.s.now().sheets[0].signals, 8, "9.8 metres at 5 metres per second");
    }
}
