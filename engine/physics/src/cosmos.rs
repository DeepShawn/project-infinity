//! The universe as an N-body system, in units of astronomical units, years and solar masses.
//!
//! Integration is kick–drift–kick leapfrog, which conserves energy over long times instead of
//! slowly leaking it. Each tick is divided so that the tightest pair is resolved. Up to
//! [`DIRECT`] bodies attract each other pairwise; beyond that a Barnes–Hut tree approximates
//! distant groups. The tree is a binary tree over Morton order rather than an octree, so the same
//! code works in two, three and four dimensions.

use crate::{force::Force, orbit};
use inf_core::{Codec, DecodeError, Reader, Rng, StateHasher, V4, Writer, codec_enum, codec_struct, jobs::Jobs, m, v4};
use inf_spacetime::World;

/// Newton's constant in AU³ / (M☉ yr²).
pub const G0: f64 = 4.0 * m::PI * m::PI;
/// The speed of light in AU / yr.
pub const C0: f64 = 63_241.077;
/// Largest number of bodies handled pair by pair.
pub const DIRECT: usize = 192;
const THETA: f64 = 0.42;
/// Fraction of the shortest dynamical time covered by one sub-step.
const ETA: f64 = 0.06;
/// Up to this many bodies move with great care (see [`Cosmos::advance`]). In larger crowds chance
/// encounters matter more than the last digits.
const FEW: usize = 64;
/// Fourth order, symplectic, six forces a step: S. Blanes and P. C. Moan, "Practical symplectic
/// partitioned Runge–Kutta and Runge–Kutta–Nyström methods" (2002). For the same number of forces
/// it is hundreds of times more exact than a leapfrog.
const KICK: [f64; 7] = { let (a, b, c) = (0.082_984_406_417_405_2, 0.396_309_801_498_368, -0.039_056_304_922_348_6); [a, b, c, 1.0 - 2.0 * (a + b + c), c, b, a] };
const MOVE: [f64; 6] = { let (a, b) = (0.245_298_957_184_271, 0.604_872_665_711_08); let c = 0.5 - (a + b); [a, b, c, c, b, a] };
/// The numbers of steps to choose from. Few of them, so that it seldom changes.
fn rung(n: u32, most: u32) -> u32 { [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128].into_iter().find(|r| *r >= n).unwrap_or(most).min(most) }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyKind { Fragment, Rock, Ocean, Ice, Gas, Star, Neutron, Hole, Core }
impl BodyKind {
    pub const ALL: &'static [BodyKind] = &[BodyKind::Fragment, BodyKind::Rock, BodyKind::Ocean, BodyKind::Ice, BodyKind::Gas, BodyKind::Star, BodyKind::Neutron, BodyKind::Hole, BodyKind::Core];
}
codec_enum!(BodyKind);

/// What happens when bodies touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collide { Natural, Merge, Bounce, Pass }
impl Collide { pub const ALL: &'static [Collide] = &[Collide::Natural, Collide::Merge, Collide::Bounce, Collide::Pass]; }
codec_enum!(Collide);

/// The shape of space: endless, or closed on itself with the given edge length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape { Open, Torus(f64) }
impl Codec for Shape {
    fn enc(&self, w: &mut Writer) { match self { Shape::Open => w.f64(0.0), Shape::Torus(l) => w.f64(*l) } }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> { let l = r.finite()?; Ok(if l > 0.0 { Shape::Torus(l) } else { Shape::Open }) }
}
impl Shape {
    /// The shortest way from the origin to `d`, going round the universe if that is nearer.
    #[inline] pub fn nearest(&self, d: V4) -> V4 {
        let Shape::Torus(l) = *self else { return d };
        let f = |x: f64| x - l * (x / l).round();
        v4(f(d.x), f(d.y), f(d.z), f(d.w))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Laws {
    /// Multiples of our universe's G and c.
    pub g: f64,
    pub c: f64,
    pub force: Force,
    /// Dimensions that matter can move in: 2, 3 or 4.
    pub dim: u8,
    pub collide: Collide,
    pub shape: Shape,
    pub drag: f64,
    /// Hubble-like stretching of space, per year.
    pub expansion: f64,
    pub softening: f64,
    /// First post-Newtonian correction and the energy carried away by gravitational waves.
    pub relativity: bool,
    /// A pull that is the same everywhere, as if all of space were falling.
    pub pull: V4,
}
codec_struct!(Laws { g, c, force, dim, collide, shape, drag, expansion, softening, relativity, pull });
impl Default for Laws {
    /// In the palm-sized universe light is a hundred times slower than in ours, so that black
    /// holes of modest mass are large enough to see.
    fn default() -> Self { Laws { g: 1.0, c: 0.01, force: Force::default(), dim: 3, collide: Collide::Natural, shape: Shape::Open, drag: 0.0, expansion: 0.0, softening: 1e-4, relativity: true, pull: V4::ZERO } }
}
impl Laws {
    #[inline] pub fn big_g(&self) -> f64 { G0 * self.g }
    #[inline] pub fn light(&self) -> f64 { C0 * self.c }
    pub fn schwarzschild(&self, mass: f64) -> f64 { let c = self.light(); 2.0 * self.big_g() * mass / (c * c) }
}

/// Dark matter around a galaxy's core: a flat rotation curve out to `rt`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halo { pub v2: f64, pub rc2: f64, pub rt: f64 }
codec_struct!(Halo { v2, rc2, rt });
impl Halo {
    /// Pull per unit distance at squared distance `r2`.
    #[inline] pub fn k(&self, r2: f64) -> f64 {
        let rt2 = self.rt * self.rt;
        if r2 < rt2 { self.v2 / (r2 + self.rc2) } else { self.v2 * rt2 * self.rt / ((rt2 + self.rc2) * r2 * r2.sqrt()) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    pub id: u32,
    pub kind: BodyKind,
    pub pos: V4,
    pub vel: V4,
    pub mass: f64,
    pub radius: f64,
    /// Surface temperature in kelvin.
    pub temp: f64,
    /// Rotation in radians per year, and a number that decides the look of the surface.
    pub spin: f64,
    pub look: u32,
    pub halo: Option<Halo>,
}
codec_struct!(Body { id, kind, pos, vel, mass, radius, temp, spin, look, halo });

/// Radius of a body of this kind and mass, in AU, before any enlargement.
pub fn natural_radius(kind: BodyKind, mass: f64) -> f64 {
    match kind {
        BodyKind::Fragment | BodyKind::Rock | BodyKind::Ocean => 4.26e-5 * m::pow(mass / 3.0e-6, 0.29),
        BodyKind::Ice => 5.2e-5 * m::pow(mass / 3.0e-6, 0.3),
        BodyKind::Gas => 4.67e-4 * m::pow(mass / 9.5e-4, 0.1),
        BodyKind::Star => 4.65e-3 * m::pow(mass, if mass < 1.0 { 0.85 } else { 0.6 }),
        BodyKind::Neutron => 8.0e-8,
        BodyKind::Hole | BodyKind::Core => 0.0,
    }
}
pub fn star_temperature(mass: f64) -> f64 { (5772.0 * m::pow(mass.max(0.05), 0.54)).clamp(2400.0, 42_000.0) }
/// In solar luminosities.
pub fn star_luminosity(mass: f64) -> f64 { if mass < 0.43 { 0.23 * m::pow(mass, 2.3) } else if mass < 2.0 { m::pow(mass, 4.0) } else { 1.4 * m::pow(mass, 3.5) } }

impl Body {
    /// `scale` enlarges bodies so that they can be seen (and hit) from orbit.
    pub fn new(kind: BodyKind, mass: f64, scale: f64) -> Body {
        let temp = match kind { BodyKind::Star => star_temperature(mass), BodyKind::Neutron => 6e5, BodyKind::Hole | BodyKind::Core => 0.0, _ => 250.0 };
        Body { id: 0, kind, pos: V4::ZERO, vel: V4::ZERO, mass, radius: natural_radius(kind, mass) * scale, temp, spin: 0.0, look: 0, halo: None }
    }
    pub fn at(mut self, pos: V4, vel: V4) -> Body { self.pos = pos; self.vel = vel; self }
}

/// Things that happened during the last tick, for sound, light and vibration.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// `of` are the two that met; the second may be gone, or both (0 stands for nobody).
    Impact { pos: V4, energy: f64, vapour: bool, of: [u32; 2] },
    Bounce { pos: V4, energy: f64, of: [u32; 2] },
    Absorb { pos: V4, by: u32, mass: f64, what: u32 },
    HolesMerge { pos: V4, mass: f64, of: [u32; 2] },
    Ignite { id: u32 },
    Collapse { id: u32 },
    TidalBreak { pos: V4, by: u32 },
}

/// Massless particles: rings, gas, the billions of stars in a galaxy's disc.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dust {
    pub x: Vec<f32>, pub y: Vec<f32>, pub z: Vec<f32>, pub w: Vec<f32>,
    pub u: Vec<f32>, pub v: Vec<f32>, pub s: Vec<f32>, pub q: Vec<f32>,
    /// Colour class and brightness, chosen by whoever created the particle.
    pub tint: Vec<u32>,
}
impl Dust {
    pub fn len(&self) -> usize { self.x.len() }
    pub fn is_empty(&self) -> bool { self.x.is_empty() }
    pub fn push(&mut self, p: V4, v: V4, tint: u32) {
        self.x.push(p.x as f32); self.y.push(p.y as f32); self.z.push(p.z as f32); self.w.push(p.w as f32);
        self.u.push(v.x as f32); self.v.push(v.y as f32); self.s.push(v.z as f32); self.q.push(v.w as f32);
        self.tint.push(tint);
    }
    pub fn swap_remove(&mut self, i: usize) {
        for a in [&mut self.x, &mut self.y, &mut self.z, &mut self.w, &mut self.u, &mut self.v, &mut self.s, &mut self.q] { a.swap_remove(i); }
        self.tint.swap_remove(i);
    }
    pub fn clear(&mut self) { *self = Dust::default() }
}
impl Codec for Dust {
    fn enc(&self, w: &mut Writer) {
        w.uint(self.len() as u64);
        for a in [&self.x, &self.y, &self.z, &self.w, &self.u, &self.v, &self.s, &self.q] { for f in a { w.f32(*f) } }
        for t in &self.tint { w.u32le(*t) }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        let n = r.len(36)?;
        let mut f = || -> Result<Vec<f32>, DecodeError> { (0..n).map(|_| r.f32()).collect() };
        let (x, y, z, w, u, v, s, q) = (f()?, f()?, f()?, f()?, f()?, f()?, f()?, f()?);
        let tint = (0..n).map(|_| r.u32le()).collect::<Result<_, _>>()?;
        Ok(Dust { x, y, z, w, u, v, s, q, tint })
    }
}

/// Something the player did to the universe. Commands are logged, so rewinding replays them.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Add(Body),
    Remove(u32),
    Launch { id: u32, vel: V4 },
    Move { id: u32, pos: V4 },
    Laws(Laws),
    /// A ring of particles on circular orbits around a body.
    Ring { id: u32, inner: f64, outer: f64, count: u32, tint: u32, seed: u64, tilt: f64 },
    /// Blow a body apart.
    Burst(u32),
    Clear,
    /// Space itself is pulled wider or narrower around a place. Speeds stay what they are.
    Stretch { about: V4, by: f64 },
    /// A ball of gas and dust, turning around `spin` once in 2π/|spin| years.
    Cloud { pos: V4, vel: V4, radius: f64, spin: V4, count: u32, tint: u32, seed: u64 },
    /// A heart in a halo of dark matter, with a disc of stars around `axis`.
    Galaxy { pos: V4, vel: V4, mass: f64, radius: f64, axis: V4, count: u32, tint: u32, seed: u64 },
    /// Several things at one moment.
    Many(Vec<Body>),
}
impl Codec for Cmd {
    fn enc(&self, w: &mut Writer) {
        match self {
            Cmd::Add(b) => { w.u8(0); b.enc(w) }
            Cmd::Remove(i) => { w.u8(1); i.enc(w) }
            Cmd::Launch { id, vel } => { w.u8(2); id.enc(w); vel.enc(w) }
            Cmd::Move { id, pos } => { w.u8(3); id.enc(w); pos.enc(w) }
            Cmd::Laws(l) => { w.u8(4); l.enc(w) }
            Cmd::Ring { id, inner, outer, count, tint, seed, tilt } => { w.u8(5); id.enc(w); inner.enc(w); outer.enc(w); count.enc(w); tint.enc(w); seed.enc(w); tilt.enc(w) }
            Cmd::Burst(i) => { w.u8(6); i.enc(w) }
            Cmd::Clear => w.u8(7),
            Cmd::Stretch { about, by } => { w.u8(8); about.enc(w); by.enc(w) }
            Cmd::Cloud { pos, vel, radius, spin, count, tint, seed } => { w.u8(9); pos.enc(w); vel.enc(w); radius.enc(w); spin.enc(w); count.enc(w); tint.enc(w); seed.enc(w) }
            Cmd::Galaxy { pos, vel, mass, radius, axis, count, tint, seed } => { w.u8(10); pos.enc(w); vel.enc(w); mass.enc(w); radius.enc(w); axis.enc(w); count.enc(w); tint.enc(w); seed.enc(w) }
            Cmd::Many(b) => { w.u8(11); b.enc(w) }
        }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        Ok(match r.u8()? {
            0 => Cmd::Add(Codec::dec(r)?),
            1 => Cmd::Remove(Codec::dec(r)?),
            2 => Cmd::Launch { id: Codec::dec(r)?, vel: Codec::dec(r)? },
            3 => Cmd::Move { id: Codec::dec(r)?, pos: Codec::dec(r)? },
            4 => Cmd::Laws(Codec::dec(r)?),
            5 => Cmd::Ring { id: Codec::dec(r)?, inner: r.finite()?, outer: r.finite()?, count: Codec::dec(r)?, tint: Codec::dec(r)?, seed: Codec::dec(r)?, tilt: r.finite()? },
            6 => Cmd::Burst(Codec::dec(r)?),
            7 => Cmd::Clear,
            8 => Cmd::Stretch { about: Codec::dec(r)?, by: r.finite()? },
            9 => Cmd::Cloud { pos: Codec::dec(r)?, vel: Codec::dec(r)?, radius: r.finite()?, spin: Codec::dec(r)?, count: Codec::dec(r)?, tint: Codec::dec(r)?, seed: Codec::dec(r)? },
            10 => Cmd::Galaxy { pos: Codec::dec(r)?, vel: Codec::dec(r)?, mass: r.finite()?, radius: r.finite()?, axis: Codec::dec(r)?, count: Codec::dec(r)?, tint: Codec::dec(r)?, seed: Codec::dec(r)? },
            11 => Cmd::Many(Codec::dec(r)?),
            _ => return Err(DecodeError::BadValue("指令")),
        })
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input { /// Simulated years that pass during this tick.
    pub dt: f64, pub cmds: Vec<Cmd> }
codec_struct!(Input { dt, cmds });

struct Node { com: V4, mass: f64, half: f64, reach: f64, lo: u32, hi: u32, right: u32 }

#[derive(Clone, Debug)]
pub struct Cosmos {
    pub laws: Laws,
    pub bodies: Vec<Body>,
    pub dust: Dust,
    pub years: f64,
    pub next_id: u32,
    pub rng: Rng,
    /// Enlargement of radii used by things created during collisions.
    pub scale: f64,
    pub max_bodies: usize,
    /// How finely a tick may be divided; higher tiers allow more.
    pub max_sub: u32,
    /// Slowly fading maximum of the squared orbital frequency. Choosing the step from this
    /// instead of the momentary value keeps it constant around an orbit; a step that follows the
    /// planet in and out is not symmetric in time, and energy would creep away.
    pub pace: f64,
    /// Particles that a great impact throws up, and how many there may be in all.
    pub spray: u32,
    pub most_dust: u32,
    // Derived or transient, not part of the state:
    pub events: Vec<Event>,
    acc: Vec<V4>,
    stale: bool,
    pub substeps: u32,
}

impl Cosmos {
    pub fn new(seed: u64) -> Cosmos {
        Cosmos { laws: Laws::default(), bodies: Vec::new(), dust: Dust::default(), years: 0.0, next_id: 1, rng: Rng::new(seed), scale: 1.0, max_bodies: 600, max_sub: 64, pace: 0.0, spray: 260, most_dust: 60_000, events: Vec::new(), acc: Vec::new(), stale: true, substeps: 1 }
    }
    pub fn add(&mut self, mut b: Body) -> u32 {
        b.id = self.next_id;
        self.next_id += 1;
        if self.laws.dim < 4 { b.pos.w = 0.0; b.vel.w = 0.0 }
        if self.laws.dim < 3 { b.pos.y = 0.0; b.vel.y = 0.0 }
        if b.kind == BodyKind::Hole { b.radius = self.laws.schwarzschild(b.mass) }
        self.bodies.push(b);
        self.stale = true;
        self.next_id - 1
    }
    pub fn get(&self, id: u32) -> Option<&Body> { self.bodies.iter().find(|b| b.id == id) }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Body> { self.stale = true; self.bodies.iter_mut().find(|b| b.id == id) }
    /// The pull felt at `p`, leaving out body `skip`.
    pub fn field(&self, p: V4, skip: Option<u32>) -> V4 {
        let (g, e2) = (self.laws.big_g(), self.laws.softening * self.laws.softening);
        let mut a = V4::ZERO;
        for b in &self.bodies {
            if Some(b.id) == skip { continue }
            let d = self.laws.shape.nearest(b.pos - p);
            let r2 = d.len2();
            a += d * (g * b.mass * self.laws.force.k(r2 + e2) + b.halo.map_or(0.0, |h| h.k(r2)));
        }
        a
    }
    /// The accelerations of all bodies as the simulation reckons them: pair by pair when they are
    /// few, with a tree when they are many.
    pub fn pulls(&mut self) -> Vec<V4> { self.accelerate(None, &mut Vec::new()); self.stale = true; self.acc.clone() }
    /// The longest step that `n` divisions can follow accurately.
    pub fn reach(&self, n: u32) -> f64 { n as f64 * ETA / self.pace.sqrt().max(1e-12) }
    /// The body whose pull at `p` is strongest.
    pub fn dominant(&self, p: V4, skip: Option<u32>) -> Option<&Body> {
        let e2 = self.laws.softening * self.laws.softening;
        let f = |b: &Body| { let r2 = self.laws.shape.nearest(b.pos - p).len2(); b.mass * self.laws.force.k(r2 + e2) * r2.sqrt() };
        self.bodies.iter().filter(|b| Some(b.id) != skip).max_by(|a, b| f(a).total_cmp(&f(b)))
    }
    /// Velocity for a circular orbit at `p` around whatever dominates there. A heavy newcomer pulls
    /// back, so that the two go round each other faster.
    pub fn circular(&self, p: V4, mass: f64) -> V4 {
        let Some(b) = self.dominant(p, None) else { return V4::ZERO };
        let d = p - b.pos;
        let r = d.len();
        let g = self.laws.big_g() * b.mass * self.laws.force.k(r * r) * r + b.halo.map_or(0.0, |h| h.k(r * r) * r);
        b.vel + orbit::prograde(d) * orbit::circular_speed(r, g * (1.0 + mass / b.mass))
    }

    // ---- forces ---------------------------------------------------------------------------

    fn accelerate(&mut self, jobs: Option<&Jobs>, touch: &mut Vec<(u32, u32)>) -> f64 {
        let force = std::mem::take(&mut self.laws.force);
        let w = match &force {
            Force::Power(p) if *p == 2.0 => self.accelerate_with(|r2| 1.0 / (r2 * r2.sqrt()), jobs, touch),
            Force::Power(p) if *p == 3.0 => self.accelerate_with(|r2| 1.0 / (r2 * r2), jobs, touch),
            f => self.accelerate_with(|r2| f.k(r2), jobs, touch),
        };
        self.laws.force = force;
        w
    }
    /// Fills `acc`, records touching pairs, and returns the largest squared orbital frequency of
    /// any pair, which sets the time step.
    fn accelerate_with(&mut self, k: impl Fn(f64) -> f64 + Sync, jobs: Option<&Jobs>, touch: &mut Vec<(u32, u32)>) -> f64 {
        let n = self.bodies.len();
        self.acc.clear();
        self.acc.resize(n, V4::ZERO);
        touch.clear();
        let g = self.laws.big_g();
        let e2 = self.laws.softening * self.laws.softening;
        let shape = self.laws.shape;
        let mut w2 = 0.0f64;
        if n <= DIRECT {
            for i in 0..n {
                let mut ai = V4::ZERO;
                for j in i + 1..n {
                    let (a, b) = (&self.bodies[i], &self.bodies[j]);
                    let d = shape.nearest(b.pos - a.pos);
                    let r2 = d.len2();
                    let kk = g * k(r2 + e2);
                    ai += d * (kk * b.mass);
                    self.acc[j] -= d * (kk * a.mass);
                    w2 = w2.max(kk * (a.mass + b.mass));
                    let rr = a.radius + b.radius;
                    if r2 < rr * rr { touch.push((i as u32, j as u32)) }
                }
                self.acc[i] += ai;
            }
        } else {
            let (order, nodes) = build_tree(&self.bodies);
            let bodies = &self.bodies;
            let found = std::sync::Mutex::new((Vec::new(), 0.0f64));
            let work = |start: usize, out: &mut [V4]| {
                let (mut near, mut wm) = (Vec::new(), 0.0f64);
                for (o, a) in out.iter_mut().enumerate() {
                    let i = start + o;
                    let bi = &bodies[i];
                    let mut acc = V4::ZERO;
                    let mut st = [0u32; 64];
                    let mut sp = 1;
                    while sp > 0 {
                        sp -= 1;
                        let nd = &nodes[st[sp] as usize];
                        let d = shape.nearest(nd.com - bi.pos);
                        let r2 = d.len2();
                        let open = nd.half / THETA + nd.reach + bi.radius;
                        if r2 > open * open {
                            let kk = g * k(r2 + e2);
                            acc += d * (kk * nd.mass);
                            wm = wm.max(kk * (nd.mass + bi.mass));
                        } else if nd.right == 0 {
                            for &j in &order[nd.lo as usize..nd.hi as usize] {
                                if j as usize == i { continue }
                                let b = &bodies[j as usize];
                                let d = shape.nearest(b.pos - bi.pos);
                                let r2 = d.len2();
                                let kk = g * k(r2 + e2);
                                acc += d * (kk * b.mass);
                                wm = wm.max(kk * (b.mass + bi.mass));
                                let rr = bi.radius + b.radius;
                                if (i as u32) < j && r2 < rr * rr { near.push((i as u32, j)) }
                            }
                        } else {
                            st[sp] = nd.right;
                            st[sp + 1] = nd.lo;
                            sp += 2;
                        }
                    }
                    *a = acc;
                }
                let mut f = found.lock().unwrap();
                f.0.append(&mut near);
                f.1 = f.1.max(wm);
            };
            match jobs { Some(j) => j.for_chunks(&mut self.acc, 64, work), None => work(0, &mut self.acc) }
            let (near, wm) = found.into_inner().unwrap();
            *touch = near;
            touch.sort_unstable();
            w2 = wm;
        }
        // Halos are few and extended; they act on everything directly.
        for j in 0..n {
            let Some(h) = self.bodies[j].halo else { continue };
            let pj = self.bodies[j].pos;
            for i in 0..n {
                if i == j { continue }
                let d = shape.nearest(pj - self.bodies[i].pos);
                let r2 = d.len2();
                let kk = h.k(r2);
                self.acc[i] += d * kk;
                w2 = w2.max(kk);
                // Dynamical friction: a massive core ploughing through a halo leaves a wake that
                // drags it back, which is what makes galaxies merge instead of passing by.
                if let Some(hi) = self.bodies[i].halo && r2 < h.rt * h.rt {
                    let v = self.bodies[i].vel - self.bodies[j].vel;
                    let ratio = (hi.v2 * hi.rt) / (h.v2 * h.rt);
                    self.acc[i] -= v * (0.10 * ratio.min(2.0) * kk.sqrt());
                }
            }
        }
        if self.laws.relativity { self.post_newtonian(g) }
        if self.laws.drag > 0.0 { for (a, b) in self.acc.iter_mut().zip(&self.bodies) { *a -= b.vel * self.laws.drag } }
        if self.laws.pull != V4::ZERO { for a in &mut self.acc { *a += self.laws.pull } }
        w2
    }
    /// First post-Newtonian pull of the heaviest bodies on much lighter ones, and the decay of
    /// tight massive pairs by gravitational radiation (Peters 1964, circular orbits).
    fn post_newtonian(&mut self, g: f64) {
        let c2 = self.laws.light() * self.laws.light();
        let n = self.bodies.len();
        let mut heavy: Vec<usize> = (0..n).filter(|&i| 2.0 * g * self.bodies[i].mass / c2 > 1e-9).collect();
        heavy.sort_by(|a, b| self.bodies[*b].mass.total_cmp(&self.bodies[*a].mass).then(a.cmp(b)));
        heavy.truncate(4);
        for &j in &heavy {
            let (pj, vj, mj) = (self.bodies[j].pos, self.bodies[j].vel, self.bodies[j].mass);
            for i in 0..n {
                if i == j { continue }
                let b = &self.bodies[i];
                let d = self.laws.shape.nearest(b.pos - pj);
                let r = d.len().max(1e-12);
                let gm = g * mj;
                if b.mass * 20.0 < mj {
                    if gm / (c2 * r) < 1e-8 { continue }
                    let (nn, v) = (d / r, b.vel - vj);
                    let a = (nn * (4.0 * gm / r - v.len2()) + v * (4.0 * v.dot(nn))) * (gm / (c2 * r * r));
                    // Closer than a few horizon radii the expansion is meaningless; cap it.
                    let cap = 0.5 * gm / (r * r);
                    let l = a.len();
                    self.acc[i] += if l > cap { a * (cap / l) } else { a };
                } else if j < i || !heavy.contains(&i) {
                    let mi = b.mass;
                    let mt = mi + mj;
                    let c5 = c2 * c2 * c2.sqrt();
                    let decay = 64.0 / 5.0 * g * g * g * mi * mj * mt / (c5 * r * r * r * r);
                    let rate = (0.5 * decay).min(0.05 * (g * mt / (r * r * r)).sqrt());
                    let v = b.vel - vj;
                    self.acc[i] -= v * (rate * mj / mt);
                    self.acc[j] += v * (rate * mi / mt);
                }
            }
        }
    }

    // ---- time -----------------------------------------------------------------------------

    pub fn advance(&mut self, dt: f64, jobs: Option<&Jobs>) {
        self.events.clear();
        self.years += dt;
        if dt <= 0.0 { return }
        let mut touch = Vec::new();
        let w2 = self.accelerate(jobs, &mut touch);
        self.stale = false;
        self.pace = w2.max(self.pace * m::exp(-0.02 * dt * self.pace.sqrt()));
        let most = self.max_sub;
        let need = |w2: f64| ((dt * w2.sqrt() / ETA).ceil() as u32).clamp(1, most);
        let start: Vec<(V4, V4)> = self.bodies.iter().map(|b| (b.pos, b.vel)).collect();
        let before: Vec<V4> = self.bodies.iter().map(|b| b.pos).collect();
        let ids: Vec<u32> = self.bodies.iter().map(|b| b.id).collect();
        let mut n = need(self.pace);
        if self.bodies.len() <= FEW {
            // Steps that are longer on the way in than on the way out would slowly pump energy into
            // every long orbit. So the number of steps depends on both ends of the way alike: if it
            // turns out to have been too small for where the way led, it is walked again.
            let steps = |w2: f64| rung(need(w2).div_ceil(6), most.div_ceil(6));
            let (mut k, acc) = (steps(w2), self.acc.clone());
            let (end, hit) = self.glide(dt, k, jobs, &mut touch);
            if steps(end) > k && !hit {
                for (b, s) in self.bodies.iter_mut().zip(&start) { (b.pos, b.vel) = *s }
                self.acc = acc;
                k = steps(end);
                self.glide(dt, k, jobs, &mut touch);
            }
            self.pace = self.pace.max(end);
            n = k * 6;
        } else { self.march(dt, n, jobs, &mut touch); }
        self.substeps = n;
        // Dust sees each attractor move in a straight line from where it was to where it is.
        let from: Vec<V4> = self.bodies.iter().map(|b| ids.iter().position(|i| *i == b.id).map_or(b.pos, |k| before[k])).collect();
        self.move_dust(dt, need(self.pace), &from);
        self.tides();
        self.heat(dt);
        self.become_what_they_are();
    }
    fn kick(&mut self, h: f64) { for (b, a) in self.bodies.iter_mut().zip(&self.acc) { b.vel += *a * h } }
    /// Goes on by `dt` in `n` equal steps of fourth order. Where bodies touch, the way is walked in
    /// small steps instead, so that they meet where and when they should.
    fn glide(&mut self, dt: f64, n: u32, jobs: Option<&Jobs>, touch: &mut Vec<(u32, u32)>) -> (f64, bool) {
        let h = dt / n as f64;
        let (mut w2, mut hit) = (0.0, false);
        let mut start: Vec<(V4, V4)> = Vec::with_capacity(self.bodies.len());
        'steps: for _ in 0..n {
            start.clear();
            start.extend(self.bodies.iter().map(|b| (b.pos, b.vel)));
            let acc = self.acc.clone();
            for i in 0..6 {
                self.kick(KICK[i] * h);
                self.drift(MOVE[i] * h);
                w2 = self.accelerate(jobs, touch);
                if touch.is_empty() || self.laws.collide == Collide::Pass { continue }
                for (b, s) in self.bodies.iter_mut().zip(&start) { (b.pos, b.vel) = *s }
                self.acc = acc;
                let (w, met) = self.march(h, 8, jobs, touch);
                (w2, hit) = (w, hit | met);
                continue 'steps;
            }
            self.kick(KICK[6] * h);
        }
        (w2, hit)
    }
    /// Goes on by `dt` in `n` equal steps, kick, drift, kick. Returns how fast things turn at the
    /// end, and whether anything collided.
    fn march(&mut self, dt: f64, n: u32, jobs: Option<&Jobs>, touch: &mut Vec<(u32, u32)>) -> (f64, bool) {
        let h = dt / n as f64;
        let (mut w2, mut hit) = (0.0, false);
        for _ in 0..n {
            self.kick(h * 0.5);
            self.drift(h);
            w2 = self.accelerate(jobs, touch);
            self.kick(h * 0.5);
            if !touch.is_empty() && self.laws.collide != Collide::Pass && self.resolve(touch) { w2 = self.accelerate(jobs, touch); hit = true }
        }
        (w2, hit)
    }
    fn drift(&mut self, h: f64) {
        let grow = 1.0 + self.laws.expansion * h;
        let (dim, shape) = (self.laws.dim, self.laws.shape);
        for b in &mut self.bodies {
            b.pos += b.vel * h;
            if grow != 1.0 { b.pos = b.pos * grow }
            if dim < 4 { b.pos.w = 0.0; b.vel.w = 0.0 }
            if dim < 3 { b.pos.y = 0.0; b.vel.y = 0.0 }
            b.pos = shape.nearest(b.pos);
        }
    }

    // ---- collisions -------------------------------------------------------------------------

    fn resolve(&mut self, touch: &[(u32, u32)]) -> bool {
        let mut dead = vec![false; self.bodies.len()];
        let mut born = Vec::new();
        let mut changed = false;
        for &(i, j) in touch {
            let (i, j) = (i as usize, j as usize);
            if dead[i] || dead[j] { continue }
            // Where the tide is stronger than their own weight, pieces do not hold together.
            if self.bodies[i].kind == BodyKind::Fragment && self.bodies[j].kind == BodyKind::Fragment && self.torn(&self.bodies[i], self.bodies[j].mass) { continue }
            changed |= self.collide(i, j, &mut dead, &mut born);
        }
        let mut k = 0;
        self.bodies.retain(|_| { k += 1; !dead[k - 1] });
        for b in born { self.add(b); }
        changed
    }
    fn collide(&mut self, i: usize, j: usize, dead: &mut [bool], born: &mut Vec<Body>) -> bool {
        // `a` is the heavier one and survives.
        let (i, j) = if self.bodies[i].mass >= self.bodies[j].mass { (i, j) } else { (j, i) };
        let (a, b) = (self.bodies[i].clone(), self.bodies[j].clone());
        let d = self.laws.shape.nearest(b.pos - a.pos);
        let v = b.vel - a.vel;
        let mt = a.mass + b.mass;
        let mu = a.mass * b.mass / mt;
        let energy = 0.5 * mu * v.len2();
        let n = if d.len2() > 0.0 { d.norm() } else { V4::X };
        let contact = a.pos + n * a.radius;
        let holes = a.kind == BodyKind::Hole || b.kind == BodyKind::Hole;
        let esc2 = 2.0 * self.laws.big_g() * mt / (a.radius + b.radius);
        let q = v.len2() / esc2.max(1e-12);
        // Rubble does not shatter again: fast pieces glance off each other, slow ones clump.
        // Otherwise one impact sets off an endless cascade.
        let rubble = a.kind == BodyKind::Fragment && b.kind == BodyKind::Fragment;
        if !holes && (self.laws.collide == Collide::Bounce || (self.laws.collide == Collide::Natural && rubble && q > 1.4)) {
            let vn = v.dot(n);
            if vn < 0.0 {
                let p = -(if rubble { 1.3 } else { 1.8 }) * vn * mu;
                self.bodies[i].vel -= n * (p / a.mass);
                self.bodies[j].vel += n * (p / b.mass);
                self.events.push(Event::Bounce { pos: contact, energy: 0.5 * mu * vn * vn, of: [a.id, b.id] });
            }
            let gap = a.radius + b.radius - d.len();
            self.bodies[i].pos -= n * (gap * b.mass / mt);
            self.bodies[j].pos += n * (gap * a.mass / mt);
            return true;
        }
        let com_v = (a.vel * a.mass + b.vel * b.mass) / mt;
        let com_p = a.pos + d * (b.mass / mt);
        dead[j] = true;
        if holes {
            let r = self.laws.schwarzschild(mt);
            let k = &mut self.bodies[i];
            // A light hole swallowed by a heavier star still ends up as the hole.
            k.kind = BodyKind::Hole;
            (k.mass, k.radius, k.vel, k.pos, k.temp) = (mt, r, com_v, com_p, 0.0);
            let id = k.id;
            self.events.push(if a.kind == b.kind { Event::HolesMerge { pos: com_p, mass: mt, of: [id, b.id] } } else { Event::Absorb { pos: b.pos, by: id, mass: b.mass, what: b.id } });
            return true;
        }
        // With no room for debris the mass has to stay where it is, not disappear.
        let room = self.max_bodies.saturating_sub(self.bodies.len() + born.len()) >= 16;
        let whole = [a.kind, b.kind].iter().all(|k| !matches!(k, BodyKind::Fragment | BodyKind::Core));
        // How much of the speed runs along the surface. A slanting blow between bodies of similar
        // size tears a piece off even when it is no faster than a fall.
        let along = v - n * v.dot(n);
        let slant = along.len() / v.len().max(1e-300);
        let graze = q > 0.85 && slant > 0.45 && b.mass > a.mass * 0.03;
        let shatter = self.laws.collide == Collide::Natural && (q > 1.4 && b.mass > a.mass * 1e-3 || graze) && whole && room;
        let lost = if !shatter { 0.0 } else if q > 1.4 { (0.05 * q * (4.0 * b.mass / mt)).clamp(0.02, 0.65) } else { (0.22 * slant * b.mass / mt).clamp(0.01, 0.06) };
        let r3 = a.radius * a.radius * a.radius + b.radius * b.radius * b.radius;
        let keep = mt * (1.0 - lost);
        {
            let k = &mut self.bodies[i];
            (k.mass, k.radius, k.vel, k.pos) = (keep, m::cbrt(r3 * (1.0 - lost)), com_v, com_p);
            // Two hearts of galaxies share one halo of the same total mass.
            if let Some(h) = b.halo {
                let old = a.halo.unwrap_or(Halo { v2: 0.0, rc2: h.rc2, rt: h.rt });
                let rt = old.rt.max(h.rt) * 1.1;
                k.halo = Some(Halo { v2: (old.v2 * old.rt + h.v2 * h.rt) / rt, rc2: old.rc2.max(h.rc2) * 1.4, rt });
            }
            if a.kind != b.kind && b.kind == BodyKind::Core { k.kind = BodyKind::Core }
            if !matches!(k.kind, BodyKind::Star | BodyKind::Neutron | BodyKind::Core) { k.temp = (k.temp + energy / mt / 1.5e-4).min(9000.0) }
            k.spin += v.cross_xz(d) * b.mass / (mt * k.radius * k.radius).max(1e-12) * 0.4;
        }
        if lost > 0.0 {
            let cnt = (4.0 + 8.0 * lost + q.min(6.0)) as usize;
            let (each, vesc) = (mt * lost / cnt as f64, (2.0 * self.laws.big_g() * keep / self.bodies[i].radius).sqrt());
            let rad = m::cbrt(r3 * lost / cnt as f64);
            let mut kick = V4::ZERO;
            for _ in 0..cnt {
                // Debris leaves mostly sideways, in the plane of contact, like a splash.
                let mut u = self.rng.unit4();
                if self.laws.dim < 4 { u.w = 0.0 }
                if self.laws.dim < 3 { u.y = 0.0 }
                let side = (u - n * u.dot(n)).norm();
                let dir = (side + n * self.rng.range(-0.1, 0.55) + u * 0.25).norm();
                let sp = vesc * self.rng.range(0.85, 1.25) + v.len() * self.rng.range(0.05, 0.25);
                let mut f = Body::new(BodyKind::Fragment, each, 1.0);
                f.radius = rad;
                f.temp = 2500.0 + 3000.0 * self.rng.f64();
                f.look = self.rng.next_u32();
                (f.pos, f.vel) = if graze && self.rng.f64() < 0.7 {
                    // What was torn off keeps the sideways motion, and much of it goes into orbit.
                    let t = along.norm();
                    let out = (n + u * 0.35 - t * self.rng.range(0.0, 0.8)).norm();
                    let t = (t - out * t.dot(out) + side * 0.12).norm();
                    let r = self.bodies[i].radius * self.rng.range(1.5, 3.6);
                    (com_p + out * r, com_v + t * ((self.laws.big_g() * keep / r).sqrt() * self.rng.range(0.92, 1.22)))
                } else { (com_p + dir * (self.bodies[i].radius + rad * 1.3), com_v + dir * sp) };
                kick += (f.vel - com_v) * each;
                born.push(f);
            }
            // And a spray too fine to count, which weighs nothing.
            let tint = if a.kind == BodyKind::Star { 0x02FF_C080 } else { 0x02FF_9050 };
            for _ in 0..(self.spray as f64 * (0.25 + 3.0 * lost).max(if graze { 0.9 } else { 0.0 }).min(1.0)) as usize {
                if self.dust.len() >= self.most_dust as usize { break }
                let mut u = self.rng.unit4();
                if self.laws.dim < 4 { u.w = 0.0 }
                if self.laws.dim < 3 { u.y = 0.0 }
                let side = (u - n * u.dot(n)).norm();
                let dir = (side + n * self.rng.range(-0.15, 0.6) + along.norm() * (0.8 * slant)).norm();
                let sp = vesc * self.rng.range(0.55, 1.3);
                let from = com_p + dir * (self.bodies[i].radius * self.rng.range(1.02, 1.5));
                let t = vary(tint, &mut self.rng);
                if graze && self.rng.f64() < 0.7 {
                    // Torn off sideways, it does not fall back but spreads out into a glowing disc.
                    let ahead = along.norm();
                    let turn = self.rng.f64() * m::TAU;
                    let out = n * m::cos(turn) + ahead * m::sin(turn);
                    let on = ahead * m::cos(turn) - n * m::sin(turn);
                    let r = self.bodies[i].radius * self.rng.range(1.25, 3.8);
                    let v = (self.laws.big_g() * keep / r).sqrt() * self.rng.range(0.93, 1.09);
                    self.dust.push(com_p + (out + u * 0.045).norm() * r, com_v + (on + u * 0.05) * v, t);
                    continue;
                }
                self.dust.push(from, com_v + dir * sp, t);
            }
            self.bodies[i].vel -= kick / keep;
        }
        self.events.push(Event::Impact { pos: contact, energy, vapour: lost > 0.0, of: [a.id, b.id] });
        true
    }
    /// Whether something much heavier is so close that `a`, together with `more` mass, would be pulled apart.
    fn torn(&self, a: &Body, more: f64) -> bool {
        let mass = a.mass + more;
        self.laws.collide == Collide::Natural && self.bodies.iter().any(|b| b.id != a.id && b.mass > mass * 50.0 && self.laws.shape.nearest(b.pos - a.pos).len() < 1.9 * a.radius * m::cbrt((1.0 + more / a.mass) * b.mass / mass))
    }
    /// Bodies held together only by their own gravity come apart inside the Roche limit:
    /// `k R (ρ_M/ρ_m)^⅓` with k = 1.26 for solid rock and 2.44 for a liquid; 1.9 is a rubble pile.
    fn tides(&mut self) {
        if self.laws.collide != Collide::Natural || self.bodies.len() + 26 > self.max_bodies { return }
        let mut hit = None;
        'o: for (i, a) in self.bodies.iter().enumerate() {
            if matches!(a.kind, BodyKind::Fragment | BodyKind::Hole | BodyKind::Neutron | BodyKind::Core) { continue }
            for b in &self.bodies {
                if b.id == a.id || b.mass < a.mass * 50.0 { continue }
                let r = self.laws.shape.nearest(b.pos - a.pos).len();
                let roche = 1.9 * a.radius * m::cbrt(b.mass / a.mass);
                if r < roche && r > b.radius + a.radius { hit = Some((i, b.id, b.pos, b.vel)); break 'o }
            }
        }
        let Some((i, by, bp, _)) = hit else { return };
        let a = self.bodies.remove(i);
        self.events.push(Event::TidalBreak { pos: a.pos, by });
        // Gas is torn into beads too light to shine again by themselves.
        let n = if a.kind == BodyKind::Star { ((a.mass / 0.078).ceil() as usize).clamp(6, 24) } else { 6 };
        self.crumble(&a, n, (a.pos - bp).norm());
        self.stale = true;
    }
    /// Turns a body into fragments strung out along `axis`, conserving mass and momentum.
    fn crumble(&mut self, a: &Body, n: usize, axis: V4) {
        let dusty = a.kind == BodyKind::Star || a.kind == BodyKind::Gas;
        // The tide has pulled the ends apart faster than their own weight can call them back.
        let fling = (2.0 * self.laws.big_g() * a.mass / a.radius).sqrt() * 1.1;
        for k in 0..n {
            let s = (k as f64 + 0.5) / n as f64 * 2.0 - 1.0;
            let mut f = Body::new(BodyKind::Fragment, a.mass / n as f64, 1.0);
            f.radius = a.radius / m::cbrt(n as f64);
            f.temp = if dusty { 6500.0 } else { 1600.0 };
            f.look = self.rng.next_u32();
            f.pos = a.pos + axis * (s * a.radius * 1.5);
            f.vel = a.vel + axis * (s * fling);
            self.add(f);
        }
        let spread = a.radius * 1.2;
        let sigma = 0.35 * (2.0 * self.laws.big_g() * a.mass / a.radius).sqrt();
        for _ in 0..if dusty { self.spray } else { self.spray / 3 } {
            if self.dust.len() >= self.most_dust as usize { break }
            let mut u = self.rng.unit4() * self.rng.f64();
            if self.laws.dim < 4 { u.w = 0.0 }
            let s = self.rng.range(-1.0, 1.0);
            let v = a.vel + u * sigma + axis * (s * fling);
            self.dust.push(a.pos + (u + axis * s) * spread, v, if dusty { 0x02FF_A050 } else { 0x01C0_9070 });
        }
    }
    fn heat(&mut self, dt: f64) {
        let lights: Vec<(V4, f64)> = self.bodies.iter().filter(|b| b.kind == BodyKind::Star).map(|b| (b.pos, star_luminosity(b.mass))).collect();
        for b in &mut self.bodies {
            if matches!(b.kind, BodyKind::Star | BodyKind::Hole | BodyKind::Core | BodyKind::Neutron) { continue }
            let flux: f64 = lights.iter().map(|(p, l)| l / (*p - b.pos).len2().max(1e-6)).sum();
            let eq = 278.0 * flux.max(1e-6).sqrt().sqrt();
            // Exact solution of dT/dt = −k T⁴ for the glow left by impacts, relaxing to sunlight.
            let hot = (b.temp - eq).max(0.0);
            let cooled = hot / m::cbrt(1.0 + 3.0 * 4e-12 * hot * hot * hot * dt);
            b.temp = eq + cooled + (b.temp - eq).min(0.0) * m::exp(-dt * 4.0);
        }
    }
    /// Lets mass and the current laws decide what a body is.
    fn become_what_they_are(&mut self) {
        let laws = &self.laws;
        for b in &mut self.bodies {
            let rs = laws.schwarzschild(b.mass);
            match b.kind {
                BodyKind::Hole => b.radius = rs,
                BodyKind::Core => {}
                // Shreds stay shreds until they have come to rest and cooled.
                BodyKind::Fragment if b.temp > 3000.0 => {}
                k => {
                    let bare = natural_radius(k, b.mass);
                    if rs > bare && rs > 1e-9 {
                        b.kind = BodyKind::Hole;
                        b.radius = rs;
                        b.temp = 0.0;
                        self.events.push(Event::Collapse { id: b.id });
                    } else if b.mass > 0.08 && !matches!(k, BodyKind::Star | BodyKind::Neutron) {
                        b.kind = BodyKind::Star;
                        b.temp = star_temperature(b.mass);
                        self.events.push(Event::Ignite { id: b.id });
                    } else if k == BodyKind::Star {
                        b.temp += (star_temperature(b.mass) - b.temp) * 0.05;
                    } else if b.mass > 3.5e-5 && matches!(k, BodyKind::Rock | BodyKind::Ocean | BodyKind::Fragment) {
                        b.kind = BodyKind::Gas;
                    } else if k == BodyKind::Fragment && b.mass > 2e-7 && b.temp < 900.0 {
                        b.kind = BodyKind::Rock;
                    }
                }
            }
        }
    }

    // ---- dust -------------------------------------------------------------------------------

    /// How finely a tick has to be divided for all but the innermost particles to go round
    /// smoothly. Found from a sample of them, so that it depends on nothing but the state.
    fn dust_steps(&self, dt: f64, idx: &[usize]) -> u32 {
        let (g, e2) = (self.laws.big_g(), self.laws.softening * self.laws.softening);
        let d = &self.dust;
        // An odd stride that three does not divide, so that it cannot keep step with the way things are made.
        let every = { let k = (d.len() / 500).max(1) | 1; if k > 1 && k % 3 == 0 { k + 2 } else { k } };
        let mut w: Vec<f64> = (0..d.len()).step_by(every).map(|i| {
            let p = v4(d.x[i] as f64, d.y[i] as f64, d.z[i] as f64, d.w[i] as f64);
            idx.iter().fold(0.0f64, |m, &j| { let b = &self.bodies[j]; let r2 = (b.pos - p).len2(); m.max(g * b.mass * self.laws.force.k(r2 + e2.max(0.16 * b.radius * b.radius)) + b.halo.map_or(0.0, |h| h.k(r2))) })
        }).collect();
        w.sort_by(f64::total_cmp);
        (dt * w[(w.len() * 79 / 80).min(w.len() - 1)].max(0.0).sqrt() / 0.45).ceil() as u32
    }

    fn move_dust(&mut self, dt: f64, sub: u32, from: &[V4]) {
        if self.dust.is_empty() { return }
        // Only the heaviest bodies matter to dust.
        let mut idx: Vec<usize> = (0..self.bodies.len()).collect();
        idx.sort_by(|a, b| self.bodies[*b].mass.total_cmp(&self.bodies[*a].mass).then(a.cmp(b)));
        idx.truncate(12);
        let g = self.laws.big_g();
        let n = sub.max(self.dust_steps(dt, &idx)).clamp(1, 8);
        let h = (dt / n as f64) as f32;
        for s in 0..n {
            let t = (s as f64 + 0.5) / n as f64;
            let att: Vec<Attractor> = idx.iter().map(|&i| {
                let b = &self.bodies[i];
                let p = from[i].lerp(b.pos, t);
                let soft = (0.4 * b.radius).max(self.laws.softening) as f32;
                Attractor { p: p.f32(), gm: (g * b.mass) as f32, e2: soft * soft, eat2: { let r = match b.kind { BodyKind::Hole => b.radius * 1.2, /* The heart of a galaxy is mostly empty. */ BodyKind::Core => 0.0, _ => b.radius * 0.96 }; (r * r) as f32 }, halo: b.halo.map(|h| [h.v2 as f32, h.rc2 as f32, h.rt as f32]) }
            }).collect();
            let four = self.laws.dim == 4;
            match &self.laws.force {
                Force::Power(p) if *p == 2.0 => dust_step(&mut self.dust, &att, h, four, |r2| { let i = 1.0 / r2.sqrt(); i * i * i }),
                Force::Power(p) if *p == 3.0 => dust_step(&mut self.dust, &att, h, four, |r2| 1.0 / (r2 * r2)),
                f => dust_step(&mut self.dust, &att, h, four, |r2| f.k(r2 as f64) as f32),
            }
            if self.laws.pull != V4::ZERO { let p = self.laws.pull.f32(); for (a, p) in [(&mut self.dust.u, p[0]), (&mut self.dust.v, p[1]), (&mut self.dust.s, p[2])] { for v in a { *v += p * h } } }
        }
        // Particles that fell into something are marked with a NaN and swept up here.
        let mut i = 0;
        while i < self.dust.len() { if self.dust.x[i].is_nan() { self.dust.swap_remove(i) } else { i += 1 } }
        if let Shape::Torus(l) = self.laws.shape {
            let l = l as f32;
            for a in [&mut self.dust.x, &mut self.dust.y, &mut self.dust.z] { for x in a.iter_mut() { *x -= l * (*x / l).round() } }
        }
    }

    // ---- player ------------------------------------------------------------------------------

    pub fn obey(&mut self, c: &Cmd) {
        self.stale = true;
        match c {
            Cmd::Add(b) => { if self.bodies.len() < self.max_bodies { self.add(b.clone()); } }
            Cmd::Remove(i) => self.bodies.retain(|b| b.id != *i),
            Cmd::Launch { id, vel } => if let Some(b) = self.get_mut(*id) { b.vel = *vel },
            Cmd::Move { id, pos } => if let Some(b) = self.get_mut(*id) { b.pos = *pos },
            Cmd::Laws(l) => self.laws = l.clone(),
            Cmd::Ring { id, inner, outer, count, tint, seed, tilt } => self.ring(*id, *inner, *outer, *count, *tint, *seed, *tilt),
            Cmd::Burst(id) => if let Some(i) = self.bodies.iter().position(|b| b.id == *id) {
                let a = self.bodies.remove(i);
                self.events.push(Event::Impact { pos: a.pos, energy: a.mass, vapour: true, of: [a.id, 0] });
                let v = (2.0 * self.laws.big_g() * a.mass / a.radius.max(1e-9)).sqrt();
                let spin = inf_core::Quat::from_rotvec(self.rng.unit3() * self.rng.range(0.0, m::PI));
                for k in 0..10 {
                    // Evenly spread (a Fibonacci sphere), so that the pieces do not start inside
                    // one another and fuse again.
                    let y = 1.0 - 2.0 * (k as f64 + 0.5) / 10.0;
                    let (s, c) = m::sincos(k as f64 * 2.399_963_229_728_653);
                    let q = (1.0 - y * y).sqrt();
                    let mut u = spin.rot(inf_core::v3(q * c, y, q * s)).ext(if self.laws.dim == 4 { self.rng.range(-0.5, 0.5) } else { 0.0 });
                    if self.laws.dim < 3 { u.y = 0.0 }
                    let u = u.norm();
                    let mut f = Body::new(BodyKind::Fragment, a.mass / 10.0, 1.0);
                    (f.radius, f.temp, f.look) = (a.radius * 0.46, 4000.0, self.rng.next_u32());
                    (f.pos, f.vel) = (a.pos + u * a.radius * 1.5, a.vel + u * v * 1.1);
                    self.add(f);
                }
            },
            Cmd::Clear => { self.bodies.clear(); self.dust.clear() }
            Cmd::Many(v) => for b in v { if self.bodies.len() < self.max_bodies { self.add(b.clone()); } },
            Cmd::Stretch { about, by } => {
                let by = by.clamp(0.5, 2.0);
                for b in &mut self.bodies { b.pos = *about + self.laws.shape.nearest(b.pos - *about) * by }
                let (a, k) = (about.arr().map(|v| v as f32), by as f32);
                for (v, a) in [(&mut self.dust.x, a[0]), (&mut self.dust.y, a[1]), (&mut self.dust.z, a[2]), (&mut self.dust.w, a[3])] { for x in v { *x = a + (*x - a) * k } }
                if let Shape::Torus(l) = &mut self.laws.shape { *l = (*l * by).clamp(1e-6, 1e9) }
            }
            Cmd::Cloud { pos, vel, radius, spin, count, tint, seed } => {
                let mut r = Rng::new(*seed);
                let ax = spin.xyz();
                for _ in 0..(*count).min(200_000) {
                    if self.dust.len() >= self.most_dust as usize { break }
                    // Denser towards the middle, and torn by a few large folds.
                    let mut u = r.unit3() * (*radius * m::pow(r.f64(), 0.55));
                    if self.laws.dim < 3 { u.y = 0.0 }
                    let v = ax.cross(u) + r.unit3() * (radius * ax.len() * 0.12);
                    self.dust.push(*pos + u.ext(0.0), *vel + v.ext(0.0), vary(*tint, &mut r));
                }
            }
            Cmd::Galaxy { pos, vel, mass, radius, axis, count, tint, seed } => {
                let mut r = Rng::new(*seed);
                let up = axis.xyz().norm();
                let (e1, e2) = (up.any_perp(), up.any_perp().cross(up));
                // Halo and heart together turn the disc at an even speed nearly to its rim.
                let v2 = self.laws.big_g() * mass * 6.0 / radius;
                let mut b = Body::new(BodyKind::Core, *mass, 1.0).at(*pos, *vel);
                b.halo = Some(Halo { v2, rc2: (radius * 0.12) * (radius * 0.12), rt: radius * 2.5 });
                b.radius = radius * 0.012;
                b.look = *seed as u32;
                let halo = b.halo.unwrap();
                self.add(b);
                let (gm, soft) = (self.laws.big_g() * mass, (radius * 0.012) * (radius * 0.012));
                for i in 0..(*count).min(200_000) {
                    if self.dust.len() >= self.most_dust as usize { break }
                    let bulge = i % 6 == 0;
                    // An exponential disc, with a rounder heart.
                    let rr = if bulge { radius * 0.22 * m::pow(r.f64(), 1.4) } else { radius * (-0.24 * m::ln((1.0 - r.f64() * 0.985).max(1e-9))).min(1.05) } + radius * 0.01;
                    // Two arms that trail behind the turning, as dense waves in the disc.
                    let crest = 3.3 * m::ln(rr / (radius * 0.15));
                    let mut a = r.f64() * m::TAU;
                    let mut on = 0.0;
                    if !bulge { for _ in 0..5 { on = m::cos(a - crest).powi(4); if r.f64() < 0.16 + on { break } a = r.f64() * m::TAU } }
                    let (s, c) = m::sincos(a);
                    let k = gm * self.laws.force.k(rr * rr + soft) + halo.k(rr * rr);
                    let sp = rr * k.max(0.0).sqrt();
                    let h = r.gauss() * if bulge { rr * 0.45 } else { radius * 0.012 };
                    let p = e1 * (rr * c) + e2 * (rr * s) + up * h;
                    // `up` × outward: everything turns the same way.
                    let v = up.cross(e1 * c + e2 * s) * (sp * if bulge { 0.93 } else { 1.0 }) + r.unit3() * (sp * if bulge { 0.30 } else { 0.05 });
                    let (mut p, mut v) = (p.ext(0.0), v.ext(0.0));
                    if self.laws.dim < 3 { p.y = 0.0; v.y = 0.0 }
                    // Old suns in the middle, young blue ones and glowing clouds along the arms.
                    let warm = if bulge { 0x02FF_C890 } else if on > 0.5 && r.f64() < 0.10 { 0x02FF_8CA8 } else if on < 0.2 && r.f64() < 0.6 { 0x01E8_C8A8 } else { *tint };
                    self.dust.push(*pos + p, *vel + v, vary(warm, &mut r));
                }
            }
        }
    }
    fn ring(&mut self, id: u32, inner: f64, outer: f64, count: u32, tint: u32, seed: u64, tilt: f64) {
        let Some(b) = self.get(id).cloned() else { return };
        let g = self.laws.big_g();
        let mut r = Rng::new(seed);
        let (st, ct) = m::sincos(tilt);
        for _ in 0..count.min(200_000) {
            let rr = (inner * inner + (outer * outer - inner * inner) * r.f64()).sqrt();
            let (s, c) = m::sincos(r.f64() * m::TAU);
            let k = g * b.mass * self.laws.force.k(rr * rr) + b.halo.map_or(0.0, |h| h.k(rr * rr));
            let sp = rr * k.max(0.0).sqrt();
            let y = r.gauss() * 0.004 * rr;
            let (x, z) = (rr * c, rr * s);
            let (p, v) = (v4(x * ct - y * st, x * st + y * ct, z, 0.0), v4(s * sp * ct, s * sp * st, -c * sp, 0.0));
            if self.dust.len() >= self.most_dust as usize { break }
            self.dust.push(b.pos + p, b.vel + v, vary(tint, &mut r));
        }
    }

    // ---- measurements ------------------------------------------------------------------------

    /// Total energy for a pure power law without halos.
    pub fn energy(&self) -> f64 {
        let Force::Power(p) = self.laws.force else { return f64::NAN };
        let (g, e2) = (self.laws.big_g(), self.laws.softening * self.laws.softening);
        let mut e = 0.0;
        for (i, a) in self.bodies.iter().enumerate() {
            e += 0.5 * a.mass * a.vel.len2();
            for b in &self.bodies[i + 1..] {
                let r = ((a.pos - b.pos).len2() + e2).sqrt();
                e += g * a.mass * b.mass * if p == 1.0 { m::ln(r) } else { -m::pow(r, 1.0 - p) / (p - 1.0) };
            }
        }
        e
    }
    pub fn momentum(&self) -> V4 { self.bodies.iter().fold(V4::ZERO, |s, b| s + b.vel * b.mass) }
    pub fn total_mass(&self) -> f64 { self.bodies.iter().map(|b| b.mass).sum() }
    /// Where a new body would go, launched from `p` with velocity `v`: the other bodies move too.
    pub fn predict(&self, p: V4, v: V4, steps: usize, dt: f64) -> Vec<V4> { self.predict_beside(p, v, steps, dt, None, None) }
    /// The same without body `skip`, and as it would look from body `about`.
    pub fn predict_beside(&self, p: V4, v: V4, steps: usize, dt: f64, skip: Option<u32>, about: Option<u32>) -> Vec<V4> {
        let mut c = Cosmos::new(0);
        c.laws = self.laws.clone();
        c.laws.collide = Collide::Pass;
        let mut big: Vec<&Body> = self.bodies.iter().filter(|b| Some(b.id) != skip).collect();
        big.sort_by(|a, b| b.mass.total_cmp(&a.mass).then(a.id.cmp(&b.id)));
        // The one we look from has to come along, however light it is.
        if let Some(i) = about.and_then(|a| big.iter().position(|b| b.id == a)) && i >= 24 { big.swap(23, i) }
        c.bodies = big.into_iter().take(24).cloned().collect();
        c.max_sub = 8;
        let from = about.and_then(|a| c.get(a)).map(|b| b.pos);
        let mut t = Body::new(BodyKind::Fragment, 1e-15, 0.0).at(p, v);
        t.id = u32::MAX;
        c.bodies.push(t);
        let mut o = Vec::with_capacity(steps);
        for _ in 0..steps {
            c.advance(dt, None);
            let Some(b) = c.bodies.last() else { break };
            let shift = from.zip(about.and_then(|a| c.get(a))).map_or(V4::ZERO, |(f, b)| f - b.pos);
            o.push(b.pos + shift);
            if c.bodies.iter().any(|k| k.id != u32::MAX && (k.pos - b.pos).len() < k.radius) { break }
        }
        o
    }
}
/// More particles than this are not kept.
pub const MOST_DUST: usize = 200_000;
/// Tints carry a little variation so that rings are not flat discs of one colour.
fn vary(tint: u32, r: &mut Rng) -> u32 {
    let (light, warm) = (r.range(0.7, 1.12), r.range(-0.12, 0.12));
    let f = |sh: u32, k: f64| ((((tint >> sh & 0xFF) as f64 * light * k).clamp(0.0, 255.0)) as u32) << sh;
    (tint & 0xFF00_0000) | f(16, 1.0 + warm) | f(8, 1.0) | f(0, 1.0 - warm)
}
struct Attractor { p: [f32; 4], gm: f32, e2: f32, eat2: f32, halo: Option<[f32; 3]> }

/// One kick–drift step for all dust, in blocks small enough to stay in the first-level cache and
/// written so that the compiler turns the inner loops into SIMD.
fn dust_step(d: &mut Dust, att: &[Attractor], h: f32, four: bool, k: impl Fn(f32) -> f32) {
    const B: usize = 512;
    let cap = 0.7 / (h * h).max(1e-30);
    let n = d.len();
    let (mut ax, mut ay, mut az, mut aw, mut eat) = ([0f32; B], [0f32; B], [0f32; B], [0f32; B], [0u32; B]);
    let mut s = 0;
    while s < n {
        let e = (s + B).min(n);
        let c = e - s;
        let (x, y, z, w) = (&d.x[s..e], &d.y[s..e], &d.z[s..e], &d.w[s..e]);
        for a in [&mut ax, &mut ay, &mut az, &mut aw] { a[..c].fill(0.0) }
        eat[..c].fill(0);
        for a in att {
            let [px, py, pz, pw] = a.p;
            let pw = if four { pw } else { 0.0 };
            // Closer in than a step can follow, the pull stops growing: a particle there swings
            // through the middle instead of being thrown out by a mistake.
            for i in 0..c {
                let (dx, dy, dz, dw) = (px - x[i], py - y[i], pz - z[i], pw - w[i]);
                let r2 = dx * dx + dy * dy + dz * dz + dw * dw;
                let f = (a.gm * k(r2 + a.e2)).clamp(-cap, cap);
                ax[i] += dx * f; ay[i] += dy * f; az[i] += dz * f; aw[i] += dw * f;
                eat[i] |= (r2 < a.eat2) as u32;
            }
            if let Some([v2, rc2, rt]) = a.halo {
                let rt2 = rt * rt;
                let far = v2 * rt2 * rt / (rt2 + rc2);
                for i in 0..c {
                    let (dx, dy, dz) = (px - x[i], py - y[i], pz - z[i]);
                    let r2 = dx * dx + dy * dy + dz * dz;
                    let f = if r2 < rt2 { v2 / (r2 + rc2) } else { far / (r2 * r2.sqrt()) };
                    ax[i] += dx * f; ay[i] += dy * f; az[i] += dz * f;
                }
            }
        }
        let (u, v, q, r) = (&mut d.u[s..e], &mut d.v[s..e], &mut d.s[s..e], &mut d.q[s..e]);
        for i in 0..c { u[i] += ax[i] * h; v[i] += ay[i] * h; q[i] += az[i] * h }
        if four { for i in 0..c { r[i] += aw[i] * h } }
        let (x, y, z, w) = (&mut d.x[s..e], &mut d.y[s..e], &mut d.z[s..e], &mut d.w[s..e]);
        for i in 0..c { x[i] += u[i] * h; y[i] += v[i] * h; z[i] += q[i] * h }
        if four { for i in 0..c { w[i] += r[i] * h } }
        for i in 0..c { if eat[i] != 0 { x[i] = f32::NAN } }
        s = e;
    }
}

/// A balanced binary tree over bodies in Morton order. Leaves have `right == 0` and hold
/// `order[lo..hi]`; inner nodes store their children in `lo` and `right`.
fn build_tree(b: &[Body]) -> (Vec<u32>, Vec<Node>) {
    let (mut lo, mut hi) = (b[0].pos, b[0].pos);
    for x in b { lo = lo.min_v(x.pos); hi = hi.max_v(x.pos) }
    let ext = hi - lo;
    let s = 65_535.0 / ext.x.max(ext.y).max(ext.z).max(ext.w).max(1e-300);
    let key = |p: V4| {
        let q = (p - lo) * s;
        let sp = |v: f64| { let mut x = v as u64 & 0xFFFF; x = (x | x << 24) & 0x0000_00FF_0000_00FF; x = (x | x << 12) & 0x000F_000F_000F_000F; x = (x | x << 6) & 0x0303_0303_0303_0303; (x | x << 3) & 0x1111_1111_1111_1111 };
        sp(q.x) | sp(q.y) << 1 | sp(q.z) << 2 | sp(q.w) << 3
    };
    let mut o: Vec<(u64, u32)> = b.iter().enumerate().map(|(i, x)| (key(x.pos), i as u32)).collect();
    o.sort_unstable();
    let order: Vec<u32> = o.iter().map(|x| x.1).collect();
    let mut nodes = Vec::with_capacity(b.len() / 2);
    fn rec(b: &[Body], order: &[u32], lo: usize, hi: usize, nodes: &mut Vec<Node>) -> (usize, V4, V4) {
        let me = nodes.len();
        nodes.push(Node { com: V4::ZERO, mass: 0.0, half: 0.0, reach: 0.0, lo: lo as u32, hi: hi as u32, right: 0 });
        let (mut mn, mut mx, mut com, mut ms, mut reach) = (V4::splat(f64::MAX), V4::splat(f64::MIN), V4::ZERO, 0.0, 0.0f64);
        if hi - lo <= 8 {
            for &i in &order[lo..hi] {
                let x = &b[i as usize];
                mn = mn.min_v(x.pos); mx = mx.max_v(x.pos);
                com += x.pos * x.mass; ms += x.mass; reach = reach.max(x.radius);
            }
        } else {
            let mid = (lo + hi) / 2;
            for (k, (p, q)) in [(lo, mid), (mid, hi)].into_iter().enumerate() {
                let (c, a, z) = rec(b, order, p, q, nodes);
                mn = mn.min_v(a); mx = mx.max_v(z);
                com += nodes[c].com * nodes[c].mass; ms += nodes[c].mass; reach = reach.max(nodes[c].reach);
                if k == 0 { nodes[me].lo = c as u32 } else { nodes[me].right = c as u32 }
            }
        }
        let nd = &mut nodes[me];
        nd.com = if ms > 0.0 { com / ms } else { (mn + mx) * 0.5 };
        nd.mass = ms;
        nd.reach = reach;
        // Distance from the centre of mass to the farthest corner of the bounds.
        nd.half = (mx - nd.com).max_v(nd.com - mn).len();
        (me, mn, mx)
    }
    rec(b, &order, 0, b.len(), &mut nodes);
    (order, nodes)
}
trait CrossXz { fn cross_xz(self, o: Self) -> f64; }
impl CrossXz for V4 { fn cross_xz(self, d: V4) -> f64 { self.x * d.z - self.z * d.x } }

impl World for Cosmos {
    type Input = Input;
    fn tick(&mut self, i: &Input) {
        self.events.clear();
        for c in &i.cmds { self.obey(c) }
        let mut e = std::mem::take(&mut self.events);
        self.advance(i.dt, None);
        e.append(&mut self.events);
        self.events = e;
    }
    fn save(&self, w: &mut Writer) {
        self.laws.enc(w); self.bodies.enc(w); self.dust.enc(w);
        self.years.enc(w); self.next_id.enc(w); self.rng.enc(w); self.scale.enc(w); self.max_bodies.enc(w); self.max_sub.enc(w); self.pace.enc(w); self.spray.enc(w); self.most_dust.enc(w);
    }
    fn load(&self, r: &mut Reader) -> Result<Self, DecodeError> {
        let mut c = Cosmos::new(0);
        c.laws = Codec::dec(r)?; c.bodies = Codec::dec(r)?; c.dust = Codec::dec(r)?;
        c.years = r.finite()?; c.next_id = Codec::dec(r)?; c.rng = Codec::dec(r)?; c.scale = r.finite()?; c.max_bodies = Codec::dec(r)?; c.max_sub = Codec::dec(r)?; c.pace = r.finite()?; c.spray = Codec::dec(r)?; c.most_dust = Codec::dec(r)?;
        Ok(c)
    }
    fn hash(&self) -> u64 {
        let mut h = StateHasher::new();
        for b in &self.bodies { h.u64(b.id as u64).u64(b.kind as u64).f64s(&b.pos.arr()).f64s(&b.vel.arr()).f64(b.mass).f64(b.radius).f64(b.temp); }
        for a in [&self.dust.x, &self.dust.u] { for v in a { h.u64(v.to_bits() as u64); } }
        h.f64(self.years).u64(self.rng.state);
        h.finish()
    }
    fn weight(&self) -> usize { 512 + self.bodies.len() * size_of::<Body>() + self.dust.len() * 36 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::v3;
    use inf_spacetime::Timeline;

    fn sun_and(p: V4, v: V4, mass: f64) -> Cosmos {
        let mut c = Cosmos::new(1);
        c.laws.relativity = false;
        c.add(Body::new(BodyKind::Star, 1.0, 1.0));
        c.add(Body::new(BodyKind::Rock, mass, 1.0).at(p, v));
        c
    }
    fn cluster(n: usize, seed: u64) -> Cosmos {
        let mut c = Cosmos::new(seed);
        c.laws.relativity = false;
        c.laws.collide = Collide::Pass;
        c.laws.softening = 0.05;
        c.max_bodies = 5000;
        let mut r = Rng::new(seed);
        for _ in 0..n { let p = r.unit3() * (r.f64().sqrt() * 5.0); let v = r.unit3() * 0.8; c.add(Body::new(BodyKind::Rock, r.range(0.5, 1.5) / n as f64, 0.0).at(p.ext(0.0), v.ext(0.0))); }
        c
    }

    #[test] fn a_year_is_a_year() {
        // Kepler's third law: at 1 AU around one solar mass the period is exactly one year.
        let mut c = sun_and(V4::X, v4(0.0, 0.0, -m::TAU, 0.0), 3e-6);
        for _ in 0..1000 { c.advance(1e-3, None) }
        let d = c.bodies[1].pos - c.bodies[0].pos;
        assert!((d - V4::X).len() < 2e-3, "{d:?}");
    }
    #[test] fn a_disc_of_stars_keeps_turning_and_keeps_its_shape() {
        let mut c = Cosmos::new(3);
        c.laws.relativity = false;
        c.laws.softening = 0.05;
        c.obey(&Cmd::Galaxy { pos: V4::ZERO, vel: V4::ZERO, mass: 20.0, radius: 30.0, axis: V4::Y, count: 3000, tint: 0x01FF_FFFF, seed: 5 });
        assert_eq!((c.bodies.len(), c.dust.len()), (1, 3000));
        let size = |c: &Cosmos| { let mut r: Vec<f32> = (0..c.dust.len()).map(|i| c.dust.x[i].hypot(c.dust.z[i])).collect(); r.sort_by(f32::total_cmp); [r[r.len() / 4], r[r.len() / 2], r[r.len() * 9 / 10]] };
        let turn = |c: &Cosmos| (0..c.dust.len()).map(|i| (c.dust.z[i] * c.dust.u[i] - c.dust.x[i] * c.dust.s[i]) as f64).sum::<f64>();
        let (a, t0) = (size(&c), turn(&c));
        for _ in 0..600 { c.advance(0.02, None) }
        let (b, t1) = (size(&c), turn(&c));
        // The round heart settles a little; the disc stays.
        for i in 0..3 { assert!((b[i] / a[i] - 1.0).abs() < [0.2, 0.1, 0.05][i], "{a:?} {b:?}") }
        assert!(t0.abs() > 0.0 && (t1 / t0 - 1.0).abs() < 0.02, "{t0} {t1}");
        // Its thickness stays small.
        let h = (0..c.dust.len()).map(|i| c.dust.y[i].abs()).sum::<f32>() / c.dust.len() as f32;
        assert!(h < 2.0, "{h}");
    }
    #[test] fn stretching_space_moves_everything_alike() {
        let mut c = sun_and(V4::X, V4::ZERO, 1e-6);
        c.obey(&Cmd::Cloud { pos: V4::X * 2.0, vel: V4::ZERO, radius: 0.3, spin: V4::Y, count: 50, tint: 0x01FF_FFFF, seed: 1 });
        let (p, d) = (c.bodies[1].pos, c.dust.x[7]);
        c.obey(&Cmd::Stretch { about: V4::ZERO, by: 1.5 });
        assert!((c.bodies[1].pos - p * 1.5).len() < 1e-12 && (c.dust.x[7] - d * 1.5).abs() < 1e-5);
        assert_eq!(c.bodies[1].vel, V4::ZERO);
    }
    #[test] fn a_pull_from_outside_moves_everything_alike() {
        let mut c = sun_and(V4::X * 5.0, V4::ZERO, 1e-6);
        c.laws.g = 0.0;
        c.laws.pull = v4(0.0, -2.0, 0.0, 0.0);
        c.dust.push(V4::X * 3.0, V4::ZERO, 0);
        for _ in 0..100 { c.advance(0.01, None) }
        for y in [c.bodies[0].pos.y, c.bodies[1].pos.y, c.dust.y[0] as f64] { assert!((y + 1.0).abs() < 0.02, "{y}") }
    }
    #[test] fn commands_survive_being_written_down() {
        let b = Body::new(BodyKind::Gas, 1e-3, 1.0).at(V4::X, V4::Z);
        for c in [Cmd::Add(b.clone()), Cmd::Remove(3), Cmd::Launch { id: 2, vel: V4::Y }, Cmd::Move { id: 1, pos: V4::W }, Cmd::Laws(Laws { pull: V4::X, dim: 4, ..Laws::default() }), Cmd::Ring { id: 1, inner: 1.0, outer: 2.0, count: 9, tint: 7, seed: 8, tilt: 0.3 }, Cmd::Burst(4), Cmd::Clear, Cmd::Stretch { about: V4::X, by: 1.1 },
            Cmd::Cloud { pos: V4::X, vel: V4::Y, radius: 2.0, spin: V4::Z, count: 3, tint: 4, seed: 5 }, Cmd::Galaxy { pos: V4::X, vel: V4::Y, mass: 1.0, radius: 2.0, axis: V4::Y, count: 3, tint: 4, seed: 5 }, Cmd::Many(vec![b.clone(), b])] {
            assert_eq!(Cmd::from_bytes(&c.to_bytes()).unwrap(), c);
        }
    }
    #[test] fn energy_and_momentum_are_conserved_over_a_thousand_orbits() {
        let (p, v) = orbit::state(1.0, 0.3, 0.2, 0.0, 0.0, 0.0, G0);
        let mut c = sun_and(p.ext(0.0), v.ext(0.0), 1e-3);
        let (e0, p0) = (c.energy(), c.momentum());
        for _ in 0..20_000 { c.advance(0.05, None) }
        assert!((c.energy() / e0 - 1.0).abs() < 1e-3, "{}", c.energy() / e0 - 1.0);
        assert!((c.momentum() - p0).len() < 1e-9 * p0.len().max(1.0));
    }
    #[test] fn a_long_ellipse_keeps_its_shape() {
        // A comet, seen in coarse ticks: the steps have to become shorter near the sun and longer
        // again without stealing or giving away energy.
        for e in [0.6, 0.9] {
            let (p, v) = orbit::state(1.0, e, 0.1, 0.0, 0.0, 0.0, G0);
            let mut c = sun_and(p.ext(0.0), v.ext(0.0), 1e-12);
            c.laws.softening = 0.0;
            let energy = |c: &Cosmos| { let (r, u) = (c.bodies[1].pos - c.bodies[0].pos, c.bodies[1].vel - c.bodies[0].vel); 0.5 * u.len2() - G0 / r.len() };
            let e0 = energy(&c);
            for _ in 0..200 * 40 { c.advance(0.025, None) }
            let q = energy(&c) / e0 - 1.0;
            println!("e = {e}: {q}");
            assert!(q.abs() < 1e-4, "e = {e}: {q}");
        }
    }
    #[test] fn halving_the_steps_divides_the_error_by_sixteen_or_more() {
        let off = |n: u32| {
            let (p, v) = orbit::state(1.0, 0.3, 0.0, 0.0, 0.0, 0.0, G0);
            let mut c = sun_and(p.ext(0.0), v.ext(0.0), 1e-12);
            c.laws.softening = 0.0;
            c.accelerate(None, &mut Vec::new());
            c.glide(0.37, n, None, &mut Vec::new());
            let (q, _) = orbit::state(1.0, 0.3, 0.0, 0.0, 0.0, 0.37 * m::TAU, G0);
            ((c.bodies[1].pos - c.bodies[0].pos).xyz() - q).len()
        };
        let (a, b, c) = (off(6), off(12), off(24));
        assert!(a > 15.0 * b && b > 15.0 * c && c < 1e-6, "{a} {b} {c}");
    }
    #[test] fn the_tree_agrees_with_direct_summation() {
        let mut c = cluster(1200, 3);
        let exact: Vec<V4> = c.bodies.iter().map(|b| c.field(b.pos, Some(b.id))).collect();
        c.accelerate(None, &mut Vec::new());
        let mut worst = 0.0f64;
        let mut rms = 0.0;
        for (a, e) in c.acc.iter().zip(&exact) { let q = (*a - *e).len() / e.len(); worst = worst.max(q); rms += q * q }
        let rms = (rms / 1200.0f64).sqrt();
        assert!(rms < 0.01 && worst < 0.08, "rms {rms} worst {worst}");
    }
    #[test] fn threads_do_not_change_the_result() {
        let (mut a, mut b) = (cluster(700, 4), cluster(700, 4));
        let j = Jobs::new(4);
        for _ in 0..5 { a.advance(0.01, None); b.advance(0.01, Some(&j)) }
        assert_eq!(a.hash(), b.hash());
    }
    #[test] fn the_perihelion_advances_as_einstein_said() {
        // Mercury with light slowed fiftyfold, so that the effect is large enough to measure.
        let (a, e) = (0.387_098, 0.205_63);
        let (p, v) = orbit::state(a, e, 0.0, 0.0, 0.0, 0.0, G0);
        let run = |rel: bool| {
            let mut c = sun_and(p.ext(0.0), v.ext(0.0), 1e-12);
            c.laws.c = 0.02;
            c.laws.relativity = rel;
            c.laws.softening = 0.0;
            c.max_sub = 1;
            let period = (a * a * a).sqrt();
            let n = 20.0;
            for _ in 0..(n * 6000.0) as usize { c.advance(period / 6000.0, None) }
            let q = orbit::elements((c.bodies[1].pos - c.bodies[0].pos).xyz(), (c.bodies[1].vel - c.bodies[0].vel).xyz(), G0).peri;
            m::atan2(-q.z, q.x) / n
        };
        let got = run(true) - run(false);
        let cc = C0 * 0.02;
        let want = 6.0 * m::PI * G0 / (cc * cc * a * (1.0 - e * e));
        assert!((got / want - 1.0).abs() < 0.03, "{got} {want}");
    }
    #[test] fn collisions_conserve_mass_and_momentum() {
        let mut c = Cosmos::new(5);
        c.laws.relativity = false;
        let s = 30.0;
        for (x, vx) in [(-0.02, 3.0), (0.02, -3.0)] { c.add(Body::new(BodyKind::Rock, 3e-6, s).at(v4(x, 0.0, 0.0, 0.0), v4(vx, 0.0, 0.02 * vx, 0.0))); }
        let (m0, p0) = (c.total_mass(), c.momentum());
        let mut hits = 0;
        for _ in 0..60 { c.advance(2e-4, None); hits += c.events.iter().filter(|e| matches!(e, Event::Impact { vapour: true, .. })).count() }
        assert!(hits > 0, "fast head-on impacts shatter");
        assert!(c.bodies.len() > 2);
        assert!((c.total_mass() / m0 - 1.0).abs() < 1e-12);
        assert!((c.momentum() - p0).len() < 1e-12, "{:?}", c.momentum() - p0);
        assert!(c.bodies.iter().any(|b| b.temp > 1500.0), "and glow");
    }
    #[test] fn slow_collisions_merge_and_enough_mass_ignites() {
        let mut c = Cosmos::new(6);
        c.laws.relativity = false;
        for x in [-0.02, 0.02] { c.add(Body::new(BodyKind::Gas, 0.05, 20.0).at(v4(x, 0.0, 0.0, 0.0), V4::ZERO)); }
        c.laws.collide = Collide::Merge;
        let mut lit = false;
        for _ in 0..400 { c.advance(1e-4, None); lit |= c.events.iter().any(|e| matches!(e, Event::Ignite { .. })) }
        assert!(lit && c.bodies.len() == 1 && c.bodies[0].kind == BodyKind::Star);
    }
    #[test] fn slowing_light_turns_the_sun_into_a_black_hole() {
        let mut c = Cosmos::new(7);
        let id = c.add(Body::new(BodyKind::Star, 1.0, 10.0));
        c.advance(0.01, None);
        assert_eq!(c.get(id).unwrap().kind, BodyKind::Star);
        c.laws.c = 0.001;
        c.advance(0.01, None);
        let b = c.get(id).unwrap();
        assert_eq!(b.kind, BodyKind::Hole);
        assert!((b.radius / c.laws.schwarzschild(1.0) - 1.0).abs() < 1e-12);
    }
    #[test] fn black_holes_swallow_and_merge() {
        let mut c = Cosmos::new(8);
        c.add(Body::new(BodyKind::Hole, 800.0, 1.0));
        c.add(Body::new(BodyKind::Rock, 3e-6, 20.0).at(v4(0.4, 0.0, 0.0, 0.0), V4::ZERO));
        c.add(Body::new(BodyKind::Hole, 500.0, 1.0).at(v4(-3.0, 0.0, 0.0, 0.0), V4::ZERO));
        let (mut ate, mut merged) = (false, false);
        for _ in 0..3000 { c.advance(1e-4, None); for e in &c.events { match e { Event::Absorb { .. } => ate = true, Event::HolesMerge { mass, .. } => { merged = true; assert!((mass - 1300.0).abs() < 1.0) } _ => {} } } if merged { break } }
        assert!(ate && merged);
        assert_eq!(c.bodies.len(), 1);
    }
    #[test] fn a_moon_inside_the_roche_limit_becomes_a_stream() {
        let mut c = Cosmos::new(9);
        c.laws.relativity = false;
        let p = Body::new(BodyKind::Gas, 1e-3, 10.0);
        let r = p.radius;
        c.add(p);
        let q = v4(r * 1.6, 0.0, 0.0, 0.0);
        let v = c.circular(q, 0.0);
        c.add(Body::new(BodyKind::Ice, 1e-8, 10.0).at(q, v));
        c.advance(1e-6, None);
        assert!(c.events.iter().any(|e| matches!(e, Event::TidalBreak { .. })), "{:?}", c.events);
        assert!(c.dust.len() > 50 && c.bodies.len() > 5);
    }
    #[test] fn orbits_are_stable_in_three_dimensions_and_not_in_four() {
        // Ehrenfest 1917: with a 1/r³ pull a nudged planet spirals in or escapes.
        let drift = |p: f64| {
            let mut c = sun_and(V4::X, V4::ZERO, 1e-9);
            c.laws.force = Force::Power(p);
            c.laws.softening = 0.0;
            c.bodies[1].vel = v4(0.0, 0.0, -m::TAU * 0.99, 0.0);
            let (mut lo, mut hi) = (1.0f64, 1.0f64);
            for _ in 0..12_000 { c.advance(5e-4, None); if c.bodies.len() < 2 { return 9.0 } let r = (c.bodies[1].pos - c.bodies[0].pos).len(); lo = lo.min(r); hi = hi.max(r) }
            hi / lo
        };
        assert!(drift(2.0) < 1.06);
        assert!(drift(3.0) > 2.0);
    }
    #[test] fn dust_rings_keep_their_shape() {
        let mut c = Cosmos::new(10);
        c.laws.relativity = false;
        let id = c.add(Body::new(BodyKind::Gas, 1e-3, 1.0));
        c.obey(&Cmd::Ring { id, inner: 0.002, outer: 0.003, count: 2000, tint: 0x01FF_FFFF, seed: 4, tilt: 0.0 });
        let period = m::TAU / (G0 * 1e-3 / (0.0025f64.powi(3))).sqrt();
        for _ in 0..1000 { c.advance(period / 100.0, None) }
        assert_eq!(c.dust.len(), 2000);
        for i in 0..2000 { let r = v3(c.dust.x[i] as f64, c.dust.y[i] as f64, c.dust.z[i] as f64).len(); assert!((0.0018..0.0033).contains(&r), "{r}") }
    }
    #[test] fn a_closed_universe_attracts_across_its_edge() {
        let mut c = Cosmos::new(11);
        c.laws.shape = Shape::Torus(10.0);
        c.laws.relativity = false;
        c.add(Body::new(BodyKind::Star, 1.0, 1.0).at(v4(4.5, 0.0, 0.0, 0.0), V4::ZERO));
        c.add(Body::new(BodyKind::Star, 1.0, 1.0).at(v4(-4.5, 0.0, 0.0, 0.0), V4::ZERO));
        c.advance(0.01, None);
        assert!(c.bodies[0].vel.x > 0.0 && c.bodies[1].vel.x < 0.0, "the short way is round the back");
    }
    #[test] fn rewinding_the_universe_restores_a_shattered_planet() {
        let mut c = Cosmos::new(12);
        c.laws.relativity = false;
        c.add(Body::new(BodyKind::Star, 1.0, 5.0));
        let id = c.add(Body::new(BodyKind::Ocean, 3e-6, 30.0).at(V4::X, v4(0.0, 0.0, -m::TAU, 0.0)));
        c.obey(&Cmd::Ring { id: 1, inner: 1.5, outer: 2.0, count: 300, tint: 0x01FF_FFFF, seed: 1, tilt: 0.1 });
        let mut t = Timeline::new(c, 30, 8 << 20);
        for _ in 0..200 { t.step(Input { dt: 0.002, cmds: vec![] }) }
        let before = t.now.hash();
        t.step(Input { dt: 0.002, cmds: vec![Cmd::Burst(id)] });
        for _ in 0..100 { t.step(Input { dt: 0.002, cmds: vec![] }) }
        assert!(t.now.get(id).is_none() && t.now.bodies.len() > 8);
        t.seek(200);
        assert_eq!(t.now.hash(), before);
        assert_eq!(t.now.get(id).unwrap().kind, BodyKind::Ocean);
        assert!(t.verify());
    }
    #[test] fn prediction_matches_what_happens() {
        let c = sun_and(V4::X, v4(0.0, 0.0, -m::TAU, 0.0), 3e-6);
        let (p, v) = (v4(2.0, 0.0, 0.0, 0.0), v4(0.5, 0.0, -4.0, 0.0));
        let path = c.predict(p, v, 200, 0.01);
        let mut d = c.clone();
        let id = d.add(Body::new(BodyKind::Rock, 1e-12, 1.0).at(p, v));
        for _ in 0..200 { d.advance(0.01, None) }
        assert!((d.get(id).unwrap().pos - path[199]).len() < 0.01);
    }
    #[test] fn commands_survive_encoding() {
        let i = Input { dt: 0.5, cmds: vec![Cmd::Add(Body::new(BodyKind::Hole, 3.0, 1.0)), Cmd::Remove(4), Cmd::Laws(Laws::default()), Cmd::Clear, Cmd::Ring { id: 1, inner: 1.0, outer: 2.0, count: 5, tint: 6, seed: 7, tilt: 0.5 }, Cmd::Burst(3), Cmd::Launch { id: 1, vel: V4::X }, Cmd::Move { id: 1, pos: V4::Y }] };
        assert_eq!(Input::from_bytes(&i.to_bytes()).unwrap(), i);
    }
}
