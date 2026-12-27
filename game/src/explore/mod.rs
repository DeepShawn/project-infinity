//! The ring of scales: one camera that travels from the rim of a universe down to a proton, inside
//! of which lies the next universe. After three of them one is back where one started.
//!
//! [`Explorer`] is the traveller: a place (a [`Path`]), a distance to it, and a direction. It knows
//! nothing of pictures; [`view`] turns it into layers for the renderer.

pub mod beasts;
pub mod folk;
pub mod ground;
pub mod micro;
pub mod path;
pub(crate) mod port;
pub mod quest;
pub mod ride;
pub mod sight;
pub mod town;
pub mod view;
pub mod wild;

use ground::Feet;
use inf_core::{Quat, V3, clamp01, damp, hash, lerp, m, smoothstep, v3};
use inf_physics::cosmos::BodyKind;
use inf_universe::{galaxy::{Form, Galaxy}, planet::{Climate, Land}, rules::Rules, stars::{self, StarId}, system::{AU, EARTH, Planet, Star, System, Where}, web::Web};
use micro::Grain;
use path::*;

/// Decimal logarithms of the sizes in [`path`], in metres.
pub const LW: f64 = 24.477_121_254_719_66;
pub const LP: f64 = -15.075_720_713_938_118;
/// Where one universe gives way to the next: this many decades beyond its rim.
pub const RIM: f64 = 0.95;
/// The black hole in the middle of a galaxy has an address of its own.
pub const HEART: StarId = StarId { k: 255, x: 0, y: 0, z: 0 };
/// Suns to AU: the radius of a black hole's horizon.
const HORIZON: f64 = 1.974e-8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stage { Web, Galaxy, Stars, System, Planet, Ground, Crystal, Atom, Core }
impl Stage {
    pub const ALL: [Stage; 9] = [Stage::Web, Stage::Galaxy, Stage::Stars, Stage::System, Stage::Planet, Stage::Ground, Stage::Crystal, Stage::Atom, Stage::Core];
    pub fn name(self) -> &'static str { ["宇宙网", "星系", "星海", "恒星系", "行星", "大地", "晶体", "原子", "原子核"][self as usize] }
}

/// Galaxies come in clusters. A path names one by its knot in the web and, in the upper half of the
/// number, by its place in the cluster; the first is the chief one in the middle.
pub fn galaxy_seed(web: u64, code: u32) -> u64 { let s = Web::seed_of(web, (code & 0xffff) as usize); if code >> 16 == 0 { s } else { hash::seed(s, (code >> 16) as u64) } }
/// Where that galaxy lies relative to the chief one, in light years.
pub fn galaxy_place(web: u64, code: u32) -> V3 {
    if code >> 16 == 0 { return V3::ZERO }
    let mut r = inf_core::Rng::new(galaxy_seed(web, code) ^ 0x9a1);
    let u = r.range(0.04, 0.93);
    let d = (6.5e5 / (m::pow(u, -2.0 / 3.0) - 1.0).sqrt()).clamp(2.2e5, 3.2e6);
    r.unit3() * d
}
/// How many galaxies a cluster has.
pub const CLUSTER: u32 = 400;

/// A path with everything along it worked out.
pub struct Place { pub path: Path, pub seed: u64, pub rules: Rules, pub galaxy: Option<Galaxy>, pub system: Option<System>, pub land: Option<Land>, pub grain: Grain }
impl Place {
    /// The survey planet carries its tides into the open world, including
    /// visits by address and time reversal. Other worlds retain their datum.
    pub fn tide(&self, years: f64) -> Option<inf_universe::tide::Field> {
        let sys = self.system.as_ref()?;
        if sys.seed != crate::tide::SYSTEM || self.path.body != Some(crate::tide::BODY)
            || self.rules != Rules::home() { return None }
        Some(inf_universe::tide::Tide::at(sys, crate::tide::BODY, years, &self.rules)?.field)
    }
    pub fn new(home: u64, own: Option<Rules>, path: Path) -> Place {
        let (seed, rules) = universe(home, path.ring, own);
        let mut p = Place { path: Path { ring: path.ring % RING, ..Path::default() }, seed, rules, galaxy: None, system: None, land: None, grain: Grain::new(seed, None) };
        p.go(path);
        p
    }
    /// Changes the path within the same universe, working out only what is new.
    pub fn go(&mut self, to: Path) {
        let ring = self.path.ring;
        let old = std::mem::replace(&mut self.path, Path { ring, ..to });
        let to = &self.path;
        let mut new = to.knot != old.knot;
        if new { self.galaxy = to.knot.map(|k| Galaxy::new(galaxy_seed(self.seed, k), &self.rules)) }
        new |= to.star != old.star;
        if new { self.system = self.galaxy.as_ref().zip(to.star).map(|(g, s)| if s.k == HEART.k { heart(g) } else { System::new(s.seed(g), &self.rules) }) }
        new |= to.body != old.body;
        // An address may name a body that these laws have not made.
        if self.path.body.is_some_and(|b| !self.system.as_ref().is_some_and(|s| s.has(b))) { (self.path.body, self.path.spot) = (None, None) }
        let to = &self.path;
        if new {
            self.land = self.system.as_ref().zip(to.body).and_then(|(s, w)| s.planet(w)).map(|p| p.land.clone());
            self.grain = Grain::new(self.land.as_ref().map_or(self.seed, |l| l.seed), self.land.as_ref());
        }
    }
    pub fn planet(&self) -> Option<&Planet> { self.system.as_ref()?.planet(self.path.body?) }
    /// The black hole in focus: its horizon in AU.
    pub fn hole(&self) -> Option<f64> { match self.path.body { Some(Where::Star(i)) => self.system.as_ref()?.stars.get(i as usize).filter(|s| s.kind == BodyKind::Hole).map(|s| s.mass * HORIZON), _ => None } }
    /// Radius of the galaxy, as a power of ten of metres.
    pub fn wide(&self) -> f64 { self.galaxy.as_ref().map_or(20.7, |g| m::log10(g.radius * LY)) }
    /// Position of the chosen star in galactic radii, in the frame of the disc.
    pub fn star(&self, age: f64) -> V3 { self.galaxy.as_ref().zip(self.path.star).filter(|(_, s)| s.k != HEART.k).and_then(|(g, s)| s.place(g, age)).unwrap_or(V3::ZERO) }
    /// The lowest power of ten that can be reached from above: some things have no ground.
    pub fn floor(&self) -> f64 {
        let Some((s, w)) = self.system.as_ref().zip(self.path.body) else { return f64::NEG_INFINITY };
        let r = m::log10(s.radius(w).max(1e-12) * AU);
        match w {
            _ if self.hole().is_some() => f64::NEG_INFINITY,
            Where::Star(_) => r - 0.6,
            _ if self.land.as_ref().is_some_and(|l| l.climate == Climate::Gas) => r - 0.8,
            _ => f64::NEG_INFINITY,
        }
    }
    /// Distance in decades at which the way in to the next universe is crossed.
    fn gate(&self) -> f64 { self.hole().map_or(LP + RIM, |h| m::log10(h * AU * 1.12)) }
}
/// What lies at the centre of a galaxy.
fn heart(g: &Galaxy) -> System { System { seed: hash::seed(g.seed, 0x4ea7), name: format!("{}之心", g.name), stars: vec![Star { seed: hash::seed(g.seed, 1), name: format!("{}之心", g.name), kind: BodyKind::Hole, mass: g.hole, temp: 0.0, lum: 40.0 }], apart: 0.0, planets: vec![], belt: None, mild: (0.0, 0.0) } }

/// A place on a world where it is good to come down.
pub fn arrive(l: &Land, sd: u64) -> V3 { inf_life::grove::meadow(l, l.spot(sd)) }
/// The way to a living planet that is the same for everyone who asks: where journeys start, and
/// where one comes out when one leaves a universe one never entered.
pub fn cradle(seed: u64, rules: &Rules) -> Path {
    cradle_in(seed, rules, 0)
}
/// Start with the richest spiral of the selected knot. A knot of zero
/// retains the existing sequence, including the second-choice destination.
pub fn cradle_in(seed: u64, rules: &Rules, cluster: u16) -> Path {
    // The chief galaxy of a cluster is mostly an old ball of stars; a spiral among its companions
    // has the gas, the arms and the band across the night sky.
    let knot = (1..CLUSTER).map(|m| (m << 16) | cluster as u32).find(|k| matches!(Galaxy::new(galaxy_seed(seed, *k), rules).form, Form::Spiral | Form::Barred)).unwrap_or(cluster as u32);
    let g = Galaxy::new(galaxy_seed(seed, knot), rules);
    let mut r = inf_core::Rng::new(seed ^ 0xc4ad1e);
    let mut second = None;
    for i in 0..400 {
        let a = r.range(0.0, m::TAU);
        let q = r.range(0.32, 0.55);
        let Some(p) = stars::nearest(&g, 4 + (i % 3) as u8, v3(q * m::cos(a), 0.0, q * m::sin(a)), 0.0) else { continue };
        let s = System::new(p.id.seed(&g), rules);
        let to = |b: usize| Path { ring: 0, knot: Some(knot), star: Some(p.id), body: Some(Where::Planet(b as u8)), spot: None };
        if let Some(b) = s.garden() {
            let q = &s.planets[b];
            // A world to remember has a moon and about our weight.
            if !q.moons.is_empty() && (0.4..3.0).contains(&(q.mass / EARTH)) { return Path { spot: Some(arrive(&q.land, 3)), ..to(b) } }
            second.get_or_insert_with(|| Path { spot: Some(arrive(&q.land, 3)), ..to(b) });
        } else if second.is_none() && i > 200 && let Some(b) = s.planets.iter().position(|p| p.land.climate != Climate::Gas) { second = Some(Path { spot: Some(s.planets[b].land.spot(3)), ..to(b) }) }
    }
    second.unwrap_or(Path { knot: Some(cluster as u32), ..Path::default() })
}

/// A crystal on the ground, the way from the world of stones to that of atoms.
#[derive(Clone, Copy, Debug)]
pub struct Seed { /** Its corner, metres from the planet's centre. */ pub at: V3, /** From the crystal's frame to the planet's. */ pub turn: Quat, pub grown: f64 }
/// Side of that crystal's outermost level, metres, over two.
pub const UNIT: f64 = 0.11;

/// What the player wants during one step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Steer {
    /** Decades to go at once, inwards positive. */ pub zoom: f64, /** The ruler: −1 out … 1 in. */ pub push: f64, /** Turning round the thing in focus, radians. */ pub turn: [f64; 2], pub twist: f64,
    /** Right and ahead, −1 … 1. */ pub walk: [f64; 2], /** Turning one's head, radians. */ pub look: [f64; 2], /** Dragging the ground, as tangents of the view. */ pub pan: [f64; 2],
    /** Where the fingers spread, as tangents of the view. */ pub at: [f64; 2],
}
/// Where a flight ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal { pub lg: f64, pub rot: Option<Quat> }

pub struct Explorer {
    pub home: u64, pub own: Option<Rules>, pub here: Place,
    /// The universes one has come through, outermost first, and how each was turned relative to the next.
    pub outer: Vec<(Path, Quat)>, /** The one just outside, when it can be seen. */ pub shell: Option<(Place, Quat)>,
    /// Power of ten of the distance in metres, and its speed.
    pub lg: f64, pub vel: f64, /** Attitude of the camera; it looks along −z. Below the ground it is relative to the crystal. */ pub rot: Quat,
    /** Where the focus really is, minus where the camera looks, in units of the distance. */ pub slip: V3,
    pub feet: Option<Feet>, pub seed: Option<Seed>,
    pub goal: Option<Goal>, pub route: Vec<(Path, Goal)>, /** Whether the flight ends at the spot in the path, and when the sun stands well there. */ pub landing: bool, pub dawn: Option<f64>, /** Which way to look once there. */ pub view: V3,
    /// For a town, come in along the avenue and keep the square in view.
    avenue: Option<V3>,
    pub years: f64, pub age: f64, /** How far the universe has grown. */ pub growth: f64, /** The player's hand on the clock. */ pub pace: f64,
    /// Knots of the webs that are known, by ring.
    pub knots: [Vec<V3>; RING as usize],
    /// How often the ring was closed inwards, and how many borders were crossed.
    pub loops: u32, pub crossed: i32,
    /// Eye and axes of a camera that goes after somebody, in the planet's frame.
    pub mount: Option<(V3, [V3; 3])>,
}

fn weigh(d: f64, size: f64, a: f64, b: f64) -> f64 { 1.0 - smoothstep(m::ln(a), m::ln(b), m::ln((d / size.max(1e-300)).max(1e-300))) }
/// An attitude that sees a thing from this direction.
pub fn facing(back: V3, up: V3) -> Quat { let r = up.cross(back); let r = if r.len2() < 1e-9 { back.any_perp() } else { r.norm() }; Quat::from_basis(r, back.cross(r), back) }
/// The direction from which a crystal is looked at.
pub fn diagonal() -> V3 { V3::splat(1.0).norm() }

impl Explorer {
    pub fn new(home: u64, own: Option<Rules>) -> Explorer {
        Explorer { home, own, here: Place::new(home, own, Path::default()), outer: vec![], shell: None, lg: LW + 0.57, vel: 0.0, rot: facing(v3(0.25, 0.3, 1.0).norm(), V3::Y), slip: V3::ZERO, feet: None, seed: None, goal: None, route: vec![], landing: false, avenue: None, dawn: None, view: V3::ZERO, years: 0.0, age: 0.0, growth: 1.0, pace: 1.0, knots: Default::default(), loops: 0, crossed: 0, mount: None }
    }
    pub fn at(a: &Address) -> Explorer {
        let mut e = Explorer::new(a.seed, a.rules);
        e.here = Place::new(a.seed, a.rules, a.path.clone());
        e.outer = a.outer.iter().map(|p| (p.clone(), Quat::ID)).collect();
        (e.lg, e.rot, e.years, e.age) = (a.lg.clamp(LP + RIM, LW + RIM), a.rot.norm(), a.years, a.age);
        if let (Some(l), Some(dir)) = (&e.here.land, a.path.spot) && e.lg < m::log10(l.radius) && e.lg > -14.0 {
            let dir = if dir.len2() > 0.5 { dir.norm() } else { V3::X };
            let f = a.fwd - dir * a.fwd.dot(dir);
            let mut f = Feet { dir, fwd: if f.len2() > 1e-9 { f.norm() } else { dir.any_perp() }, pitch: a.pitch, ground: 0.0 };
            f.ground = footing(l, dir, 1.0, e.here.tide(e.years));
            e.feet = Some(f);
        }
        e
    }
    pub fn address(&self) -> Address {
        let mut path = self.here.path.clone();
        if let Some(f) = &self.feet { path.spot = Some(f.dir) }
        Address { seed: self.home, rules: self.own, path, outer: self.outer.iter().map(|o| o.0.clone()).collect(), lg: self.lg, rot: self.rot, years: self.years, age: self.age, fwd: self.feet.map_or(V3::Y, |f| f.fwd), pitch: self.feet.map_or(0.0, |f| f.pitch) }
    }
    /// Distance to the thing in focus, metres. Above a body it counts from the surface.
    pub fn d(&self) -> f64 { m::pow(10.0, self.lg) }
    pub fn axes(&self) -> [V3; 3] { [self.rot.rot(V3::X), self.rot.rot(V3::Y), self.rot.rot(V3::Z)] }
    pub fn ring(&self) -> u32 { self.here.path.ring }
    /// The universe inside the matter of this one: its place on the ring, and its seed.
    pub fn inner(&self) -> (u32, u64) { let k = (self.ring() + 1) % RING; (k, universe(self.home, k, self.own).0) }
    pub fn stage(&self) -> Stage {
        let lg = self.lg;
        let w = self.here.wide();
        let size = self.here.system.as_ref().zip(self.here.path.body).map(|(s, b)| m::log10(s.radius(b).max(1e-12) * AU));
        if lg > w + 1.6 { Stage::Web } else if lg > w - 1.4 { Stage::Galaxy } else if lg > 15.2 { Stage::Stars }
        else if size.is_none_or(|r| lg > r + 1.5) { Stage::System } else if self.here.land.is_none() || lg > size.unwrap_or(0.0) - 0.9 { Stage::Planet }
        else if lg > -0.35 { Stage::Ground } else if lg > -8.7 { Stage::Crystal } else if lg > -12.4 { Stage::Atom } else { Stage::Core }
    }
    /// Attitude of the planet in focus, from its own frame to that of space.
    pub fn spin(&self) -> Quat { match (&self.here.system, self.here.path.body) { (Some(s), Some(w)) => s.turn(w, self.years, &self.here.rules), _ => Quat::ID } }

    // ---- where the camera is, in the units of every stage ----------------------------------------
    /// In radii of the universe.
    pub fn web_eye(&self) -> V3 {
        let d = m::pow(10.0, self.lg - LW);
        self.knot() * weigh(d, 1.0, 0.12, 1.1) + (self.slip + self.axes()[2]) * d
    }
    /// Where the galaxy in focus lies, in radii of the universe.
    pub fn knot(&self) -> V3 { self.here.path.knot.map_or(V3::ZERO, |k| self.knots[self.ring() as usize].get(k as usize & 0xffff).copied().unwrap_or(V3::ZERO) + galaxy_place(self.here.seed, k) * (LY / WEB)) }
    /// In light years from the middle of the cluster of galaxies.
    pub fn cluster_eye(&self) -> V3 {
        let Some(k) = self.here.path.knot else { return V3::ZERO };
        let c = galaxy_place(self.here.seed, k);
        if self.lg > self.here.wide() + 1.0 { (self.web_eye() - self.knot()) * (WEB / LY) + c } else { self.galaxy_eye() * self.here.galaxy.as_ref().map_or(1.0, |g| g.radius) + c }
    }
    /// In galactic radii from the galaxy's centre; axes as in space.
    pub fn galaxy_eye(&self) -> V3 {
        let Some(g) = &self.here.galaxy else { return V3::ZERO };
        let d = m::pow(10.0, self.lg) / (g.radius * LY);
        inf_renderer::deep::in_disc(g, self.here.star(self.age)) * weigh(d, 1.0, 0.12, 1.5) + (self.slip + self.axes()[2]) * d
    }
    /// The thing in focus, in AU from the centre of the system.
    pub fn focus(&self) -> V3 {
        let (Some(s), Some(w)) = (&self.here.system, self.here.path.body) else { return V3::ZERO };
        let d = self.d() / AU;
        let r = &self.here.rules;
        let at = |w| s.place(w, self.years, r);
        match w {
            Where::Star(_) => at(w) * weigh(d, s.apart, 0.5, 4.0),
            Where::Planet(i) => at(w) * weigh(d, s.planets[i as usize].a, 0.4, 3.0),
            Where::Moon(i, k) => { let p = &s.planets[i as usize]; at(Where::Planet(i)).lerp(at(w), weigh(d, p.moons[k as usize].a, 0.5, 4.0)) * weigh(d, p.a, 0.4, 3.0) }
        }
    }
    /// In AU from the centre of the system.
    pub fn system_eye(&self) -> V3 {
        let d = self.d() / AU;
        let size = match (&self.here.system, self.here.path.body) { (Some(s), Some(w)) if self.here.hole().is_none() => s.radius(w), _ => 0.0 };
        if let (Some(f), Some(l)) = (&self.feet, &self.here.land) { let _ = f; return self.focus() + self.spin().rot(self.land_eye()) * (1.0 / AU) + V3::ZERO * l.radius }
        self.focus() + (self.slip + self.axes()[2]) * d + self.axes()[2] * size
    }
    /// How far the camera has left the walker's eyes for the crystal: 0 … 1.
    pub fn stoop(&self) -> f64 { if self.seed.is_some() { 1.0 - smoothstep(-0.32, 0.2, self.lg) } else { 0.0 } }
    /// In metres from the planet's centre, in the frame that turns with it.
    pub fn land_eye(&self) -> V3 {
        if let Some(q) = &self.mount { return q.0 }
        let (Some(f), Some(l)) = (&self.feet, &self.here.land) else { return V3::ZERO };
        let h = self.d();
        // Seen from far above, hills do not lift the camera.
        let up = f.dir * (l.radius + f.ground * (1.0 - smoothstep(0.05, 0.5, h / l.radius)) + h.max(1.62));
        match &self.seed { Some(s) if self.lg < 0.2 => up.lerp(s.at + s.turn.rot(self.axes()[2]) * h, self.stoop()), _ => up }
    }
    pub fn land_axes(&self) -> [V3; 3] {
        if let Some(q) = &self.mount { return q.1 }
        let (Some(f), Some(l)) = (&self.feet, &self.here.land) else { return [V3::X, V3::Y, V3::Z] };
        let a = f.axes(self.d().max(1.62), l.radius);
        let t = self.stoop();
        match &self.seed { Some(s) if t > 0.0 => { let q = Quat::from_basis(a[0], a[1], a[2]).slerp(s.turn * self.rot, t); [q.rot(V3::X), q.rot(V3::Y), q.rot(V3::Z)] } _ => a }
    }
    /// Camera of the crystal, in halves of its side: position and axes, set back by whole levels.
    pub fn crystal(&self) -> (V3, [V3; 3]) {
        let (e, q) = micro::wind(self.d());
        let (at, axes) = match (&self.seed, &self.feet) {
            (Some(s), Some(_)) if self.lg > -0.5 => { let k = s.turn.conj(); (k.rot(self.land_eye() - s.at) * (e / self.d()), self.land_axes().map(|a| k.rot(a))) }
            _ => (self.axes()[2] * e, self.axes()),
        };
        (q.rot(at), axes.map(|a| q.rot(a)))
    }
    /// Camera in the nucleus, femtometres from its centre.
    pub fn core_eye(place: &Place, d: f64, back: V3) -> V3 { let g = place.grain.core[place.grain.gate].0; g * weigh(d, 1.0, 2.5, 26.0) + back * d }

    // ---- choices -----------------------------------------------------------------------------------
    /// How far to stand back to see something of this size whole. `tan` belongs to half the view.
    pub fn fit(size: f64, tan: f64) -> f64 { m::log10(size / tan * 1.25) }
    /// A good place to look at whatever a path leads to.
    pub fn frame(&self, path: &Path, tan: f64) -> Goal {
        let p = Place::new(self.home, self.own, Path { ring: self.ring(), ..path.clone() });
        let side = self.axes()[2];
        if let Some(l) = p.land.as_ref().filter(|l| path.spot.is_some() && l.climate != Climate::Gas) { let _ = l; return Goal { lg: m::log10(1.7), rot: None } }
        if let (Some(s), Some(w)) = (&p.system, path.body) {
            if let Some(h) = p.hole() { return Goal { lg: m::log10(h * AU * 15.0 * (0.36 / tan).max(1.0)), rot: Some(facing(v3(side.x, 0.0, side.z + 1e-6).norm() * 0.99 + V3::Y * 0.13, v3(0.12, 1.0, 0.0))) } }
            let r = s.radius(w);
            let wide = p.planet().and_then(|q| q.ring).map_or(r, |g| g.outer.min(2.4 * r));
            let rot = match w { Where::Star(_) => None, _ => { let at = s.place(w, self.years, &p.rules); let sun = (at * -1.0).norm(); let e = sun.cross(V3::Y).norm(); Some(facing((sun + e * if e.dot(side) < 0.0 { -0.9 } else { 0.9 } + V3::Y * 0.28).norm(), V3::Y)) } };
            return Goal { lg: Self::fit(wide * AU, tan) - 0.05, rot };
        }
        if let Some(s) = &p.system {
            // Inner planets matter more than the far cold ones.
            let far = s.garden().map(|g| s.planets[g].a * 2.6).or_else(|| s.planets.get(s.planets.len() / 2).map(|p| p.a * 1.1)).unwrap_or(1.0).max(s.apart * 1.2);
            return Goal { lg: Self::fit(far * AU, tan), rot: Some(facing(v3(side.x, 0.62, side.z).norm(), V3::Y)) };
        }
        if let Some(g) = &p.galaxy { let t = g.tilt; let s = side - t * side.dot(t); let s = if s.len2() < 0.01 { t.any_perp() } else { s.norm() }; let t = if t.dot(side) < 0.0 { t * -1.0 } else { t }; return Goal { lg: Self::fit(g.radius * LY * 0.9, tan), rot: Some(facing((t * 0.75 + s * 0.8).norm(), t)) } }
        Goal { lg: LW + m::log10(1.15 / tan).min(0.62), rot: None }
    }
    /// Turns to something in sight and flies there.
    pub fn choose(&mut self, path: Path, tan: f64) {
        self.avenue = None;
        let g = self.frame(&path, tan);
        self.landing = path.spot.is_some();
        self.switch(path);
        self.route.clear();
        self.goal = Some(g);
        self.expect_light();
    }
    /// Rise over the roofs first, even when starting on the ground. Arriving
    /// does not move the sun if this is just a short trip across the meadow.
    pub fn visit(&mut self, dir: V3, seed: u64, tan: f64) {
        let path = Path { spot: Some(dir), ..self.here.path.clone() };
        let away = self.feet.zip(self.here.land.as_ref()).map_or(0.0, |(f,l)| (f.dir - dir).len() * l.radius);
        self.choose(path.clone(), tan);
        self.seed = None;
        self.view = -inf_life::town::orientation(dir, seed).rot(V3::Z);
        self.avenue = Some(self.view);
        if away > 32.0 && self.lg < 1.85 {
            self.route.push((path, self.goal.unwrap()));
            self.goal = Some(Goal { lg: m::log10((away * 0.36).clamp(150.0, 3500.0)), rot: None });
        }
    }
    /// While one falls towards a place, the world turns it to the sun.
    fn expect_light(&mut self) {
        self.view = self.avenue.unwrap_or_else(|| self.here.path.spot.zip(self.here.land.as_ref()).filter(|_| self.landing).map_or(V3::ZERO, |(d, l)| prospect(l, d)));
        self.dawn = self.here.path.spot.filter(|_| self.landing && self.lg > 3.5).map(|d| self.morning(d));
    }
    /// Puts another thing into focus without a jump in the picture.
    fn switch(&mut self, path: Path) {
        let same = |a: &Path, b: &Path| a.knot == b.knot && a.star == b.star;
        let old = (self.web_eye(), self.galaxy_eye(), self.system_eye());
        let near = same(&path, &self.here.path);
        let knot = path.knot == self.here.path.knot;
        if path.body != self.here.path.body || !near { self.leave_ground(); self.seed = None }
        self.here.go(path);
        let d = self.d();
        if near { self.slip += (old.2 - self.system_eye()) * (AU / d) }
        else if knot && let Some(g) = &self.here.galaxy { let r = g.radius * LY; self.slip += (old.1 - self.galaxy_eye()) * (r / d) }
        else if !knot { self.slip += (old.0 - self.web_eye()) * m::pow(10.0, LW - self.lg) }
        if self.slip.len() > 60.0 { self.slip = V3::ZERO }
    }
    /// Flies to any place of this universe: out as far as the ways part, and in again.
    pub fn travel(&mut self, to: Path, last: Option<f64>, tan: f64) {
        self.avenue = None;
        self.route.clear();
        let h = self.here.path.clone();
        let mut stops = vec![];
        let up = |p: &Path, n: usize| Path { ring: h.ring, knot: p.knot.filter(|_| n > 0), star: p.star.filter(|_| n > 1), body: p.body.filter(|_| n > 2), spot: p.spot.filter(|_| n > 3) };
        let same = if h.knot != to.knot { 0 } else if h.star != to.star { 1 } else if h.body != to.body { 2 } else { 3 };
        // Out, still holding on to what we leave, until both places are in sight.
        let out = self.frame(&up(&h, same), tan);
        let deep = [LW + 1.0, 22.4, 16.0, 9.0][same];
        if self.lg < deep && same < 3 { stops.push((h.clone(), Goal { rot: None, ..out })) }
        for n in same + 1..=4 { let p = up(&to, n); if n > 1 && p == up(&to, n - 1) { continue } let g = self.frame(&p, tan); stops.push((p, g)) }
        if let (Some(l), Some(s)) = (last, stops.last_mut()) { s.1.lg = l }
        stops.reverse();
        self.landing = to.spot.is_some();
        self.dawn = None;
        self.route = stops;
        self.next_leg();
    }
    /// The next moment when the sun stands well up over a place on the body in focus.
    pub fn morning(&self, dir: V3) -> f64 {
        let (Some(s), Some(w)) = (&self.here.system, self.here.path.body) else { return self.years };
        let Some(p) = s.planet(w) else { return self.years };
        let day = match w { Where::Moon(i, _) => { let q = &s.planets[i as usize]; (p.a * p.a * p.a / (q.mass * self.here.rules.g)).sqrt() } _ => p.day / 8766.0 };
        let r = &self.here.rules;
        let up = |t: f64| (s.place(Where::Star(s.sun() as u8), t, r) - s.place(w, t, r)).norm().dot(s.turn(w, t, r).rot(dir));
        let (mut best, mut at) = (-2.0, self.years);
        // Near a pole the sun may stay away for half a year: then a later season has to do.
        let q = match w { Where::Moon(i, _) | Where::Planet(i) => &s.planets[i as usize], _ => p };
        let year = (q.a * q.a * q.a / (s.stars[s.sun()].mass * r.g)).sqrt();
        for k in 0..8 {
            for i in 0..96 { let t = self.years + year * k as f64 / 8.0 + day * i as f64 / 96.0; let (a, b) = (up(t), up(t + day / 200.0)); let q = -(a - 0.52).abs() + if b > a { 0.08 } else { 0.0 }; if q > best { (best, at) = (q, t) } }
            if best > -0.2 { break }
        }
        at
    }
    fn next_leg(&mut self) { if let Some((p, g)) = self.route.pop() { if p != self.here.path { self.switch(p) } self.goal = Some(g); if self.here.path.spot.is_some() { self.expect_light() } } }
    /// Something under the camera's gaze is chosen when one comes close without having chosen.
    fn settle(&mut self) {
        let p = self.here.path.clone();
        let back = self.axes()[2];
        if p.knot.is_none() && self.lg < LW - 0.9 {
            let k = &self.knots[self.ring() as usize];
            let eye = self.web_eye();
            // Nearest to the line of sight, a little less than near to the eye.
            let best = k.iter().enumerate().map(|(i, q)| { let v = *q - eye; let along = -v.dot(back); (i, if along < 0.0 { 9.0 } else { (v + back * along).len() / (along + 0.05) + 0.3 * along }) }).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |b| b.0);
            self.switch(Path { knot: Some(best as u32), ..p });
        } else if p.knot.is_some() && p.star.is_none() && self.lg < self.here.wide() - 1.1 { self.switch(Path { star: Some(HEART), ..p }) }
        else if let Some(s) = self.here.system.as_ref().filter(|_| p.body.is_none()) {
            let near = s.planets.first().map_or(0.3, |p| p.a * 0.5).min(30.0 * s.stars[0].mass.max(0.2)).max(if s.stars[0].kind == BodyKind::Hole { 90.0 * s.stars[0].mass * HORIZON } else { 0.0 });
            if self.d() < near * AU { let b = s.sun() as u8; self.switch(Path { body: Some(Where::Star(b)), ..p }) }
        }
    }
    fn leave_ground(&mut self) { if let Some(f) = self.feet.take() { let l = self.here.land.as_ref().map_or(6e6, |l| l.radius); let a = f.axes(self.d(), l); self.rot = (self.spin() * Quat::from_basis(a[0], a[1], a[2])).norm(); self.here.path.spot = Some(f.dir) } }
    /// Whether the camera is bound to a planet that turns.
    fn mind_ground(&mut self) {
        let Some(l) = &self.here.land else { self.feet = None; return };
        if l.climate == Climate::Gas { return }
        let h = self.d() / l.radius;
        if self.feet.is_none() && h < 0.9 && self.lg > 0.0 {
            let mut f = Feet::land(self.spin().conj() * self.rot);
            f.ground = level(l, f.dir, 500.0);
            self.feet = Some(f);
            self.slip = V3::ZERO;
        } else if self.feet.is_some() && h > 1.0 { self.leave_ground() }
    }
    /// Passes the border between two universes when the camera has crossed it.
    fn cross(&mut self) {
        if self.lg < self.here.gate() {
            let over = self.lg - self.here.gate();
            let (ring, _) = self.inner();
            let old = std::mem::replace(&mut self.here, Place::new(self.home, self.own, Path { ring, ..Path::default() }));
            self.outer.push((old.path.clone(), Quat::ID));
            if self.outer.len() > 24 { self.outer.remove(0); }
            self.shell = Some((old, Quat::ID));
            self.lg = LW + RIM + over;
            self.crossed += 1;
            if self.crossed > 0 && self.crossed as u32 % RING == 0 { self.loops += 1 }
            (self.feet, self.seed, self.slip, self.growth) = (None, None, V3::ZERO, 1.0);
            if let Some(g) = &mut self.goal { g.lg += LW - LP; g.rot = None }
        } else if self.lg > LW + RIM {
            let over = self.lg - LW - RIM;
            self.see_shell();
            let Some((p, tie)) = self.shell.take() else { return };
            self.outer.pop();
            self.here = p;
            self.rot = (tie * self.rot).norm();
            self.lg = self.here.gate() + over;
            self.crossed -= 1;
            if let Some(g) = &mut self.goal { g.lg -= LW - LP; g.rot = None }
            self.slip = V3::ZERO;
            // One steps out of a crystal lying on the ground.
            if self.here.hole().is_none() && let (Some(l), Some(dir)) = (&self.here.land, self.here.path.spot) { let mut f = Feet { dir, fwd: dir.any_perp(), pitch: 0.0, ground: 0.0 }; f.ground = level(l, dir, 1.0); self.feet = Some(f); self.plant() }
        }
    }
    /// Works out what surrounds this universe, if it is not known.
    pub fn see_shell(&mut self) {
        if self.shell.is_some() { return }
        let ring = (self.ring() + RING - 1) % RING;
        let path = match self.outer.last() { Some((p, _)) => p.clone(), None => { let (s, r) = universe(self.home, ring, self.own); Path { ring, ..cradle(s, &r) } } };
        let p = Place::new(self.home, self.own, Path { ring, ..path });
        // A ball looks the same from everywhere, so the outside can be turned until the way in faces us.
        self.shell = Some((p, Quat::between(self.axes()[2], diagonal())));
    }
    /// Puts a crystal on the ground a few steps ahead.
    fn plant(&mut self) {
        let (Some(f), Some(l)) = (&self.feet, &self.here.land) else { return };
        let mut g = *f;
        g.go(0.62 / l.radius, 3.3 / l.radius);
        let at = g.dir * (l.radius + level(l, g.dir, 0.5) + 0.95);
        let (s, c) = m::sincos(0.38);
        let back = f.dir * s - f.fwd * c;
        // Its diagonal points at the walker.
        let turn = facing(back, f.dir) * facing(diagonal(), V3::Y).conj();
        self.seed = Some(Seed { at, turn, grown: 0.0 });
        if self.lg > -0.4 { self.rot = facing(diagonal(), V3::Y) }
    }

    // ---- moving --------------------------------------------------------------------------------------
    /// Decades per second that feel right at this scale: empty stretches pass quickly.
    pub fn swift(&self) -> f64 {
        let lg = self.lg;
        let w = self.here.wide();
        let gap = |a: f64, b: f64| smoothstep(a, a + 0.9, lg) * (1.0 - smoothstep(b - 0.9, b, lg));
        1.0 + 1.5 * gap(14.6, w - 1.6) + 1.3 * gap(w + 1.2, LW - 0.4) + 0.9 * gap(-8.4, -2.0) + 1.4 * gap(-13.0, -10.2) + 0.5 * gap(8.8, 11.0)
    }
    pub fn step(&mut self, dt: f64, s: &Steer) {
        let from = self.lg;
        if self.mount.is_some() {
            // Somebody else moves the camera. Only time goes on.
            (self.vel, self.goal, self.landing, self.seed) = (0.0, None, false, None);
            self.route.clear();
            self.pass(dt);
            return;
        }
        // ---- the hand on the scale ----
        if self.avenue.is_some() && (s.zoom != 0.0 || s.push != 0.0 || s.walk != [0.0; 2] || s.pan != [0.0; 2] || self.mount.is_some()) {
            (self.goal, self.landing, self.avenue, self.dawn) = (None, false, None, None);
            self.route.clear();
        }
        if s.zoom != 0.0 || s.push != 0.0 { self.goal = None; self.route.clear() }
        if s.walk != [0.0; 2] || s.pan != [0.0; 2] { self.landing = false }
        let want = match self.goal { Some(g) => { let v = (2.6 * self.swift()).min(5.5); ((g.lg - self.lg) * 2.1).clamp(-v, v) } None => -s.push * s.push.abs() * 2.2 * self.swift() };
        self.vel += (want - self.vel) * damp(if s.push != 0.0 { 6.0 } else { 4.2 }, dt);
        self.lg += self.vel * dt - s.zoom;
        let floor = self.here.floor();
        if self.lg < floor { self.lg += (floor - self.lg) * damp(9.0, dt).max(0.2); self.vel *= 0.6; if self.goal.is_some_and(|g| g.lg < floor) { self.goal = None } }
        if let Some(g) = self.goal {
            // Towards a place on a world: it comes to lie in the middle of the picture.
            let over = self.here.path.spot.filter(|_| self.landing && self.feet.is_none()).map(|d| { let b = self.spin().rot(d); facing(b, self.axes()[1]) });
            if let Some(q) = over.or(g.rot) && self.feet.is_none() { let k = damp(2.4, dt); self.rot = self.rot.slerp(q, k).norm() }
            if (g.lg - self.lg).abs() < if self.route.is_empty() { 0.004 } else { 0.35 } {
                // An arrival can spend a few more frames turning towards the square.
                // Don't coast past eye level and start diving into the crystal meanwhile.
                if self.route.is_empty() && self.avenue.is_some() { (self.lg, self.vel) = (g.lg, 0.0) }
                self.goal = None;
                self.next_leg()
            }
        }
        self.slip = self.slip * (1.0 - damp(3.2, dt));
        self.pass(dt);
        // ---- turning ----
        let micro = self.lg < -0.35;
        if self.feet.is_some() && !micro && self.stoop() < 0.5 { self.tread(dt, s, from) }
        else {
            let q = Quat::axis_angle(self.axes()[1], -s.turn[0]) * Quat::axis_angle(self.axes()[0], -s.turn[1]) * Quat::axis_angle(self.axes()[2], s.twist);
            self.rot = (q * self.rot).norm();
            if micro || self.lg < 0.5 && self.seed.is_some() { self.keep_in_front(dt) }
        }
        if let Some(d) = &mut self.seed { d.grown = (d.grown + dt * 1.6).min(1.0) }
        if self.feet.is_some() && self.lg < 1.1 && self.seed.is_none() && !self.landing { self.plant() }
        if self.lg > 1.5 { self.seed = None }
        self.settle();
        self.mind_ground();
        if self.lg > LW + 0.4 { self.see_shell(); let b = self.axes()[2]; if self.lg < LW + 0.58 && let Some((_, q)) = &mut self.shell { *q = Quat::between(b, diagonal()) } } else { self.shell = None }
        self.cross();
    }
    /// Time goes on, at the pace that fits what one sees.
    fn pass(&mut self, dt: f64) {
        match self.dawn { Some(t) => { let left = t - self.years; self.years += left * damp(1.9, dt); if left.abs() < 2e-7 { self.dawn = None } } None => self.years += self.rate() * dt }
        self.age += self.pace * 0.02 * smoothstep(self.here.wide() - 2.4, self.here.wide() - 0.8, self.lg) * dt;
        if self.lg > LW - 1.6 && self.pace != 1.0 { self.growth = (self.growth + self.pace * 0.06 * dt).clamp(0.0, 1.12) }
    }
    /// What is small has to be looked at from outside its corner.
    fn keep_in_front(&mut self, dt: f64) {
        let b = self.axes()[2];
        let c = b.dot(diagonal());
        if c < 0.86 { let q = Quat::between(b, diagonal()); self.rot = (Quat::ID.slerp(q, damp(7.0, dt) * clamp01((0.86 - c) * 4.0)) * self.rot).norm() }
    }
    /// Years that pass in a second.
    pub fn rate(&self) -> f64 {
        const P: [(f64, f64); 5] = [(2.5, 6.4e-7), (5.0, 4.0e-6), (7.4, 4.0e-5), (9.6, 1.5e-3), (11.6, 0.022)];
        let x = self.lg;
        let i = P.iter().position(|p| x < p.0).unwrap_or(P.len());
        let l = if i == 0 { m::ln(P[0].1) } else if i == P.len() { m::ln(P[i - 1].1) } else { lerp(m::ln(P[i - 1].1), m::ln(P[i].1), (x - P[i - 1].0) / (P[i].0 - P[i - 1].0)) };
        self.pace * m::exp(l)
    }
    /// Walking, and floating over the land.
    fn tread(&mut self, dt: f64, s: &Steer, from: f64) {
        let (Some(f), Some(l)) = (&mut self.feet, &self.here.land) else { return };
        let h = m::pow(10.0, self.lg).max(1.62);
        let r = l.radius;
        f.turn(-s.look[0] - s.twist);
        if self.landing && (self.avenue.is_none() || self.route.is_empty()) && let Some(spot) = self.here.path.spot {
            // Down to a few steps before the place, and then a look at it with the best view behind.
            let town = self.avenue.is_some();
            let near = (h * 0.9).clamp(if town { 10.0 } else { 8.5 }, 0.2 * r) / r;
            let to = (spot - self.view * near).norm();
            let left = m::atan2(f.dir.cross(to).len(), f.dir.dot(to)) * r;
            // As fast across as down, so that one comes in on a slope and not along the ground.
            f.approach(to, damp(2.4 + 4.0 * m::ln((left / (2.0 * h + 1.0)).max(1.0)), dt));
            // A little to the right of it: what one came for stands in the left half of the picture.
            let ahead = f.dir + Quat::axis_angle(f.dir, if town { -0.065 } else { -0.14 }).rot(self.view - f.dir * self.view.dot(f.dir));
            let off = f.face(if self.view.len2() > 0.5 { ahead } else { spot }, damp(1.8, dt));
            // On a slope the thing itself may lie above or below the horizon.
            let rise = level(l, spot, 1.0) + if town { 3.2 } else { 1.9 } - f.ground - h;
            f.pitch += (m::atan2(rise, near * r).clamp(-0.5, 0.5) * 0.75 * (1.0 - smoothstep(2.0, 60.0, h)) - f.pitch) * damp(1.5, dt);
            if left < 0.12 && off < 0.015 && self.goal.is_none() { self.landing = false; self.avenue = None }
        }
        let own = 1.0 - smoothstep(m::ln(300.0), m::ln(6000.0), m::ln(h));
        f.pitch = (f.pitch * (1.0 - damp(1.2, dt) * (1.0 - own)) + s.look[1] * own).clamp(-1.35, 1.35);
        // The land follows the finger; spreading two fingers draws the point between them nearer.
        let drop = m::pow(10.0, from).max(1.62) - h;
        f.go((-s.pan[0] * h + s.at[0] * drop) / r, (s.pan[1] * h + s.at[1] * drop) / r);
        let v = (2.6 + 1.5 * h).min(0.25 * r);
        let w = (s.walk[0].hypot(s.walk[1])).max(1.0);
        f.go(s.walk[0] / w * v * dt / r, s.walk[1] / w * v * dt / r);
        let tide = self.here.tide(self.years);
        if tide.is_some() { port::keep_out(f, l, h) }
        let g = footing(l, f.dir, (h * 0.03).clamp(0.4, 4000.0), tide);
        f.ground += (g - f.ground) * if h > 2000.0 { damp(3.0, dt) } else { damp(9.0, dt) };
        // Never below the ground.
        if f.ground + h < g + 1.2 { f.ground = g + 1.2 - h }
        if let Some(d) = &self.seed && (d.at.norm() - f.dir).len() * r > 11.0 && self.lg > 0.0 { self.seed = None; self.plant() }
    }
}
/// The direction in which a place on the ground has the best view: open in front, with water or
/// mountains behind.
pub fn prospect(l: &Land, dir: V3) -> V3 {
    if l.climate == Climate::Gas { return V3::ZERO }
    let (e, n) = (dir.any_perp(), dir.any_perp().cross(dir));
    let eye = level(l, dir, 2.0) + 1.7;
    let mut best = (f64::NEG_INFINITY, e);
    for i in 0..24 {
        let (s, c) = m::sincos(m::TAU * i as f64 / 24.0);
        let v = e * c + n * s;
        let mut score = 0.0;
        let mut wall = -0.02;
        for (d, near) in [(14.0, 1.0), (45.0, 1.0), (140.0, 0.8), (450.0, 0.4), (1400.0, 0.0), (4000.0, 0.0), (9000.0, 0.0)] {
            let p = (dir + v * (d / l.radius)).norm();
            let (g, w) = l.shape(p, d * 0.02);
            let rise = (g.max(w) - eye) / d;
            score -= near * rise.max(-0.06) * 14.0;
            // What is hidden by something nearer counts for nothing.
            if rise > wall { score += if w > g { 0.5 } else { 0.0 } + if d > 1000.0 { (rise - wall.max(0.0)).clamp(0.0, 0.12) * 9.0 } else { 0.0 }; wall = rise }
        }
        if score > best.0 { best = (score, v) }
    }
    best.1
}
/// Height of what one stands on: ground, or water.
fn footing(l: &Land, dir: V3, finest: f64, tide: Option<inf_universe::tide::Field>) -> f64 {
    let Some(field) = tide else { return level(l, dir, finest) };
    let (bed, water) = l.shape(dir, finest);
    bed.max(if water == 0. { field.height(dir) } else { water })
}
pub fn level(l: &Land, dir: V3, finest: f64) -> f64 { l.surface(dir, finest) }

#[cfg(test)]
mod tests {
    use super::*;
    fn webs(x: &mut Explorer) { for k in 0..RING { if x.knots[k as usize].is_empty() { x.knots[k as usize] = inf_universe::web::grow(universe(x.home, k, x.own).0, 32, 4000).knots } } }
    fn fly(x: &mut Explorer, seconds: f64) { for _ in 0..(seconds * 60.0) as usize { x.step(1.0 / 60.0, &Steer::default()) } }
    #[test] fn both_the_meadow_and_the_globe_lead_to_the_avenue() {
        let mut a = Explorer::new(7,None).address();
        a.path = cradle(7, &Rules::home());
        let p = Place::new(7,None,a.path.clone());
        let l = p.land.as_ref().unwrap();
        let place = &inf_life::folk::places(l, Some(arrive(l,3)))[0];
        let frame = inf_life::town::orientation(place.dir,place.seed);
        for lg in [0.23,7.2] {
            a.lg = lg;
            let mut x = Explorer::at(&a);
            x.visit(place.dir,place.seed,0.31);
            let mut high = x.d();
            for j in 0..600 {
                x.step(if j%3 == 0 { 0.1 } else { 0.03 },&Steer::default());
                high = high.max(x.d());
                if !x.landing { break }
            }
            assert!(high > 60.0 && x.avenue.is_none() && x.goal.is_none());
            let f = x.feet.unwrap();
            let at = frame.conj().rot((f.dir-place.dir)*l.radius);
            assert!(at.x.abs()<0.15 && (at.z-10.0).abs()<0.15, "{at:?}");
            assert!(f.fwd.dot(-frame.rot(V3::Z))>0.99);
            assert!((x.d()-1.7).abs()<0.035, "from {lg} ended at {}",x.d());
            fly(&mut x,1.0);
            assert!((x.d()-1.7).abs()<0.035);
        }
    }
    #[test] fn a_flight_ends_a_few_steps_before_its_goal_looking_at_it() {
        let mut x = Explorer::new(7, None);
        webs(&mut x);
        for law in [0, 1] {
            let c = quest::cores(7, None)[law].clone();
            x.travel(c.path.clone(), Some(c.lg), 0.28);
            x.landing = true;
            // Never far to the side while low above the ground.
            for _ in 0..1200 { fly(&mut x, 0.02); if x.here.path.body == c.path.body && x.feet.is_some() && x.lg < 3.0 { let v = x.toward(&c.path).unwrap(); assert!(v.len() < 14.0 * x.d() + 30.0, "{v:?} at {}", x.lg) } }
            assert_eq!(x.here.path.body, c.path.body);
            assert!((x.lg - c.lg).abs() < 0.02 && x.goal.is_none(), "{} of {}", x.lg, c.lg);
            let v = x.toward(&c.path).unwrap();
            assert!(v.z > 5.0 && v.len() < 12.0 && v.x < 0.0 && v.x > -2.0 && v.y.abs() < 0.4 * v.z, "law {law}: {v:?}");
        }
    }
    #[test] fn three_universes_inwards_lead_home_and_the_way_out_is_the_way_in() {
        let mut x = Explorer::new(7, None);
        webs(&mut x);
        let c = quest::cores(7, None)[0].clone();
        x.travel(c.path.clone(), Some(c.lg), 0.28);
        x.landing = true;
        fly(&mut x, 16.0);
        let (mut rings, mut last) = (vec![x.ring()], x.lg);
        let down = Steer { push: 1.0, ..Steer::default() };
        for _ in 0..60 * 60 * 3 {
            x.step(1.0 / 60.0, &down);
            // The only leaps are those from the rim of a proton, or of a hole, to that of a universe.
            assert!((x.lg - last).abs() < 0.2 || x.lg > LW + RIM - 0.2, "from {last} to {}", x.lg);
            assert!(x.lg.is_finite() && (x.rot.dot(x.rot) - 1.0).abs() < 1e-6);
            last = x.lg;
            if *rings.last().unwrap() != x.ring() { rings.push(x.ring()) }
            if x.loops > 0 { break }
        }
        assert_eq!(rings, [0, 1, 2, 0]);
        assert_eq!((x.loops, x.crossed), (1, 3));
        // Out again: every universe is left where it was entered.
        let doors: Vec<Path> = x.outer.iter().map(|o| o.0.clone()).collect();
        assert_eq!(doors.len(), 3);
        let up = Steer { push: -1.0, ..Steer::default() };
        let mut seen = vec![];
        for _ in 0..60 * 60 * 3 {
            let n = x.crossed;
            x.step(1.0 / 60.0, &up);
            if x.crossed < n { seen.push(x.here.path.clone()) }
            if x.crossed == 0 && x.lg > 3.0 { break }
        }
        assert_eq!(seen.iter().rev().map(|p| (p.ring, p.knot, p.star, p.body)).collect::<Vec<_>>(), doors.iter().map(|p| (p.ring, p.knot, p.star, p.body)).collect::<Vec<_>>());
        // And back on the planet one stands where one had left it.
        let (a, b) = (x.feet.unwrap().dir, c.path.spot.unwrap());
        assert!((a - b).len() * 6.4e6 < 60.0, "{} m away", (a - b).len() * 6.4e6);
    }
    #[test] fn a_picture_never_jumps_when_something_else_is_chosen() {
        let mut x = Explorer::new(7, None);
        webs(&mut x);
        let c = quest::cores(7, None)[0].clone();
        let up = |n: usize| Path { spot: None, body: c.path.body.filter(|_| n > 2), star: c.path.star.filter(|_| n > 1), ..c.path.clone() };
        for n in 1..=3 {
            // Where the galaxy, the star and the planet stand before and after the choice.
            let old = (n > 1).then(|| x.toward(&up(n - 1))).flatten();
            x.choose(up(n), 0.28);
            if let (Some(a), Some(b)) = (old, x.toward(&up(n - 1))) { assert!((a - b).len() < 1e-3 * a.len(), "{n}: {a:?} {b:?}") }
            fly(&mut x, 7.0);
            let v = x.toward(&up(n)).unwrap();
            assert!(v.z > 0.0 && v.x.hypot(v.y) < 0.02 * v.z, "{n}: {v:?}");
        }
    }
}
