//! Plants that have come about rather than been designed.
//!
//! A genome says how a plant branches and what its leaves are like. What it is worth is worked out
//! from physics: the light its leaves catch in the shade of its neighbours, less the price of the
//! leaves, which rises with drought, and of the wood, whose thickness follows from gravity, wind
//! and snow. Selection does the rest, so a light world grows tall trees and a heavy one squat ones,
//! and nobody had to say so.

use inf_core::{Rng, V3, clamp01, hash::seed, lerp, m, mesh::{Mesh, Paint, look}, smoothstep, v3};
use inf_universe::planet::Land;
use std::collections::VecDeque;

pub const GENES: usize = 16;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Genome(pub [f64; GENES]);
/// What each gene is about.
#[derive(Clone, Copy)]
pub enum Gene { Tall, Nodes, Fork, Turn, Angle, Ratio, Shape, Bare, Bend, Depth, Leaf, Many, Round, Tilt, Rough, Fat }
use Gene::*;

/// Where a kind of plant has to live.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habitat {
    /// Gravity and sunlight, ours are 1.
    pub g: f64, pub light: f64,
    /// Water 0..1, push of storms (ours is 1), weight of snow 0..1.
    pub wet: f64, pub wind: f64, pub snow: f64,
    /// How high the sun climbs on an ordinary day, radians.
    pub sun: f64,
    /// How closely neighbours stand, 0..1, and the shade that taller kinds cast on all of them.
    pub crowd: f64, pub shade: f64,
    /// How many years a plant lasts: what lives for one summer cannot afford a trunk.
    pub years: f64,
    /// Smallest and largest height that belongs to this way of life, metres.
    pub span: (f64, f64),
}

/// A genome read out in metres and radians.
#[derive(Clone, Copy, Debug)]
pub struct Form { pub tall: f64, pub nodes: f64, pub fork: usize, pub turn: f64, pub angle: f64, pub ratio: f64, pub shape: f64, pub bare: f64, pub bend: f64, pub depth: u8, pub leaf: f64, pub many: f64, pub round: f64, pub tilt: f64, pub rough: f64, pub fat: f64 }
impl Genome {
    pub fn get(&self, g: Gene) -> f64 { self.0[g as usize] }
    pub fn random(r: &mut Rng) -> Genome { Genome(core::array::from_fn(|_| r.f64())) }
    pub fn mutate(&self, r: &mut Rng, much: f64) -> Genome { Genome(self.0.map(|g| if r.chance(0.35) { let v = g + much * r.gauss(); let v = if v < 0.0 { -v } else if v > 1.0 { 2.0 - v } else { v }; clamp01(v) } else { g })) }
    pub fn cross(&self, o: &Genome, r: &mut Rng) -> Genome { Genome(core::array::from_fn(|i| if r.chance(0.5) { self.0[i] } else { o.0[i] })) }
    pub fn form(&self, span: (f64, f64)) -> Form {
        let g = |k: Gene| self.get(k);
        let tall = span.0 * m::pow(span.1 / span.0, g(Tall));
        Form {
            tall, nodes: 3.0 + 12.0 * g(Nodes), fork: 1 + (3.99 * g(Fork)) as usize, turn: lerp(1.0, m::PI, g(Turn)), angle: lerp(0.2, 1.85, g(Angle)), ratio: lerp(0.12, 0.95, g(Ratio)), shape: g(Shape),
            bare: 0.88 * g(Bare), bend: lerp(-1.0, 1.0, g(Bend)), depth: 1 + (2.99 * g(Depth)) as u8, leaf: (0.02 * m::pow(90.0, g(Leaf))).min(0.62 * tall), many: 1.0 + 11.0 * g(Many), round: lerp(0.06, 0.95, g(Round)),
            tilt: g(Tilt), rough: 0.55 * g(Rough) * g(Rough), fat: g(Fat),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Twig { pub a: V3, pub b: V3, /** `u32::MAX` for the first. */ pub parent: u32, pub level: u8 }
/// A bunch of leaves, or a whole branch that is not worked out further.
#[derive(Clone, Copy, Debug)]
pub struct Tuft { pub at: V3, pub dir: V3, pub twig: u32, /** How many shoots it stands for. */ pub share: f64, pub wide: f64 }
#[derive(Clone, Debug, Default)]
pub struct Body { pub twigs: Vec<Twig>, pub tufts: Vec<Tuft>, pub high: f64, pub wide: f64 }

/// How long a side branch is, by its place on the parent, 0 at the lowest: cones, balls and parasols.
fn profile(shape: f64, t: f64) -> f64 {
    let (cone, ball, top) = (1.06 - t, m::sin(m::PI * (0.08 + 0.84 * t)), 0.14 + 0.86 * t * t);
    if shape < 0.5 { lerp(cone, ball, 2.0 * shape) } else { lerp(ball, top, 2.0 * shape - 1.0) }
}
/// Grows a plant, breadth first, so that a small budget gives the same plant with less detail.
pub fn grow(f: &Form, sd: u64, budget: usize) -> Body {
    struct Axis { level: u8, at: V3, dir: V3, len: f64, parent: u32, spin: f64 }
    let mut r = Rng::new(sd ^ 0xf10a);
    let count = |l: u8| if l == 0 { f.nodes.round() } else { (f.nodes * m::pow(0.55, l as f64)).round().max(2.0) };
    // Shoots on a branch that is not worked out.
    let shoots = |l: u8| { let mut s = count(f.depth); for k in (l..f.depth).rev() { s = 1.0 + count(k) * f.fork as f64 * s * 0.8 } s };
    let mut b = Body::default();
    let mut q = VecDeque::from([Axis { level: 0, at: V3::ZERO, dir: V3::Y, len: f.tall, parent: u32::MAX, spin: 0.0 }]);
    while let Some(x) = q.pop_front() {
        let n = count(x.level) as usize;
        if b.twigs.len() + n > budget && x.level > 0 {
            // One stroke stands for all that would have grown here.
            let end = x.at + (x.dir + V3::Y * (f.bend * 0.4)).norm() * (0.62 * x.len);
            b.tufts.push(Tuft { at: end, dir: x.dir, twig: x.parent, share: shoots(x.level), wide: 0.42 * x.len });
            continue;
        }
        let step = x.len / n as f64;
        let (mut p, mut d, mut par, mut spin) = (x.at, x.dir, x.parent, x.spin);
        for i in 0..n {
            let t = (i + 1) as f64 / n as f64;
            // The trunk seeks the light more than it obeys its habit of bending.
            let lean = if x.level == 0 { 0.12 * f.bend.abs() * (1.0 - t) } else { f.bend * 1.3 / n as f64 };
            d = (d + V3::Y * lean + r.unit3() * (f.rough / (n as f64).sqrt())).norm();
            let e = p + d * step;
            b.twigs.push(Twig { a: p, b: e, parent: par, level: x.level });
            par = (b.twigs.len() - 1) as u32;
            p = e;
            let bare = if x.level == 0 { f.bare } else { 0.12 };
            if x.level < f.depth && t > bare {
                let k = profile(f.shape, (t - bare) / (1.0 - bare));
                let u = d.any_perp();
                let w = d.cross(u);
                for j in 0..f.fork {
                    let a = spin + m::TAU * j as f64 / f.fork as f64;
                    let (s, c) = m::sincos(a);
                    let (sa, ca) = m::sincos(f.angle);
                    let len = x.len * f.ratio * k * r.range(0.82, 1.18);
                    if len < 0.02 * f.tall { continue }
                    q.push_back(Axis { level: x.level + 1, at: p, dir: d * ca + (u * c + w * s) * sa, len, parent: par, spin: a });
                }
                spin += f.turn;
            }
            if x.level == f.depth || i + 1 == n { b.tufts.push(Tuft { at: p, dir: d, twig: par, share: 1.0, wide: f.leaf }) }
        }
    }
    b.high = b.twigs.iter().map(|t| t.b.y).chain(b.tufts.iter().map(|t| t.at.y + 0.3 * t.wide)).fold(0.05, f64::max);
    b.wide = b.tufts.iter().map(|t| t.at.x.hypot(t.at.z) + 0.5 * t.wide).fold(0.02, f64::max);
    b
}

/// Steps in which the leaves of a stand are counted, from its foot to its top.
const BINS: usize = 24;
/// Leaf area over every square metre of ground, by height above it, for a stand of plants.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Crowd { pub top: f64, pub above: [f64; BINS + 1] }
impl Crowd {
    fn over(&self, y: f64) -> f64 { if self.top <= 0.0 { return 0.0 } let t = (y / self.top * BINS as f64).max(0.0); if t >= BINS as f64 { 0.0 } else { let i = t as usize; lerp(self.above[i], self.above[i + 1], t - i as f64) } }
}
/// What a plant earns and spends in a year, in units of the light that falls on a square metre.
#[derive(Clone, Debug, Default)]
pub struct Worth { pub light: f64, /** Square metres. */ pub leaf: f64, /** Cubic metres. */ pub wood: f64, pub net: f64, /** Per ground it needs: what selection goes by. */ pub fit: f64, pub ground: f64, /** Radius of every twig at its foot. */ pub thick: Vec<f64>, /** Light that reaches every tuft, 0..1. */ pub lit: Vec<f64> }
/// Weakening of light by one layer of leaves.
const DIM: f64 = 0.55;
pub fn weigh(b: &Body, f: &Form, h: &Habitat, crowd: &Crowd) -> Worth {
    let shoot = f.many * f.leaf * f.leaf * f.round * 0.6;
    let mut w = Worth { thick: vec![0.0; b.twigs.len()], lit: vec![0.0; b.tufts.len()], ..Worth::default() };
    // ---- how thick the wood has to be, from the tips down ----
    let n = b.twigs.len();
    let (mut mass, mut sail, mut leaf) = (vec![(0.0, V3::ZERO); n], vec![(0.0, V3::ZERO); n], vec![0.0; n]);
    let flat = m::sin(f.angle.min(m::PI - f.angle).max(0.0));
    for t in &b.tufts {
        let a = shoot * t.share;
        w.leaf += a;
        let i = t.twig as usize;
        if i >= n { continue }
        // Fresh leaves, and the snow that stays on what lies level.
        let k = a * (0.3 + 9.0 * h.snow * flat * flat);
        mass[i].0 += k; mass[i].1 += t.at * k;
        sail[i].0 += a; sail[i].1 += t.at * a;
        leaf[i] += a;
    }
    let strong = 14e6 * (1.0 - 0.72 * f.fat);
    for i in (0..n).rev() {
        let t = &b.twigs[i];
        let bend = 9.81 * h.g * { let d = mass[i].1 - t.a * mass[i].0; d.x.hypot(d.z) } + 17.0 * h.wind * (sail[i].1 - t.a * sail[i].0).len();
        let mut r = m::cbrt(4.0 * bend / (m::PI * strong));
        // A column gives way under its own weight, however straight it stands.
        if t.level == 0 { r = r.max(0.0027 * m::pow((b.high - t.a.y).max(0.0), 1.5) * h.g.sqrt()) }
        r = r.max((leaf[i] * 2.2e-5).sqrt()).max(0.0012 * b.high.sqrt()) * (1.0 + 4.0 * f.fat * f.fat);
        w.thick[i] = r;
        let v = m::PI * r * r * (t.b - t.a).len() * 0.85;
        w.wood += v;
        let k = v * 750.0;
        let p = t.parent as usize;
        if p < n {
            let (m0, m1, s0, s1, l0) = (mass[i].0 + k, mass[i].1 + (t.a + t.b) * (0.5 * k), sail[i].0, sail[i].1, leaf[i]);
            mass[p].0 += m0; mass[p].1 += m1; sail[p].0 += s0; sail[p].1 += s1; leaf[p] += l0;
        }
    }
    // ---- the light that is caught, with the sun in two places ----
    let (se, ce) = m::sincos(h.sun);
    let cell = (0.24 * b.wide).max(0.3 * f.leaf).max(0.015);
    let mut order: Vec<(f64, usize, i64)> = Vec::with_capacity(b.tufts.len());
    // Leaves already met in every column of light, found by the column's number.
    const SLOTS: usize = 1024;
    let mut shade = vec![(i64::MIN, 0.0f64); SLOTS];
    for (sx, sz) in [(ce, 0.0), (-0.42 * ce, 0.91 * ce)] {
        let s = v3(sx, se, sz).norm();
        let u = s.cross(if se > 0.95 { V3::X } else { V3::Y }).norm();
        let q = s.cross(u);
        order.clear();
        order.extend(b.tufts.iter().enumerate().map(|(i, t)| (t.at.dot(s), i, ((t.at.dot(u) / cell).floor() as i64) * 4096 + (t.at.dot(q) / cell).floor() as i64)));
        order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        shade.fill((i64::MIN, 0.0));
        for (_, i, c) in &order {
            let t = &b.tufts[*i];
            let mut k = (c.wrapping_mul(0x9E37_79B9) >> 7) as usize % SLOTS;
            for _ in 0..SLOTS { if shade[k].0 == *c || shade[k].0 == i64::MIN { break } k = (k + 1) % SLOTS }
            shade[k].0 = *c;
            let a = shoot * t.share;
            // A large bunch reaches over its cell: only a part of it stands in its own shade.
            let room = (cell * cell).max(1.6 * t.wide * t.wide);
            let from = shade[k].1;
            let sky = m::exp(-DIM * (h.crowd * crowd.over(t.at.y) + h.shade) / se.max(0.3)) * m::exp(-DIM * from);
            w.light += 0.5 * room * sky * (1.0 - m::exp(-DIM * a / room));
            w.lit[*i] += 0.5 * sky;
            shade[k].1 += a / room;
        }
    }
    // Green stems catch light too, and keep water for the dry season.
    let skin: f64 = b.twigs.iter().zip(&w.thick).map(|(t, r)| 2.0 * r * (t.b - t.a).len()).sum();
    w.light += 0.45 * f.fat * f.fat * skin;
    let dry = (1.0 - h.wet) * (1.0 - 0.75 * f.fat);
    w.ground = m::PI * b.wide * b.wide * 0.7 + 0.004 * b.high * b.high + 0.002;
    // An old forest stands on three to eight hundredths of a cubic metre of wood per square metre:
    // that is where the upkeep of wood has to eat up what the leaves earn.
    w.net = 1.0 * h.light * w.light - w.leaf * (0.07 + 0.42 * dry * dry) - (4.0 + 520.0 / h.years) * w.wood * (1.0 + 0.5 * dry) - 0.02 * w.ground;
    // What is large takes long to grow, and is often broken by a storm before it bears seed.
    w.fit = w.net / m::pow(w.ground, 1.03) * if w.net > 0.0 { m::exp(-(b.high + 2.4 * b.wide) / h.span.1) } else { 1.0 };
    w
}

/// A line of descent.
#[derive(Clone, Debug)]
pub struct Lineage { pub best: Genome, /** The fittest of every generation. */ pub line: Vec<Genome>, pub fit: Vec<f64>, pub crowd: Crowd }
const FOLK: usize = 26;
/// Twigs that are looked at while plants are compared.
const SKETCH: usize = 96;
pub fn evolve(sd: u64, h: &Habitat, ancestor: &Genome, ages: usize) -> Lineage {
    let mut r = Rng::new(sd ^ 0xe701);
    let mut all: Vec<Genome> = (0..FOLK).map(|i| if i == 0 { *ancestor } else { ancestor.mutate(&mut r, 0.22) }).collect();
    let mut l = Lineage { best: *ancestor, line: vec![], fit: vec![], crowd: Crowd::default() };
    // A stand in which nobody can live grows thinner until somebody can.
    let mut dense = 1.0f64;
    let build = |g: &Genome| { let f = g.form(h.span); (f, grow(&f, sd, SKETCH)) };
    for age in 0..ages {
        let made: Vec<_> = all.iter().map(build).collect();
        let worth: Vec<Worth> = made.iter().map(|(f, b)| weigh(b, f, h, &l.crowd)).collect();
        let mut rank: Vec<usize> = (0..all.len()).collect();
        rank.sort_by(|a, b| worth[*b].fit.total_cmp(&worth[*a].fit).then(a.cmp(b)));
        l.best = all[rank[0]];
        l.line.push(l.best);
        l.fit.push(worth[rank[0]].fit);
        // The better half makes up the stand in whose shade the next generation grows.
        let half = &rank[..FOLK / 2];
        let top = half.iter().map(|i| made[*i].1.high).fold(0.0, f64::max);
        let mut c = Crowd { top, ..Crowd::default() };
        for i in half {
            let (f, b) = &made[*i];
            let k = f.many * f.leaf * f.leaf * f.round * 0.6 / worth[*i].ground / half.len() as f64;
            for t in &b.tufts { let y = (t.at.y / top * BINS as f64).clamp(0.0, BINS as f64 - 1.0) as usize; c.above[y] += k * t.share }
        }
        for i in (0..BINS).rev() { c.above[i] += c.above[i + 1] }
        dense = (dense * m::exp((worth[rank[FOLK / 4]].fit * 4.0).clamp(-0.35, 0.12))).clamp(0.02, 1.0);
        // Nobody stands under more leaves than light can feed.
        for v in &mut c.above { *v = (*v * dense).min(7.0) }
        let old = l.crowd;
        l.crowd = if age == 0 { c } else { Crowd { top: lerp(old.top, c.top, 0.5), above: core::array::from_fn(|i| lerp(old.above[i], c.above[i], 0.5)) } };
        let much = lerp(0.16, 0.035, age as f64 / ages as f64);
        let mut next: Vec<Genome> = rank[..3].iter().map(|i| all[*i]).collect();
        let pick = |r: &mut Rng| { let a = r.below(FOLK as u32) as usize; let b = r.below(FOLK as u32) as usize; let c = r.below(FOLK as u32) as usize; all[rank[a.min(b).min(c)]] };
        while next.len() < FOLK { let (a, b) = (pick(&mut r), pick(&mut r)); let g = if r.chance(0.7) { a.cross(&b, &mut r) } else { a }; next.push(g.mutate(&mut r, much)) }
        all = next;
    }
    l
}

/// A kind of plant, ready to be planted.
#[derive(Clone, Debug)]
pub struct Species { pub seed: u64, pub gene: Genome, pub home: Habitat, pub line: Lineage, pub high: f64, pub wide: f64, pub leaf: f64, pub wood: f64, /** Colours as the eye sees them. */ pub green: [f64; 3], pub bark: [f64; 3], pub bloom: Option<[f64; 3]> }
/// Levels of detail of a plant: twigs, sides of the trunk, leaves.
const DETAIL: [(usize, usize, usize); 4] = [(200, 6, 620), (64, 4, 190), (20, 3, 56), (5, 3, 15)];
pub const LODS: usize = DETAIL.len();
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] { let t = clamp01(t); core::array::from_fn(|i| lerp(a[i], b[i], t)) }
impl Species {
    pub fn new(sd: u64, home: Habitat, ancestor: &Genome, ages: usize, green: [f64; 3], bark: [f64; 3], bloom: Option<[f64; 3]>) -> Species {
        let line = evolve(sd, &home, ancestor, ages);
        let f = line.best.form(home.span);
        let b = grow(&f, sd, DETAIL[0].0);
        let w = weigh(&b, &f, &home, &line.crowd);
        Species { seed: sd, gene: line.best, home, high: b.high, wide: b.wide, leaf: w.leaf, wood: w.wood, line, green, bark, bloom }
    }
    pub fn form(&self) -> Form { self.gene.form(self.home.span) }
    /// The plant as it is seen from near (0) to far (3).
    pub fn mesh(&self, lod: usize) -> Mesh { shape(&self.form(), self.seed, &self.home, &self.line.crowd, lod, self.green, self.bark, self.bloom) }
    /// What one would call it.
    pub fn title(&self) -> String {
        let f = self.form();
        let slim = self.high / self.wide.max(1e-6);
        let look = if f.fat > 0.55 { "肉茎" } else if slim > 3.6 { "独柱" } else if f.shape > 0.72 && f.bare > 0.3 { "伞冠" } else if f.bend < -0.45 { "垂枝" } else if f.shape < 0.28 { "塔形" } else if f.leaf > 0.55 { "巨叶" } else if f.round < 0.16 { "针叶" } else if f.round > 0.7 { "圆叶" } else { "球冠" };
        let c = self.green;
        let (r, g, b) = (c[0], c[1], c[2]);
        let hue = if r > 1.18 * g && b > 0.8 * g { "绯" } else if r > 1.05 * g { "金" } else if b > 1.02 * g { "蓝" } else if g > 1.25 * r { "青" } else { "苍" };
        let sort = if self.high > 7.0 { "木" } else if self.high > 2.2 { "树" } else if self.high > 0.75 { "丛" } else if self.bloom.is_some() { "花" } else { "草" };
        format!("{look}{hue}{sort}")
    }
}

/// Builds the surface of a plant.
fn shape(f: &Form, sd: u64, h: &Habitat, crowd: &Crowd, lod: usize, green: [f64; 3], bark: [f64; 3], bloom: Option<[f64; 3]>) -> Mesh {
    let (budget, sides, leaves) = DETAIL[lod.min(LODS - 1)];
    let b = grow(f, sd, budget);
    let w = weigh(&b, f, h, &Crowd { top: crowd.top, above: crowd.above.map(|v| v * 0.4) });
    let mut o = Mesh::default();
    let mut r = Rng::new(seed(sd, lod as u64 ^ 0x1eaf));
    let high = b.high;
    let sway = |p: V3| { let t = clamp01(p.y / high); 0.035 * high.min(12.0) * t * t };
    let heart = v3(0.0, 0.58 * high, 0.0);
    let stem = mix(bark, green, smoothstep(0.25, 0.8, f.fat) * 0.9);
    // From afar a trunk is a few long pieces.
    let trunk = b.twigs.iter().take_while(|t| t.level == 0).count();
    let hop = [1, 1, trunk.div_ceil(4), trunk.div_ceil(2)][lod.min(LODS - 1)].max(1);
    for (i, t) in b.twigs.iter().enumerate() {
        let ra = w.thick[i];
        if hop > 1 && i < trunk {
            if i % hop != 0 { continue }
            let k = (i + hop - 1).min(trunk - 1);
            let c = |p: V3| Paint { col: stem, sway: sway(p), glow: 0.0, open: 0.7, mark: [0; 4] };
            o.tube(t.a, b.twigs[k].b, ra * 1.1, w.thick[k] * 0.8, sides, c(t.a), c(b.twigs[k].b));
            continue;
        }
        let kid = b.twigs.iter().enumerate().skip(i + 1).take(24).find(|k| k.1.parent == i as u32 && k.1.level == t.level).map(|k| w.thick[k.0]);
        let rb = kid.unwrap_or(ra * 0.45);
        // What is thinner than a hair at the distance of this detail is left out.
        if lod > 0 && ra < 0.0016 * high * lod as f64 && t.level > 0 { continue }
        let sd = if t.level == 0 { sides } else if lod == 0 && t.level == 1 { 4 } else { 3 };
        // Close up, thick wood shows its bark, with more ridges the thicker it is.
        let rind = if lod == 0 && ra > 0.035 && f.fat < 0.6 { [0, 0, look::with(look::BARK, (3.0 + 9.0 * m::sqrt(ra)) as usize), (i % 97) as i8] } else { [0; 4] };
        let c = |p: V3, r: f64| Paint { col: mix(stem, green, smoothstep(0.02, 0.002, r / high.sqrt()) * 0.55), sway: sway(p), glow: 0.0, open: lerp(0.55, 0.95, clamp01(p.x.hypot(p.z) / b.wide)), mark: rind };
        // The foot of a trunk widens and goes into the ground.
        let (a, ra) = if t.parent == u32::MAX { (t.a - V3::Y * (0.05 * high).min(0.8), ra * 1.35) } else { (t.a, ra) };
        o.tube(a, t.b, ra, rb, sd, c(t.a, ra), c(t.b, rb));
    }
    // ---- leaves: as many as this distance needs, as large as makes up for the rest ----
    let total: f64 = b.tufts.iter().map(|t| t.share * f.many).sum();
    let thin = (leaves as f64 / total.max(1.0)).min(1.0);
    // Fewer leaves hide each other less, so a little less than the whole area will do.
    let grown = m::pow(1.0 / thin, 0.46).min(0.62 * high / f.leaf);
    // Where one piece stands for many leaves it is drawn as a twig that carries them.
    let twig = grown > 1.45;
    let kind = if !twig { look::with(look::LEAF, (4.0 + 5.0 * (1.0 - f.round)) as usize) } else if f.round < 0.2 { look::with(look::NEEDLES, 15) } else { look::with(look::FROND, ((2.6 * grown / (0.4 + f.round)) as usize).clamp(4, 12)) };
    // Air between the leaflets has to be made up for as well.
    let len = f.leaf * grown * if twig { 1.25 } else { 1.0 };
    let slim = if twig { f.round.clamp(0.42, 0.95) } else { f.round.max(0.05) };
    let mut owed = 0.5;
    for (i, t) in b.tufts.iter().enumerate() {
        owed += t.share * f.many * thin;
        let lit = clamp01(w.lit[i] / m::exp(-DIM * h.shade / m::sin(h.sun).max(0.3)));
        let (u, v) = { let u = t.dir.any_perp(); (u, t.dir.cross(u)) };
        let n = owed.floor() as usize;
        owed -= n as f64;
        let turn = r.range(0.0, m::TAU);
        for k in 0..n {
            let a = turn + m::TAU * k as f64 / n as f64 + r.range(-0.25, 0.25);
            let (s, c) = m::sincos(a);
            let out = u * c + v * s;
            let tilt = lerp(0.25, 1.75, f.tilt) + r.range(-0.2, 0.2);
            let (st, ct) = m::sincos(tilt);
            let along = (t.dir * ct + out * st + V3::Y * (0.25 * f.bend)).norm();
            // A bunch that stands for a branch fills the room of that branch.
            let spread = if t.share > 1.0 { r.unit3() * (t.wide * m::cbrt(r.f64())) } else { V3::ZERO };
            let foot = t.at + spread + along * (0.05 * len);
            let size = len * r.range(0.78, 1.2) * if t.share > 1.0 { 1.0 } else { lerp(0.8, 1.0, lit) };
            let mut across = along.cross(out);
            if across.len2() < 1e-6 { across = along.any_perp() }
            let across = Rng::unit3(&mut r).lerp(across.norm(), 0.8);
            let across = (across - along * across.dot(along)).norm();
            let face = along.cross(across).norm();
            let face = if face.dot(foot - heart) + face.y * 0.4 * high < 0.0 { -face } else { face };
            // Light falls on a crown as on one body, with a hint of every leaf's own lie.
            let soft = ((foot - heart).norm() * 0.9 + V3::Y * 0.45 + face * 0.55).norm();
            let half = across * (0.5 * size * slim);
            let mid = foot + along * (0.46 * size) + face * (0.05 * size);
            let tip = foot + along * size - V3::Y * (0.16 * size * (1.0 - f.fat));
            let tone = r.range(0.86, 1.12);
            let flower = bloom.filter(|_| f.tall < 1.2 && t.at.y > 0.62 * high && (k as u32).is_multiple_of(2));
            let col = flower.unwrap_or_else(|| mix(green, [green[0] * 1.25 + 0.05, green[1] * 1.12 + 0.03, green[2] * 0.8], 0.5 * lit).map(|c| c * tone));
            let paint = Paint { col, sway: sway(foot) + 0.10 * size.min(0.6), glow: if flower.is_some() { 0.5 } else { lerp(0.85, 0.3, f.fat) }, open: lerp(0.34, 1.0, m::pow(lit, 0.6)), mark: [0, 0, if flower.is_some() { look::with(look::PETAL, 6) } else { kind }, r.below(127) as i8] };
            o.leaf([foot, mid - half, tip, mid + half], soft, paint);
            // It hangs on something, even where that is only a hint of a branch.
            if lod == 0 && spread.len2() > 0.0 { let w = across * (0.007 * high.sqrt()); o.tri([t.at - w, t.at + w, foot], soft, Paint { col: stem, mark: [0; 4], glow: 0.0, ..paint }) }
        }
    }
    o
}

/// Ways of life on a living world, in the order in which [`Flora::kinds`] has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Niche { Wood, Mate, Steppe, Cold, Shrub, Herb, Flower }
pub const NICHES: [Niche; 7] = [Niche::Wood, Niche::Mate, Niche::Steppe, Niche::Cold, Niche::Shrub, Niche::Herb, Niche::Flower];
/// All that grows on one world.
#[derive(Clone, Debug)]
pub struct Flora { pub kinds: Vec<Species> }
/// Generations between the first plants and those one meets.
const AGES: usize = 36;
impl Flora {
    /// `g` is the pull at the ground, `light` the strength of the sun, ours being 1.
    pub fn of(l: &Land, g: f64, light: f64) -> Flora { Flora { kinds: NICHES.iter().map(|n| Flora::kind(l, *n, g, light)).collect() } }
    /// One of its kinds; they can be worked out in any order.
    pub fn kind(l: &Land, n: Niche, g: f64, light: f64) -> Species {
        let sd = seed(l.seed ^ 0xf107a, n as u64);
        let mut r = Rng::new(l.seed ^ 0xa9ce);
        // Everything on a world descends from the same first plant, and still shows it.
        let first = Genome::random(&mut r);
        let (flower, flower2) = { let h = r.f64(); (h, h + r.range(0.25, 0.6)) };
        let bark = hsv(r.range(0.02, 0.12), r.range(0.08, 0.5), r.range(0.26, 0.72));
        let mut r = Rng::new(sd);
        let first = first.mutate(&mut r, if n == Niche::Mate { 0.5 } else { 0.22 });
        let g = g.clamp(0.05, 6.0);
        let tall = 50.0 * m::pow(g, -0.35).clamp(0.5, 2.2);
        let base = Habitat { g, light: light.clamp(0.35, 2.2), wet: lerp(0.62, 1.0, l.wet), wind: lerp(0.35, 1.3, clamp01(l.air.dense / 2.0)), snow: 0.0, sun: 1.0, crowd: 1.0, shade: 0.0, years: 80.0, span: (0.6, tall) };
        let home = match n {
            Niche::Wood => base,
            Niche::Mate => Habitat { crowd: 0.8, years: 45.0, ..base },
            Niche::Steppe => Habitat { wet: 0.25, crowd: 0.3, years: 60.0, span: (0.6, 0.55 * tall), ..base },
            Niche::Cold => Habitat { wet: 0.7, snow: 1.0, sun: 0.42, crowd: 0.7, ..base },
            Niche::Shrub => Habitat { shade: 0.9, crowd: 0.4, years: 14.0, span: (0.2, 3.4), ..base },
            Niche::Herb | Niche::Flower => Habitat { shade: 0.2, crowd: 0.35, years: 1.0, span: (0.05, 0.62), ..base },
        };
        let p = tame(l.plant.map(|v| m::pow(v, 1.0 / 2.2)));
        let k = r.range(-0.10, 0.10);
        let green = [p[0] * (1.0 + 1.4 * k), p[1] * (1.0 - 0.4 * k), p[2] * (1.0 - 1.6 * k)].map(|v| (v * r.range(0.92, 1.06)).clamp(0.02, 0.98));
        let green = if n == Niche::Steppe { mix(green, l.soil.map(|v| m::pow(v, 1.0 / 2.2)), 0.3) } else if n == Niche::Cold { green.map(|v| v * 0.8) } else { green };
        let bloom = match n { Niche::Herb => Some(hsv(flower, r.range(0.35, 0.75), 0.95)), Niche::Flower => Some(hsv(flower2, r.range(0.2, 0.7), 0.98)), _ => None };
        Species::new(sd, home, &first, AGES, green, bark, bloom)
    }
}
/// Leaves are never as pure in colour as a planet looks from afar.
pub(crate) fn tame(c: [f64; 3]) -> [f64; 3] { let g = 0.30 * c[0] + 0.59 * c[1] + 0.11 * c[2]; let w = [1.06, 1.0, 0.72]; [0, 1, 2].map(|i| lerp(c[i], g * w[i], 0.42)) }
pub(crate) fn hsv(h: f64, s: f64, v: f64) -> [f64; 3] { let f = |n: f64| { let k = (n + h * 6.0).rem_euclid(6.0); v - v * s * k.min(4.0 - k).clamp(0.0, 1.0) }; [f(5.0), f(3.0), f(1.0)] }

/// One bunch of grass. Its blades are as long and as stiff as wind and weight allow. From afar,
/// fewer and wider ones do.
pub fn turf(l: &Land, g: f64, blades: usize, far: bool) -> Mesh {
    let mut r = Rng::new(l.seed ^ 0x7a2f);
    let high = 0.30 * m::pow(g.clamp(0.1, 6.0), -0.4) * r.range(0.7, 1.5);
    let (wide, lean) = (r.range(0.007, 0.020) * if far { 2.6 } else { 1.0 }, r.range(0.25, 0.75));
    let p = tame(l.plant.map(|v| m::pow(v, 1.0 / 2.2)));
    let tip = mix(p, l.soil.map(|v| m::pow(v, 1.0 / 2.2)), r.range(0.15, 0.6)).map(|v| (v * 1.12).min(1.0));
    let mut o = Mesh::default();
    for i in 0..blades {
        let a = m::TAU * (i as f64 + r.range(-0.4, 0.4)) / blades as f64 * 2.4;
        let (s, c) = m::sincos(a);
        let (out, side) = (v3(c, 0.0, s), v3(-s, 0.0, c));
        let h = high * r.range(0.6, 1.25);
        let k = lean * r.range(0.4, 1.5);
        let foot = out * (0.24 * m::sqrt(r.f64()));
        let at = |t: f64| foot + out * (k * h * t * t) + V3::Y * (h * t * (1.0 - 0.25 * k * t));
        // The light on grass is that on the ground it covers.
        let n = (V3::Y + out * 0.25).norm();
        let c = |t: f64| Paint { col: mix(p.map(|v| v * 0.62), tip, t), sway: 0.5 * h * t * t, glow: 0.8, open: 0.45 + 0.55 * t, mark: [0; 4] };
        let (b, m1) = (at(0.0) - V3::Y * 0.05, at(0.55));
        let w = wide * r.range(0.7, 1.3);
        if !o.room(5) { break }
        if far { let k = [(b - side * (0.5 * w), 0.1), (b + side * (0.5 * w), 0.1), (at(1.0), 1.0)].map(|q| o.push(q.0, n, c(q.1))); o.index.extend(k); continue }
        let k0 = o.push(b - side * (0.5 * w), n, c(0.0));
        let k1 = o.push(b + side * (0.5 * w), n, c(0.0));
        let k2 = o.push(m1 - side * (0.42 * w), n, c(0.6));
        let k3 = o.push(m1 + side * (0.42 * w), n, c(0.6));
        let k4 = o.push(at(1.0), n, c(1.0));
        o.index.extend([k0, k1, k2, k1, k3, k2, k2, k3, k4]);
    }
    o
}
#[cfg(test)]
mod tests {
    use super::*;
    pub fn wood(g: f64) -> Habitat { Habitat { g, light: 1.0, wet: 0.9, wind: 1.0, snow: 0.0, sun: 1.0, crowd: 1.0, shade: 0.0, years: 80.0, span: (0.6, 50.0) } }
    fn mean_height(h: Habitat) -> f64 { let n = 6; (0..n).map(|s| { let a = Genome::random(&mut Rng::new(s + 40)); let l = evolve(s, &h, &a, 40); grow(&l.best.form(h.span), s, SKETCH).high }).sum::<f64>() / n as f64 }
    #[test] fn everything_grows_from_something() {
        let mut r = Rng::new(2);
        for i in 0..60 {
            let f = Genome::random(&mut r).form((0.5, 60.0));
            for budget in [5, 40, 200] {
                let b = grow(&f, i, budget);
                assert!(b.twigs.len() <= budget.max(16) && !b.tufts.is_empty());
                for (k, t) in b.twigs.iter().enumerate() { if t.parent != u32::MAX { let p = b.twigs[t.parent as usize]; assert!((t.parent as usize) < k && (p.b - t.a).len() < 1e-9) } }
                assert!(b.tufts.iter().all(|t| (t.twig as usize) < b.twigs.len() && t.at.is_finite()));
            }
        }
    }
    #[test] fn wood_is_thicker_where_more_hangs_on_it() {
        let mut r = Rng::new(9);
        let h = wood(1.0);
        for i in 0..20 {
            let f = Genome::random(&mut r).form((2.0, 40.0));
            let b = grow(&f, i, 150);
            let w = weigh(&b, &f, &h, &Crowd::default());
            for (k, t) in b.twigs.iter().enumerate() { if t.parent != u32::MAX { assert!(w.thick[t.parent as usize] >= 0.8 * w.thick[k]) } }
            let heavy = weigh(&b, &f, &Habitat { g: 3.0, ..h }, &Crowd::default());
            assert!(heavy.wood > w.wood);
            // Nobody catches more light than falls on the ground they shade, whatever the sun's height.
            assert!(w.light <= 4.0 * (b.wide + f.leaf + 0.2).powi(2) * 2.0 + 3.0 * b.high * b.wide, "{} {}", w.light, b.wide);
        }
    }
    #[test] fn selection_makes_plants_fitter() {
        let h = wood(1.0);
        let a = Genome::random(&mut Rng::new(5));
        let l = evolve(5, &h, &a, 40);
        // Measured in the same shade, the last generation beats the first.
        let fit = |g: &Genome| { let f = g.form(h.span); weigh(&grow(&f, 5, SKETCH), &f, &h, &l.crowd).fit };
        assert!(fit(l.line.last().unwrap()) > fit(&l.line[0]) + 0.05, "{} {}", fit(&l.line[0]), fit(l.line.last().unwrap()));
        assert_eq!(l.best, evolve(5, &h, &a, 40).best);
    }
    #[test] fn the_world_shapes_its_trees() {
        let (light, ours, heavy) = (mean_height(wood(0.3)), mean_height(wood(1.0)), mean_height(wood(3.0)));
        println!("heights {light} {ours} {heavy}");
        assert!(light > 1.15 * ours && ours > 1.15 * heavy, "{light} {ours} {heavy}");
        // Without neighbours there is nobody to outgrow.
        let alone = mean_height(Habitat { crowd: 0.0, ..wood(1.0) });
        assert!(alone < 0.6 * ours, "{alone} {ours}");
        assert!(ours > 6.0 && ours < 60.0);
    }
    #[test] fn surfaces_are_sound_and_far_ones_cheap() {
        let h = wood(1.0);
        for s in 0..4 {
            let k = Species::new(s, h, &Genome::random(&mut Rng::new(s ^ 77)), 12, [0.2, 0.4, 0.1], [0.4, 0.3, 0.2], None);
            let n: Vec<usize> = (0..LODS).map(|l| { let m = k.mesh(l); assert!(m.sound()); m.tris() }).collect();
            println!("{} {:.1} m × {:.1} m, {n:?}", k.title(), k.high, k.wide);
            assert!(n[0] < 4200 && n[1] < 1100 && n[2] < 320 && n[3] < 90 && n[3] > 8, "{n:?}");
        }
    }
}
