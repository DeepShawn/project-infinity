//! Star systems: what orbits a star, and what it is like there.

use crate::{names, planet::{Air, Climate, Land}, rules::Rules};
use inf_core::{Quat, Rng, V3, V4, hash::seed, m};
use inf_physics::{cosmos::{Body, BodyKind, Cosmos, Laws, natural_radius, star_luminosity, star_temperature}, force::Force, orbit};

pub const EARTH: f64 = 3.003e-6;
/// Metres per astronomical unit.
pub const AU: f64 = 1.495_978_707e11;

#[derive(Clone, Debug)]
pub struct Star { pub seed: u64, pub name: String, pub kind: BodyKind, pub mass: f64, pub temp: f64, pub lum: f64 }
#[derive(Clone, Copy, Debug)]
pub struct Ring { pub inner: f64, pub outer: f64, pub hue: f32, pub dense: f32 }
#[derive(Clone, Debug)]
pub struct Planet {
    pub seed: u64, pub name: String, pub kind: BodyKind, pub mass: f64,
    /// Orbit around the star (or, for moons, around the planet), lengths in AU.
    pub a: f64, pub e: f64, pub inc: f64, pub node: f64, pub arg: f64, pub mean: f64,
    /// Axis tilt in radians and length of the day in hours.
    pub tilt: f64, pub day: f64,
    pub ring: Option<Ring>, pub moons: Vec<Planet>,
    pub land: Land,
}
impl Planet {
    /// Real radius in metres.
    pub fn radius(&self) -> f64 { self.land.radius }
    pub fn axis(&self) -> V3 { let mut r = Rng::new(self.seed ^ 0xa815); let a = r.range(0.0, m::TAU); Quat::axis_angle(inf_core::v3(m::cos(a), 0.0, m::sin(a)), self.tilt).rot(V3::Y) }
}
#[derive(Clone, Debug)]
pub struct System {
    pub seed: u64, pub name: String, pub stars: Vec<Star>, /** Separation of a double star, AU. */ pub apart: f64,
    pub planets: Vec<Planet>, pub belt: Option<(f64, f64)>,
    /// Inner and outer edge of the zone where water is liquid, AU.
    pub mild: (f64, f64),
}

fn climate(lum: f64, a: f64, air: f64) -> f64 { 255.0 * m::pow(lum, 0.25) / a.sqrt() * (1.0 + 0.13 * air) }

fn world(sd: u64, name: String, mass: f64, a: f64, lum: f64, snow: f64, r: &mut Rng, moon: bool) -> (BodyKind, Land) {
    let me = mass / EARTH;
    if me > 9.0 { let l = Land::new(sd, name, Climate::Gas, natural_radius(BodyKind::Gas, mass) * AU, climate(lum, a, 0.0), 0.0, Air::gas(r)); return (BodyKind::Gas, l) }
    let air = if me < 0.08 { 0.0 } else { (me.min(3.0) * r.range(0.3, 1.8)).min(3.0) };
    let t = climate(lum, a, air);
    let wet = if a > snow { 0.9 } else { r.range(0.0, 1.0) };
    let c = if t > 640.0 { Climate::Lava } else if t < 238.0 { if wet > 0.35 || moon { Climate::Ice } else { Climate::Rock } } else if air < 0.05 { Climate::Rock } else if (262.0..325.0).contains(&t) && wet > 0.18 { Climate::Garden } else if t > 325.0 && air > 1.2 { Climate::Steam } else { Climate::Desert };
    let kind = match c { Climate::Garden => BodyKind::Ocean, Climate::Ice => BodyKind::Ice, _ => BodyKind::Rock };
    (kind, Land::new(sd, name, c, natural_radius(kind, mass) * AU, t, wet, Air::new(c, air, t, r)))
}

impl System {
    pub fn new(sd: u64, rules: &Rules) -> System {
        let mut r = Rng::new(sd ^ 0x515);
        let name = names::star(sd);
        let odd = r.f64();
        let mass = (0.32 * m::pow(1.0 - 0.985 * r.f64(), -0.75)).clamp(0.12, 14.0);
        let mut stars = vec![];
        let star = |i: u64, mass: f64, kind: BodyKind, name: String| match kind {
            BodyKind::Star => Star { seed: seed(sd, i), name, kind, mass, temp: star_temperature(mass), lum: star_luminosity(mass) },
            _ => Star { seed: seed(sd, i), name, kind, mass, temp: if kind == BodyKind::Neutron { 600_000.0 } else { 0.0 }, lum: if kind == BodyKind::Hole { 0.6 } else { 0.05 } },
        };
        let mut apart = 0.0;
        if odd < 0.05 { stars.push(star(0, r.range(6.0, 30.0), BodyKind::Hole, name.clone())) }
        else if odd < 0.09 { stars.push(star(0, r.range(1.3, 2.0), BodyKind::Neutron, name.clone())) }
        else {
            stars.push(star(0, mass, BodyKind::Star, name.clone()));
            if odd > 0.86 { apart = r.range(0.08, 0.25); stars.push(star(1, mass * r.range(0.3, 0.95), BodyKind::Star, format!("{name}伴"))) }
        }
        let lum: f64 = stars.iter().map(|s| s.lum).sum();
        let total: f64 = stars.iter().map(|s| s.mass).sum();
        let mild = (0.95 * lum.sqrt(), 1.55 * lum.sqrt());
        let snow = 2.7 * lum.sqrt();
        let mut s = System { seed: sd, name: name.clone(), stars, apart, planets: vec![], belt: None, mild };
        let mut a = (0.22 * lum.sqrt()).max(0.06).max(4.5 * apart) * r.range(0.8, 1.4);
        let count = r.below(6) as usize + 3;
        for i in 0..count {
            let ps = seed(sd ^ 0x91a, i as u64);
            let mut q = Rng::new(ps);
            let icy = a > snow;
            let me = if icy && q.chance(0.62) { m::exp(q.range(m::ln(12.0), m::ln(600.0))) } else { m::exp(q.range(m::ln(0.12), m::ln(5.0))) };
            // Keep neighbours at least a dozen mutual Hill radii apart.
            let hill = a * m::cbrt(me * EARTH / (3.0 * total));
            if let Some(p) = s.planets.last() && a - p.a < 12.0 * (hill + p.a * m::cbrt(p.mass / (3.0 * total))) { a = p.a * r.range(1.5, 1.9); }
            if a > snow * 14.0 { break }
            if i > 1 && s.belt.is_none() && icy && r.chance(0.6) { s.belt = Some((a * 0.94, a * 1.08)); a *= 1.7; continue }
            let pname = names::planet(&name, s.planets.len());
            let mass = me * EARTH;
            let (kind, land) = world(ps, pname.clone(), mass, a, lum, snow, &mut q, false);
            let mut p = Planet { seed: ps, name: pname.clone(), kind, mass, a, e: 0.05 * q.f64() * q.f64(), inc: 0.03 * q.gauss(), node: q.range(0.0, m::TAU), arg: q.range(0.0, m::TAU), mean: q.range(0.0, m::TAU), tilt: 0.45 * q.gauss().abs(), day: q.range(9.0, 40.0), ring: None, moons: vec![], land };
            let rad = natural_radius(kind, mass);
            if (kind == BodyKind::Gas && q.chance(0.55)) || q.chance(0.05) { p.ring = Some(Ring { inner: rad * q.range(1.3, 1.6), outer: rad * q.range(2.0, 2.6), hue: q.f64() as f32, dense: q.range(0.35, 0.95) as f32 }) }
            let hill = a * m::cbrt(mass / (3.0 * total));
            let moons = if kind == BodyKind::Gas { 1 + q.below(4) } else { (q.chance(0.55) && me > 0.4) as u32 };
            let mut ma = rad * q.range(4.0, 7.0).max(p.ring.map_or(0.0, |g| g.outer / rad * 1.4));
            for k in 0..moons {
                if ma > 0.3 * hill { break }
                let ms = seed(ps ^ 0x3003, k as u64);
                let mut w = Rng::new(ms);
                let mm = mass * if kind == BodyKind::Gas { m::exp(w.range(m::ln(2e-6), m::ln(9e-5))) } else { m::exp(w.range(m::ln(1e-3), m::ln(1.3e-2))) };
                let mn = names::moon(&pname, k as usize);
                let (mk, ml) = world(ms, mn.clone(), mm, a, lum, snow, &mut w, true);
                p.moons.push(Planet { seed: ms, name: mn, kind: mk, mass: mm, a: ma, e: 0.01 * w.f64(), inc: 0.04 * w.gauss(), node: w.range(0.0, m::TAU), arg: 0.0, mean: w.range(0.0, m::TAU), tilt: 0.02, day: 0.0, ring: None, moons: vec![], land: ml });
                ma *= w.range(1.6, 2.1);
            }
            s.planets.push(p);
            a *= r.range(1.45, 2.05);
        }
        let _ = rules;
        s
    }
    /// Which planet is the best place to look for company.
    pub fn garden(&self) -> Option<usize> { self.planets.iter().position(|p| p.land.climate == Climate::Garden) }
    /// The moving system: bodies in the order stars, then each planet followed by its moons.
    /// Ids are assigned in that order from 1 upwards.
    pub fn cosmos(&self, rules: &Rules) -> Cosmos {
        let mut c = Cosmos::new(self.seed);
        c.laws = Laws { g: rules.g, c: rules.c, force: Force::Power(rules.power), ..Laws::default() };
        c.scale = 1.0;
        let gm = c.laws.big_g();
        let total: f64 = self.stars.iter().map(|s| s.mass).sum();
        let up = |v: V3| v.ext(0.0);
        for (i, s) in self.stars.iter().enumerate() {
            let mut b = Body::new(s.kind, s.mass, c.scale);
            if s.kind == BodyKind::Star { b.temp = s.temp }
            if self.stars.len() == 2 {
                let other = self.stars[1 - i].mass / total;
                let v = (gm * total / self.apart).sqrt();
                let sg = if i == 0 { 1.0 } else { -1.0 };
                b = b.at(V4::X * (sg * self.apart * other), V4::Z * (-sg * v * other));
            }
            b.look = s.seed as u32;
            c.add(b);
        }
        let speed = |mu: f64, p: &Planet| {
            let (mut x, mut v) = orbit::state(p.a, p.e, p.inc, p.node, p.arg, p.mean, mu);
            // Other force laws need other circular speeds; keep the shape of the orbit.
            if rules.power != 2.0 { v = v * (m::pow(x.len(), 1.0 - rules.power) / (1.0 / x.len())).sqrt() }
            if !x.is_finite() { x = V3::X * p.a }
            (x, v)
        };
        for p in &self.planets {
            let (x, v) = speed(gm * (total + p.mass), p);
            let mut b = Body::new(p.kind, p.mass, c.scale).at(up(x), up(v));
            b.look = p.seed as u32;
            c.add(b);
            for q in &p.moons {
                let (y, w) = speed(gm * (p.mass + q.mass), q);
                let mut b = Body::new(q.kind, q.mass, c.scale).at(up(x + y), up(v + w));
                b.look = q.seed as u32;
                c.add(b);
            }
        }
        // Put the centre of mass at rest in the middle, or the whole system would drift away.
        let mt = c.total_mass();
        let (x, v) = (c.bodies.iter().fold(V4::ZERO, |s, b| s + b.pos * b.mass) / mt, c.momentum() / mt);
        for b in &mut c.bodies { b.pos -= x; b.vel -= v }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_physics::cosmos::Event;
    #[test] fn generated_systems_are_stable() {
        // Several years are hundreds of turns for the inner planets and thousands for moons.
        let rules = Rules::home();
        let mut planets = 0;
        for sd in 0..8u64 {
            let s = System::new(seed(1, sd), &rules);
            assert!(!s.planets.is_empty());
            let mut c = s.cosmos(&rules);
            let r0: Vec<f64> = s.planets.iter().map(|p| p.a).collect();
            let hits = { let mut n = 0; c.max_sub = 512; for _ in 0..1000 { c.advance(0.003, None); n += c.events.iter().filter(|e| matches!(e, Event::Impact { .. } | Event::Absorb { .. } | Event::TidalBreak { .. })).count(); c.events.clear() } n };
            assert_eq!(hits, 0, "system {sd} lost something");
            let mut id = s.stars.len() as u32 + 1;
            for (p, a) in s.planets.iter().zip(&r0) {
                let b = c.get(id).unwrap();
                let d = (b.pos - if s.stars.len() == 1 { c.get(1).unwrap().pos } else { V4::ZERO }).len();
                assert!((d / a - 1.0).abs() < 0.03 + 1.2 * p.e + 0.5 * s.apart / a, "system {sd} {}: {a} → {d}", p.name);
                id += 1 + p.moons.len() as u32;
                planets += 1;
            }
        }
        assert!(planets > 25, "{planets}");
    }
    #[test] fn gardens_exist_and_are_mild() {
        let rules = Rules::home();
        let s: Vec<System> = (0..200).map(|i| System::new(i, &rules)).collect();
        let n = s.iter().filter(|s| s.garden().is_some()).count();
        assert!((20..150).contains(&n), "{n} of 200");
        for s in &s { if let Some(i) = s.garden() { assert!((255.0..330.0).contains(&s.planets[i].land.temp)) } }
        assert!(s.iter().any(|s| s.stars[0].kind == BodyKind::Hole));
    }
}
