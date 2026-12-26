//! From the state of a chamber to things that can be drawn.
//!
//! The simulation runs in fixed ticks; the picture is made for a moment between two of them.
//! Someone who crossed a gate during the tick is drawn on the near side of it until the crossing.

use crate::{chamber::*, level::*, session::Session};
use inf_core::{M4, Rot4, Sim4, V4, m, v4};
use inf_renderer::chamber::{self as rc, Beam, BoxItem, CellItem, Eye, Figure, GateItem, Lamp, Mote, mat};
use inf_spacetime::GateNet;

/// Colours of gates, things and signals.
pub const HUES: [[f32; 3]; 8] = [[1.0, 0.66, 0.30], [0.36, 0.68, 1.0], [1.0, 0.34, 0.22], [0.36, 0.88, 0.62], [0.72, 0.50, 1.0], [0.92, 0.94, 1.0], [1.0, 0.86, 0.42], [1.0, 0.52, 0.66]];
pub fn hue(h: u8, a: f32) -> [f32; 4] { let c = HUES[h as usize % 8]; [c[0], c[1], c[2], a] }

/// The light of each kind of place. No two are lit alike.
pub fn mood(m: Mood) -> rc::Mood {
    let v = |x: f64, y: f64, z: f64| v4(x, y, z, 0.0).norm();
    let day = rc::Mood::day();
    match m {
        Mood::Day => day,
        Mood::Night => rc::Mood::night(),
        Mood::Dusk => rc::Mood { sun: v(-0.80, 0.26, 0.42), sun_color: [1.0, 0.50, 0.20], bright: 2.3, zenith: [0.050, 0.060, 0.190], horizon: [0.62, 0.27, 0.15], ground: [0.10, 0.06, 0.06], fog: 0.004, stars: 0.15, open: 0.75, tone: [0.66, 0.55, 0.46], accent: [1.0, 0.55, 0.25], painted: 0.0 },
        Mood::Dawn => rc::Mood { sun: v(0.72, 0.36, -0.45), sun_color: [1.0, 0.74, 0.62], bright: 1.7, zenith: [0.13, 0.21, 0.36], horizon: [0.62, 0.50, 0.50], ground: [0.20, 0.17, 0.18], fog: 0.012, stars: 0.0, open: 0.9, tone: [0.68, 0.63, 0.60], accent: [1.0, 0.70, 0.55], painted: 0.0 },
        Mood::Void => rc::Mood { sun: v(0.30, 0.86, 0.30), sun_color: [1.0, 0.97, 0.90], bright: 1.9, zenith: [0.001, 0.001, 0.003], horizon: [0.002, 0.003, 0.007], ground: [0.001, 0.001, 0.002], fog: 0.0, stars: 1.0, open: 0.42, tone: [0.56, 0.55, 0.55], accent: [1.0, 0.80, 0.50], painted: 0.0 },
        Mood::Deep => rc::Mood { sun: v(0.12, 0.95, 0.20), sun_color: [0.42, 0.92, 0.86], bright: 1.25, zenith: [0.018, 0.130, 0.150], horizon: [0.012, 0.075, 0.092], ground: [0.004, 0.020, 0.028], fog: 0.034, stars: 0.0, open: 0.9, tone: [0.44, 0.58, 0.57], accent: [0.40, 1.0, 0.86], painted: 0.0 },
        Mood::Mist => rc::Mood { sun: v(-0.25, 0.80, -0.35), sun_color: [0.92, 0.95, 1.0], bright: 0.8, zenith: [0.42, 0.45, 0.48], horizon: [0.60, 0.62, 0.63], ground: [0.36, 0.36, 0.36], fog: 0.042, stars: 0.0, open: 0.95, tone: [0.70, 0.70, 0.69], accent: [1.0, 0.90, 0.78], painted: 0.0 },
        Mood::Ember => rc::Mood { sun: v(0.55, 0.34, 0.62), sun_color: [1.0, 0.33, 0.13], bright: 1.5, zenith: [0.030, 0.008, 0.012], horizon: [0.160, 0.040, 0.020], ground: [0.050, 0.012, 0.008], fog: 0.016, stars: 0.3, open: 0.75, tone: [0.40, 0.31, 0.29], accent: [1.0, 0.42, 0.16], painted: 0.0 },
    }
}
fn stuff(s: Stuff) -> u8 { match s { Stuff::Ivory => mat::IVORY, Stuff::Ink => mat::INK, Stuff::Brass => mat::BRASS, Stuff::Light => mat::LIGHT, Stuff::Glass => mat::GLASS, Stuff::Screen => mat::SCREEN, Stuff::Moss => mat::MOSS } }

/// Everything of one room that the renderer needs, reused from frame to frame.
#[derive(Default)]
pub struct Scene {
    pub moods: Vec<rc::Mood>, pub up: Vec<V4>, pub fixed: Vec<BoxItem>, pub rev: u64, key: (usize, usize),
    pub moving: Vec<BoxItem>, pub cells: Vec<CellItem>, pub gates: Vec<GateItem>, pub lamps: Vec<Lamp>, still: Vec<Lamp>, pub beams: Vec<Beam>, pub motes: Vec<Mote>, pub figures: Vec<Figure>,
    /// Whether some block shows the picture itself.
    pub mirror: bool,
}

/// The gate somebody went through between two positions, and its map.
fn through(net: &GateNet, a: (u16, V4), b: (u16, V4)) -> Option<Sim4> {
    for (i, g) in net.gates.iter().enumerate() {
        if g.space != a.0 { continue }
        let Some((t, sp)) = net.map(i as u16) else { continue };
        if sp != b.0 { continue }
        let back = t.inv().point(b.1);
        if (back - a.1).len() < 2.0 * g.half.y + 1.0 && g.enter(a.1 + g.out() * 1e-6, back - g.out() * 1e-6).is_some() { return Some(t) }
    }
    None
}
fn blend(a: &M4, b: &M4, t: f64) -> M4 { let mut c = [V4::ZERO; 4]; for i in 0..4 { c[i] = a.c[i].lerp(b.c[i], t) } M4 { c }.ortho() }

/// The eye between two ticks: space, position, axes, size.
pub fn eye(s: &Session, k: f64) -> (u16, V4, M4, f64) {
    // The returned actor materialises at the start of the *next* physics
    // tick. A screen may still draw the exact instant between the two steps.
    let Some(me) = s.me() else {
        let pending = &s.now().lives.last().expect("each room has a starting life").actor;
        let space = if s.now().sheet_of(pending.space) < s.now().sheets.len() { pending.space }
            else { s.now().local(pending.space) as u16 };
        return (space, pending.eye(), pending.view(), pending.size);
    };
    let now = (me.space, me.eye(), me.view(), me.size);
    let Some(p) = s.before.as_ref().and_then(|b| b.actors.iter().find(|a| a.life == me.life)) else { return now };
    let net = &s.now().ar.net;
    let (a, b) = ((p.space, p.eye()), (now.0, now.1));
    if a.0 == b.0 && (a.1 - b.1).len() < 0.7 * me.size { return (now.0, a.1.lerp(b.1, k), blend(&p.view(), &now.2, k), m::exp(inf_core::lerp(m::ln(p.size), m::ln(me.size), k))) }
    let Some(t) = through(net, a, b) else { return now };
    // Go in a straight line in the space that was left, and cross when the line does.
    let i = t.inv();
    let v = blend(&p.view(), &M4 { c: now.2.c.map(|c| i.dir(c)) }, k);
    let (sp, q, map, n) = net.travel(a.0, a.1, a.1.lerp(i.point(b.1), k));
    if n == 0 { (sp, q, v, p.size) } else { (sp, q, M4 { c: v.c.map(|c| map.dir(c)) }, me.size) }
}

impl Scene {
    fn still(&mut self, c: &Chamber, open: f32) {
        // The renderer keeps what does not change, and tells rooms apart by this number.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        self.rev = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.fixed.clear();
        self.still.clear();
        self.moods.clear();
        self.up.clear();
        self.mirror = false;
        let n = c.places() as u16;
        for k in 0..c.sheets.len() as u16 {
            for p in &c.level.places { let mut q = mood(p.mood); if k > 0 { q = shifted(q) } q.open *= open; self.moods.push(q); self.up.push(p.up) }
            for b in &c.built.shown {
                let m = stuff(b.stuff);
                self.mirror |= m == mat::SCREEN;
                let glow = if b.stuff == Stuff::Light { [1.0, 0.86, 0.62, 1.0] } else { [1.0; 4] };
                self.fixed.push(BoxItem { space: b.space + k * n, center: b.center, half: b.half, rot: b.rot.unwrap_or(M4::ID), mat: m, seed: 0, tint: glow });
                if b.stuff == Stuff::Light { let r = b.half.xyz().len(); self.still.push(Lamp { space: b.space + k * n, pos: b.center, reach: (5.0 + 5.0 * r) as f32, color: [1.0, 0.80, 0.52].map(|v| v * (0.7 + 1.2 * r.min(1.5)) as f32) }) }
            }
        }
    }
    /// Describes the room at `k` of the way from the last tick to the present one.
    pub fn update(&mut self, s: &Session, k: f64, time: f64) {
        let c = s.now();
        let key = (std::sync::Arc::as_ptr(&c.level) as usize, c.sheets.len());
        if self.key != key { self.key = key; self.still(c, 1.0) }
        self.moving.clear(); self.cells.clear(); self.gates.clear(); self.beams.clear(); self.motes.clear(); self.figures.clear();
        self.lamps.clone_from(&self.still);
        let n = c.places() as u16;
        let old = s.before.as_ref();
        let four = c.level.four;
        for (b, t) in c.bodies.iter().zip(&c.tags) {
            let (mut pos, mut rot) = (b.pos, b.rot);
            if let Some(p) = old.and_then(|o| o.body(b.id)) && p.space == b.space && (p.pos - b.pos).len() < 1.5 * b.shape.bound() + 0.5 { pos = p.pos.lerp(b.pos, k); rot = p.rot.slerp(b.rot, k) }
            let held = c.actors.iter().any(|a| a.held == Some(b.id));
            if t.thing == SHARD {
                let inf_physics::rigid::Shape::Box(h) = b.shape else { continue };
                self.moving.push(BoxItem { space: b.space, center: pos, half: h, rot: rot.mat(), mat: mat::GLASS, seed: b.id as u8, tint: [1.0; 4] });
                continue;
            }
            let h = &c.level.things[t.thing as usize];
            let owed = t.debt.is_some();
            let glow = if held { 1.0 } else { 0.55 } * if owed { 0.75 + 0.25 * m::sin(time * 9.0) as f32 } else { 1.0 };
            let col = if owed { [0.45, 0.80, 1.0, glow] } else { hue(h.hue, glow) };
            match (h.form.polytope(), b.shape) {
                (Some(kind), sh) => self.cells.push(CellItem { space: b.space, kind, sim: Sim4 { s: sh.bound(), r: rot.mat(), t: pos }, tint: col }),
                (None, inf_physics::rigid::Shape::Box(half)) => self.moving.push(BoxItem { space: b.space, center: pos, half, rot: rot.mat(), mat: mat::CARGO, seed: h.hue, tint: col }),
                // A ball is drawn as the roundest polytope there is.
                (None, inf_physics::rigid::Shape::Ball(r)) => self.cells.push(CellItem { space: b.space, kind: inf_dimension::Kind::Cell120, sim: Sim4 { s: r, r: rot.mat(), t: pos }, tint: col }),
            }
        }
        let per = c.built.solids.len();
        for (q, sh) in c.sheets.iter().enumerate() {
            let sp = q as u16 * n;
            let l = &c.level;
            for (i, d) in l.doors.iter().enumerate() {
                let j = q * per + c.built.door + i;
                let now = c.ar.solids[j].center;
                let was = old.and_then(|o| o.ar.solids.get(j)).map_or(now, |s| s.center);
                self.moving.push(BoxItem { space: d.space + sp, center: was.lerp(now, k), half: d.half, rot: M4::ID, mat: mat::DOOR, seed: i as u8, tint: [1.0, 0.72, 0.36, if d.logic.holds(sh.signals) { 1.0 } else { 0.25 }] });
            }
            for (i, p) in l.plates.iter().enumerate() {
                let on = sh.pressed >> i & 1 == 1 || sh.kept >> i & 1 == 1;
                let sink = if on { 0.03 } else { 0.0 };
                self.moving.push(BoxItem { space: p.space + sp, center: p.center - l.places[p.space as usize].up * sink, half: p.half, rot: M4::ID, mat: mat::PLATE, seed: p.signal, tint: hue(p.signal, if on { 1.0 } else { 0.35 }) });
                if on { let c = HUES[p.signal as usize % 8]; self.lamps.push(Lamp { space: p.space + sp, pos: p.center + l.places[p.space as usize].up * 0.6, reach: 4.0, color: c.map(|v| v * 0.7) }) }
            }
            for (i, v) in l.levers.iter().enumerate() {
                let on = sh.levers >> i & 1 == 1;
                let up = l.places[v.space as usize].up;
                self.moving.push(BoxItem { space: v.space + sp, center: v.center, half: v.half, rot: M4::ID, mat: mat::BRASS, seed: 0, tint: [1.0; 4] });
                let reach = (0..4).map(|k| (v.half[k] * up[k]).abs()).sum::<f64>();
                let mut h = v.half * 0.62;
                for k in 0..4 { if up[k].abs() > 0.5 { h[k] = 0.05 } }
                h.w = v.half.w;
                self.moving.push(BoxItem { space: v.space + sp, center: v.center + up * (reach + if on { 0.01 } else { 0.05 }), half: h, rot: M4::ID, mat: mat::LIGHT, seed: 0, tint: hue(v.signal, if on { 1.0 } else { 0.25 }) });
            }
            for (i, p) in l.panes.iter().enumerate() { if sh.broken >> i & 1 == 0 { self.moving.push(BoxItem { space: p.space + sp, center: p.center, half: p.half, rot: p.rot.unwrap_or(M4::ID), mat: mat::GLASS, seed: 0, tint: [1.0; 4] }) } }
            for (i, z) in l.sensors.iter().enumerate() { let on = sh.signals >> z.signal & 1 == 1; let _ = i; self.moving.push(BoxItem { space: z.space + sp, center: z.center, half: z.half, rot: M4::ID, mat: mat::LIGHT, seed: 0, tint: [1.0, 0.36, 0.20, if on { 1.0 } else { 0.12 }] }) }
            for (i, z) in l.lasers.iter().enumerate() {
                self.moving.push(BoxItem { space: z.space + sp, center: z.pos - z.dir * 0.16, half: v4(0.12, 0.12, 0.12, FAR), rot: M4::ID, mat: mat::BRASS, seed: 0, tint: [1.0; 4] });
                let (legs, _) = c.beam(q, i);
                for (space, a, b) in legs { self.beams.push(Beam { space, a, b, width: 0.02, color: [1.0, 0.26, 0.12, 1.0] }) }
            }
        }
        let me = s.me();
        for (i, g) in c.ar.net.gates.iter().enumerate() {
            let p = &c.level.portals[i % c.level.portals.len()];
            let picked = me.is_some_and(|a| a.thread == Some(i as u16));
            let pulse = if picked { 1.6 + 0.7 * m::sin(time * 6.0) as f32 } else { 1.0 };
            let c0 = HUES[p.hue as usize % 8];
            let dim = if p.free { 1.0 } else { 0.55 };
            self.gates.push(GateItem { gate: *g, map: c.ar.net.map(i as u16), tint: [c0[0] * pulse * dim, c0[1] * pulse * dim, c0[2] * pulse * dim, 1.0] });
        }
        for a in &c.actors {
            let mine = me.is_some_and(|x| x.life == a.life) && s.outside.is_none();
            let (mut feet, mut face) = (a.feet, a.frame.c[2] * -1.0);
            if let Some(p) = old.and_then(|o| o.actors.iter().find(|x| x.life == a.life)) && p.space == a.space && (p.feet - a.feet).len() < 0.7 * a.size { feet = p.feet.lerp(a.feet, k); face = (p.frame.c[2] * -1.0).lerp(face, k) }
            let echo = if mine { 0.0 } else { 1.0 };
            self.figures.push(Figure { space: a.space, feet, up: a.up(), facing: face, size: a.size, echo, color: if mine { [1.0, 0.80, 0.50, 0.25] } else { [0.42, 0.76, 1.0, 1.0] }, me: mine });
        }
        // The way out: a ring of light that turns slowly.
        let g = &c.level.goal;
        for q in 0..c.sheets.len() as u16 {
            let open = g.logic.holds(c.sheets[q as usize].signals);
            let up = c.level.places[g.space as usize].up;
            let (x, z) = if up.x.abs() > 0.5 { (V4::Y, V4::Z) } else if up.z.abs() > 0.5 { (V4::X, V4::Y) } else { (V4::X, V4::Z) };
            let k = if open { 1.0 } else { 0.25 };
            for i in 0..46 {
                let t = i as f64 / 46.0;
                let (s1, c1) = m::sincos(t * m::TAU + time * 0.35);
                let y = 0.12 * m::sin(t * m::TAU * 3.0 + time * 1.3) - 0.45 + if i % 3 == 0 { ((t * 7.0 + time * 0.16) % 1.0) * 1.9 } else { 0.0 };
                self.motes.push(Mote { space: g.space + q * n, pos: g.pos + (x * c1 + z * s1) * (0.62 * g.reach.min(1.4)) + up * y, size: if i % 3 == 0 { 0.012 } else { 0.02 }, color: [1.0, 0.80, 0.46, 0.9 * k as f32] });
            }
            self.lamps.push(Lamp { space: g.space + q * n, pos: g.pos + up * 0.3, reach: 6.0, color: [1.0, 0.74, 0.40].map(|v| v * 1.3 * k as f32) });
        }
        // Dust in the air, fixed in space, wherever the watcher goes.
        if let Some(a) = me {
            let e = a.eye();
            let cell = 1.7 * a.size;
            for i in 0..54u64 {
                let r = |j: u64| (inf_core::hash::seed(i, j) >> 11) as f64 / (1u64 << 53) as f64;
                let f = |v: f64, c: f64, d: f64| { let q = v * 4.0 * cell + d; c + (q - c + 2.0 * cell).rem_euclid(4.0 * cell) - 2.0 * cell };
                let w = time * 0.05 * a.size;
                let mut p = v4(f(r(1), e.x, w * (r(4) - 0.5)), f(r(2), e.y, w * (r(5) - 0.7)), f(r(3), e.z, w * (r(6) - 0.5)), e.w);
                if four && a.frame.c[3].w.abs() < 0.7 { p = e + a.frame.mul_v(a.frame.t().mul_v(p - e)) }
                self.motes.push(Mote { space: a.space, pos: p, size: (0.004 * a.size) as f32, color: [1.0, 0.93, 0.80, 0.30] });
            }
        }
    }
    pub fn room<'a>(&'a self, c: &Chamber, e: (u16, V4, M4, f64), tan: [f64; 2], time: f64) -> rc::Room<'a> {
        rc::Room { moods: &self.moods, up: &self.up, fixed: &self.fixed, rev: self.rev, moving: &self.moving, cells: &self.cells, gates: &self.gates, lamps: &self.lamps, beams: &self.beams, motes: &self.motes, figures: &self.figures, eye: Eye { space: e.0, pos: e.1, axes: e.2, tan, near: 0.02 * e.3 }, time: time as f32, hint: if c.level.four { 1.0 } else { 0.0 } }
    }
}
/// The same place in another timeline: colder, a little further from the sun.
fn shifted(mut q: rc::Mood) -> rc::Mood {
    let turn = |c: [f32; 3]| { let g = (c[0] + c[1] + c[2]) / 3.0; [g * 0.55 + c[2] * 0.35, g * 0.72 + c[1] * 0.30, g * 0.85 + c[0] * 0.45] };
    q.sun_color = turn(q.sun_color);
    q.horizon = turn(q.horizon);
    q.zenith = turn(q.zenith);
    q.tone = q.tone.map(|v| v * 0.9);
    q
}
/// A small rotation that keeps a turning thing turning, for menus and previews.
pub fn tumble(t: f64) -> M4 { Rot4::exp(inf_core::Biv4 { xw: 0.37 * t, yz: 0.29 * t, zw: 0.23 * t, xy: 0.17 * t, ..inf_core::Biv4::ZERO }).mat() }
