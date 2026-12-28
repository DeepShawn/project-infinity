//! Rigid bodies in four dimensions.
//!
//! There is no separate 3D engine: a crate in an ordinary room is a 4D box that is locked in w.
//! Orientation is a [`Rot4`], angular velocity a bivector with six components, and a box's
//! inertia is diagonal in its own frame: turning in plane ij costs `m (hᵢ² + hⱼ²) / 3`.
//!
//! Contacts are found once per step and solved over several sub-steps with soft constraints
//! (the "TGS soft" scheme), which keeps stacks steady without storing impulses between steps, so
//! a snapshot of positions and velocities is a complete state. A body part-way through a gate is
//! tested in both spaces, and contacts across a gate push both bodies, each in its own frame.

use inf_core::{Biv4, M4, Rot4, Sim4, V4, codec_struct, m, v4};
use inf_spacetime::{GateNet, SpaceId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape { Box(V4), Ball(f64) }
impl Shape {
    pub fn bound(&self) -> f64 { match self { Shape::Box(h) => h.len(), Shape::Ball(r) => *r } }
    pub fn scaled(&self, s: f64) -> Shape { match self { Shape::Box(h) => Shape::Box(*h * s), Shape::Ball(r) => Shape::Ball(r * s) } }
    /// Second moments per unit mass along each body axis.
    fn moments(&self) -> V4 { match self { Shape::Box(h) => h.mul_v(*h) / 3.0, Shape::Ball(r) => V4::splat(r * r / 6.0) } }
}
impl inf_core::Codec for Shape {
    fn enc(&self, w: &mut inf_core::Writer) { match self { Shape::Box(h) => { w.u8(0); h.enc(w) } Shape::Ball(r) => { w.u8(1); w.f64(*r) } } }
    fn dec(r: &mut inf_core::Reader) -> Result<Self, inf_core::DecodeError> {
        Ok(match r.u8()? { 0 => Shape::Box(inf_core::Codec::dec(r)?), 1 => Shape::Ball(r.finite()?), _ => return Err(inf_core::DecodeError::BadValue("形状")) })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rigid {
    pub id: u16,
    pub space: SpaceId,
    pub pos: V4,
    pub rot: Rot4,
    pub vel: V4,
    pub ang: Biv4,
    pub shape: Shape,
    pub mass: f64,
    pub friction: f64,
    pub bounce: f64,
    /// Kinematic bodies are carried by something else; the solver treats them as immovable.
    pub held: bool,
    /// Ticks spent lying still. Large values mean asleep.
    pub still: u16,
}
codec_struct!(Rigid { id, space, pos, rot, vel, ang, shape, mass, friction, bounce, held, still });
impl Rigid {
    pub fn new(id: u16, space: SpaceId, pos: V4, shape: Shape, mass: f64) -> Rigid {
        Rigid { id, space, pos, rot: Rot4::ID, vel: V4::ZERO, ang: Biv4::ZERO, shape, mass, friction: 0.6, bounce: 0.05, held: false, still: 0 }
    }
    pub fn asleep(&self) -> bool { self.still >= SLEEP }
    pub fn wake(&mut self) { self.still = 0 }
    /// Kinetic energy, for tests and impact sounds.
    pub fn kinetic(&self) -> f64 {
        let s = self.shape.moments();
        let w = self.ang.rotate(&self.rot.mat().t()).arr();
        let mut e = self.vel.len2();
        for (k, (i, j)) in PLANES.iter().enumerate() { e += (s[*i] + s[*j]) * w[k] * w[k] }
        0.5 * self.mass * e
    }
    /// Sends the body through a similarity: position, motion, orientation and size.
    pub fn map(&mut self, t: &Sim4, space: SpaceId) {
        self.pos = t.point(self.pos);
        self.vel = t.vector(self.vel);
        self.ang = self.ang.rotate(&t.r);
        self.rot = (Rot4::from_mat(&t.r) * self.rot).norm();
        if (t.s - 1.0).abs() > 1e-12 { self.shape = self.shape.scaled(t.s); self.mass *= t.s * t.s * t.s }
        self.space = space;
    }
}
const PLANES: [(usize, usize); 6] = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
const SLEEP: u16 = 40;

/// A box that bodies cannot move: walls, floors, doors, lifts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid { pub space: SpaceId, pub center: V4, pub half: V4, pub rot: M4, pub vel: V4, pub friction: f64, pub on: bool }
impl Solid {
    pub fn new(space: SpaceId, center: V4, half: V4) -> Solid { Solid { space, center, half, rot: M4::ID, vel: V4::ZERO, friction: 0.7, on: true } }
}

/// What bodies move in. Built by the game from the level; the solver only reads it.
#[derive(Clone, Debug, Default)]
pub struct Arena { pub solids: Vec<Solid>, pub net: GateNet, /** Acceleration of free fall in every space. */ pub gravity: Vec<V4>, /** Whether matter may move along w. */ pub four: bool, pub air: f64, /** Rolling losses: how quickly spin dies away, per second. */ pub spin: f64, /** Multiplies every friction coefficient. */ pub grip: f64 }

/// A contact reported to the game.
#[derive(Clone, Copy, Debug)]
pub struct Touch { pub body: u16, pub solid: Option<u16>, pub other: Option<u16>, pub impulse: f64, pub speed: f64, pub point: V4, pub normal: V4, pub space: SpaceId }

#[derive(Clone, Copy)]
struct Cp { p: V4, n: V4, sep: f64 }

struct Contact {
    a: usize, b: usize, solid: u16,
    n: V4, nb: V4, sb: f64,
    la: V4, lb: V4, pa0: V4, pb0: V4,
    sep: f64, mu: f64, bounce: f64, vs: V4,
    t: [V4; 3], tb: [V4; 3],
    pn: f64, pt: [f64; 3], vn0: f64, peak: f64,
    point: V4, space: SpaceId,
}
const NONE: usize = usize::MAX;

/// Per-body data that is expensive to derive, refreshed every sub-step.
#[derive(Clone, Copy)]
struct Dyn { im: V4, r: M4, ii: [f64; 6] }
impl Dyn {
    fn new(b: &Rigid, four: bool) -> Dyn {
        if b.held { return Dyn { im: V4::ZERO, r: b.rot.mat(), ii: [0.0; 6] } }
        let i = 1.0 / b.mass;
        let s = b.shape.moments();
        let mut ii = [0.0; 6];
        for (k, (p, q)) in PLANES.iter().enumerate() { ii[k] = if !four && *q == 3 { 0.0 } else { i / (s[*p] + s[*q]) } }
        Dyn { im: v4(i, i, i, if four { i } else { 0.0 }), r: b.rot.mat(), ii }
    }
    /// Inverse inertia applied to a world-space bivector.
    #[inline] fn inv_inertia(&self, b: Biv4) -> Biv4 {
        let l = b.rotate(&self.r.t()).arr();
        let mut o = [0.0; 6];
        for k in 0..6 { o[k] = l[k] * self.ii[k] }
        Biv4::from_arr(o).rotate(&self.r)
    }
}

/// Advances every body by `dt`. Returns contacts for the game to react to.
pub fn step(bodies: &mut [Rigid], ar: &Arena, dt: f64, sub: u32) -> Vec<Touch> {
    let n = bodies.len();
    let g = |s: SpaceId| ar.gravity.get(s as usize).copied().unwrap_or(V4::ZERO);
    let mut dy: Vec<Dyn> = bodies.iter().map(|b| Dyn::new(b, ar.four)).collect();
    let mut cs: Vec<Contact> = Vec::new();
    for i in 0..n { collide_solids(bodies, i, &dy, ar, dt, &mut cs) }
    for i in 0..n { for j in i + 1..n { collide_bodies(bodies, i, j, &dy, ar, dt, &mut cs) } }
    wake_up(bodies, ar, &cs);

    let h = dt / sub as f64;
    let hertz = (0.25 / h).min(30.0);
    let (zeta, om) = (10.0, m::TAU * hertz);
    let a1 = 2.0 * zeta + h * om;
    let a2 = h * om * a1;
    let a3 = 1.0 / (1.0 + a2);
    let soft = (om / a1, a2 * a3, a3);
    for c in &mut cs { c.vn0 = normal_speed(c, bodies) }
    for _ in 0..sub {
        for b in bodies.iter_mut() {
            if b.held || b.asleep() { continue }
            b.vel += g(b.space) * h;
            let k = 1.0 / (1.0 + ar.air * h);
            b.vel = b.vel * k;
            b.ang = b.ang * (1.0 / (1.0 + (ar.air + ar.spin) * h));
            if !ar.four { b.vel.w = 0.0 }
        }
        for c in &mut cs { warm(c, bodies, &dy) }
        solve(&mut cs, bodies, &dy, h, Some(soft));
        for (b, d) in bodies.iter_mut().zip(&mut dy) {
            if b.asleep() { continue }
            b.pos += b.vel * h;
            b.rot = (Rot4::exp(b.ang * h) * b.rot).norm();
            d.r = b.rot.mat();
        }
        solve(&mut cs, bodies, &dy, h, None);
    }
    for c in &mut cs {
        if c.bounce > 0.0 && c.vn0 < -1.0 && c.peak > 0.0 {
            let v = normal_speed(c, bodies);
            let k = 1.0 / eff_mass(c, &dy, c.n, c.nb).max(1e-12);
            let p = (-k * (v + c.bounce * c.vn0)).max(-c.pn);
            c.pn += p;
            push(c, bodies, &dy, c.n, c.nb, p);
        }
    }
    let mut out = Vec::new();
    for c in &cs {
        if c.peak <= 0.0 { continue }
        out.push(Touch { body: bodies[c.a].id, solid: (c.solid != u16::MAX).then_some(c.solid), other: (c.b != NONE).then(|| bodies[c.b].id), impulse: c.peak, speed: -c.vn0, point: c.point, normal: c.n, space: c.space });
    }
    settle(bodies, &cs);
    out
}
fn settle(bodies: &mut [Rigid], cs: &[Contact]) {
    let mut held = vec![false; bodies.len()];
    for c in cs { if c.peak > 0.0 { held[c.a] = true; if c.b != NONE { held[c.b] = true } } }
    for (i, b) in bodies.iter_mut().enumerate() {
        // Sleepers are not solved, so they have no impulses; `wake_up` decides when they stir.
        if b.asleep() && !b.held { continue }
        let r2 = b.shape.bound() * b.shape.bound();
        let calm = b.vel.len2() < 2.5e-4 && b.ang.len2() * r2 < 2.5e-4;
        if held[i] && calm && !b.held { b.still = (b.still + 1).min(SLEEP) } else { b.still = 0 }
        if b.asleep() { b.vel = V4::ZERO; b.ang = Biv4::ZERO }
    }
}
/// Sleeping bodies stay asleep only while something holds them and nothing disturbs them.
fn wake_up(bodies: &mut [Rigid], ar: &Arena, cs: &[Contact]) {
    let mut support = vec![false; bodies.len()];
    loop {
        let mut again = false;
        for c in cs {
            if c.sep > 0.02 { continue }
            if c.b == NONE {
                support[c.a] = true;
                if c.vs.len2() > 1e-8 && bodies[c.a].asleep() { bodies[c.a].wake() }
            } else {
                support[c.a] = true;
                support[c.b] = true;
                let (a, b) = (&bodies[c.a], &bodies[c.b]);
                let lively = |x: &Rigid| !x.asleep() && x.vel.len2() > 1e-3;
                if a.asleep() && lively(b) { bodies[c.a].wake(); again = true } else if b.asleep() && lively(a) { bodies[c.b].wake(); again = true }
            }
        }
        if !again { break }
    }
    for (b, s) in bodies.iter_mut().zip(support) { if b.asleep() && !s && ar.gravity.get(b.space as usize).is_some_and(|g| g.len2() > 0.0) { b.wake() } }
}

#[inline] fn point_vel(b: &Rigid, r: V4) -> V4 { b.vel + b.ang.apply(r) }
fn normal_speed(c: &Contact, bodies: &[Rigid]) -> f64 {
    let a = &bodies[c.a];
    let va = point_vel(a, c.pa0 - a.pos).dot(c.n);
    va - if c.b == NONE { c.vs.dot(c.n) } else { let b = &bodies[c.b]; c.sb * point_vel(b, c.pb0 - b.pos).dot(c.nb) }
}
fn eff_mass(c: &Contact, dy: &[Dyn], n: V4, nb: V4) -> f64 {
    let f = |d: &Dyn, l: V4, n: V4| { let j = d.r.mul_v(l).wedge(n); n.mul_v(n).dot(d.im) + j.dot(d.inv_inertia(j)) };
    f(&dy[c.a], c.la, n) + if c.b == NONE { 0.0 } else { c.sb * c.sb * f(&dy[c.b], c.lb, nb) }
}
fn push(c: &Contact, bodies: &mut [Rigid], dy: &[Dyn], n: V4, nb: V4, p: f64) {
    let d = &dy[c.a];
    let a = &mut bodies[c.a];
    a.vel += n.mul_v(d.im) * p;
    a.ang += d.inv_inertia(d.r.mul_v(c.la).wedge(n)) * p;
    if c.b != NONE {
        let d = &dy[c.b];
        let b = &mut bodies[c.b];
        let q = -p * c.sb;
        b.vel += nb.mul_v(d.im) * q;
        b.ang += d.inv_inertia(d.r.mul_v(c.lb).wedge(nb)) * q;
    }
}
fn warm(c: &mut Contact, bodies: &mut [Rigid], dy: &[Dyn]) {
    if c.pn != 0.0 { push(c, bodies, dy, c.n, c.nb, c.pn) }
    for k in 0..3 { if c.pt[k] != 0.0 { push(c, bodies, dy, c.t[k], c.tb[k], c.pt[k]) } }
}
fn solve(cs: &mut [Contact], bodies: &mut [Rigid], dy: &[Dyn], h: f64, soft: Option<(f64, f64, f64)>) {
    for c in cs.iter_mut() {
        if bodies[c.a].asleep() && (c.b == NONE || bodies[c.b].asleep()) { continue }
        let rel = |c: &Contact, bodies: &[Rigid], n: V4, nb: V4| {
            let a = &bodies[c.a];
            let va = point_vel(a, dy[c.a].r.mul_v(c.la)).dot(n);
            va - if c.b == NONE { c.vs.dot(n) } else { c.sb * point_vel(&bodies[c.b], dy[c.b].r.mul_v(c.lb)).dot(nb) }
        };
        // Friction is bounded by the load. The soft pass lowers the load a little, so friction goes
        // first there and last in the exact pass; the other order would lose a tenth of it.
        for pass in 0..2 {
            if (pass == 0) == soft.is_some() { rub(c, bodies, dy, &rel) } else { bear(c, bodies, dy, &rel, h, soft) }
        }
    }
}
type Rel<'a> = dyn Fn(&Contact, &[Rigid], V4, V4) -> f64 + 'a;
fn rub(c: &mut Contact, bodies: &mut [Rigid], dy: &[Dyn], rel: &Rel) {
    let max = c.mu * c.pn;
    if max <= 0.0 { return }
    let old = c.pt;
    for k in 0..3 {
        let km = eff_mass(c, dy, c.t[k], c.tb[k]);
        if km > 1e-12 { c.pt[k] -= rel(c, bodies, c.t[k], c.tb[k]) / km }
    }
    let l = (c.pt[0] * c.pt[0] + c.pt[1] * c.pt[1] + c.pt[2] * c.pt[2]).sqrt();
    if l > max { for k in 0..3 { c.pt[k] *= max / l } }
    for k in 0..3 { let d = c.pt[k] - old[k]; if d != 0.0 { push(c, bodies, dy, c.t[k], c.tb[k], d) } }
}
fn bear(c: &mut Contact, bodies: &mut [Rigid], dy: &[Dyn], rel: &Rel, h: f64, soft: Option<(f64, f64, f64)>) {
    let km = eff_mass(c, dy, c.n, c.nb);
    if km < 1e-12 { return }
    let sep = {
        let a = &bodies[c.a];
        let mut s = c.sep + (a.pos + dy[c.a].r.mul_v(c.la) - c.pa0).dot(c.n);
        if c.b != NONE { let b = &bodies[c.b]; s -= c.sb * (b.pos + dy[c.b].r.mul_v(c.lb) - c.pb0).dot(c.nb) }
        s
    };
    let (bias, ms, is) = if sep > 0.0 { (sep / h, 1.0, 0.0) } else if let Some((rate, ms, is)) = soft { ((rate * (sep + 0.002).min(0.0)).max(-3.0), ms, is) } else { (0.0, 1.0, 0.0) };
    let p = -(rel(c, bodies, c.n, c.nb) + bias) * ms / km - is * c.pn;
    let new = (c.pn + p).max(0.0);
    let d = new - c.pn;
    c.pn = new;
    c.peak = c.peak.max(new);
    if d != 0.0 { push(c, bodies, dy, c.n, c.nb, d) }
}

// ---- finding contacts --------------------------------------------------------------------------

/// Three unit vectors perpendicular to `n` and to each other.
fn tangents(n: V4) -> [V4; 3] {
    let mut o = [V4::ZERO; 3];
    let mut k = 0;
    let mut ax = [0usize, 1, 2, 3];
    // Start from the axes least aligned with n; the order is stable, so results are repeatable.
    ax.sort_by(|a, b| n[*a].abs().total_cmp(&n[*b].abs()).then(a.cmp(b)));
    for i in ax {
        let mut v = V4::AXES[i] - n * n[i];
        for t in &o[..k] { v -= *t * t.dot(v) }
        if v.len2() > 1e-6 { o[k] = v.norm(); k += 1; if k == 3 { break } }
    }
    o
}
fn reach(b: &Rigid, dt: f64) -> f64 { b.shape.bound() + 0.02 + b.vel.len() * dt }

fn collide_solids(bodies: &[Rigid], i: usize, dy: &[Dyn], ar: &Arena, dt: f64, out: &mut Vec<Contact>) {
    let b = &bodies[i];
    if b.held { return }
    let rad = reach(b, dt);
    let mut cps = Vec::new();
    // The body where it is, and its images beyond every gate it touches.
    against(b.space, b.pos, &dy[i].r, &b.shape, rad, ar, |si, s, cp| {
        cps.push((si, s.vel, s.friction, cp, None::<Sim4>));
    });
    for (gi, gt) in ar.net.gates.iter().enumerate() {
        if gt.space != b.space || gt.link.is_none() { continue }
        let l = gt.local(b.pos);
        if l.z.abs() > rad || !gt.inside(l, rad) { continue }
        let Some((t, sp)) = ar.net.map(gi as u16) else { continue };
        let far = ar.net.gates[gt.link.unwrap() as usize];
        against(sp, t.point(b.pos), &t.r.mul_m(&dy[i].r), &b.shape.scaled(t.s), rad * t.s, ar, |si, s, cp| {
            // Only the part that has come out of the far side is really there.
            if far.local(cp.p).z > 1e-4 { cps.push((si, s.vel, s.friction, cp, Some(t))) }
        });
    }
    for (si, vel, fr, cp, via) in cps {
        let (p, n, sep, vs) = match via { None => (cp.p, cp.n, cp.sep, vel), Some(t) => { let q = t.inv(); (q.point(cp.p), q.dir(cp.n), cp.sep * q.s, q.vector(vel)) } };
        let t = tangents(n);
        out.push(Contact { a: i, b: NONE, solid: si, n, nb: n, sb: 0.0, la: dy[i].r.tmul_v(p - b.pos), lb: V4::ZERO, pa0: p, pb0: p, sep, mu: (b.friction * fr).sqrt() * ar.grip, bounce: b.bounce, vs, t, tb: t, pn: 0.0, pt: [0.0; 3], vn0: 0.0, peak: 0.0, point: p, space: b.space });
    }
}
fn against(space: SpaceId, pos: V4, rot: &M4, shape: &Shape, rad: f64, ar: &Arena, mut f: impl FnMut(u16, &Solid, Cp)) {
    let margin = (rad - shape.bound()).max(0.01);
    let mut buf = Vec::new();
    for (si, s) in ar.solids.iter().enumerate() {
        if !s.on || s.space != space { continue }
        let l = s.rot.tmul_v(pos - s.center);
        if (0..4).any(|k| l[k].abs() > s.half[k] + rad) { continue }
        buf.clear();
        match shape {
            Shape::Ball(r) => { if let Some(c) = ball_box(pos, *r, s.center, s.half, &s.rot, margin) { buf.push(c) } }
            Shape::Box(h) => box_box(pos, *h, rot, s.center, s.half, &s.rot, margin, !ar.four, &mut buf),
        }
        for c in &buf { f(si as u16, s, *c) }
    }
}
fn collide_bodies(bodies: &[Rigid], i: usize, j: usize, dy: &[Dyn], ar: &Arena, dt: f64, out: &mut Vec<Contact>) {
    let (a, b) = (&bodies[i], &bodies[j]);
    if a.held && b.held { return }
    let (ra, rb) = (reach(a, dt), reach(b, dt));
    let mut found: Vec<(Cp, Sim4)> = Vec::new();
    let mut buf = Vec::new();
    if a.space == b.space && (a.pos - b.pos).len() < ra + rb {
        pair(a.pos, &a.shape, &dy[i].r, b.pos, &b.shape, &dy[j].r, (ra - a.shape.bound()) + (rb - b.shape.bound()), !ar.four, &mut buf);
        found.extend(buf.drain(..).map(|c| (c, Sim4::ID)));
    }
    for (gi, gt) in ar.net.gates.iter().enumerate() {
        if gt.space != a.space || gt.link.is_none() { continue }
        let l = gt.local(a.pos);
        if l.z.abs() > ra || !gt.inside(l, ra) { continue }
        let Some((t, sp)) = ar.net.map(gi as u16) else { continue };
        if sp != b.space { continue }
        let p = t.point(a.pos);
        if (p - b.pos).len() > ra * t.s + rb { continue }
        let far = ar.net.gates[gt.link.unwrap() as usize];
        pair(p, &a.shape.scaled(t.s), &t.r.mul_m(&dy[i].r), b.pos, &b.shape, &dy[j].r, 0.03 * t.s.max(1.0), !ar.four, &mut buf);
        found.extend(buf.drain(..).filter(|c| far.local(c.p).z > -0.02).map(|c| (c, t)));
    }
    for (cp, t) in found {
        let q = t.inv();
        let (pa, n) = (q.point(cp.p), q.dir(cp.n));
        let tb = tangents(cp.n);
        let ta = tb.map(|x| q.dir(x));
        out.push(Contact { a: i, b: j, solid: u16::MAX, n, nb: cp.n, sb: q.s, la: dy[i].r.tmul_v(pa - a.pos), lb: dy[j].r.tmul_v(cp.p - b.pos), pa0: pa, pb0: cp.p, sep: cp.sep * q.s, mu: (a.friction * b.friction).sqrt() * ar.grip, bounce: a.bounce.max(b.bounce), vs: V4::ZERO, t: ta, tb, pn: 0.0, pt: [0.0; 3], vn0: 0.0, peak: 0.0, point: pa, space: a.space });
    }
}
fn pair(pa: V4, sa: &Shape, ra: &M4, pb: V4, sb: &Shape, rb: &M4, margin: f64, flat: bool, out: &mut Vec<Cp>) {
    match (sa, sb) {
        (Shape::Ball(r), Shape::Ball(q)) => {
            let d = pa - pb;
            let l = d.len();
            if l - r - q < margin { let n = if l > 1e-9 { d / l } else { V4::Y }; out.push(Cp { p: pb + n * *q, n, sep: l - r - q }) }
        }
        (Shape::Ball(r), Shape::Box(h)) => if let Some(c) = ball_box(pa, *r, pb, *h, rb, margin) { out.push(c) },
        (Shape::Box(h), Shape::Ball(r)) => if let Some(c) = ball_box(pb, *r, pa, *h, ra, margin) { out.push(Cp { p: c.p, n: c.n * -1.0, sep: c.sep }) },
        (Shape::Box(h), Shape::Box(k)) => box_box(pa, *h, ra, pb, *k, rb, margin, flat, out),
    }
}
/// Contact between a hypersphere and a box; the normal points towards the ball.
fn ball_box(c: V4, r: f64, bc: V4, h: V4, rot: &M4, margin: f64) -> Option<Cp> {
    let l = rot.tmul_v(c - bc);
    let q = l.max_v(h * -1.0).min_v(h);
    let d = l - q;
    let d2 = d.len2();
    if d2 > 1e-18 {
        let len = d2.sqrt();
        if len - r > margin { return None }
        return Some(Cp { p: bc + rot.mul_v(q), n: rot.mul_v(d / len), sep: len - r });
    }
    let mut k = 0;
    for i in 1..4 { if h[i] - l[i].abs() < h[k] - l[k].abs() { k = i } }
    let s = if l[k] < 0.0 { -1.0 } else { 1.0 };
    let mut p = l;
    p[k] = h[k] * s;
    Some(Cp { p: bc + rot.mul_v(p), n: rot.c[k] * s, sep: -(h[k] - l[k].abs()) - r })
}
/// Contact between two 4D boxes; normals point from B to A.
///
/// Two convex bodies are apart exactly if some facet normal of their Minkowski difference
/// separates them. In four dimensions those are the cell normals of either box (4 + 4) and the
/// directions perpendicular to an edge of one and a square of the other (2 × 4 × 6).
#[allow(clippy::too_many_arguments)]
fn box_box(ca: V4, ha: V4, ra: &M4, cb: V4, hb: V4, rb: &M4, margin: f64, flat: bool, out: &mut Vec<Cp>) {
    let d = ca - cb;
    let ext = |h: &V4, r: &M4, n: V4| (0..4).map(|k| h[k] * r.c[k].dot(n).abs()).sum::<f64>();
    let gap = |n: V4| d.dot(n).abs() - ext(&ha, ra, n) - ext(&hb, rb, n);
    let (mut best, mut face, mut sep) = (0usize, true, f64::MIN);
    for k in 0..8 {
        let n = if k < 4 { ra.c[k] } else { rb.c[k - 4] };
        let s = gap(n);
        if s > margin { return }
        // Prefer the current choice on near ties, so that a resting face does not flicker.
        if s > sep + 1e-4 * ha.len() { sep = s; best = k }
    }
    let mut edge = V4::ZERO;
    let mut ek = (0, 0, 0);
    if !(aligned(ra, rb)) {
        for e in 0..4 { for (p, q) in PLANES { for swap in [false, true] {
            if flat && (e == 3 || (p != 3 && q != 3)) { continue }
            let n = if swap { V4::cross3(rb.c[e], ra.c[p], ra.c[q]) } else { V4::cross3(ra.c[e], rb.c[p], rb.c[q]) };
            let l = n.len();
            if l < 1e-4 { continue }
            let n = n / l;
            let s = gap(n);
            if s > margin { return }
            if s > sep + 0.02 * ha.len().min(hb.len()) + 1e-3 { sep = s; edge = n; face = false; ek = (e, p * 4 + q, swap as usize) }
        } } }
    }
    if !face {
        let n = if d.dot(edge) < 0.0 { edge * -1.0 } else { edge };
        let (e, pq, swap) = ek;
        let (p, q) = (pq / 4, pq % 4);
        // Corner of the supporting edge / square, then where the two flats meet.
        let sup = |c: V4, h: &V4, r: &M4, s: f64, skip: &[usize]| (0..4).filter(|k| !skip.contains(k)).fold(c, |a, k| a + r.c[k] * (h[k] * if r.c[k].dot(n) * s > 0.0 { 1.0 } else { -1.0 }));
        let (o1, u, o2, v, w) = if swap == 0 { (sup(ca, &ha, ra, -1.0, &[e]), ra.c[e], sup(cb, &hb, rb, 1.0, &[p, q]), rb.c[p], rb.c[q]) } else { (sup(cb, &hb, rb, 1.0, &[e]), rb.c[e], sup(ca, &ha, ra, -1.0, &[p, q]), ra.c[p], ra.c[q]) };
        let rhs = o2 - o1;
        let det = M4 { c: [u, v * -1.0, w * -1.0, n] }.det();
        if det.abs() < 1e-9 { return }
        let s = M4 { c: [rhs, v * -1.0, w * -1.0, n] }.det() / det;
        out.push(Cp { p: o1 + u * s, n, sep });
        return;
    }
    // Reference box and its cell; the incident box and its most opposed cell.
    let refa = best < 4;
    let i = best & 3;
    let (rc, rh, rr, ic, ih, ir) = if refa { (ca, ha, ra, cb, hb, rb) } else { (cb, hb, rb, ca, ha, ra) };
    let nr = { let n = rr.c[i]; if (ic - rc).dot(n) < 0.0 { n * -1.0 } else { n } };
    let mut j = 0;
    for k in 1..4 { if ir.c[k].dot(nr).abs() > ir.c[j].dot(nr).abs() { j = k } }
    let ni = { let n = ir.c[j]; if n.dot(nr) > 0.0 { n * -1.0 } else { n } };
    let ax = |s: usize| -> [usize; 3] { match s { 0 => [1, 2, 3], 1 => [0, 2, 3], 2 => [0, 1, 3], _ => [0, 1, 2] } };
    let (re, ie) = (ax(i), ax(j));
    let (rf, inf) = (rc + nr * rh[i], ic + ni * ih[j]);
    let mut pts: [(V4, f64); 64] = [(V4::ZERO, 0.0); 64];
    let mut np = 0;
    let mut add = |p: V4, s: f64| if s < margin && np < 64 { pts[np] = (p, s); np += 1 };
    let slab = |p: V4, u: V4, l: f64, c: V4, ax: &[usize; 3], h: &V4, r: &M4| -> Option<(f64, f64)> {
        // The part of the segment p + t·u, |t| ≤ l, inside three pairs of planes.
        let (mut a, mut b) = (-l, l);
        for &k in ax {
            let (o, v) = ((p - c).dot(r.c[k]), u.dot(r.c[k]));
            let hk = h[k] * (1.0 + 1e-9) + 1e-9;
            if v.abs() < 1e-10 { if o.abs() > hk { return None } continue }
            let (t0, t1) = ((-hk - o) / v, (hk - o) / v);
            a = a.max(t0.min(t1));
            b = b.min(t0.max(t1));
        }
        (a <= b).then_some((a, b))
    };
    // Edges of the incident cell clipped by the reference cell. Whole vertices come out as the
    // ends of unclipped edges.
    for a in 0..3 {
        let (e1, e2) = (ie[(a + 1) % 3], ie[(a + 2) % 3]);
        for s in 0..4 {
            let o = inf + ir.c[e1] * (ih[e1] * if s & 1 == 0 { 1.0 } else { -1.0 }) + ir.c[e2] * (ih[e2] * if s & 2 == 0 { 1.0 } else { -1.0 });
            let u = ir.c[ie[a]];
            if let Some((t0, t1)) = slab(o, u, ih[ie[a]], rc, &re, &rh, rr) { for t in [t0, t1] { let p = o + u * t; add(p, (p - rf).dot(nr)) } }
        }
    }
    // Edges of the reference cell, dropped along the normal onto the incident cell.
    let cosn = ni.dot(nr);
    for a in 0..3 {
        let (e1, e2) = (re[(a + 1) % 3], re[(a + 2) % 3]);
        for s in 0..4 {
            let o = rf + rr.c[e1] * (rh[e1] * if s & 1 == 0 { 1.0 } else { -1.0 }) + rr.c[e2] * (rh[e2] * if s & 2 == 0 { 1.0 } else { -1.0 });
            let u = rr.c[re[a]];
            let drop = |p: V4| p + nr * (ni.dot(inf - p) / cosn);
            let (p0, u2) = (drop(o), drop(o + u) - drop(o));
            if let Some((t0, t1)) = slab(p0, u2, rh[re[a]], ic, &ie, &ih, ir) { for t in [t0, t1] { let p = p0 + u2 * t; add(p, (p - rf).dot(nr)) } }
        }
    }
    if np == 0 { return }
    // Keep a well-spread handful: the deepest point, then repeatedly the one farthest from those kept.
    let dist = |a: V4, b: V4| { let mut d = a - b; if flat { d.w = 0.0 } d.len2() };
    let mut keep = [0usize; 8];
    let mut nk = 1;
    for k in 1..np { if pts[k].1 < pts[keep[0]].1 - 1e-9 { keep[0] = k } }
    let min = 1e-4 * rh.len().min(ih.len()).min(1.0);
    while nk < if flat { 4 } else { 8 } {
        let (mut bk, mut bd) = (0, 0.0);
        for k in 0..np {
            let q = keep[..nk].iter().map(|x| dist(pts[*x].0, pts[k].0)).fold(f64::MAX, f64::min);
            if q > bd * (1.0 + 1e-9) + 1e-15 { bd = q; bk = k }
        }
        if bd < min * min { break }
        keep[nk] = bk;
        nk += 1;
    }
    let n = if refa { nr * -1.0 } else { nr };
    for k in &keep[..nk] { let (p, s) = pts[*k]; out.push(Cp { p, n, sep: s }) }
}
fn aligned(a: &M4, b: &M4) -> bool { (0..4).all(|i| (0..4).any(|j| a.c[i].dot(b.c[j]).abs() > 1.0 - 1e-9)) }

// ---- questions the game asks ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What { Solid(u16), Body(u16) }
#[derive(Clone, Copy, Debug)]
pub struct Hit { pub what: What, pub space: SpaceId, pub point: V4, pub normal: V4, /** Distance travelled, in units of the starting space. */ pub dist: f64, /** Map from the starting space to the space of the hit. */ pub map: Sim4, pub gates: u32 }

fn ray_box(o: V4, d: V4, c: V4, h: V4, r: &M4) -> Option<(f64, V4)> {
    let (l, v) = (r.tmul_v(o - c), r.tmul_v(d));
    let (mut t0, mut t1, mut n) = (f64::MIN, f64::MAX, V4::ZERO);
    for k in 0..4 {
        if v[k].abs() < 1e-14 { if l[k].abs() > h[k] { return None } continue }
        let s = if v[k] > 0.0 { -1.0 } else { 1.0 };
        let (a, b) = ((s * h[k] - l[k]) / v[k], (-s * h[k] - l[k]) / v[k]);
        if a > t0 { t0 = a; n = r.c[k] * s }
        t1 = t1.min(b);
    }
    (t0 <= t1 && t0 > 0.0).then_some((t0, n))
}
pub mod acoustics;
pub mod ruler;

struct RayPart {
    cross: Option<inf_spacetime::Crossing>,
    lim: f64,
    hit: Option<(f64, V4, What)>,
}

/// One straight piece. Instruments and physics see the same door, solid,
/// body or aperture, including the priority of an exact contact on a seam.
fn until_boundary(ar: &Arena, bodies: &[Rigid], space: SpaceId, o: V4, d: V4, left: f64, skip: Option<u16>) -> RayPart {
    let cross = ar.net.first_crossing(space, o, o + d * left);
    let lim = cross.as_ref().map_or(left, |c| c.t * left);
    let mut hit: Option<(f64, V4, What)> = None;
    let mut take = |r: Option<(f64, V4)>, w: What| if let Some((t, n)) = r && t <= lim && hit.is_none_or(|h| t < h.0) { hit = Some((t, n, w)) };
    for (i, s) in ar.solids.iter().enumerate() { if s.on && s.space == space { take(ray_box(o, d, s.center, s.half, &s.rot), What::Solid(i as u16)) } }
    for b in bodies {
        if b.space != space || Some(b.id) == skip { continue }
        take(match b.shape {
            Shape::Box(h) => ray_box(o, d, b.pos, h, &b.rot.mat()),
            Shape::Ball(r) => { let q = b.pos - o; let t = q.dot(d); let e = r * r - (q.len2() - t * t); (e >= 0.0 && t - e.sqrt() > 0.0).then(|| { let t = t - e.sqrt(); (t, (o + d * t - b.pos).norm()) }) }
        }, What::Body(b.id));
    }
    RayPart { cross, lim, hit }
}

/// Follows a ray through solids, bodies and gates, for up to `max` metres.
pub fn raycast(ar: &Arena, bodies: &[Rigid], space: SpaceId, o: V4, dir: V4, max: f64, skip: Option<u16>) -> Option<Hit> { trace(ar, bodies, space, o, dir, max, skip, |_, _, _| {}) }
/// The same, reporting every straight piece of the path.
pub fn trace(ar: &Arena, bodies: &[Rigid], mut space: SpaceId, mut o: V4, dir: V4, max: f64, skip: Option<u16>, mut leg: impl FnMut(SpaceId, V4, V4)) -> Option<Hit> {
    let (mut d, mut left, mut map, mut gone, mut gates) = (dir.norm(), max, Sim4::ID, 0.0, 0);
    loop {
        let RayPart { cross, lim, hit } = until_boundary(ar, bodies, space, o, d, left, skip);
        leg(space, o, o + d * hit.map_or(lim, |h| h.0));
        if let Some((t, normal, what)) = hit { return Some(Hit { what, space, point: o + d * t, normal, dist: gone + t / map.s, map, gates }) }
        let c = cross?;
        gates += 1;
        if gates > 12 { return None }
        gone += lim / map.s;
        o = c.map.point(o + d * lim);
        d = c.map.dir(d);
        o += d * 1e-7;
        left = (left - lim) * c.map.s;
        map = c.map.then_after(&map);
        space = c.space;
    }
}
/// Pushes a ball out of everything it overlaps. Calls `f` with each contact.
pub fn resolve_ball(ar: &Arena, bodies: &[Rigid], space: SpaceId, c: &mut V4, r: f64, skip: Option<u16>, mut f: impl FnMut(What, V4, V4, V4)) {
    for _ in 0..5 {
        let mut worst: Option<(Cp, What, V4)> = None;
        let mut see = |cp: Option<Cp>, w: What, v: V4| if let Some(cp) = cp && worst.is_none_or(|x| cp.sep < x.0.sep) { worst = Some((cp, w, v)) };
        for (i, s) in ar.solids.iter().enumerate() {
            if !s.on || s.space != space { continue }
            let l = s.rot.tmul_v(*c - s.center);
            if (0..4).any(|k| l[k].abs() > s.half[k] + r) { continue }
            see(ball_box(*c, r, s.center, s.half, &s.rot, -1e-7), What::Solid(i as u16), s.vel);
        }
        for b in bodies {
            if b.space != space || Some(b.id) == skip || (b.pos - *c).len() > r + b.shape.bound() { continue }
            let cp = match b.shape { Shape::Box(h) => ball_box(*c, r, b.pos, h, &b.rot.mat(), -1e-7), Shape::Ball(q) => { let d = *c - b.pos; let l = d.len(); (l < r + q - 1e-7).then(|| Cp { p: b.pos + d * (q / l.max(1e-9)), n: d / l.max(1e-9), sep: l - r - q }) } };
            see(cp, What::Body(b.id), b.vel);
        }
        let Some((cp, w, v)) = worst else { return };
        let mut n = cp.n;
        // A being locked in w is never pushed out of its world.
        if !ar.four { n.w = 0.0; n = n.norm() }
        *c += n * -cp.sep;
        f(w, cp.p, n, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::{Quat, Rng, V3, v3};
    use inf_spacetime::Gate;

    fn floor(four: bool) -> Arena {
        Arena { solids: vec![Solid::new(0, v4(0.0, -1.0, 0.0, 0.0), v4(50.0, 1.0, 50.0, 50.0))], net: GateNet::default(), gravity: vec![v4(0.0, -9.81, 0.0, 0.0); 4], four, air: 0.0, spin: 0.15, grip: 1.0 }
    }
    fn cube(id: u16, p: V4) -> Rigid { Rigid::new(id, 0, p, Shape::Box(V4::splat(0.5)), 10.0) }
    fn run(b: &mut [Rigid], a: &Arena, secs: f64) { for _ in 0..(secs * 60.0) as usize { step(b, a, 1.0 / 60.0, 6); } }

    #[test] fn free_fall_and_spin_are_exact_enough() {
        let mut a = floor(true);
        a.solids.clear();
        let mut b = [cube(0, V4::ZERO)];
        b[0].ang = Biv4 { xw: 1.0, yz: 0.5, ..Biv4::ZERO };
        let e = b[0].ang;
        run(&mut b, &a, 1.0);
        assert!((b[0].vel.y + 9.81).abs() < 1e-9 && (b[0].pos.y + 4.905).abs() < 0.02);
        assert!((b[0].ang.xw / e.xw - 0.86).abs() < 0.02, "a tesseract turns evenly in every plane: {:?}", b[0].ang);
    }
    #[test] fn crates_come_to_rest_and_sleep_in_three_and_four_dimensions() {
        for four in [false, true] {
            let a = floor(four);
            let mut b = [cube(0, v4(0.0, 1.5, 0.0, 0.0))];
            b[0].rot = Rot4::exp(Biv4 { xy: 0.4, yz: 0.3, yw: if four { 0.35 } else { 0.0 }, ..Biv4::ZERO });
            run(&mut b, &a, 5.0);
            assert!(b[0].asleep(), "four={four}: {:?}", b[0]);
            assert!((b[0].pos.y - 0.5).abs() < 0.01, "four={four}: resting at {}", b[0].pos.y);
            let up = b[0].rot.mat().tmul_v(V4::Y);
            assert!((0..4).any(|k| up[k].abs() > 0.9999), "on a flat cell: {up:?}");
        }
    }
    #[test] fn a_stack_stands() {
        for four in [false, true] {
            let a = floor(four);
            let mut b: Vec<Rigid> = (0..5).map(|i| cube(i, v4(0.02 * (i % 2) as f64, 0.5 + 1.001 * i as f64, 0.0, 0.0))).collect();
            run(&mut b, &a, 5.0);
            for (i, x) in b.iter().enumerate() { assert!((x.pos.y - 0.5 - i as f64).abs() < 0.03 && x.pos.x.abs() < 0.1, "four={four} box {i}: {:?}", x.pos) }
        }
    }
    #[test] fn friction_holds_below_the_critical_slope_and_not_above() {
        for (deg, slides) in [(20.0, false), (40.0, true)] {
            let mut a = floor(false);
            let th = m::PI / 180.0 * deg;
            // Tilt gravity instead of the floor: tan 20° < 0.6 < tan 40°.
            a.gravity[0] = v4(9.81 * m::sin(th), -9.81 * m::cos(th), 0.0, 0.0);
            a.solids[0].friction = 0.6;
            let mut b = [cube(0, v4(0.0, 0.5, 0.0, 0.0))];
            run(&mut b, &a, 1.0);
            let want = 0.5 * 9.81 * (m::sin(th) - 0.6 * m::cos(th));
            if slides { assert!((b[0].pos.x / want - 1.0).abs() < 0.1, "{} {want}", b[0].pos.x) } else { assert!(b[0].pos.x.abs() < 0.01, "{}", b[0].pos.x) }
        }
    }
    #[test] fn momentum_is_conserved_when_bodies_collide_in_4d() {
        let mut a = floor(true);
        a.solids.clear();
        a.gravity = vec![V4::ZERO];
        a.spin = 0.0;
        let mut r = Rng::new(2);
        for _ in 0..20 {
            let mut b = [cube(0, V4::ZERO), cube(1, v4(2.0, 0.2, 0.1, 0.3))];
            for x in &mut b { x.rot = Rot4::exp(Biv4::from_arr(core::array::from_fn(|_| r.range(-2.0, 2.0)))); x.bounce = 0.4 }
            b[1].mass = 4.0;
            b[0].vel = v4(3.0, 0.0, 0.0, 0.2);
            let p = |b: &[Rigid; 2]| b[0].vel * b[0].mass + b[1].vel * b[1].mass;
            let l = |b: &[Rigid; 2]| {
                let mut s = Biv4::ZERO;
                for x in b { let mo = x.shape.moments(); let w = x.ang.rotate(&x.rot.mat().t()).arr(); let mut o = [0.0; 6]; for (k, (i, j)) in PLANES.iter().enumerate() { o[k] = (mo[*i] + mo[*j]) * w[k] * x.mass } s += Biv4::from_arr(o).rotate(&x.rot.mat()) + x.pos.wedge(x.vel) * x.mass }
                s
            };
            let (p0, l0) = (p(&b), l(&b));
            let ke0: f64 = b.iter().map(|x| x.kinetic()).sum();
            let mut hit = false;
            for _ in 0..160 { hit |= !step(&mut b, &a, 1.0 / 240.0, 6).is_empty() }
            assert!(hit);
            assert!((p(&b) - p0).len() < 1e-9 * p0.len());
            assert!((l(&b) - l0).len() < 0.06 * l0.len().max(5.0), "{:?} {:?}", l(&b), l0);
            assert!(b.iter().map(|x| x.kinetic()).sum::<f64>() < ke0 * 1.001);
        }
    }
    #[test] fn boxes_never_sink_into_each_other() {
        let mut r = Rng::new(5);
        let a = floor(true);
        let mut b: Vec<Rigid> = (0..14).map(|i| { let mut c = cube(i, v4(r.range(-1.0, 1.0), 1.0 + 1.3 * i as f64, r.range(-1.0, 1.0), r.range(-0.6, 0.6))); c.rot = Rot4::exp(Biv4::from_arr(core::array::from_fn(|_| r.range(-1.0, 1.0)))); c }).collect();
        run(&mut b, &a, 10.0);
        for x in &b {
            assert!(x.pos.is_finite() && x.pos.y > 0.45, "{:?}", x.pos);
            assert!(x.vel.len() < 0.6, "still moving at {}", x.vel.len());
        }
    }
    #[test] fn a_wall_in_our_slice_can_be_passed_along_w() {
        // The wall fills w ∈ (−1, 1). At w = 0 the ball is stopped; at w = 2 it is not.
        let mut a = floor(true);
        a.gravity = vec![V4::ZERO];
        a.solids = vec![Solid::new(0, v4(3.0, 0.0, 0.0, 0.0), v4(0.2, 5.0, 5.0, 1.0))];
        for (w, passes) in [(0.0, false), (2.0, true)] {
            let mut b = [Rigid::new(0, 0, v4(0.0, 0.0, 0.0, w), Shape::Ball(0.4), 1.0)];
            b[0].vel = v4(4.0, 0.0, 0.0, 0.0);
            run(&mut b, &a, 2.0);
            assert_eq!(b[0].pos.x > 4.0, passes, "w={w}: {:?}", b[0].pos);
        }
    }
    #[test] fn a_crate_rests_half_way_through_a_gate() {
        // Gate in a wall of space 0 leading to space 1, whose floor is at the same height: a
        // crate standing in the doorway is supported on both sides and does not notice.
        let mut a = floor(false);
        a.solids = vec![Solid::new(0, v4(0.0, -1.0, 5.0, 0.0), v4(5.0, 1.0, 5.0, 50.0)), Solid::new(1, v4(100.0, -1.0, -5.0, 0.0), v4(5.0, 1.0, 5.0, 50.0))];
        a.net.gates.push(Gate::upright(0, v4(0.0, 1.0, 0.0, 0.0), V4::Z, v3(1.0, 1.0, 50.0)));
        a.net.gates.push(Gate::upright(1, v4(100.0, 1.0, 0.0, 0.0), V4::Z * -1.0, v3(1.0, 1.0, 50.0)));
        a.net.connect(0, 1);
        let mut b = [cube(0, v4(0.0, 0.5, 0.1, 0.0))];
        run(&mut b, &a, 3.0);
        assert!((b[0].pos.y - 0.5).abs() < 0.01 && b[0].rot.mat().c[1].y > 0.999, "{:?}", b[0]);
        // Without the far floor it would tip over the edge: check that the test can fail.
        a.solids[1].on = false;
        let mut c = [cube(0, v4(0.0, 0.5, -0.05 + 0.1 - 0.06, 0.0))];
        c[0].pos.z = 0.02;
        c[0].vel = V4::Z * -0.3;
        run(&mut c, &a, 1.0);
        assert!(c[0].rot.mat().c[1].y < 0.99 || c[0].pos.y < 0.4, "{:?}", c[0]);
    }
    #[test] fn bodies_on_both_sides_of_a_gate_push_each_other() {
        let mut a = floor(false);
        a.solids.clear();
        a.gravity = vec![V4::ZERO; 2];
        a.net.gates.push(Gate::upright(0, V4::ZERO, V4::Z, v3(2.0, 2.0, 50.0)));
        a.net.gates.push(Gate::upright(1, v4(100.0, 0.0, 0.0, 0.0), V4::X, v3(2.0, 2.0, 50.0)));
        a.net.connect(0, 1);
        let mut b = [cube(0, v4(0.0, 0.0, 0.55, 0.0)), { let mut c = cube(1, v4(100.6, 0.0, 0.0, 0.0)); c.space = 1; c }];
        b[0].vel = V4::Z * -2.0;
        for _ in 0..12 { step(&mut b, &a, 1.0 / 60.0, 6); }
        assert!(b[1].vel.x > 0.8, "pushed out along its own x: {:?}", b[1].vel);
        assert!((-b[0].vel.z + b[1].vel.x - 2.0).abs() < 1e-6, "momentum along the seam");
    }
    #[test] fn rays_go_through_gates_and_report_where() {
        let mut a = floor(false);
        a.solids = vec![Solid::new(1, v4(110.0, 0.0, 0.0, 0.0), v4(1.0, 5.0, 5.0, 5.0))];
        a.net.gates.push(Gate::upright(0, v4(0.0, 0.0, -3.0, 0.0), V4::Z, v3(1.0, 1.0, 9.0)));
        a.net.gates.push(Gate::upright(1, v4(100.0, 0.0, 0.0, 0.0), V4::X, v3(1.0, 1.0, 9.0)));
        a.net.connect(0, 1);
        let h = raycast(&a, &[], 0, V4::ZERO, V4::Z * -1.0, 50.0, None).unwrap();
        assert_eq!((h.what, h.space, h.gates), (What::Solid(0), 1, 1));
        assert!((h.dist - 12.0).abs() < 1e-5 && (h.point - v4(109.0, 0.0, 0.0, 0.0)).len() < 1e-5);
        assert!(raycast(&a, &[], 0, v4(2.0, 0.0, 0.0, 0.0), V4::Z * -1.0, 50.0, None).is_none());
    }
    #[test] fn balls_are_pushed_out_of_corners() {
        let mut a = floor(false);
        a.solids.push(Solid::new(0, v4(-3.0, 0.0, 0.0, 0.0), v4(1.0, 5.0, 5.0, 5.0)));
        let mut c = v4(-1.8, 0.1, 0.0, 0.0);
        resolve_ball(&a, &[], 0, &mut c, 0.4, None, |_, _, _, _| {});
        assert!(c.x > -1.6 - 1e-6 && c.y > 0.4 - 1e-6 && c.w == 0.0, "{c:?}");
    }
    #[test] fn scaling_gates_change_size_and_mass() {
        let mut b = cube(0, V4::ZERO);
        b.vel = V4::X;
        b.map(&Sim4 { s: 0.5, r: Rot4::from_quat(Quat::axis_angle(V3::Y, 0.5 * m::PI)).mat(), t: V4::Y }, 3);
        assert_eq!(b.shape, Shape::Box(V4::splat(0.25)));
        assert!((b.mass - 1.25).abs() < 1e-12 && (b.vel - V4::Z * -0.5).len() < 1e-12 && b.space == 3);
    }
}
