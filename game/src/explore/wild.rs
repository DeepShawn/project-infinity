//! What stands around the traveller: which plants and stones there are, in how much detail each is
//! drawn, and what casts a shadow.

use super::{Explorer, Seed, folk::Folk, town::Visit};
use crate::app::work::{Ground, Grown, Task};
use inf_core::{Quat, V3, hash, m, mesh::{Prop, f16}, smoothstep, v3};
use inf_life::{flora::{self, LODS, NICHES}, grove::{self, STONE, Sprout}, herd::{Herd, NEAR, Posts}, rock::{self, MARKS, STONES}};
use inf_renderer::{Renderer, wild::{Cast, Set, WildView}};
use inf_universe::{planet::{Climate, Land, TileId}, rules::Rules, system::{EARTH, Planet, System}};
use std::collections::{HashMap, HashSet};

/// How far one sees what, by quality. Lengths in metres.
struct Scope { wood: f64, under: f64, turf: f32, lush: f32, side: u32, casts: &'static [f64], /** Detail: how many heights away a plant is still drawn with every leaf. */ fine: f64 }
const SCOPES: [Scope; 4] = [
    Scope { wood: 340.0, under: 46.0, turf: 20.0, lush: 0.45, side: 1024, casts: &[80.0], fine: 1.0 },
    Scope { wood: 620.0, under: 78.0, turf: 30.0, lush: 0.8, side: 1536, casts: &[38.0, 230.0], fine: 1.7 },
    Scope { wood: 1100.0, under: 120.0, turf: 36.0, lush: 1.0, side: 2048, casts: &[42.0, 320.0], fine: 2.4 },
    Scope { wood: 1900.0, under: 170.0, turf: 40.0, lush: 1.0, side: 3072, casts: &[46.0, 420.0], fine: 3.6 },
];
/// Bunches of grass that are prepared for a tile.
pub const TURF: usize = 1500;
const KINDS: usize = NICHES.len() + (STONES + MARKS) as usize;

/// Weight of things at the ground and strength of the sun, ours being 1.
pub fn conditions(s: &System, p: &Planet, a: f64, rules: &Rules) -> (f64, f64) {
    let r = p.land.radius / 6.371e6;
    let lum: f64 = s.stars.iter().map(|t| t.lum).sum();
    (rules.g * p.mass / EARTH / (r * r), lum / (a * a).max(1e-9))
}

struct Stem { pos: [f32; 3], turn: [i16; 4], scale: f32, tone: [u8; 3], kind: u8, rank: u8 }
struct Patch { center: V3, reach: f64, stems: Vec<Stem> }
#[derive(Default)]
struct Shade { rev: u64, data: u64, at: V3, foot: V3, sun: V3, range: f64, items: Vec<Prop>, sets: Vec<Set> }
/// A kind of plant one can read about.
#[derive(Clone, Debug, Default)]
pub struct Card { pub title: String, pub high: f64, pub wide: f64, pub leaf: f64, pub wood: f64, pub fit: Vec<f32> }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Errand { Kind(u8), Wood(TileId), Under(TileId) }

#[derive(Default)]
pub struct Wild {
    pub town: Option<Visit>,
    world: u64, pub cards: [Option<Card>; NICHES.len()], room: Vec<f32>,
    wood: HashMap<TileId, Patch>, under: HashMap<TileId, Patch>, asked: HashSet<Errand>,
    /// Counts changes of what stands around.
    data: u64, rev: u64, looked: Option<(V3, usize)>, want: Vec<Errand>,
    buckets: Vec<Vec<Prop>>, items: Vec<Prop>, sets: Vec<Set>, casts: Vec<Shade>, turf: Vec<TileId>,
}
pub fn key(world: u64, kind: usize, lod: usize) -> u64 { hash::seed(world ^ 0x3e5a, (kind * 8 + lod) as u64) }

impl Wild {
    /// Prepare the local terrain before any worker is sent to that place. Only new
    /// foundations invalidate ground tasks. Passing years just move the buildings.
    pub fn settle(&mut self, x: &mut Explorer, r: &mut Renderer, folk: &Folk) -> bool {
        let Some(i) = Visit::nearby(x, folk) else {
            if self.town.take().is_some() { self.data += 1 }
            return false
        };
        if self.world != folk.world() {
            let (Some(l), Some(s), Some(p)) = (&x.here.land, &x.here.system, x.here.planet()) else { return false };
            self.begin(r, l, conditions(s, p, p.a, &x.here.rules).0);
        }
        let mut changed = false;
        if self.town.as_ref().is_none_or(|v| v.place != i)
            || x.here.land.as_ref().is_some_and(|l| l.sites.is_empty()) {
            let (v, new_ground) = Visit::begin(x, folk, i, r);
            self.town = Some(v);
            self.data += 1;
            if new_ground {
                changed = true;
                self.wood.clear();
                self.under.clear();
            }
        }
        if let Some(v) = &mut self.town {
            if v.refresh(folk) { self.data += 1 }
            v.settle(x);
        }
        changed
    }
    /// Paired with Canvas dropping the old tile and vegetation jobs. If a traveller
    /// comes back to this world before visiting any other ground, it can ask again.
    pub(super) fn cancel_patches(&mut self) {
        self.looked = None;
        self.asked.retain(|e| matches!(e, Errand::Kind(_)));
    }

    fn begin(&mut self, r: &mut Renderer, l: &Land, g: f64) {
        *self = Wild { world: l.seed, rev: self.rev, buckets: vec![vec![]; KINDS * LODS], casts: vec![Shade::default(), Shade::default()], ..Wild::default() };
        r.land.wild.clear();
        // Stones and grass are quickly made; plants have to evolve first.
        for k in 0..STONES as usize { for (lod, fine) in [3, 2, 1, 0].into_iter().enumerate() { r.land.wild.add(&r.gpu, key(l.seed, NICHES.len() + k, lod), &rock::stone(l, k as u64, fine)) } }
        if l.climate != Climate::Garden { for k in 0..MARKS as usize { for (lod, fine) in [3, 2, 1, 0].into_iter().enumerate() { r.land.wild.add(&r.gpu, key(l.seed, NICHES.len() + STONES as usize + k, lod), &rock::mark(l, k as u64, fine)) } } self.room = vec![1.0] }
        if l.climate == Climate::Garden { for (i, (n, far)) in [(9, false), (6, true)].into_iter().enumerate() { r.land.wild.add(&r.gpu, key(l.seed, KINDS, i), &flora::turf(l, g, n, far)) } }
    }
    /// Asks for what is missing around the traveller, nearest first. Returns the next errand.
    pub fn tend(&mut self, x: &Explorer, r: &mut Renderer, tier: usize, at: &Ground, patches: bool) -> Option<Task> {
        let (Some(l), Some(f), Some(s), Some(p)) = (&x.here.land, &x.feet, &x.here.system, x.here.planet()) else { return None };
        if l.climate == Climate::Gas || x.lg > 5.2 { return None }
        if self.world != l.seed { let a = match x.here.path.body { Some(inf_universe::system::Where::Moon(i, _)) => s.planets[i as usize].a, _ => p.a }; self.begin(r, l, conditions(s, p, a, &x.here.rules).0) }
        let alive = l.climate == Climate::Garden;
        if alive { for (k, c) in self.cards.iter().enumerate() { if c.is_none() && self.asked.insert(Errand::Kind(k as u8)) { return Some(Task::Flora { at: at.clone(), kind: k as u8 }) } } }
        if !patches || x.lg > 3.3 || x.lg < -1.5 { return None }
        let q = &SCOPES[tier.min(3)];
        // Where one stands decides what is needed; it is looked at again after some steps.
        if self.looked.is_none_or(|w| (w.0 - f.dir).len() * l.radius > 9.0 || w.1 != tier) {
            self.looked = Some((f.dir, tier));
            let ready = self.cards.iter().all(Option::is_some);
            self.want.clear();
            let near = |v: Vec<TileId>| { let mut v: Vec<(f64, TileId)> = v.into_iter().map(|t| ((t.dir(0.5, 0.5) - f.dir).len2(), t)).collect(); v.sort_by(|a, b| b.0.total_cmp(&a.0)); v };
            let (kw, ku) = (grove::level(l.radius, grove::WOOD), grove::level(l.radius, grove::UNDER));
            if !alive || ready { self.want.extend(near(grove::around(l.radius, kw, f.dir, q.wood)).into_iter().map(|t| Errand::Wood(t.1))) } else { self.looked = None }
            self.want.extend(near(grove::around(l.radius, ku, f.dir, q.under)).into_iter().map(|t| Errand::Under(t.1)));
            self.want.retain(|e| match e { Errand::Wood(t) => !self.wood.contains_key(t), Errand::Under(t) => !self.under.contains_key(t), _ => false } && !self.asked.contains(e));
            // What was left behind is forgotten.
            let c = f.dir * l.radius;
            self.wood.retain(|_, p| (p.center - c).len() < q.wood * 1.7 + 300.0);
            self.under.retain(|_, p| (p.center - c).len() < q.under * 1.7 + 80.0);
        }
        if self.asked.len() > 10 { return None }
        let e = self.want.pop()?;
        self.asked.insert(e);
        let id = |t: TileId| (t.face, t.level, t.x, t.y);
        Some(match e { Errand::Wood(t) => Task::Grove { at: at.clone(), id: id(t), room: self.room.clone() }, Errand::Under(t) => Task::Grove { at: at.clone(), id: id(t), room: vec![] }, Errand::Kind(kind) => Task::Flora { at: at.clone(), kind } })
    }
    /// The errand of a task, to be handed back with its result.
    pub fn errand(t: &Task) -> Option<Errand> { let id = |i: &(u8, u8, u32, u32)| TileId { face: i.0, level: i.1, x: i.2, y: i.3 }; match t { Task::Flora { kind, .. } => Some(Errand::Kind(*kind)), Task::Grove { id: i, room, .. } => Some(if room.is_empty() { Errand::Under(id(i)) } else { Errand::Wood(id(i)) }), _ => None } }
    pub fn grown(&mut self, r: &mut Renderer, world: u64, e: Errand, g: &mut Grown) {
        let Errand::Kind(k) = e else { return };
        if world != self.world { return }
        self.asked.remove(&e);
        for (lod, m) in g.lods.iter().enumerate() { r.land.wild.add(&r.gpu, key(world, k as usize, lod), m) }
        self.cards[k as usize] = Some(Card { title: std::mem::take(&mut g.title), high: g.high, wide: g.wide, leaf: g.leaf, wood: g.wood, fit: std::mem::take(&mut g.fit) });
        self.room = self.cards.iter().map(|c| c.as_ref().map_or(4.0, |c| c.wide as f32)).collect();
    }
    pub fn planted(&mut self, l: &Land, e: Errand, v: &[Sprout]) {
        if l.seed != self.world { return }
        self.asked.remove(&e);
        let (Errand::Wood(t) | Errand::Under(t)) = e else { return };
        let center = t.dir(0.5, 0.5) * l.radius;
        let q0 = Quat::between(V3::Y, center.norm());
        let stems: Vec<Stem> = v.iter().map(|s| {
            let (sn, c) = m::sincos(0.5 * s.turn as f64);
            let q = q0 * Quat { x: 0.0, y: sn, z: 0.0, w: c };
            // Neighbours of one kind differ a little in colour.
            let k = s.tone as f64 / 255.0 - 0.5;
            let f = |v: f64| (128.0 * v).clamp(0.0, 255.0) as u8;
            let i = |v: f64| (v * 32767.0) as i16;
            Stem { pos: s.pos, turn: [i(q.x), i(q.y), i(q.z), i(q.w)], scale: s.size, tone: [f(1.0 + 0.20 * k), f(1.0 + 0.10 * k), f(1.0 - 0.16 * k)], kind: if s.kind >= STONE { (NICHES.len() as u8) + s.kind - STONE } else { s.kind }, rank: s.rank }
        }).collect();
        let reach = stems.iter().map(|s| (s.pos[0].hypot(s.pos[1]).hypot(s.pos[2])) as f64).fold(0.0, f64::max) + 12.0;
        self.data += 1;
        if matches!(e, Errand::Wood(_)) { self.wood.insert(t, Patch { center, reach, stems }); } else { self.under.insert(t, Patch { center, reach, stems }); }
    }
    pub fn lost(&mut self, world: u64, e: Errand) {
        if world == self.world { self.asked.remove(&e); self.looked = None }
    }
    /// Heights of all kinds of plants, once they are known.
    pub fn heights(&self, world: u64) -> Option<Vec<f32>> {
        if world != self.world {return None}
        self.cards.iter().map(|c| c.as_ref().map(|c| c.high as f32)).collect()
    }
    /// Counts changes of what stands around.
    pub fn data(&self) -> u64 { self.data }
    /// What animals cannot walk through.
    pub fn posts(&self, h: &Herd) -> Posts {
        let mut v = Posts::default();
        if let Some(t) = &self.town { t.posts(h, &mut v) }
        let middle = h.dir * h.radius;
        for (big, p) in self.wood.values().map(|p| (true, p)).chain(self.under.values().map(|p| (false, p))) {
            if (p.center - middle).len() - p.reach > NEAR { continue }
            for s in &p.stems {
                let k = s.kind as usize;
                let (r, high) = match self.cards.get(k) {
                    // Half of a trunk's cylinder is wood.
                    Some(Some(c)) if big && c.high > 1.5 => (m::sqrt(c.wood / (0.5 * m::PI * c.high)).max(0.05), c.high),
                    Some(_) => continue,
                    None if s.scale > 0.45 => (0.62, 0.0),
                    None => continue,
                };
                let at = p.center + v3(s.pos[0] as f64, s.pos[1] as f64, s.pos[2] as f64);
                if self.town.as_ref().is_some_and(|t| t.cleared(at)) { continue }
                v.put(h.map(at.norm()), r * s.scale as f64, high * s.scale as f64);
            }
        }
        v
    }
    pub(super) fn pending(&self) -> usize { self.asked.len() }
    pub(super) fn patches(&self) -> usize { self.under.len() + self.wood.len() }

    /// Whether everything near the traveller has been planted.
    pub fn ready(&self) -> bool { self.looked.is_some() && self.want.is_empty() && self.asked.is_empty() }

    /// Chooses what is drawn this frame.
    pub fn look(&mut self, x: &Explorer, tier: usize, eye: V3, axes: [V3; 3], tan: [f64; 2], sun: V3, tiles: &[TileId]) {
        let (Some(l), true) = (&x.here.land, self.buckets.len() == KINDS * LODS) else { return };
        if l.seed != self.world { return }
        let q = &SCOPES[tier.min(3)];
        let high: Vec<f64> = (0..KINDS).map(|k| self.cards.get(k).map_or(1.0, |c| c.as_ref().map_or(0.0, |c| c.high))).collect();
        let above = (eye.len() - l.radius - x.feet.map_or(0.0, |f| f.ground)).max(0.0);
        let far = [q.wood, q.under];
        let mut b = std::mem::take(&mut self.buckets);
        for v in &mut b { v.clear() }
        self.gather(&mut b, eye, eye, far, q.fine, 0, Some((axes, tan)), x.seed.as_ref(), &high);
        Self::flatten(self.world, &mut b, &mut self.items, &mut self.sets);
        if let Some(t) = &self.town {
            t.draw(&mut self.items, &mut self.sets, eye, 2450.0, q.fine, Some((axes, tan)));
        }
        self.turf.clear();
        if l.climate == Climate::Garden && above < 30.0 { self.turf.extend(tiles.iter().filter(|t| grove::grassy(t.span() * l.radius) && (t.dir(0.5, 0.5) * eye.len() - eye).len() < q.turf as f64 + t.span() * l.radius * 0.75)) }
        // ---- shadows, only when something has moved ----
        // They lie on the ground: from high up they would not be seen at all.
        let foot = eye.norm() * (eye.len() - above);
        for i in 0..q.casts.len() {
            let range = q.casts[i];
            let c = &self.casts[i];
            if above > 1.2 * range { self.casts[i].rev = 0; continue }
            if c.data == self.data && c.range == range && (c.foot - foot).len() < 0.16 * range && c.sun.dot(sun) > 0.999_98 && c.rev != 0 { continue }
            // Long shadows come from far behind.
            let toward = (sun - eye.norm() * sun.dot(eye.norm())).norm() * (0.12 * range);
            for v in &mut b { v.clear() }
            self.gather(&mut b, foot + toward, foot, [range * 1.45, (range * 1.2).min(q.under)], q.fine * 0.6, 1 + i, None, x.seed.as_ref(), &high);
            self.rev += 1;
            let mut c = std::mem::take(&mut self.casts[i]);
            Self::flatten(self.world, &mut b, &mut c.items, &mut c.sets);
            if let Some(t) = &self.town { t.draw(&mut c.items, &mut c.sets, foot + toward, range * 1.6, q.fine * 0.55, None) }
            (c.rev, c.data, c.at, c.foot, c.sun, c.range) = (self.rev, self.data, foot + toward, foot, sun, range);
            self.casts[i] = c;
        }
        self.buckets = b;
    }
    /// Sorts everything within `far` into buckets by kind and detail, placed relative to `origin`.
    fn gather(&self, out: &mut [Vec<Prop>], origin: V3, eye: V3, far: [f64; 2], fine: f64, bias: usize, view: Option<([V3; 3], [f64; 2])>, seed: Option<&Seed>, high: &[f64]) {
        for (group, all) in [&self.wood, &self.under].into_iter().enumerate() {
            let far = far[group];
            for p in all.values() {
                let c = p.center - origin;
                let c2 = p.center - eye;
                if c.len() - p.reach > far { continue }
                if let Some((a, tan)) = &view && !seen(c2, p.reach, a, tan) { continue }
                let clear = seed.map(|s| s.at - p.center);
                for s in &p.stems {
                    let at = v3(s.pos[0] as f64, s.pos[1] as f64, s.pos[2] as f64);
                    let q = c + at;
                    let d2 = q.len2();
                    if d2 > far * far { continue }
                if self.town.as_ref().is_some_and(|t| t.cleared(p.center + at)) { continue }
                    let k = s.kind as usize;
                    let h = high[k] * s.scale as f64;
                    if let Some((a, tan)) = &view && !seen(q, h * 1.2 + 0.5, a, tan) { continue }
                    // Nothing stands in the way of the crystal.
                    if let Some(z) = clear && (z - at).len2() < (1.6 + 0.35 * h).powi(2) { continue }
                    let d = if bias == 0 { d2.sqrt() } else { (c2 + at).len() };
                    let near = d / (h * fine).max(1e-6);
                    let lod = ((near > 1.0) as usize + (near > 3.2) as usize + (near > 9.0) as usize + bias).min(LODS - 1);
                    let fade = 1.0 - smoothstep(0.86, 1.0, d2.sqrt() / far + 0.10 * (s.rank as f64 / 255.0 - 0.5));
                    if fade <= 0.02 { continue }
                    let z = f16(s.scale as f64);
                    out[k * LODS + lod].push(Prop { pos: q.f32(), tint: [s.tone[0], s.tone[1], s.tone[2], (fade * 255.0) as u8], turn: s.turn, size: [z, z, z, 0] });
                }
            }
        }
    }
    fn flatten(world: u64, b: &mut [Vec<Prop>], items: &mut Vec<Prop>, sets: &mut Vec<Set>) {
        items.clear();
        sets.clear();
        for (i, v) in b.iter().enumerate() { if !v.is_empty() { sets.push(Set { mesh: key(world, i / LODS, i % LODS), from: items.len() as u32, many: v.len() as u32 }); items.extend_from_slice(v) } }
    }
    /// Things in the picture, kinds of meshes, tiles with grass.
    pub fn count(&self) -> [usize; 3] { [self.items.len(), self.sets.len(), self.turf.len()] }
    pub(super) fn port(&mut self, r: &mut Renderer, x: &Explorer, tide: inf_universe::tide::Field, lit: bool) {
        if self.buckets.len() == KINDS * LODS && x.here.land.as_ref().is_some_and(|l| l.seed == self.world) {
            super::port::visit(r, x, &mut self.items, &mut self.sets, tide, lit);
        }
    }
    pub fn view(&self, l: &Land, tier: usize) -> Option<WildView<'_>> {
        if l.seed != self.world { return None }
        let q = &SCOPES[tier.min(3)];
        let e = v3(0.6, 0.2, -0.77);
        let mut on = self.casts.iter().take(q.casts.len()).filter(|c| c.rev != 0);
        let casts = core::array::from_fn(|_| on.next().map(|c| Cast { rev: c.rev, at: c.at, sun: c.sun, range: c.range, items: &c.items, sets: &c.sets }));
        Some(WildView { items: &self.items, sets: &self.sets, casts, side: if casts[0].is_none() { 0 } else { q.side }, turf: &self.turf, blade: [0, 1].map(|i| key(l.seed, KINDS, i)), far: q.turf, lush: q.lush, wind: e.norm(), storm: (0.55 + 0.7 * l.air.dense.min(2.0)) as f32 * if l.air.dense < 0.02 { 0.0 } else { 1.0 }, herd: None, open: None, streets: self.town.as_ref().and_then(Visit::streets) })
    }
}
/// Whether a ball can be in the picture.
pub fn seen(q: V3, r: f64, a: &[V3; 3], tan: &[f64; 2]) -> bool {
    let z = -q.dot(a[2]);
    if z < -r { return false }
    let side = |v: f64, t: f64| v.abs() < z * t + r * (1.0 + t * t).sqrt();
    side(q.dot(a[0]), tan[0]) && side(q.dot(a[1]), tan[1])
}

#[test]
fn only_the_current_garden_can_feed_its_herd() {
    let mut w = Wild { world: 31, ..Wild::default() };
    let pending = Errand::Kind(4);
    w.asked.insert(pending);
    w.lost(17, pending);
    assert!(w.asked.contains(&pending));
    assert_eq!(w.heights(31), None);
    for (i, p) in w.cards.iter_mut().enumerate() {
        *p = Some(Card { high: i as f64 + 0.5, ..Card::default() });
    }
    assert_eq!(w.heights(17), None);
    assert_eq!(w.heights(31).unwrap()[4], 4.5);
    w.lost(31, pending);
    assert!(!w.asked.contains(&pending));
}
