//! What the traveller sees. [`Canvas::tend`] fetches what the present place needs — webs, maps and
//! ground come from workers and arrive when they are ready — and [`Canvas::layers`] turns the state
//! of the [`Explorer`] into layers, neighbouring scales fading into each other.

use super::{ground, micro::*, path::*, *};
use crate::app::work::{Done, Ground, Task};
use inf_core::{Rng, hash};
use inf_physics::orbit;
use inf_renderer::{Layer, Look, Display, deep::*, land::{Land as _Land, LandView}, micro::*, space::{self, Ball, CHART, CHARTS, Hole, Kind, Line, SpaceView, Speck, Sun}, wild::WildView};
use inf_universe::{atom::Orbital, blackbody, planet::TileId, stars::Point};
use std::collections::{HashMap, HashSet};

enum Ask { Web(u64), Tiles(Vec<TileId>), Chart(u64), Wild(u64, wild::Errand), Beasts(u64), Folk(u64) }
/// What the electrons of the atom in focus are doing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Atom { /** Share of the excited state. */ pub mix: f64, pub phase: f64 }

#[derive(Default)]
pub struct Canvas {
    atlas_epoch: u64,
    terrain: Option<u64>,
    asked: HashMap<u64, Ask>, busy: HashSet<u64>, wanted: HashSet<TileId>,
    charts: Vec<(u64, u64)>, sky: Option<(u64, bool)>, /** The frame in which the sky was finished: it does not appear at once. */ lit: u64, frame: u64,
    pub(super) field: Vec<Option<(StarId, f64, Vec<Point>)>>, orbits: Option<(u64, Vec<Vec<V3>>)>, belt: Option<(u64, Vec<[f64; 4]>)>,
    balls: Vec<Ball>, lines: Vec<Line>, specks: Vec<Speck>, tiles: Vec<TileId>, shown: Vec<TileId>, lattice: Vec<Bead>, core: Vec<Bead>, gate: Vec<Bead>,
    pub(super) cluster: Option<(u64, u32, Vec<(V3, Galaxy)>)>, isles: Vec<Isle>,
    /// Whether the ground in view is complete.
    pub beacon_lit: bool,
    pub solid: bool, pub atom: Atom, pub wild: wild::Wild, pub beasts: beasts::Beasts, pub folk: folk::Folk,
}
/// Sizes of things by quality.
struct Scope { web: (u32, u32), isles: u32, stars: usize, sky: u32, squares: u32, reach: i32, fine: f64, tiles: usize, belt: usize }
const SCOPES: [Scope; 4] = [
    Scope { web: (32, 24_000), isles: 100, stars: 14_000, sky: 256, squares: 1, reach: 2, fine: 1.05, tiles: 260, belt: 160 },
    Scope { web: (64, 60_000), isles: 200, stars: 36_000, sky: 512, squares: 2, reach: 3, fine: 0.85, tiles: 360, belt: 400 },
    Scope { web: (64, 110_000), isles: 300, stars: 70_000, sky: 768, squares: 4, reach: 3, fine: 0.62, tiles: 620, belt: 900 },
    Scope { web: (64, 220_000), isles: 400, stars: 160_000, sky: 1024, squares: 8, reach: 3, fine: 0.42, tiles: 1100, belt: 2000 },
];
pub fn web_size(tier: usize) -> (u32, u32) { SCOPES[tier.min(3)].web }
fn chart_key(s: &System, w: Where) -> u64 { hash::seed(s.seed, match w { Where::Star(i) => i as u64, Where::Planet(i) => 256 + i as u64, Where::Moon(i, k) => 65536 + ((i as u64) << 8) + k as u64 }) }
fn f3(c: [f64; 3]) -> [f32; 3] { c.map(|v| v as f32) }
/// The colour of a star's light once an eye has got used to it.
pub fn sunlight(temp: f64) -> [f32; 3] { if temp <= 0.0 { return [1.0, 0.72, 0.45] } let c = blackbody(temp); let k = 0.45; c.map(|v| v * k + 1.0 - k) }

impl Canvas {
    pub fn new() -> Canvas { Canvas::default() }
    /// A chart result can arrive between the pressure signal and the
    /// next frame. Retire old indices before assigning that work a slot.
    fn sync_atlas(&mut self, epoch: u64) {
        if self.atlas_epoch == epoch { return }
        self.atlas_epoch = epoch;
        self.charts.clear();
        self.sky = None;
    }

    /// The errand with this number has been run.
    pub fn done(&mut self, x: &mut Explorer, r: &mut Display, id: u64, d: &mut Done) -> bool {
        self.sync_atlas(r.atlas_epoch());
        let Some(a) = self.asked.remove(&id) else { return false };
        if let Ask::Folk(w) = a { match std::mem::replace(d, Done::Nothing) { Done::Folk(h, m) => self.folk.came(x, w, h, m), _ => self.folk.lost() } return true }
        match (a, d) {
            (Ask::Web(s), Done::Web(w)) => { self.busy.remove(&s); r.add_web(s, w); self.learn(x, r) }
            (Ask::Tiles(ids), Done::Tiles(t)) => { for i in &ids { self.wanted.remove(i); } if let Some(l) = &x.here.land && self.terrain == Some(l.seed) { let key = l.seed; if ids.len() == t.len() { for (t, turf) in t { r.add_tile(key, t); r.sow(key, t.id, turf) } } } }
            (Ask::Wild(w, e), Done::Flora(g)) => self.wild.grown(r, w, e, g),
            (Ask::Wild(w, e), Done::Grove(v)) => { if let Some(l) = x.here.land.as_ref().filter(|l| l.seed == w) { self.wild.planted(l, e, v) } }
            (Ask::Wild(w, e), _) => self.wild.lost(w, e),
            (Ask::Beasts(w), Done::Fauna(f, v)) => self.beasts.born(r, w, f.clone(), v),
            (Ask::Beasts(w), _) => self.beasts.lost(w),
            (Ask::Chart(k), Done::Chart(c)) => { self.busy.remove(&k); let i = self.slot(k); r.add_chart(i as u32, c) }
            (Ask::Tiles(ids), _) => for i in &ids { self.wanted.remove(i); },
            (Ask::Web(k) | Ask::Chart(k), _) => { self.busy.remove(&k); }
            (Ask::Folk(_), _) => {}
        }
        true
    }
    /// The laws have changed: nothing that was worked out holds any longer.
    pub fn forget(&mut self, r: &mut Display) { let f = self.frame; self.folk.forget(); *self = Canvas { frame: f, folk: std::mem::take(&mut self.folk), ..Canvas::default() }; r.clear_land(); r.forget_galaxies() }
    /// Another screen has painted over the faces of the worlds and over the sky.
    pub fn lent(&mut self) { self.charts.clear(); self.sky = None; self.folk.lent() }
    fn learn(&self, x: &mut Explorer, r: &Display) { for k in 0..RING { if x.knots[k as usize].is_empty() && let Some(v) = r.knots(universe(x.home, k, x.own).0) { x.knots[k as usize] = v.to_vec() } } }
    /// A layer of the chart texture for a body, taken from the one that was not seen for longest.
    fn slot(&mut self, key: u64) -> usize {
        if let Some(i) = self.charts.iter().position(|c| c.0 == key) { return i }
        if self.charts.len() < CHARTS as usize { self.charts.push((key, self.frame)); return self.charts.len() - 1 }
        let i = self.charts.iter().enumerate().min_by_key(|c| c.1.1).unwrap().0;
        self.charts[i] = (key, self.frame);
        i
    }
    /// Fetches what is missing. `submit` hands a task to a worker and returns its number.
    /// Tiles of the ground that are in the picture.
    pub fn around(&self) -> &[TileId] { &self.tiles }
    /// The microscopic pass has its own depth buffer. A wall or a passer-by
    /// between the observer and the crystal must hide it in both drawing and picking.
    pub fn crystal_visible(&self, x: &Explorer) -> bool {
        if x.stoop() > 0.0 { return true }
        let (Some(v), Some(s)) = (&self.wild.town, x.seed) else { return true };
        let eye = x.land_eye();
        let to = s.at - s.turn.rot(V3::splat(UNIT)) - eye;
        v.pick(eye, to.norm(), 0.0).is_none_or(|(_,d)| d + UNIT >= to.len())
    }
    pub fn tend(&mut self, x: &mut Explorer, r: &mut Display, tier: usize, tan: [f64; 2], submit: &mut dyn FnMut(Task) -> u64) {
        self.sync_atlas(r.atlas_epoch());
        self.frame += 1;
        let q = &SCOPES[tier.min(3)];
        self.learn(x, r);
        // ---- webs: the one around us, and the one we may fall into ----
        let mut webs = vec![];
        let into = x.lg < -7.0 || x.here.hole().is_some_and(|h| x.d() < h * AU * 60.0);
        if x.lg > LW - 5.0 || x.here.path.knot.is_none() { webs.push(x.here.seed) }
        if into { webs.push(x.inner().1) }
        for s in webs { if !r.has_web(s) && self.busy.insert(s) { let id = submit(Task::Web { seed: s, grid: q.web.0, count: q.web.1 }); self.asked.insert(id, Ask::Web(s)); } }
        // ---- the galaxy, and the sky seen from inside it ----
        let w = x.here.wide();
        if let Some(g) = &x.here.galaxy {
            let sky = x.here.path.star.map(|s| hash::seed(g.seed, s.seed(g)));
            let stale = sky.is_some() && self.sky != sky.map(|k| (k, true));
            if (x.lg < w + 2.4 && x.lg > w - 3.2 || stale && x.lg < w + 2.0) && !r.has_galaxy(g.seed) { r.add_galaxy(g.seed, g, q.stars) }
            if let Some(k) = sky && stale && x.lg < w + 2.0 {
                let eye = in_disc(g, x.here.star(x.age));
                let e = x.here.star(x.age);
                let band = g.exposure(e) as f32;
                let done = r.paint_sky(k, g.seed, eye, x.age, band, q.sky, q.squares);
                if done { self.lit = self.frame }
                self.sky = Some((k, done));
            }
        }
        // ---- maps of the worlds that look large enough ----
        if let Some(s) = &x.here.system && x.lg < 14.0 && x.lg > 2.0 {
            let eye = x.system_eye();
            let px = r.scene_size().1 as f64 / tan[1];
            let mut best: Option<(f64, Where)> = None;
            for w in s.all() {
                let Some(p) = s.planet(w) else { continue };
                if p.land.climate == Climate::Gas { continue }
                let big = s.radius(w) / (s.place(w, x.years, &x.here.rules) - eye).len().max(1e-12) * px;
                let k = chart_key(s, w);
                if big > 5.0 && !self.busy.contains(&k) && !self.charts.iter().any(|c| c.0 == k) && best.is_none_or(|b| big > b.0) { best = Some((big, w)) }
            }
            if let Some((_, w)) = best && self.asked.values().filter(|a| matches!(a, Ask::Chart(_))).count() < 2 {
                let k = chart_key(s, w);
                self.busy.insert(k);
                let (planet, moon) = match w { Where::Moon(i, k) => (i as u16, k as u16), Where::Planet(i) | Where::Star(i) => (i as u16, u16::MAX) };
                let id = submit(Task::Chart { at: Ground { system: s.seed, rules: x.here.rules, planet, moon, sites: vec![] }, width: CHART as u32 });
                self.asked.insert(id, Ask::Chart(k));
            }
        }
        // ---- the people of the world in focus ----
        let body = x.here.path.body;
        let to = |w: Where| match w { Where::Moon(i, k) => (i as u16, k as u16), Where::Planet(i) | Where::Star(i) => (i as u16, u16::MAX) };
        if let Some(t) = self.folk.tend(x, tier, || { let (s, (planet, moon)) = (x.here.system.as_ref()?, to(body?)); Some(Ground { system: s.seed, rules: x.here.rules, planet, moon, sites: vec![] }) }) { let id = submit(t); self.asked.insert(id, Ask::Folk(self.folk.world())); }
        self.folk.paint(r);
        // ---- ground ----
        let terrain = x.here.land.as_ref().map(|l| l.seed);
        let changed = self.wild.settle(x, r, &self.folk);
        if self.terrain != terrain || changed {
            // Tile numbers repeat on every planet. Retire outstanding work from a
            // previous planet or from before the foundations here were levelled.
            self.asked.retain(|_, a| !matches!(a, Ask::Tiles(_) | Ask::Wild(_, wild::Errand::Wood(_) | wild::Errand::Under(_))));
            self.wanted.clear();
            self.wild.cancel_patches();
            self.terrain = terrain;
        }
        r.land_mut().begin();
        self.tiles.clear();
        self.solid = false;
        if let (Some(l), Some(s), Some(b)) = (&x.here.land, &x.here.system, x.here.path.body) && l.climate != Climate::Gas && x.lg < m::log10(l.radius * 3.0) && x.lg > -1.6 {
            let (eye, axes) = if x.feet.is_some() { (x.land_eye(), x.land_axes()) } else { let k = x.spin().conj(); (k.rot((x.system_eye() - s.place(b, x.years, &x.here.rules)) * AU), x.axes().map(|a| k.rot(a))) };
            let under = x.feet.map_or(0.0, |f| f.ground);
            let room = ground::IN_FLIGHT.saturating_sub(self.wanted.len());
            let has = |t| r.land().has(l.seed, t);
            let c = if room == 0 {
                ground::plan(l, eye, under, axes[2] * -1.0, q.fine, &has, false)
            } else {
                ground::choose(l, eye, under, axes[2] * -1.0, q.fine, &has)
            };
            self.solid = c.solid();
            self.tiles = c.draw;
            let ids: Vec<TileId> = c.want.iter().map(|w| w.1).filter(|t| !self.wanted.contains(t)).take(room).collect();
            let at = Ground { system: s.seed, rules: x.here.rules, planet: match b { Where::Moon(i, _) | Where::Planet(i) | Where::Star(i) => i as u16 }, moon: match b { Where::Moon(_, k) => k as u16, _ => u16::MAX }, sites: l.sites.iter().map(|s| (s.dir, s.radius, s.height)).collect() };
            for t in ids.chunks(3) { self.wanted.extend(t); let id = submit(Task::Tiles { at: at.clone(), ids: t.iter().map(|t| (t.face, t.level, t.x, t.y)).collect() }); self.asked.insert(id, Ask::Tiles(t.to_vec())); }
            r.land_mut().trim(q.tiles.max(self.tiles.len() * 2));
            // Evolve one plant species even while the terrain queue is
            // full. Animals need the heights of these species, never an
            // entire hillside of decorative meshes. When the soil can
            // support a landing, let the nearest patch through even if
            // the horizon is still catching up, with at most two pending.
            let spare = self.wanted.len() < 6;
            let patches = spare || self.solid && self.wild.pending() < 2;
            for _ in 0..if spare { 2 } else { 1 } {
                let Some(t) = self.wild.tend(x, r, tier, &at, patches) else { break };
                let e = wild::Wild::errand(&t).unwrap();
                let id = submit(t);
                self.asked.insert(id, Ask::Wild(l.seed, e));
            }
            if let Some(t) = self.beasts.tend(x, &self.wild, &at) { let id = submit(t); self.asked.insert(id, Ask::Beasts(l.seed)); }
        }
    }

    /// Residency and work actually in flight, never a simulated progress fraction.
    pub fn streaming(&self) -> [usize; 5] {
        [self.tiles.len(), self.shown.len(), self.wanted.len(), self.wild.pending(), self.wild.patches()]
    }
    /// Lets what lives around the traveller live for so many seconds; less than none takes it back.
    pub fn live(&mut self, x: &Explorer, dt: f64) {
        self.beasts.live(x, &self.wild, dt);
        if let Some(v) = &mut self.wild.town { v.clock += dt }
    }
    /// The layers of this frame, farthest first.
    pub fn layers(&mut self, x: &Explorer, r: &mut Display, tier: usize, tan: [f64; 2], time: f64) -> (Vec<Layer<'_>>, Look) {
        self.sync_atlas(r.atlas_epoch());
        let q = &SCOPES[tier.min(3)];
        let clock = (time % 3600.0) as f32;
        let cam = |eye: V3, axes: [V3; 3]| Camera { eye, axes, tan, time: clock };
        let lg = x.lg;
        let axes = x.axes();
        let back = axes[2];
        let place = &x.here;
        let up = |a: f64, b: f64| smoothstep(a, b, lg) as f32;
        let down = |a: f64, b: f64| 1.0 - smoothstep(a, b, lg) as f32;
        let mut out: Vec<Layer> = vec![];
        let mut look = Look { tan: tan.map(|v| v as f32), time: clock, warp: (x.vel * -0.012).clamp(-0.06, 0.06) as f32, fringe: (x.vel.abs() * 0.0016).min(0.006) as f32, ..Look::default() };
        for v in [&mut self.lattice, &mut self.core, &mut self.gate] { v.clear() }
        self.isles.clear();
        self.balls.clear();
        self.lines.clear();
        self.specks.clear();

        // ---- the nucleus around this universe ----
        let tone = Tone { x: [0.30, 0.42, 0.75], y: [1.0, 0.55, 0.28], light: v3(-0.3, 0.8, 0.45) };
        let shell = x.shell.as_ref().filter(|s| s.0.hole().is_none() && lg > LW + 0.58);
        if let Some((p, _)) = shell { nucleons(&p.grain, time, &mut self.core); let c = p.grain.core[p.grain.gate].0; self.core.push(Bead { pos: c, radius: 0.86, color: [0.0, 0.0, 0.0, -1.0] }) }
        else if lg < -11.9 { nucleons(&place.grain, time, &mut self.core); let c = place.grain.core[place.grain.gate].0; self.gate.push(Bead { pos: c, radius: 0.86, color: [1.0, 0.70, 0.40, 1.3] }); self.core.push(Bead { pos: c, radius: 0.86, color: [0.0, 0.0, 0.0, -1.0] }) }
        // ---- matter ----
        if lg < -7.8 && lg > -9.9 { let n = [6, 7, 7, 7][tier.min(3)]; self.lattice.extend(place.grain.atoms.iter().filter(|b| b.pos.x > -n as f64 && b.pos.y > -n as f64 && b.pos.z > -n as f64)) }

        // ---- the galaxies of the cluster ----
        let w = place.wide();
        if let Some(code) = place.path.knot && lg < LW - 0.85 && lg > w - 1.6 {
            let k = code & 0xffff;
            if self.cluster.as_ref().is_none_or(|c| (c.0, c.1) != (place.seed, k) || c.2.len() != q.isles as usize) { self.cluster = Some((place.seed, k, (0..q.isles).map(|m| (galaxy_place(place.seed, k | m << 16), Galaxy::new(galaxy_seed(place.seed, k | m << 16), &place.rules))).collect())) }
            let eye = x.cluster_eye();
            let near = down(w + 1.1, w + 2.0);
            for (m, (p, g)) in self.cluster.as_ref().unwrap().2.iter().enumerate() {
                use inf_universe::galaxy::Form::*;
                let me = code >> 16 == m as u32;
                let size = if m == 0 { 1.0 } else { 0.8 };
                self.isles.push(Isle { pos: ((*p - eye) * 1e-5).f32(), radius: (g.radius * 1e-5 * size) as f32, axis: g.tilt.f32(), bright: if me { 1.0 - near } else { 1.0 }, age: if g.form == Elliptic { 1.0 } else { (1.0 - g.gas) as f32 * 0.6 }, twist: (g.turn(1.0) * 2.0) as f32, seed: (g.seed % 9973) as f32 / 9973.0, round: match g.form { Elliptic => 1.0, Irregular => 0.45, _ => 0.0 } });
            }
        }
        // ---- stars and worlds ----
        let painted = matches!(self.sky, Some((k, true)) if place.galaxy.as_ref().zip(place.path.star).is_some_and(|(g, s)| k == hash::seed(g.seed, s.seed(g))));
        let inside = if painted { down(w - 2.6, w - 1.7) * smoothstep(0.0, 40.0, (self.frame - self.lit) as f64) as f32 } else { 0.0 };
        let open = x.feet.is_some() && self.solid && lg < land_from(place) - 0.5;
        let show_space = lg < w - 0.7 && lg > land_from(place) - 0.6 && !open || lg < w - 0.7 && !self.solid && lg > 0.0;
        if show_space { self.field(x, q); self.system(x, r, q, tan) }
        self.shown.clear();
        let tide = place.tide(x.years);
        if let (Some(l), Some(sys), Some(b)) = (&place.land, &place.system, place.path.body) && !self.tiles.is_empty() {
            let (eye, axes) = if x.feet.is_some() { (x.land_eye(), x.land_axes()) } else { let k = x.spin().conj(); (k.rot((x.system_eye() - sys.place(b, x.years, &place.rules)) * AU), axes.map(|a| k.rot(a))) };
            let under = x.feet.map_or(0.0, |f| f.ground);
            self.shown.extend(self.tiles.iter().filter(|t| ground::in_view(l, **t, eye, under, &axes, &tan)));
        }
        if x.feet.is_some() && lg < 3.4 && lg > -1.45 && let (Some(sys), Some(b)) = (&place.system, place.path.body) {
            let to = x.spin().conj().rot((sys.place(Where::Star(sys.sun() as u8), x.years, &place.rules) - sys.place(b, x.years, &place.rules)).norm());
            self.wild.look(x, tier, x.land_eye(), x.land_axes(), tan, to, &self.shown);
            if let Some(field) = tide {
                self.wild.port(r, x, field, self.beacon_lit);
            }
            self.beasts.look(x, tier, x.land_eye(), x.land_axes(), tan, to);
            if let Some(town) = &self.wild.town {
                self.beasts.crowd(town, x, tier, tan, to);
            }
        }
        // Everything is in place; from here on nothing changes, so layers may borrow.
        let s = &*self;
        if let Some((p, tie)) = shell {
            let eye = Explorer::core_eye(p, m::pow(10.0, lg - LW) * PROTON / FM, tie.rot(back));
            out.push(Layer::Beads(BeadView { cam: cam(eye, axes.map(|a| tie.rot(a))), fade: up(LW + 0.6, LW + 0.9), beads: &s.core, fog: 0.05, back: true, tone, near: 0.02 }));
        }
        let hue = |r: &Rules| (r.hue * r.tint * 0.55) as f32;
        if lg > LW - 4.2 && r.has_web(place.seed) {
            let through = if x.shell.as_ref().is_some_and(|s| s.0.hole().is_some()) { down(LW + 0.55, LW + RIM) } else { 1.0 };
            out.push(Layer::Web(WebView { key: place.seed, cam: cam(x.web_eye(), axes), fade: up(LW - 4.1, LW - 2.9) * through, growth: x.growth as f32, hue: hue(&place.rules), bright: m::pow(10.0, (lg - LW + 0.7).min(0.0) * 0.75) as f32, dial: false, glass: lg > LW - 0.6 }));
        }
        if !s.isles.is_empty() { out.push(Layer::Isles(IsleView { cam: cam(V3::ZERO, axes), fade: down(LW - 1.6, LW - 0.9) * up(w - 1.6, w - 0.8), isles: &s.isles, bright: 0.62 })) }
        if let Some(g) = &place.galaxy && lg < w + 2.1 && lg > w - 2.8 && r.has_galaxy(g.seed) {
            out.push(Layer::Galaxy(GalaxyView { key: g.seed, cam: cam(x.galaxy_eye(), axes), fade: down(w + 1.1, w + 2.0) * (1.0 - inside), time: x.age, bright: 1.0, key_light: false, stars: lerp(2.4, 1.0, smoothstep(w - 1.9, w - 0.4, lg)) as f32 }));
        }
        if show_space && let Some(sys) = &place.system {
            let sun = sys.sun();
            let suns = [(!sys.stars.is_empty()).then_some(sun), (sys.stars.len() > 1).then_some(1 - sun.min(1))].map(|i| i.map(|i| { let t = &sys.stars[i]; let top = &sys.stars[sun]; Sun { pos: sys.place(Where::Star(i as u8), x.years, &place.rules), color: sunlight(t.temp), bright: ((t.lum / top.lum).min(1.0) as f32).max(0.02) } }));
            let hole = sys.stars.iter().enumerate().find(|t| t.1.kind == BodyKind::Hole).map(|(i, t)| Hole { pos: sys.place(Where::Star(i as u8), x.years, &place.rules), horizon: t.mass * HORIZON, axis: v3(0.12, 1.0, 0.16).norm(), glow: if sys.stars.len() > 1 || place.path.star == Some(HEART) { 1.0 } else { 0.55 } });
            let near = (x.d() / AU * 1e-3).clamp(1e-12, 1.0);
            // The light of the sky is always there; the world in front of it only once we are close.
            out.push(Layer::Space(SpaceView { cam: cam(x.system_eye(), x.gaze()), fade: 1.0, near, far: 3e3, balls: &s.balls, suns, hole, lines: &s.lines, specks: &s.specks, speck_size: (r.scene_size().1 as f32 / 260.0).clamp(2.6, 5.6), sky: inside, sky_turn: Quat::ID, living: place.land.as_ref().zip(place.path.body).filter(|(l, _)| s.folk.shows(l.seed)).and_then(|(_, b)| s.charts.iter().position(|c| c.0 == chart_key(sys, b))).map(|i| i as u32), realm: s.folk.lands, stars: place.galaxy.as_ref().filter(|g| inside > 0.0 && r.has_galaxy(g.seed)).map(|g| GalaxyView { key: g.seed, cam: cam(x.galaxy_eye(), axes), fade: inside, time: x.age, bright: 1.0, key_light: false, stars: 2.4 }) }));
        }
        if let (Some(l), Some(sys), Some(b)) = (&place.land, &place.system, place.path.body) && !s.tiles.is_empty() && lg > -1.45 {
            let turn = x.spin();
            let (eye, axes) = if x.feet.is_some() { (x.land_eye(), x.land_axes()) } else { let k = turn.conj(); (k.rot((x.system_eye() - sys.place(b, x.years, &place.rules)) * AU), axes.map(|a| k.rot(a))) };
            let sun = &sys.stars[sys.sun()];
            let solar = inf_universe::eclipse::Sunlight::at(sys, &place.rules, b, x.years, eye);
            let to = solar.map_or_else(|| turn.conj().rot((sys.place(Where::Star(sys.sun() as u8), x.years, &place.rules) - sys.place(b, x.years, &place.rules)).norm()), |light| light.sun);
            let fade = if s.solid { down(land_from(place) - 0.45, land_from(place) - 0.05) } else { 0.0 };
            if fade > 0.0 || x.feet.is_some() {
                out.push(Layer::Land(LandView { tide: tide.unwrap_or_default(), planet: l.seed, cam: cam(eye, axes), radius: l.radius, tiles: &s.shown, fade: if x.feet.is_some() && !show_space { 1.0 } else { fade }, sun: to, sun_color: sunlight(sun.temp), solar, filtered: false, bright: solar.map_or(1., |s| s.remaining() as f32), air: l.air.blue.map(|v| v * l.air.dense as f32), scale: l.air.scale, cloud: l.air.cloud, cloud_tint: l.air.cloud_tint, cloud_height: 4200.0, seed: (l.seed % 997) as f32 / 997.0, sea: if l.climate == Climate::Lava { 2 } else { l.has_sea() as u8 }, plant: f3(l.plant), living: s.folk.shows(l.seed), realm: s.folk.lands, sky: 1.0, sky_turn: turn, wild: if x.feet.is_some() && lg < 3.4 { s.wild.view(l, tier).map(|w| WildView { herd: s.beasts.view(), open: s.beasts.open, ..w }) } else { None } }));
            }
            look.ao = 0.0;
            // Under the trees it is dark, on ice it is glaring: the eye gets used to both.
            look.adapt = 0.68 * down(2.2, 4.4) * up(-1.6, -0.9);
        }
        // ---- the crystal, and matter ----
        if (x.seed.is_some() && lg < 1.3 || lg < -0.3) && lg > -9.0 && s.crystal_visible(x) {
            let (eye, a) = x.crystal();
            let big = 1.0 / x.seed.map_or(1.0, |s| s.grown).max(0.05);
            let fade = up(-8.95, -8.45);
            out.push(Layer::Crystal(CrystalView { cam: cam(eye * big, a), fade, turn: TURN as f32, glow: 1.0, tone: place.grain.tone, solid: down(-1.4, -0.75) }));
        }
        if !s.lattice.is_empty() { out.push(Layer::Beads(BeadView { cam: cam(back * (x.d() / LATTICE), axes), fade: down(-8.95, -8.45) * up(-9.8, -9.35), beads: &s.lattice, fog: 0.05, back: true, tone: place.grain.tone, near: 0.02 })) }
        if lg < -9.2 && lg > -12.7 {
            let g = &place.grain;
            let two = s.atom.mix > 0.004;
            out.push(Layer::Cloud(CloudView { cam: cam(back * (x.d() / BOHR), axes), fade: down(-9.75, -9.3) * up(-12.6, -11.9) * lerp(0.07, 1.0, smoothstep(-11.4, -9.9, lg)) as f32, a: g.state, b: two.then(|| g.excited()), mix: s.atom.mix, phase: s.atom.phase, charge: g.charge, tone: Tone { x: [0.35, 0.55, 1.0], y: [1.0, 0.62, 0.28], light: V3::Y }, back: true }));
        }
        if shell.is_none() && !s.core.is_empty() {
            let d = x.d() / FM;
            let eye = Explorer::core_eye(place, d, back);
            let fade = down(-12.6, -12.0);
            let c = cam(eye, axes);
            out.push(Layer::Beads(BeadView { cam: c, fade, beads: &s.core, fog: 0.02, back: true, tone, near: 0.02 }));
            let far = d / (PROTON / FM);
            let glass = 1.0 - smoothstep(9.5, 24.0, far) as f32;
            let (_, seed) = x.inner();
            let own = if r.has_web(seed) { glass } else { 0.0 };
            if own < 1.0 { out.push(Layer::Beads(BeadView { cam: c, fade: fade * (1.0 - own), beads: &s.gate, fog: 0.02, back: false, tone, near: 0.02 })) }
            if own > 0.0 { let (_, r) = universe(x.home, x.inner().0, x.own); out.push(Layer::Web(WebView { key: seed, cam: cam((eye - place.grain.core[place.grain.gate].0) * (FM / PROTON), axes), fade: own, growth: 1.0, hue: hue(&r), bright: 1.0, dial: false, glass: true })) }
        }
        if place.hole().is_some_and(|h| x.d() < h * AU * 1.5) { let h = place.hole().unwrap() * AU; look.veil = [0.0, 0.0, 0.0, 1.0 - smoothstep(1.12, 1.45, x.d() / h) as f32] }
        (out, look)
    }

    /// The stars around the camera, each size class from its own grid.
    fn field(&mut self, x: &Explorer, q: &Scope) {
        let Some(g) = &x.here.galaxy else { return };
        let (d, wide) = (x.d() / LY, g.radius);
        let eye = x.galaxy_eye();
        let (e1, e2) = (g.tilt.any_perp(), g.tilt.any_perp().cross(g.tilt));
        let at = v3(eye.dot(e1), eye.dot(g.tilt), eye.dot(e2));
        let first = m::log2((d / stars::CELL).max(0.02)).floor().max(0.0) as i32 - 1;
        self.field.resize_with(stars::OCTAVES as usize + 1, || None);
        let focus = x.here.path.star;
        let dim = 1.0 - smoothstep(x.here.wide() - 1.9, x.here.wide() - 0.9, x.lg);
        for k in first.max(0)..=(first + 8).min(stars::OCTAVES as i32) {
            let slot = &mut self.field[k as usize];
            let c = StarId::around(g, k as u8, at, x.age);
            if !slot.as_ref().is_some_and(|s| s.0 == c && s.1 == x.age) {
                let mut v = vec![];
                stars::near(g, k as u8, at, x.age, q.reach, |p| v.push(Point { pos: in_disc(g, p.pos), ..p }));
                *slot = Some((c, x.age, v));
            }
            let cell = stars::CELL * (1u64 << k) as f64 / wide;
            let rim = q.reach as f64;
            for p in &slot.as_ref().unwrap().2 {
                if focus == Some(p.id) { continue }
                let v = p.pos - eye;
                let l = v.len() / cell;
                let b = 0.30 * m::pow(p.lum.max(1e-3), 0.16) / (0.25 + l) * (1.0 - smoothstep(rim - 0.9, rim, l)) * dim;
                if b < 0.012 { continue }
                let c = if p.temp > 0.0 { blackbody(p.temp) } else { [1.0, 0.8, 0.6] };
                self.specks.push(Speck { pos: (v * (wide * LY / AU)).f32(), tint: [(c[0].sqrt() * 255.0) as u8, (c[1].sqrt() * 255.0) as u8, (c[2].sqrt() * 255.0) as u8, (b.min(1.0) * 255.0) as u8] });
            }
        }
    }
    /// Everything that belongs to the star system.
    fn system(&mut self, x: &Explorer, r: &Display, q: &Scope, tan: [f64; 2]) {
        let Some(s) = &x.here.system else { return };
        let rules = &x.here.rules;
        let eye = x.system_eye();
        let d = x.d() / AU;
        let px = r.scene_size().1 as f64 * 0.5 / tan[1];
        let focus = x.here.path.body;
        let close = focus.filter(|w| !matches!(w, Where::Star(_))).map(|w| d / s.radius(w));
        for w in s.all() {
            let pos = s.place(w, x.years, rules);
            let radius = s.radius(w);
            let v = pos - eye;
            let big = radius / v.len().max(1e-15) * px;
            let speck = |c: [f32; 3], b: f64| Speck { pos: v.f32(), tint: [(c[0].sqrt() * 255.0) as u8, (c[1].sqrt() * 255.0) as u8, (c[2].sqrt() * 255.0) as u8, (b.clamp(0.0, 1.0) * 255.0) as u8] };
            match w {
                Where::Star(i) => {
                    let t = &s.stars[i as usize];
                    // A hole is a point of light only as long as its disc is smaller than a point.
                    let a = if t.kind == BodyKind::Hole { 1.0 - smoothstep(0.1, 1.2, t.mass * HORIZON / v.len().max(1e-15) * px) } else { 1.0 };
                    if a > 0.0 { self.specks.push(speck(if t.temp > 0.0 { blackbody(t.temp) } else { [1.0, 0.8, 0.6] }, a)) }
                    if t.kind != BodyKind::Hole && d < 3e4 { self.balls.push(Ball { kind: Kind::Star, pos, radius, spin: s.turn(w, x.years, rules), chart: 0, seed: (t.seed % 997) as f32 / 997.0, tint: sunlight(t.temp), temp: t.temp as f32, power: 1.4, air: [0.0; 3], scale: 0.0, cloud: 0.0, cloud_tint: [1.0; 3], ring: [0.0; 4] }) }
                }
                _ => {
                    let Some(p) = s.planet(w) else { continue };
                    let l = &p.land;
                    let moon = matches!(w, Where::Moon(..));
                    let far = 1.0 - smoothstep(m::ln(120.0), m::ln(1200.0), m::ln(d / if moon { s.planets[match w { Where::Moon(i, _) => i as usize, _ => 0 }].moons[0].a * 0.3 } else { 1.0 }));
                    if big < 2.5 { self.specks.push(speck(f3(if l.climate == Climate::Gas { l.soil } else { l.color(V3::X, 0.0, 0.0)[..3].try_into().unwrap() }).map(|v| (0.35 + 0.65 * v).min(1.0)), far * (0.9 - 0.3 * moon as u8 as f64))) }
                    if big < 0.35 { continue }
                    let gas = l.climate == Climate::Gas;
                    let k = chart_key(s, w);
                    let chart = self.charts.iter_mut().position(|c| if c.0 == k { c.1 = self.frame; true } else { false });
                    let ready = chart.filter(|_| !self.busy.contains(&k));
                    self.balls.push(Ball {
                        kind: if gas { Kind::Gas } else if ready.is_some() { Kind::Ground } else { Kind::Bare }, pos, radius, spin: s.turn(w, x.years, rules), chart: ready.unwrap_or(0) as u32, seed: (l.seed % 997) as f32 / 997.0,
                        tint: f3(l.soil), temp: l.temp as f32, power: 0.0, air: if gas { f3(l.stone) } else { l.air.blue.map(|v| v * l.air.dense as f32) }, scale: (l.air.scale / l.radius) as f32, cloud: l.air.cloud, cloud_tint: l.air.cloud_tint,
                        ring: p.ring.map_or([0.0; 4], |g| [(g.inner / radius) as f32, (g.outer / radius) as f32, g.hue, g.dense]),
                    });
                }
            }
        }
        // ---- the paths of the planets, brightest just behind them ----
        let odd = (rules.power - 2.0).abs() > 1e-9;
        const N: usize = 120;
        let key = hash::seed(s.seed, if odd { x.years.to_bits() } else { 0 });
        if self.orbits.as_ref().is_none_or(|o| o.0 != key) {
            let ring = |p: &Planet, arg: f64| (0..=N).map(|i| orbit::state(p.a, p.e, p.inc, p.node, arg, m::TAU * i as f64 / N as f64, 1.0).0).collect::<Vec<_>>();
            let mut v = vec![];
            for p in &s.planets { v.push(ring(p, p.arg)); for q in &p.moons { v.push(ring(q, q.arg)) } }
            self.orbits = Some((key, v));
        }
        let all = 1.0 - smoothstep(m::ln(500.0), m::ln(4000.0), m::ln(d));
        // Close to a world the great circles step back.
        let quiet = close.map_or(1.0, |c| 0.10 + 0.90 * smoothstep(m::ln(25.0), m::ln(900.0), m::ln(c.max(1e-9))));
        let mut n = 0;
        let list = &self.orbits.as_ref().unwrap().1;
        for (i, p) in s.planets.iter().enumerate() {
            for (k, q) in std::iter::once(p).chain(&p.moons).enumerate() {
                let pts = &list[n];
                n += 1;
                let me = if k == 0 { Where::Planet(i as u8) } else { Where::Moon(i as u8, k as u8 - 1) };
                let (centre, a) = if k == 0 { (V3::ZERO, all * quiet * 0.55) } else {
                    let c = s.place(Where::Planet(i as u8), x.years, rules);
                    (c, 0.45 * (1.0 - smoothstep(m::ln(12.0), m::ln(60.0), m::ln((c - eye).len() / q.a))) * if focus == Some(me) { quiet } else { 1.0 })
                };
                if a < 0.01 { continue }
                let now = s.place(me, x.years, rules) - centre;
                // Where on the ellipse it is: the nearest of the prepared points, then backwards.
                let at = pts[..N].iter().enumerate().min_by(|a, b| (*a.1 - now).len2().total_cmp(&(*b.1 - now).len2())).unwrap().0;
                let behind = (pts[at] - now).dot(pts[(at + 1) % N] - pts[(at + N - 1) % N]) <= 0.0;
                let from = if behind { at } else { (at + N - 1) % N };
                let c = if focus == Some(me) { [0.95, 0.80, 0.52] } else { [0.62, 0.60, 0.62] };
                let mut last = now;
                for j in 0..N {
                    let next = pts[(from + N - j) % N];
                    let f = |j: usize| (a * (0.16 + 0.84 * m::exp(-3.2 * j as f64 / N as f64))) as f32;
                    self.lines.push(Line { a: centre + last, b: centre + next, width: 0.9, fade: f(j + 1) / f(j).max(1e-6), color: [c[0], c[1], c[2], f(j)] });
                    last = next;
                }
            }
        }
        // ---- rubble between the planets ----
        if let Some((a, b)) = s.belt && d < 400.0 {
            if self.belt.as_ref().is_none_or(|v| v.0 != s.seed || v.1.len() != q.belt) { let mut r = Rng::new(s.seed ^ 0xbe17); self.belt = Some((s.seed, (0..q.belt).map(|_| [lerp(a, b, 0.5 + 0.22 * r.gauss().clamp(-2.2, 2.2)), r.range(0.0, m::TAU), 0.05 * r.gauss(), r.range(0.15, 0.6)]).collect())) }
            let mu = s.stars.iter().map(|s| s.mass).sum::<f64>() * rules.g;
            for p in &self.belt.as_ref().unwrap().1 {
                let (sn, c) = m::sincos((p[1] + m::TAU * (mu / (p[0] * p[0] * p[0])).sqrt() * x.years) % m::TAU);
                self.specks.push(Speck { pos: (v3(p[0] * c, p[0] * p[2], p[0] * sn) - eye).f32(), tint: [190, 175, 155, (p[3] * all * quiet * 200.0) as u8] });
            }
        }
    }
}
/// Height, as a power of ten, below which the ground replaces the ball.
fn land_from(p: &Place) -> f64 { p.land.as_ref().map_or(f64::NEG_INFINITY, |l| if l.climate == Climate::Gas { f64::NEG_INFINITY } else { m::log10(l.radius) + 0.45 }) }
/// The nucleons of an atom, never at rest.
fn nucleons(g: &Grain, time: f64, out: &mut Vec<Bead>) {
    for (i, (p, proton)) in g.core.iter().enumerate() {
        if i == g.gate { continue }
        let f = |k: f64| m::sin(time * (2.1 + 0.37 * ((i * 7) % 5) as f64) + i as f64 * k) * 0.07;
        out.push(Bead { pos: *p + v3(f(1.3), f(2.1), f(3.7)), radius: 0.86, color: if *proton { [0.95, 0.42, 0.22, 0.28] } else { [0.34, 0.44, 0.66, 0.06] } });
    }
}
#[allow(unused)] type _Keep = (_Land, space::Ready, Orbital);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returning_chart_claims_first_slot_after_atlas_reclamation() {
        let mut canvas = Canvas::new();
        canvas.sky = Some((14, true));
        canvas.terrain = Some(745);
        assert_eq!(canvas.slot(8), 0);
        assert_eq!(canvas.slot(9), 1);
        canvas.busy.insert(70);
        canvas.asked.insert(6, Ask::Chart(70));

        canvas.sync_atlas(1);
        assert!(canvas.sky.is_none());
        assert_eq!(canvas.terrain, Some(745));
        assert!(canvas.busy.contains(&70));
        assert!(matches!(canvas.asked.remove(&6), Some(Ask::Chart(70))));
        assert_eq!(canvas.slot(70), 0);
        canvas.sync_atlas(1);
        assert_eq!(canvas.slot(8), 1);
        assert_eq!(canvas.slot(70), 0);
    }
}
