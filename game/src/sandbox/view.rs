//! What the hand-made universe looks like.

#[cfg(all(test, not(target_arch = "wasm32")))]
mod sky_test;
mod dark_trails;

use super::{scenes::WIDE, *};
use crate::{app::work::{Done, Task}, explore::{galaxy_seed, view::sunlight}};
use inf_core::{Rng, hash, smoothstep};
use inf_physics::cosmos::{Body, BodyKind, Event, Shape};
use inf_renderer::{Layer, Look, Renderer, deep::{Camera, GalaxyView, in_disc}, space::{self, *}};
use inf_universe::{blackbody, galaxy::Galaxy, planet::{Air, Climate, Land}, rules::Rules};
use std::collections::{HashMap, VecDeque};

/// Pick a lens using the current rules. The collision radius stored on a body may
/// still reflect the preceding tick when a player edits G or c with time stopped.
pub fn lens(c: &Cosmos, eye: V3) -> Option<(f64, &Body)> {
    let size = |(r, b): &(f64, &Body)| r / (b.pos.xyz() - eye).len().max(1e-300);
    c.bodies.iter().filter(|b| b.kind == BodyKind::Hole)
        .map(|b| (c.laws.schwarzschild(b.mass), b))
        .filter(|(r, _)| r.is_finite() && *r > 0.)
        .max_by(|a, b| size(a).total_cmp(&size(b)))
}

/// How a world made by hand looks from space: the same number always gives the same face.
pub fn face(kind: BodyKind, look: u32) -> Land {
    let mut r = Rng::new(look as u64 ^ 0x9E37_79B9);
    let (climate, dense, temp, wet) = match kind {
        BodyKind::Ocean => (Climate::Garden, r.range(0.7, 1.4), r.range(281.0, 297.0), r.f64()),
        BodyKind::Ice => (Climate::Ice, r.range(0.0, 0.5), r.range(60.0, 190.0), 0.3),
        BodyKind::Gas => (Climate::Gas, 1.0, r.range(80.0, 900.0), 0.0),
        _ => if r.f64() < 0.5 { (Climate::Desert, r.range(0.05, 0.7), r.range(230.0, 420.0), 0.1) } else { (Climate::Rock, 0.0, r.range(150.0, 600.0), 0.0) },
    };
    let air = if climate == Climate::Gas { Air::gas(&mut r) } else { Air::new(climate, dense, temp, &mut r) };
    let radius = match kind { BodyKind::Gas => 7e7, BodyKind::Ice => 9e6, _ => 6.4e6 };
    Land::new(look as u64, String::new(), climate, radius, temp, wet, air)
}
#[derive(Clone, Copy)]
struct Skin { tint: [f32; 3], air: [f32; 3], scale: f32, cloud: f32, cloud_tint: [f32; 3], chart: Option<usize>, asked: bool }
const PLAIN: Skin = Skin { tint: [0.4, 0.36, 0.32], air: [0.0; 3], scale: 0.0, cloud: 0.0, cloud_tint: [1.0; 3], chart: None, asked: false };
fn sort(k: BodyKind) -> u8 { match k { BodyKind::Ocean => 1, BodyKind::Ice => 2, BodyKind::Gas => 3, _ => 0 } }

/// Where everything has been, so that it can draw a line behind it.
#[derive(Default)]
struct Trails { at: VecDeque<(u64, Vec<(u32, V3)>)>, line: usize }
/// A flash of light somewhere, that fades.
struct Flash { pos: V3, age: f32, size: f64, color: [f32; 3], wave: bool }

/// Something that is about to be made or thrown.
#[derive(Clone, Debug, Default)]
pub struct Plan { pub path: Vec<V3>, pub from: Option<V3>, pub to: Option<V3>, pub ball: Option<(V3, f64, [f32; 3])>, pub ring: Option<(V3, f64)> }

#[derive(Default)]
pub struct Painter {
    atlas_epoch: u64,
    skins: HashMap<(u32, u8), Skin>, slots: Vec<((u32, u8), u64)>, jobs: HashMap<u64, (u32, u8)>, frame: u64,
    sky: Option<(u64, bool)>, lit: u64, galaxy: Option<Galaxy>, /** Turns directions here into directions in the galaxy. */ heaven: Quat,
    register: Option<dark_trails::Register>,
    trails: Trails, flashes: Vec<Flash>, fed: f32, grains: usize,
    balls: Vec<Ball>, lines: Vec<Line>, specks: Vec<Speck>, crowd: Vec<u16>,
    pub show_trails: bool, pub show_ghost: bool, pub grid: bool,
}
const CHART_SLOTS: usize = CHARTS as usize;
/// Wide sprites that stand for unseen particles, by quality.
const VEILS: [usize; 4] = [240, 460, 900, 1600];
/// Side of the grid in which particles are counted, and the size of its cells in distances of the eye.
const CROWD: usize = 32;
const CELL: f64 = 0.07;
/// Where in the galaxy all this takes place.
const HERE: V3 = V3 { x: 0.74, y: 0.02, z: 0.30 };
fn q8(c: [f32; 3], b: f32) -> [u8; 4] { [(c[0].clamp(0.0, 1.0).sqrt() * 255.0) as u8, (c[1].clamp(0.0, 1.0).sqrt() * 255.0) as u8, (c[2].clamp(0.0, 1.0).sqrt() * 255.0) as u8, (b.clamp(0.0, 1.0) * 255.0) as u8] }
/// The glow of something hot, 0 below red heat.
fn heat(t: f64) -> f32 { smoothstep(900.0, 5000.0, t) as f32 }

impl Painter {
    pub fn new() -> Painter { Painter { show_trails: true, show_ghost: true, ..Painter::default() } }
    /// Discard only indices that referred to the old GPU array. Work
    /// already in flight carries surface data and can fill the new one.
    fn sync_atlas(&mut self, epoch: u64) {
        if self.atlas_epoch == epoch { return }
        self.atlas_epoch = epoch;
        self.sky = None;
        for (key, _) in self.slots.drain(..) {
            if let Some(s) = self.skins.get_mut(&key) { (s.chart, s.asked) = (None, false) }
        }
    }

    /// Other screens have used the same pictures in the meantime.
    pub fn lost(&mut self) { for s in self.skins.values_mut() { (s.chart, s.asked) = (None, false) } self.slots.clear(); self.jobs.clear(); self.sky = None }
    /// Starts with a clean canvas, for another universe.
    pub fn clear(&mut self) { self.register=None; self.trails = Trails::default(); self.flashes.clear(); self.fed = 0.0; self.grains = 0 }
    pub fn done(&mut self, r: &mut Renderer, id: u64, d: &mut Done) -> bool {
        self.sync_atlas(r.space.atlas_epoch());
        let Some(k) = self.jobs.remove(&id) else { return false };
        let Done::Chart(c) = d else { return true };
        let i = if self.slots.len() < CHART_SLOTS { self.slots.push((k, self.frame)); self.slots.len() - 1 } else {
            let i = self.slots.iter().enumerate().min_by_key(|s| s.1.1).unwrap().0;
            if let Some(s) = self.skins.get_mut(&self.slots[i].0) { (s.chart, s.asked) = (None, false) }
            self.slots[i] = (k, self.frame);
            i
        };
        r.space.add_chart(&r.gpu, &mut r.shared, i as u32, c);
        if let Some(s) = self.skins.get_mut(&k) { s.chart = Some(i) }
        true
    }
    /// Remembers where things are and what has happened to them.
    pub fn watch(&mut self, w: &World, dt: f32) {
        self.retire_changed(w);
        self.frame += 1;
        let (c, t) = (w.now(), w.tick());
        if self.trails.line != w.many.active { self.trails.line = w.many.active; let born = w.many.lines[w.many.active].born; let p = w.many.lines[w.many.active].parent; if p.is_none_or(|p| p != self.trails.line) { while self.trails.at.back().is_some_and(|a| a.0 > born.max(t)) { self.trails.at.pop_back(); } } }
        while self.trails.at.back().is_some_and(|a| a.0 >= t) { self.trails.at.pop_back(); }
        if self.trails.at.back().is_some_and(|a| t - a.0 > 240) { self.trails.at.clear() }
        let mut v: Vec<&Body> = c.bodies.iter().collect();
        if v.len() > 60 { v.sort_by(|a, b| b.mass.total_cmp(&a.mass)); v.truncate(60) }
        self.trails.at.push_back((t, v.iter().map(|b| (b.id, b.pos.xyz())).collect()));
        while self.trails.at.len() > 2400 { self.trails.at.pop_front(); }
        // ---- light ----
        for f in &mut self.flashes { f.age += dt }
        self.flashes.retain(|f| f.age < 1.6);
        for e in &w.happened {
            let (pos, size, color, wave) = match e {
                Event::Impact { pos, energy, vapour, .. } => { let r = c.bodies.iter().map(|b| ((b.pos - *pos).len(), b.radius)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0.01, |b| b.1); let _ = energy; (*pos, r * if *vapour { 2.6 } else { 1.2 }, [1.0, 0.72, 0.42], *vapour) }
                Event::HolesMerge { pos, mass, .. } => (*pos, c.laws.schwarzschild(*mass) * 9.0, [0.6, 0.75, 1.0], true),
                Event::Absorb { pos, by, .. } => (*pos, c.get(*by).map_or(0.01, |b| b.radius * 1.4), [1.0, 0.8, 0.55], false),
                Event::TidalBreak { pos, .. } => (*pos, c.bodies.iter().map(|b| ((b.pos - *pos).len(), b.radius)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0.01, |b| b.1 * 4.0), [1.0, 0.6, 0.35], false),
                Event::Ignite { id } => { let Some(b) = c.get(*id) else { continue }; (b.pos, b.radius * 3.0, [1.0, 0.92, 0.75], true) }
                Event::Collapse { id } => { let Some(b) = c.get(*id) else { continue }; (b.pos, b.radius * 9.0, [0.7, 0.8, 1.0], true) }
                Event::Bounce { .. } => continue,
            };
            if self.flashes.len() < 40 { self.flashes.push(Flash { pos: pos.xyz(), age: 0.0, size, color, wave }) }
        }
        // Whatever vanished near a black hole has lit its disc.
        let n = c.dust.len();
        let lost = self.grains.saturating_sub(n) as f32;
        self.grains = n;
        if c.bodies.iter().any(|b| b.kind == BodyKind::Hole) { self.fed += (lost * 0.02).min(0.3) + w.happened.iter().filter(|e| matches!(e, Event::Absorb { .. })).count() as f32 * 0.5 }
        if w.lever != 0. { self.fed = (self.fed * (-0.22 * dt).exp()).min(1.6); }
    }
    fn tend_sky(&mut self, w: &World, r: &mut Renderer, home: u64) {
        // One with a small heart, so that its light stays a band across a dark sky.
        let g = self.galaxy.get_or_insert_with(|| (0..12).map(|k| Galaxy::new(galaxy_seed(home, k), &Rules::home())).min_by(|a, b| a.bulge.total_cmp(&b.bulge)).unwrap());
        // The band of the galaxy passes slantwise behind what the scene is about, a good way from its bright heart.
        self.heaven = {
            let (y, b) = (g.tilt, -(HERE.z.atan2(HERE.x) + m::PI + 1.15));
            let to = in_disc(g, v3(m::cos(b), 0.0, -m::sin(b)));
            let side = y.cross(to).norm();
            let up = (y * m::cos(0.62) + side * m::sin(0.62)).norm();
            let first = Eye::first(&w.recipe);
            Quat::from_basis(up.cross(to * -1.0), up, to * -1.0) * Quat::from_basis(first[0], first[1], first[2]).conj()
        };
        let key = hash::seed(g.seed, 0x5a4d);
        if self.sky != Some((key, true)) {
            let tier = w.tier;
            let (stars, size, squares) = [(14_000, 256, 1), (36_000, 512, 2), (70_000, 768, 4), (160_000, 1024, 8)][tier];
            if !r.deep.has_galaxy(g.seed) { r.deep.add_galaxy(&r.gpu, g.seed, g, stars) } else {
                let done = r.space.paint_sky(&r.gpu, &mut r.shared, &mut r.deep, key, g.seed, in_disc(g, HERE), 0.0, g.exposure(HERE) as f32, size, squares);
                if done { self.lit = self.frame }
                self.sky = Some((key, done));
            }
        }
    }

    /// The intergalactic camera sees the simulated discs, never the inside
    /// of the home galaxy. Skip its cube and star buffer, even on a cold
    /// start or after device loss. Planets still need their own charts.
    pub fn tend(&mut self, w: &World, eye: &Eye, r: &mut Renderer, tan: [f64; 2], home: u64, submit: &mut dyn FnMut(Task) -> u64) {
        self.sync_atlas(r.space.atlas_epoch());
        if w.unit != WIDE { self.tend_sky(w, r, home) }
        let c = w.now();
        // ---- faces ----
        let px = r.scene_size().1 as f64 * 0.5 / tan[1];
        let from = eye.eye(c);
        let mut best: Option<(f64, (u32, u8), BodyKind)> = None;
        let mut made = 0;
        for b in &c.bodies {
            if matches!(b.kind, BodyKind::Star | BodyKind::Hole | BodyKind::Core | BodyKind::Neutron | BodyKind::Fragment) { continue }
            let big = b.radius / (b.pos.xyz() - from).len().max(1e-300) * px;
            if big < 0.8 { continue }
            let k = (b.look, sort(b.kind));
            if let std::collections::hash_map::Entry::Vacant(e) = self.skins.entry(k) {
                if made > 1 { continue }
                made += 1;
                let l = face(b.kind, b.look);
                let f = |c: [f64; 3]| c.map(|v| v as f32);
                let gas = l.climate == Climate::Gas;
                e.insert(Skin { tint: if l.climate == Climate::Garden { [0.10, 0.20, 0.34] } else { f(l.soil) }, air: if gas { f(l.stone) } else { l.air.blue.map(|v| v * l.air.dense as f32) }, scale: (l.air.scale / l.radius) as f32, cloud: l.air.cloud, cloud_tint: l.air.cloud_tint, chart: None, asked: gas });
            }
            let s = &self.skins[&k];
            if let Some(i) = s.chart { self.slots[i].1 = self.frame }
            if big > 4.0 && !s.asked && best.is_none_or(|q| big > q.0) { best = Some((big, k, b.kind)) }
        }
        if let Some((_, k, kind)) = best && self.jobs.len() < 2 { let id = submit(Task::Globe { look: k.0, kind: kind as u8, width: CHART as u32 }); self.jobs.insert(id, k); self.skins.get_mut(&k).unwrap().asked = true }
    }

    /// The layers of this frame. `pick` is the body that has been touched.
    #[allow(clippy::too_many_arguments)]
    pub fn layers(&mut self, w: &World, eye: &Eye, r: &Renderer, tan: [f64; 2], time: f64, pick: Option<u32>, plan: &Plan) -> (Vec<Layer<'_>>, Look) {
        self.sync_atlas(r.space.atlas_epoch());
        let c = w.now();
        let (from, axes, d) = (eye.eye(c), eye.axes(), eye.d());
        let px = r.scene_size().1 as f64 * 0.5 / tan[1];
        let clock = (time % 3600.0) as f32;
        self.balls.clear();
        self.lines.clear();
        self.specks.clear();
        let four = c.laws.dim == 4;
        let turn = |b: &Body| Quat::axis_angle(V3::Y, (b.spin * c.years).rem_euclid(m::TAU)) * Quat::axis_angle(V3::X, (b.look % 97) as f64 / 97.0 * 0.6);
        // ---- light sources: the two that shine brightest on the middle ----
        let mid = eye.middle(c);
        let mut lamps: Vec<(f64, &Body)> = c.bodies.iter().filter(|b| matches!(b.kind, BodyKind::Star | BodyKind::Neutron)).map(|b| (if b.kind == BodyKind::Star { inf_physics::cosmos::star_luminosity(b.mass) } else { 0.3 } / ((b.pos.xyz() - mid).len2() + b.radius * b.radius), b)).collect();
        lamps.sort_by(|a, b| b.0.total_cmp(&a.0));
        let sun = |i: usize| lamps.get(i).map(|(v, b)| Sun { pos: b.pos.xyz(), color: sunlight(b.temp), bright: ((v / lamps[0].0) as f32).max(0.02) });
        // Without a sun a faint light falls over the shoulder.
        let suns = [sun(0).or(Some(Sun { pos: from + (axes[1] * 0.6 + axes[0] * 0.5) * d, color: [0.72, 0.82, 1.0], bright: 0.4 })), sun(1)];
        // ---- the black hole that looks largest bends the light ----
        let lens = lens(c, from);
        let hole = lens.map(|(radius, b)| {
            let gas = flow::measure(&c.dust, b, radius);
            Hole { pos: b.pos.xyz(), horizon: radius.max(1e-12), axis: gas.axis, glow: 0.78 * gas.strength + 0.75 * self.fed.min(1.3) }
        });
        // ---- bodies ----
        // In a universe without edges everything is there again and again.
        let mut images = vec![V3::ZERO];
        if let Shape::Torus(l) = c.laws.shape { for i in -1..=1 { for j in -1..=1 { for k in -1..=1 { if (i, j, k) != (0, 0, 0) { images.push(v3(i as f64, j as f64, k as f64) * l) } } } } }
        for (n, shift) in images.iter().enumerate() {
            for b in &c.bodies {
                let mut p = b.pos.xyz() + *shift;
                if n > 0 { p = shift.lerp(p, 1.0) }
                let v = p - from;
                let far = v.len().max(1e-300);
                // A ball in four dimensions, cut where we are: smaller the farther its middle is.
                let off = if four { b.pos.w - eye.w } else { 0.0 };
                let cut = if off == 0.0 { 1.0 } else { (1.0 - (off / b.radius).powi(2)).max(0.0).sqrt() };
                let radius = b.radius * cut;
                let big = radius / far * px;
                let hot = b.kind == BodyKind::Star || b.kind == BodyKind::Neutron;
                let hue = if hot { let c = blackbody(b.temp.min(30_000.0)); let k = c[0].max(c[1]).max(c[2]).max(1e-3); c.map(|v| v / k) } else { match b.kind { BodyKind::Fragment => { let h = heat(b.temp); [0.45 + 0.55 * h, 0.38 + 0.25 * h, 0.32 - 0.1 * h] } BodyKind::Core => [1.0, 0.86, 0.66], BodyKind::Hole => [1.0, 0.72, 0.42], _ => { let k = (b.look, sort(b.kind)); self.skins.get(&k).map_or([0.5, 0.45, 0.42], |s| s.tint).map(|v| (0.35 + 0.65 * v).min(1.0)) } } };
                if four && cut == 0.0 {
                    // Beyond our slice: a shadow, warm on one side and cold on the other.
                    let near = (1.0 / (1.0 + off.abs() / d * 6.0)) as f32;
                    self.specks.push(Speck { pos: v.f32(), tint: q8(if off > 0.0 { [1.0, 0.55, 0.30] } else { [0.35, 0.60, 1.0] }, 0.25 + 0.6 * near) });
                    continue;
                }
                let bright = match b.kind { BodyKind::Star | BodyKind::Neutron | BodyKind::Core => 1.0, BodyKind::Fragment => 0.35 + 0.65 * heat(b.temp), BodyKind::Hole => if lens.is_some_and(|l| l.1.id == b.id) { 1.0 - smoothstep(0.1, 1.2, big) as f32 } else { 0.0 }, _ => 0.85 } * if n > 0 { 0.6 } else { 1.0 };
                // The glare of a sun reaches farther than its disc.
                if hot && n == 0 { let a = q8(hue, 24.0 / 255.0); for _ in 0..(5.0 - big).clamp(1.0, 4.0) as usize { self.specks.push(Speck { pos: v.f32(), tint: a }) } }
                // What is black and small would not be seen at all: a thin ring says where it is.
                if b.kind == BodyKind::Hole && n == 0 && big < 5.0 { let a = 1.0 - smoothstep(2.0, 5.0, big) as f32; circle(&mut self.lines, p, far / px * 4.5 * (px * tan[1] / 390.0).max(1.0), axes, [1.0, 0.72, 0.42, 0.9 * a], 14, 0.6) }
                if (big < 2.6 || b.kind == BodyKind::Core) && bright > 0.0 { self.specks.push(Speck { pos: v.f32(), tint: q8(hue, bright) }) }
                if b.kind == BodyKind::Core || big < 0.35 || lens.is_some_and(|l| l.1.id == b.id && n == 0) || (n > 0 && big < 1.5) { continue }
                let s = self.skins.get(&(b.look, sort(b.kind))).copied().unwrap_or(PLAIN);
                let kind = match b.kind { BodyKind::Star | BodyKind::Neutron => space::Kind::Star, BodyKind::Gas => space::Kind::Gas, BodyKind::Rock | BodyKind::Ocean | BodyKind::Ice if s.chart.is_some() => space::Kind::Ground, _ => space::Kind::Bare };
                let tint = match b.kind { BodyKind::Hole => [0.0; 3], BodyKind::Star | BodyKind::Neutron => sunlight(b.temp), BodyKind::Fragment => [0.16, 0.13, 0.115], _ => s.tint };
                self.balls.push(Ball { kind, pos: p, radius: radius.max(1e-12), spin: turn(b), chart: s.chart.unwrap_or(0) as u32, seed: (b.look % 997) as f32 / 997.0, tint, temp: b.temp.min(30_000.0) as f32, power: if hot { 1.4 } else { heat(b.temp) }, air: s.air, scale: s.scale, cloud: s.cloud, cloud_tint: s.cloud_tint, ring: [0.0; 4] });
            }
        }
        // ---- particles ----
        let n = c.dust.len();
        let wide = w.unit == WIDE;
        let thin = (7000.0 / n.max(1) as f32).sqrt().clamp(0.5, 1.4);
        // Where many are close together there are many more that are too small to be seen.
        self.crowd.clear();
        self.crowd.resize(CROWD * CROWD * CROWD, 0);
        let step = d * CELL;
        let (o, inv) = ([mid.x, mid.y, mid.z].map(|v| (v - step * (CROWD / 2) as f64) as f32), (1.0 / step) as f32);
        let cell = |i: usize| { let q = [(c.dust.x[i] - o[0]) * inv, (c.dust.y[i] - o[1]) * inv, (c.dust.z[i] - o[2]) * inv]; q.iter().all(|v| *v >= 0.0 && *v < CROWD as f32).then(|| (q[0] as usize * CROWD + q[1] as usize) * CROWD + q[2] as usize) };
        for i in 0..n { if let Some(k) = cell(i) { self.crowd[k] = self.crowd[k].saturating_add(1) } }
        let stride = n.div_ceil(VEILS[w.tier]).max(1);
        let full = (n as f32 * 0.006).max(6.0);
        let veil = 24.0 * (VEILS[1] * stride) as f32 / n.max(1) as f32 * if wide { 1.0 } else { 0.8 };
        for i in 0..n {
            let p = [c.dust.x[i] - from.x as f32, c.dust.y[i] - from.y as f32, c.dust.z[i] - from.z as f32];
            let t = c.dust.tint[i];
            let mut k = [(t >> 16) as u8, (t >> 8) as u8, t as u8];
            // A few bright ones among many faint ones, always the same.
            let f = ((t.wrapping_mul(0x9E37_79B1) ^ (t << 9).wrapping_mul(0x85EB_CA6B)) >> 24) as f32 / 255.0;
            let hot = t >> 24 == 2;
            let mut b = (if hot { 0.22 } else { 0.16 } + 0.62 * f.powi(7)) * thin * if wide { 1.15 } else { 1.0 };
            if four { let o = c.dust.w[i] - eye.w as f32; b *= 1.0 / (1.0 + (o.abs() / d as f32) * 5.0); let far = (o.abs() / d as f32 * 8.0).min(1.0); let to = if o > 0.0 { [255.0, 128.0, 70.0] } else { [90.0, 150.0, 255.0f32] }; for q in 0..3 { k[q] = (k[q] as f32 * (1.0 - far) + to[q] * far) as u8 } }
            self.specks.push(Speck { pos: p, tint: [k[0], k[1], k[2], ((b.min(1.0) * 255.0) as u8).max(space::HAZE + 1)] });
            if i % stride == 0 && let Some(q) = cell(i) {
                let x = (self.crowd[q] as f32 / full).min(1.0);
                let a = veil * x * x * (3.0 - 2.0 * x);
                if a >= 2.0 { self.specks.push(Speck { pos: p, tint: [k[0], k[1], k[2], a.min(space::HAZE as f32) as u8] }) }
            }
        }
        // ---- the other history ----
        if self.show_ghost && let Some(g) = w.ghost() {
            for b in &g.bodies {
                let p = b.pos.xyz();
                self.specks.push(Speck { pos: (p - from).f32(), tint: q8([0.45, 0.72, 1.0], 0.6) });
                let r = (b.radius).max((p - from).len() / px * 5.0);
                circle(&mut self.lines, p, r, axes, [0.36, 0.60, 0.95, 0.75], round(r / (p - from).len() * px), 0.8);
                // A thread to what it has become here.
                if let Some(me) = c.get(b.id) { let q = me.pos.xyz(); if (q - p).len() > r * 1.5 { self.lines.push(Line { a: p, b: q, width: 0.5, fade: 0.4, color: [0.30, 0.52, 0.85, 0.22] }) } }
            }
        }
        // ---- the lines behind things, as seen from the body in the middle ----
        if self.show_trails && !self.draw_register(w,eye) && self.trails.at.len() > 2 {
            let len = [70, 110, 160, 240][w.tier];
            let list = &self.trails.at;
            let stop = list.len();
            let start = stop.saturating_sub(len);
            let find = |v: &Vec<(u32, V3)>, id: u32| v.iter().find(|q| q.0 == id).map(|q| q.1);
            let me = eye.focus.and_then(|f| find(&list[stop - 1].1, f));
            let wrap = if let Shape::Torus(l) = c.laws.shape { (l * 0.4).min(d * 1.5) } else { d * 1.5 };
            for &(id, now) in &list[stop - 1].1 {
                if Some(id) == eye.focus { continue }
                let Some(b) = c.get(id) else { continue };
                let hue = match b.kind { BodyKind::Star => sunlight(b.temp), BodyKind::Hole => [0.9, 0.6, 0.35], BodyKind::Fragment => [0.8, 0.45, 0.25], BodyKind::Core => [0.16, 0.15, 0.14], BodyKind::Ocean => [0.45, 0.65, 0.9], BodyKind::Ice => [0.65, 0.8, 0.9], _ => [0.75, 0.62, 0.48] };
                let mut last = now;
                for k in (start..stop - 1).rev() {
                    let Some(p) = find(&list[k].1, id) else { break };
                    let p = match (eye.focus, me) { (Some(f), Some(m)) => { let Some(o) = find(&list[k].1, f) else { break }; p - o + m } _ => p };
                    let a = (k - start) as f32 / len as f32;
                    // In a closed universe something may have left at one side and come back at the other.
                    if (p - last).len() > wrap { break }
                    if (p - last).len2() < (d * 0.009).powi(2) { continue }
                    self.lines.push(Line { a: last, b: p, width: 0.7, fade: 1.0, color: [hue[0], hue[1], hue[2], 0.6 * a * a] });
                    last = p;
                }
            }
        }
        // ---- what is being planned ----
        for (i, k) in plan.path.windows(2).enumerate() { if i % 4 != 3 { let a = 1.0 - i as f32 / plan.path.len() as f32; self.lines.push(Line { a: k[0], b: k[1], width: 1.4, fade: 1.0, color: [1.0, 0.80, 0.45, 0.2 + 0.7 * a] }) } }
        if let (Some(a), Some(b)) = (plan.from, plan.to) { self.lines.push(Line { a, b, width: 2.0, fade: 1.0, color: [1.0, 0.93, 0.8, 0.9] }) }
        if let Some((p, r, tint)) = plan.ball { let r = r.max((p - from).len() / px * 3.0); self.balls.push(Ball { kind: space::Kind::Bare, pos: p, radius: r, spin: Quat::ID, chart: 0, seed: 0.3, tint, temp: 0.0, power: 0.0, air: [0.0; 3], scale: 0.0, cloud: 0.0, cloud_tint: [1.0; 3], ring: [0.0; 4] }); circle(&mut self.lines, p, r * 1.6, axes, [1.0, 0.8, 0.45, 0.7], round(r * 1.6 / (p - from).len() * px), 0.8) }
        if let Some((p, r)) = plan.ring { circle(&mut self.lines, p, r, axes, [1.0, 0.8, 0.45, 0.7], 48, 1.2) }
        // ---- the plane that hands reach ----
        if self.grid {
            let step = m::pow(10.0, (eye.lg - 0.25).floor());
            for k in 1..=9 { let r = step * k as f64; if r > d * 1.6 { break } circle(&mut self.lines, mid, r, [V3::X, V3::Z, V3::Y], [0.75, 0.70, 0.60, if k == 1 { 0.20 } else { 0.075 }], 72, 0.5) }
        }
        // ---- the door to another history: two rings that turn against each other ----
        if let Some(g) = &w.gate {
            let p = g.pos.xyz();
            let t = time * 0.7;
            for k in 0..3 {
                let q = Quat::axis_angle(v3((k as f64 * 2.1).cos(), (k as f64 * 2.1).sin(), 0.4).norm(), t * (1.0 + 0.4 * k as f64) * if k & 1 == 0 { 1.0 } else { -1.0 });
                circle(&mut self.lines, p, g.radius * (1.0 - 0.06 * k as f64), [q.rot(V3::X), q.rot(V3::Y), V3::Z], [[1.0, 0.82, 0.5, 0.85], [0.5, 0.75, 1.0, 0.7], [1.0, 0.95, 0.85, 0.5]][k], 48, 1.6);
            }
            for k in 0..60 { let mut r = Rng::new(k ^ 0x6a7e); let u = r.unit3(); let s = (time * 0.35 + r.f64()).fract(); self.specks.push(Speck { pos: (p + u * (g.radius * (1.0 - s)) - from).f32(), tint: q8([0.6, 0.8, 1.0], (0.5 * s) as f32) }) }
        }
        // ---- what is chosen ----
        if let Some(b) = pick.and_then(|i| c.get(i)) { let p = b.pos.xyz(); let r = (b.radius * 1.25).max((p - from).len() / px * 9.0); let k = 28; for i in 0..k { if i % 7 > 4 { continue } let a = |i: usize| { let (s, q) = m::sincos(i as f64 * m::TAU / k as f64 + time * 0.4); p + (axes[0] * q + axes[1] * s) * r }; self.lines.push(Line { a: a(i), b: a(i + 1), width: 1.8, fade: 1.0, color: [1.0, 0.82, 0.5, 0.95] }) } }
        // ---- flashes ----
        for f in &self.flashes {
            let k = f.age / 1.6;
            let fall = (1.0 - k).powi(3);
            self.specks.push(Speck { pos: (f.pos - from).f32(), tint: q8(f.color, fall) });
            let size = f.size.max((f.pos - from).len() / px * 6.0);
            if f.age < 0.5 { for i in 0..10 { let a = i as f64 * 0.628 + (f.size * 1e6).fract(); let v = axes[0] * m::cos(a) + axes[1] * m::sin(a); let l = size * (0.6 + 2.2 * f.age as f64); self.lines.push(Line { a: f.pos + v * (l * 0.3), b: f.pos + v * l, width: 1.6, fade: 0.0, color: [f.color[0], f.color[1], f.color[2], (1.0 - f.age * 2.0) * 0.8] }) } }
            if f.wave { circle(&mut self.lines, f.pos, size * (1.0 + 9.0 * f.age as f64), axes, [f.color[0], f.color[1], f.color[2], fall * 0.6], 40, 1.4) }
        }
        let s = &*self;
        let mut look = Look { tan: tan.map(|v| v as f32), time: clock, ao: 0.0, ..Look::default() };
        look.exposure *= if wide { 1.15 } else { 1.0 };
        let sky = match s.sky { Some((_, true)) if !wide => smoothstep(0.0, 40.0, (s.frame - s.lit) as f64) as f32, _ => 0.0 };
        let near = (d * 1e-3).clamp(1e-13, 10.0);
        // The texture is only a gas model, but its phase follows the world.
        // Rewinding a paused lens should restore the same wisps.
        let phase = if lens.is_some() { (c.years / w.rate).rem_euclid(3600.) as f32 } else { clock };
        let cam = Camera { eye: from, axes, tan, time: phase };
        let turn = s.heaven;
        let skies = axes.map(|a| turn.rot(a));
        (vec![Layer::Space(SpaceView { cam, fade: 1.0, near, far: d * 4e3, balls: &s.balls, suns, hole, lines: &s.lines, specks: &s.specks, speck_size: (r.scene_size().1 as f32 / if wide { 500.0 } else { 420.0 }).clamp(1.5, 4.6), sky: sky * 0.10, sky_turn: turn, living: None, realm: 0.0, stars: s.galaxy.as_ref().filter(|g| sky > 0.0 && r.deep.has_galaxy(g.seed)).map(|g| GalaxyView { key: g.seed, cam: Camera { eye: in_disc(g, HERE), axes: skies, ..cam }, fade: sky * 0.42, time: 0.0, bright: 1.0, key_light: false, stars: 1.0 }) })], look)
    }
}
/// How many corners a circle of so many pixels needs to look round.
fn round(r: f64) -> usize { (r * 0.8).clamp(10.0, 72.0) as usize }
fn circle(out: &mut Vec<Line>, p: V3, r: f64, axes: [V3; 3], color: [f32; 4], n: usize, width: f32) {
    let at = |i: usize| { let (s, c) = m::sincos(i as f64 * m::TAU / n as f64); p + (axes[0] * c + axes[1] * s) * r };
    for i in 0..n { out.push(Line { a: at(i), b: at(i + 1), width, fade: 1.0, color }) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_reclamation_preserves_pending_surfaces() {
        let mut painter = Painter::new();
        let done = (11, 0);
        let pending = (14, 1);
        painter.sky = Some((7, true));
        painter.skins.insert(done, Skin { chart: Some(0), asked: true, ..PLAIN });
        painter.slots.push((done, 3));
        painter.skins.insert(pending, Skin { asked: true, ..PLAIN });
        painter.jobs.insert(34, pending);

        painter.sync_atlas(0);
        assert_eq!(painter.skins[&done].chart, Some(0));
        painter.sync_atlas(1);
        assert!(painter.sky.is_none() && painter.slots.is_empty());
        assert!(!painter.skins[&done].asked && painter.skins[&done].chart.is_none());
        assert!(painter.skins[&pending].asked && painter.skins[&pending].chart.is_none());
        assert_eq!(painter.jobs.get(&34), Some(&pending));

        // The next pressure notification can precede the first re-upload.
        painter.sync_atlas(2);
        assert_eq!(painter.jobs.get(&34), Some(&pending));
        painter.lost();
        assert!(painter.jobs.is_empty() && !painter.skins[&pending].asked);
    }
}
