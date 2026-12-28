//! Beginnings. A scene is a recipe: the same few numbers give the same universe on every device,
//! so that a whole history fits into a link.

use inf_core::{Rng, V3, V4, codec_struct, m, v3, v4};
use inf_physics::{cosmos::*, force::Force, orbit};
use inf_universe::{rules::Rules, system::System};

/// What one unit of length, mass and time stands for: astronomical units, suns and years.
/// Newton's law looks the same after such a change as long as `au³ / (sun · year²)` is one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit { pub au: f64, pub sun: f64, pub year: f64 }
codec_struct!(Unit { au, sun, year });
pub const HERE: Unit = Unit { au: 1.0, sun: 1.0, year: 1.0 };
/// A thousand light years, a billion suns, and the time that belongs to them.
pub const WIDE: Unit = Unit { au: 6.3241e7, sun: 1e9, year: 1.590_4e7 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recipe { pub scene: u8, pub seed: u64, /** Particles, by the power of the device it was made on. */ pub grains: u32, pub rules: Rules }
codec_struct!(Recipe { scene, seed, grains, rules });

pub struct Scene {
    pub id: &'static str, pub name: &'static str, pub line: &'static str, pub unit: Unit,
    /// Units of time that pass in a second, and how far away one stands.
    pub rate: f64, pub far: f64, /** Height of the camera above the plane, radians. */ pub tilt: f64,
    /// Index of the body to look at.
    pub watch: Option<usize>, build: fn(&Recipe, &mut Cosmos),
}
pub const SCENES: [Scene; 11] = [
    Scene { id: "void", name: "空无", line: "一颗星也没有。由你开始。", unit: HERE, rate: 0.5, far: 6.0, tilt: 0.7, watch: None, build: |_, _| {} },
    Scene { id: "system", name: "恒星系", line: "你的宇宙里的一颗恒星，和它的世界。", unit: HERE, rate: 0.12, far: 5.0, tilt: 0.6, watch: Some(0), build: system },
    Scene { id: "eight", name: "三体之舞", line: "三颗恒星，追着彼此走同一个「8」字。", unit: HERE, rate: 0.28, far: 3.4, tilt: 1.35, watch: None, build: eight },
    Scene { id: "clash", name: "星系相撞", line: "两座星系迎面而来。每一颗星都在计算。", unit: WIDE, rate: 0.5, far: 210.0, tilt: 0.95, watch: None, build: clash },
    Scene { id: "feast", name: "黑洞之宴", line: "长按天空，拖过暗环，追踪一束光。", unit: HERE, rate: 0.024, far: 4.2, tilt: 0.32, watch: Some(0), build: feast },
    Scene { id: "moon", name: "撞出月亮", line: "四十五亿年前的那一天，也许就是这样。", unit: HERE, rate: 1.6e-4, far: 5.2e-4, tilt: 0.25, watch: Some(1), build: moon },
    Scene { id: "birth", name: "行星诞生", line: "几百颗石子绕着一颗星，慢慢成为世界。", unit: HERE, rate: 4.2, far: 5.6, tilt: 0.85, watch: Some(0), build: birth },
    Scene { id: "rings", name: "环与牧者", line: "小小的卫星，在环上梳出缝隙。", unit: HERE, rate: 4.2e-4, far: 4.4e-3, tilt: 0.42, watch: Some(1), build: rings },
    Scene { id: "swarm", name: "星团", line: "三百颗恒星，谁也不肯停下。", unit: HERE, rate: 0.2, far: 26.0, tilt: 0.5, watch: None, build: swarm },
    Scene { id: "four", name: "四维宇宙", line: "多出一个方向，就再没有稳定的轨道。", unit: HERE, rate: 0.4, far: 5.5, tilt: 0.6, watch: Some(0), build: four },
    Scene { id: "torus", name: "环面宇宙", line: "没有边。走得够远，就回到自己身后。", unit: HERE, rate: 0.22, far: 11.0, tilt: 0.55, watch: None, build: torus },
];
pub fn find(id: &str) -> Option<usize> { SCENES.iter().position(|s| s.id == id) }

impl Recipe {
    pub fn new(scene: usize, seed: u64, grains: u32) -> Recipe { Recipe { scene: scene as u8, seed, grains, rules: Rules::home() } }
    pub fn scene(&self) -> &'static Scene { &SCENES[(self.scene as usize).min(SCENES.len() - 1)] }
    pub fn sane(&self) -> bool { (self.scene as usize) < SCENES.len() && self.grains <= 120_000 && self.rules.sane() }
    /// The scene as a universe that a program can live in.
    pub fn realm(&self) -> super::realm::Realm { let s = self.scene(); super::realm::Realm::new(self.build(), s.far, s.rate, s.unit) }
    pub fn build(&self) -> Cosmos {
        let mut c = Cosmos::new(self.seed);
        c.max_bodies = 420;
        (c.spray, c.most_dust) = ((self.grains / 6).clamp(60, 3000), self.grains * 3 / 2 + 200);
        (self.scene().build)(self, &mut c);
        // Bodies that nobody has given a face get one.
        let mut r = Rng::new(self.seed ^ 0xFACE);
        for b in &mut c.bodies { if b.look == 0 { b.look = r.next_u32() | 1 } }
        c
    }
}
fn flat(x: f64, z: f64) -> V4 { v4(x, 0.0, z, 0.0) }
/// Puts the centre of mass at rest in the middle.
fn settle(c: &mut Cosmos) {
    let mt = c.total_mass();
    let (x, v) = (c.bodies.iter().fold(V4::ZERO, |s, b| s + b.pos * b.mass) / mt, c.momentum() / mt);
    for b in &mut c.bodies { b.pos -= x; b.vel -= v }
}

fn system(q: &Recipe, c: &mut Cosmos) {
    let (most, spray, dust) = (c.max_bodies, c.spray, c.most_dust);
    *c = System::new(q.seed, &q.rules).cosmos(&q.rules);
    (c.max_bodies, c.spray, c.most_dust) = (most, spray, dust);
    c.laws.softening = 1e-6;
}
/// The orbit found by Moore, proven by Chenciner and Montgomery.
fn eight(_: &Recipe, c: &mut Cosmos) {
    c.scale = 7.0;
    c.laws.relativity = false;
    c.laws.softening = 0.0;
    let (p, v) = (flat(-0.970_004_36, 0.243_087_53), flat(-0.932_407_37, -0.864_731_46) * m::TAU);
    for (i, (x, v)) in [(p, v * -0.5), (-p, v * -0.5), (V4::ZERO, v)].into_iter().enumerate() {
        let mut b = Body::new(BodyKind::Star, 1.0, c.scale).at(x, v);
        b.temp = [4300.0, 6000.0, 9500.0][i];
        c.add(b);
    }
}
fn clash(q: &Recipe, c: &mut Cosmos) {
    c.laws = Laws { c: 0.2513, softening: 0.6, relativity: false, ..Laws::default() };
    let n = q.grains;
    let mut r = Rng::new(q.seed);
    let a = v3(0.25, 1.0, 0.1).norm();
    let b = v3(r.range(-0.8, 0.8), r.range(0.3, 1.0), r.range(-0.8, 0.8)).norm();
    c.obey(&Cmd::Galaxy { pos: flat(-62.0, -30.0), vel: flat(9.5, 1.5), mass: 90.0, radius: 46.0, axis: a.ext(0.0), count: n * 6 / 10, tint: 0x01A8_C4FF, seed: q.seed ^ 1 });
    c.obey(&Cmd::Galaxy { pos: flat(76.0, 39.0), vel: flat(-13.5, -2.0), mass: 60.0, radius: 36.0, axis: b.ext(0.0), count: n * 4 / 10, tint: 0x01FF_D9B0, seed: q.seed ^ 2 });
}
fn feast(q: &Recipe, c: &mut Cosmos) {
    c.scale = 8.0;
    let id = c.add(Body::new(BodyKind::Hole, 400.0, 1.0));
    c.obey(&Cmd::Ring { id, inner: 0.36, outer: 1.9, count: q.grains * 2 / 3, tint: 0x02FF_B070, seed: q.seed, tilt: 0.0 });
    let gm = c.laws.big_g() * 400.0;
    let (x, v) = orbit::state(3.2, 0.86, 0.35, 0.4, 0.0, 2.6, gm);
    c.add(Body::new(BodyKind::Star, 1.3, c.scale).at(x.ext(0.0), v.ext(0.0)));
    let (x, v) = orbit::state(5.0, 0.2, -0.2, 2.0, 0.0, 0.5, gm);
    c.add(Body::new(BodyKind::Star, 0.6, c.scale).at(x.ext(0.0), v.ext(0.0)));
}
fn moon(q: &Recipe, c: &mut Cosmos) {
    c.laws = Laws { c: 1.0, softening: 1e-9, relativity: false, ..Laws::default() };
    let mut r = Rng::new(q.seed);
    let g = c.laws.big_g();
    c.add(Body::new(BodyKind::Star, 1.0, 1.0));
    let (p, v) = (V4::X, V4::Z * -m::TAU);
    let mut e = Body::new(BodyKind::Ocean, 2.7e-6, 1.0).at(p, v);
    e.spin = 2600.0;
    let mut t = Body::new(BodyKind::Rock, 0.45e-6, 1.0);
    // It arrives at a little more than the speed of falling, and off the middle.
    let far = 7.0e-4;
    let meet = (e.radius + t.radius) * r.range(0.62, 0.74);
    let fast = (2.0 * g * (e.mass + t.mass) / far).sqrt() * 1.35;
    // Falling bends its way: this is how far beside it has to aim to pass the middle at `meet`.
    let deep = g * (e.mass + t.mass);
    let beside = meet * (fast * fast - 2.0 * deep / far + 2.0 * deep / meet).sqrt() / fast;
    let from = v4((far * far - beside * beside).sqrt(), 0.0, beside, 0.0);
    t = t.at(p + from, v + v4(-fast, 0.0, 0.0, 0.0));
    (e.look, t.look) = (r.next_u32() | 1, r.next_u32() | 1);
    c.add(e);
    c.add(t);
}
fn birth(q: &Recipe, c: &mut Cosmos) {
    c.scale = 110.0;
    c.laws.relativity = false;
    c.laws.collide = Collide::Merge;
    c.max_sub = 8;
    let mut s = Body::new(BodyKind::Star, 1.0, 1.0);
    s.radius *= 9.0;
    let id = c.add(s);
    c.obey(&Cmd::Ring { id, inner: 0.7, outer: 4.4, count: q.grains / 2, tint: 0x01D0_A070, seed: q.seed, tilt: 0.0 });
    let mut r = Rng::new(q.seed ^ 77);
    for _ in 0..240 {
        let a = (0.8 * 0.8 + (4.2 * 4.2 - 0.64) * r.f64()).sqrt();
        let cold = a > 2.6;
        let mass = 4e-6 * m::exp(r.gauss() * 0.7) * if cold { 2.5 } else { 1.0 };
        let (x, v) = orbit::state(a, r.f64() * 0.09, r.gauss() * 0.006, r.f64() * m::TAU, r.f64() * m::TAU, r.f64() * m::TAU, c.laws.big_g());
        c.add(Body::new(if cold { BodyKind::Ice } else { BodyKind::Rock }, mass, c.scale).at(x.ext(0.0), v.ext(0.0)));
    }
    settle(c);
}
fn rings(q: &Recipe, c: &mut Cosmos) {
    c.laws = Laws { c: 1.0, softening: 1e-8, relativity: false, ..Laws::default() };
    let g = c.laws.big_g();
    c.add(Body::new(BodyKind::Star, 1.0, 1.0).at(V4::X * -9.0, V4::ZERO));
    let mut p = Body::new(BodyKind::Gas, 6e-4, 1.0).at(V4::ZERO, V4::Z * (g / 9.0).sqrt());
    p.spin = 4000.0;
    let v0 = p.vel;
    let id = c.add(p);
    c.obey(&Cmd::Ring { id, inner: 7.6e-4, outer: 1.75e-3, count: q.grains, tint: 0x01D8_C4A4, seed: q.seed, tilt: 0.0 });
    // Heavier than real shepherds, so that one need not wait a thousand years.
    for (a, mass, k) in [(1.98e-3, 2.4e-8, 0.4), (1.33e-3, 3.5e-9, 2.6), (3.4e-3, 9e-8, 4.4)] {
        let (x, v) = orbit::state(a, 0.0, 0.0, 0.0, 0.0, k, g * 6e-4);
        c.add(Body::new(BodyKind::Ice, mass, 1.0).at(x.ext(0.0), v0 + v.ext(0.0)));
    }
}
fn swarm(q: &Recipe, c: &mut Cosmos) {
    c.scale = 3.0;
    c.laws = Laws { relativity: false, softening: 0.05, collide: Collide::Merge, ..Laws::default() };
    c.max_sub = 6;
    let mut r = Rng::new(q.seed);
    // A Plummer sphere: the one shape whose speeds are known exactly.
    let n = 300;
    let masses: Vec<f64> = (0..n).map(|_| 0.22 * m::pow(1.0 - r.f64() * 0.985, -0.62).min(24.0)).collect();
    let total: f64 = masses.iter().sum();
    let a = 5.0;
    for mass in masses {
        let rr = a / (m::pow(r.range(0.02, 0.96), -2.0 / 3.0) - 1.0).max(1e-3).sqrt();
        let esc = (2.0 * c.laws.big_g() * total).sqrt() * m::pow(rr * rr + a * a, -0.25);
        let q = loop { let q = r.f64(); if r.f64() * 0.1 < q * q * m::pow(1.0 - q * q, 3.5) { break q } };
        c.add(Body::new(BodyKind::Star, mass, c.scale).at((r.unit3() * rr).ext(0.0), (r.unit3() * (q * esc)).ext(0.0)));
    }
    settle(c);
}
fn four(q: &Recipe, c: &mut Cosmos) {
    // Gauss's theorem in four dimensions: the pull thins with the cube of the distance.
    c.laws = Laws { dim: 4, force: Force::Power(3.0), relativity: false, ..Laws::default() };
    c.scale = 30.0;
    let mut s = Body::new(BodyKind::Star, 1.0, 1.0);
    s.radius *= 14.0;
    c.add(s);
    let mut r = Rng::new(q.seed);
    let g = c.laws.big_g();
    for (i, a) in [0.7, 1.05, 1.5, 2.1, 2.9].into_iter().enumerate() {
        // In a cubic law a circular orbit is a knife's edge: v = √(GM)/r.
        let (s, k) = m::sincos(r.f64() * m::TAU);
        let speed = g.sqrt() / a * [1.002, 0.985, 1.008, 0.97, 1.02][i];
        let tip = r.range(-0.5, 0.5);
        let (sw, cw) = m::sincos(tip);
        c.add(Body::new([BodyKind::Rock, BodyKind::Ocean, BodyKind::Rock, BodyKind::Gas, BodyKind::Ice][i], [2e-6, 3e-6, 1e-6, 6e-4, 8e-6][i], c.scale).at(v4(k * a, 0.0, s * a, 0.0), v4(s * speed * cw, 0.0, -k * speed * cw, speed * sw)));
    }
}
fn torus(q: &Recipe, c: &mut Cosmos) {
    c.scale = 26.0;
    c.laws = Laws { shape: Shape::Torus(8.0), collide: Collide::Merge, relativity: false, softening: 0.02, ..Laws::default() };
    let mut r = Rng::new(q.seed);
    for i in 0..46 {
        let p = V3 { x: r.range(-4.0, 4.0), y: r.range(-4.0, 4.0), z: r.range(-4.0, 4.0) };
        let big = i < 2;
        let kind = if big { BodyKind::Star } else { *r.pick(&[BodyKind::Rock, BodyKind::Ocean, BodyKind::Ice, BodyKind::Gas]) };
        let mass = if big { 0.35 } else if kind == BodyKind::Gas { 8e-4 } else { 3e-6 };
        let mut b = Body::new(kind, mass, c.scale).at(p.ext(0.0), (r.unit3() * r.range(0.3, 2.2)).ext(0.0));
        if big { b.radius *= 0.35 }
        c.add(b);
    }
    settle(c);
    for b in &mut c.bodies { b.pos = c.laws.shape.nearest(b.pos) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_spacetime::World;

    fn run(id: &str, ticks: u32) -> (Cosmos, Cosmos) {
        let q = Recipe::new(find(id).unwrap(), 5, 1200);
        let a = q.build();
        assert_eq!(a.hash(), q.build().hash(), "{id}: a recipe has one outcome");
        let mut b = a.clone();
        let i = Input { dt: q.scene().rate / 60.0, cmds: vec![] };
        for _ in 0..ticks { b.tick(&i) }
        (a, b)
    }
    #[test] fn every_beginning_lives() {
        for s in &SCENES {
            let (a, b) = run(s.id, 400);
            assert!(b.bodies.iter().all(|b| b.pos.is_finite() && b.vel.is_finite() && b.mass > 0.0), "{}", s.id);
            assert!((b.total_mass() - a.total_mass()).abs() <= a.total_mass() * 1e-9, "{} lost mass", s.id);
            // Units keep Newton's constant.
            assert!((s.unit.au.powi(3) / (s.unit.sun * s.unit.year.powi(2)) - 1.0).abs() < 2e-3, "{}", s.id);
        }
    }
    #[test] fn three_suns_keep_dancing() {
        let q = Recipe::new(find("eight").unwrap(), 1, 0);
        let a = q.build();
        let mut b = a.clone();
        // One figure takes 6.3259 / 2π years.
        let n = 1200;
        for _ in 0..n * 5 { b.tick(&Input { dt: 6.325_913_98 / m::TAU / n as f64, cmds: vec![] }) }
        for (x, y) in a.bodies.iter().zip(&b.bodies) { assert!((x.pos - y.pos).len() < 0.03, "{:?} {:?}", x.pos, y.pos) }
    }
    #[test] fn galaxies_meet_and_merge() {
        let (a, b) = run("clash", 60 * 36);
        let far = |c: &Cosmos| if c.bodies.len() < 2 { 0.0 } else { (c.bodies[0].pos - c.bodies[1].pos).len() };
        assert!(far(&a) > 130.0 && far(&b) < 60.0, "{} {}", far(&a), far(&b));
        assert!(b.dust.len() * 10 > a.dust.len() * 9);
    }
    #[test] fn a_star_too_close_is_torn_apart() {
        let q = Recipe::new(find("feast").unwrap(), 5, 600);
        let mut c = q.build();
        let mut torn = false;
        for _ in 0..60 * 12 { c.tick(&Input { dt: q.scene().rate / 60.0, cmds: vec![] }); torn |= c.events.iter().any(|e| matches!(e, Event::TidalBreak { .. })) }
        assert!(torn);
        assert_eq!(c.bodies.iter().filter(|b| b.kind == BodyKind::Hole).count(), 1);
    }
    #[test] fn every_seed_makes_a_moon() {
        for seed in 1..=40 {
            let q = Recipe::new(find("moon").unwrap(), seed, 0);
            let mut c = q.build();
            let mut hit = 0;
            for k in 0..60 * 30 { c.tick(&Input { dt: q.scene().rate / 60.0, cmds: vec![] }); if hit == 0 && c.events.iter().any(|e| matches!(e, Event::Impact { vapour: true, .. })) { hit = k } }
            let e = c.bodies.iter().filter(|b| b.kind != BodyKind::Star).max_by(|a, b| a.mass.total_cmp(&b.mass)).unwrap().clone();
            let mut bound: Vec<(f64, f64)> = c.bodies.iter().filter(|b| b.id != e.id && b.kind != BodyKind::Star).filter(|b| 0.5 * (b.vel - e.vel).len2() < c.laws.big_g() * e.mass / (b.pos - e.pos).len()).map(|b| (b.mass, (b.pos - e.pos).len() / e.radius)).collect();
            bound.sort_by(|a, b| b.0.total_cmp(&a.0));
// Ours has 3.7e-8 of the mass of the Sun.
            assert!(hit > 0 && e.mass > 2.7e-6 && bound.first().is_some_and(|b| b.0 > 1e-8 && b.0 < 1.2e-7), "{seed}: {hit} {} {bound:?}", e.mass);
        }
    }
    #[test] fn pebbles_become_planets() {
        let (a, b) = run("birth", 60 * 16);
        assert!(b.bodies.len() * 2 < a.bodies.len(), "{} {}", a.bodies.len(), b.bodies.len());
        let big = b.bodies.iter().filter(|b| b.kind != BodyKind::Star).map(|b| b.mass).fold(0.0, f64::max);
        assert!(big > 3e-5, "{big}");
    }
    #[test] fn no_orbit_lasts_in_four_dimensions() {
        let (a, b) = run("four", 60 * 30);
        // Every planet has fallen in or gone far from where it began.
        let start: Vec<(u32, f64)> = a.bodies[1..].iter().map(|p| (p.id, (p.pos - a.bodies[0].pos).len())).collect();
        let mut lost = 0;
        for (id, r) in &start { match b.get(*id) { None => lost += 1, Some(p) => { let q = (p.pos - b.bodies[0].pos).len(); if !(0.6..1.6).contains(&(q / r)) { lost += 1 } } } }
        assert!(lost >= 4, "{lost}");
    }
}
