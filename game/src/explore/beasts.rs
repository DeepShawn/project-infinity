//! The animals of the world one stands on: their evolution is done by a worker, their lives are
//! led here, and every picture shows them as they are at that moment.

use super::{Explorer, ride::Ride, town::{Visit, walker_key}, wild::{Wild, conditions, seen}};
use crate::app::work::{Ground, Task};
use inf_core::{Quat, V3, hash, m, mesh::{Mesh, Prop, f16}, smoothstep, v3};
use inf_life::{body::{Frame, LODS}, fauna::{Fauna, Form, Genome}, herd::{Beast, Cry, Guest, Habit, Herd, Mood, Posts, Scene}};
use inf_renderer::{Renderer, wild::{self, Cast, ROW, Set}};
use inf_universe::{planet::Climate, system::Where};

/// How many are drawn at most, how far off, in how much detail, and how far their shadows reach.
struct Scope { many: usize, far: f64, fine: f64, shade: f64 }
const SCOPES: [Scope; 4] = [
    Scope { many: 26, far: 190.0, fine: 1.0, shade: 28.0 },
    Scope { many: 60, far: 300.0, fine: 1.6, shade: 40.0 },
    Scope { many: 120, far: 420.0, fine: 2.4, shade: 52.0 },
    Scope { many: 240, far: 600.0, fine: 3.6, shade: 64.0 },
];
#[derive(Clone,Copy,PartialEq)]
pub enum Past {
    Leader(f64),
    Reunion { generation: usize, source: u8 },
}

#[derive(Default)]
pub struct Beasts {
    world: u64, asked: bool, pub fauna: Option<Box<Fauna>>, frames: Vec<Frame>, pub herd: Option<Herd>,
    pub(super) posts: Posts, about: (u64, u32), was: Option<V3>, left: f64, pause: f64,
    items: Vec<Prop>, sets: Vec<Set>, bones: Vec<[f32; 4]>, lit: Vec<Prop>, lots: Vec<Set>, cast: Option<(V3, V3, f64)>,
    /// One kind can borrow a leader's or an actual shared source's shape.
    pub old: Option<(usize, Past)>,
    /// Those in the picture: which, where its middle is relative to the eye, and how large it is.
    pub seen: Vec<(usize, V3, f64)>,
    /// The one that somebody is just now, and the ball that must stay visible.
    pub ride: Option<Ride>, pub open: Option<(V3, f64)>,
}
fn key(world: u64, kind: usize, lod: usize) -> u64 { hash::seed(world ^ 0xbea57, (kind * 8 + lod) as u64) }

impl Beasts {
    /// Once the plants are known, animals can begin to live on them.
    pub fn tend(&mut self, x: &Explorer, wild: &Wild, at: &Ground) -> Option<Task> {
        let l = x.here.land.as_ref()?;
        if self.world != l.seed { *self = Beasts { world: l.seed, ..Beasts::default() } }
        if self.asked || l.climate != Climate::Garden || x.lg > 3.3 { return None }
        let plants = wild.heights(l.seed)?;
        self.asked = true;
        Some(Task::Fauna { at: at.clone(), plants })
    }
    pub fn born(&mut self, r: &mut Renderer, world: u64, f: Box<Fauna>, meshes: &[Mesh]) {
        if world != self.world { return }
        for (i, m) in meshes.iter().enumerate() { r.land.wild.add(&r.gpu, key(world, i / LODS, i % LODS), m) }
        self.frames = f.kinds.iter().map(|k| k.frame()).collect();
        self.fauna = Some(f);
    }
    pub fn lost(&mut self, world: u64) { if self.world == world { self.asked = false } }
    /// Lets them live for so many seconds; less than none takes them back.
    pub fn live(&mut self, x: &Explorer, wild: &Wild, dt: f64) {
        let (Some(f), Some(l), Some(feet)) = (&self.fauna, &x.here.land, &x.feet) else { return };
        if l.seed != self.world { return }
        // Nobody can see them from up there. They stay as they are.
        if x.lg > 2.9 && self.ride.is_none() || x.lg < -2.5 { return }
        let first = self.herd.is_none();
        let h = self.herd.get_or_insert_with(|| Herd::new(l, f, feet.dir));
        let high = x.d().max(1.62);
        let speed = self.was.map_or(0.0, |w| (feet.dir - w).len() * l.radius / dt.abs().max(1e-3)).min(60.0);
        self.was = Some(feet.dir);
        let sun = sun_of(x).dot(feet.dir);
        let now = (wild.data(), h.moved);
        if self.about != now { self.about = now; self.posts = wild.posts(h) }
        let s = Scene { land: l, fauna: f, posts: &self.posts, sun, guest: self.ride.is_none().then_some(Guest { dir: feet.dir, high, speed: if x.landing { 0.0 } else { speed } }) };
        // The whole land at once when one arrives, later piece by piece.
        for _ in 0..if first { 30 } else { 1 } { h.tend(&s, feet.dir, feet.fwd) }
        if dt < 0.0 { h.rewind(-dt); return }
        self.left += dt.min(0.8);
        let step = if dt > 0.12 { 0.1 } else { 0.05 };
        // Slow machines take longer steps rather than more of them.
        while self.left > 0.0 { let d = self.left.min(step); h.step(&s, d); self.left -= d }
        self.pause = 0.0;
    }
    /// Shows a kind as it was when a share of its history had passed; 1 is today. The whole herd
    /// changes: new bones, new skin, another stride.
    pub fn back(&mut self, r: &mut Renderer, kind: usize, t: f64) {
        if self.old.unwrap_or((kind, Past::Leader(1.0))) == (kind, Past::Leader(t)) { return }
        let Some(f) = &self.fauna else { return };
        let (form, worth) = f.back(kind, t);
        self.wear(r, kind, form, worth.speed);
        self.old = (t < 1.0).then_some((kind, Past::Leader(t)));
    }
    pub fn ancestor(&self) -> Option<[usize;2]> {
        if let Some((_,Past::Reunion{generation,source}))=self.old {Some([generation,source as usize])}else{None}
    }
    /// Replace the body and locomotion together, keeping the actual individual.
    pub fn borrow(&mut self, r: &mut Renderer, id: u32, kind: usize, body: Genome, generation:usize, source:u8) -> bool {
        if !self.herd.as_ref().is_some_and(|h| h.beasts.iter().any(|b| b.id == id && b.kind as usize == kind && b.mood != Mood::Dead)) { return false }
        let Some((form, worth)) = self.fauna.as_ref().and_then(|f| f.return_shape(kind, body)) else { return false };
        self.wear(r,kind,form,worth.speed);
        self.old = Some((kind, Past::Reunion{generation,source}));
        true
    }
    fn wear(&mut self, r: &mut Renderer, kind: usize, form: Form, speed: f64) {
        let (Some(f), Some(h)) = (&self.fauna, &mut self.herd) else { return };
        let mut set = |kind: usize, form: Form, speed: f64| {
            let k = &f.kinds[kind];
            let b = Frame::new(&form, k.role);
            for i in 0..LODS { r.land.wild.add(&r.gpu, key(self.world, kind, i), &b.mesh(i)) }
            self.frames[kind] = b;
            h.habits[kind] = Habit::of(&form, k.role, speed, f.world.g);
        };
        if let Some((o, _)) = self.old && o != kind { set(o, f.kinds[o].form, f.kinds[o].worth.speed) }
        set(kind,form,speed);
    }
    pub fn cries(&mut self) -> Vec<Cry> { self.herd.as_mut().map_or(vec![], |h| std::mem::take(&mut h.cries)) }
    /// Chooses who is in the picture, bends every one of them, and lays them out for the renderer.
    pub fn look(&mut self, x: &Explorer, tier: usize, eye: V3, axes: [V3; 3], tan: [f64; 2], sun: V3) {
        for v in [&mut self.items, &mut self.lit] { v.clear() }
        for v in [&mut self.sets, &mut self.lots] { v.clear() }
        self.bones.clear();
        self.seen.clear();
        (self.cast, self.open) = (None, None);
        let (Some(f), Some(h), Some(l), Some(feet)) = (&self.fauna, &self.herd, &x.here.land, &x.feet) else { return };
        if l.seed != self.world || x.lg > 3.0 || x.lg < -1.45 { return }
        let q = &SCOPES[tier.min(3)];
        let foot = feet.dir * (l.radius + feet.ground);
        let up = feet.dir.dot(sun);
        // Shadows fall away from the sun: what casts them may stand beside the map's middle.
        let near = if up > -0.02 && (eye - foot).len() < 1.6 * q.shade { q.shade } else { 0.0 };
        let mut all: Vec<(f64, usize, V3, f64, bool, bool)> = h.beasts.iter().enumerate().filter_map(|(i, b)| {
            let k = &h.habits[b.kind as usize].form;
            let size = (k.shoulder() + k.neck + k.head) * b.grown;
            let at = h.place(b.at) * (l.radius + h.floor(b) + b.high);
            let c = at + h.place(b.at) * (0.5 * size) - eye;
            let d = c.len();
            let wide = 0.6 * size + 0.8 * k.trunk + k.tail + k.wing;
            let shown = d < q.far && seen(c, wide, &axes, &tan);
            let casts = near > 0.0 && (at - foot).len() < 1.25 * near;
            (shown || casts).then_some((d, i, at, size, shown, casts))
        }).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.truncate(q.many);
        let kinds = f.kinds.len();
        let mut main: Vec<Vec<Prop>> = vec![vec![]; kinds * LODS];
        let mut cast: Vec<Vec<Prop>> = vec![vec![]; kinds * LODS];
        for (n, (d, i, at, size, shown, casts)) in all.into_iter().enumerate() {
            let b = &h.beasts[i];
            let k = b.kind as usize;
            hide(&mut self.bones, f, b);
            self.frames[k].pose(&h.act(b), f.world.g, &mut self.bones);
            self.bones.resize((n + 1) * ROW, [0.0; 4]);
            let [fw, u, r] = h.axes(b);
            let t = Quat::from_basis(fw, u, r);
            let turn = [t.x, t.y, t.z, t.w].map(|v| (v * 32767.0) as i16);
            let s = f16(b.grown);
            let fade = (1.0 - smoothstep(0.85, 1.0, d / q.far)) * (1.0 - smoothstep(225.0, 240.0, if b.mood == Mood::Dead { b.since } else { 0.0 }));
            let p = |o: V3| Prop { pos: (at - o).f32(), tint: [128, 128, 128, (fade * 255.0) as u8], turn, size: [s, s, s, f16(n as f64)] };
            let far = d / (size * q.fine).max(1e-3);
            let lod = (far > 5.5) as usize + (far > 14.0) as usize + (far > 38.0) as usize;
            if self.ride.as_ref().is_some_and(|r| r.id == b.id) { let k = &h.habits[k].form; self.open = Some((at + u * (0.5 * size) - eye, 0.55 * size + 0.45 * k.trunk * b.grown)) }
            if shown && fade > 0.02 { main[k * LODS + lod.min(LODS - 1)].push(p(eye)); self.seen.push((i, at + u * (0.55 * size) - eye, 0.6 * size + 0.35 * f.kinds[k].form.trunk)) }
            if casts { cast[k * LODS + (lod + 1).min(LODS - 1)].push(p(foot)) }
        }
        let flat = |v: Vec<Vec<Prop>>, items: &mut Vec<Prop>, sets: &mut Vec<Set>| for (i, v) in v.into_iter().enumerate() { if !v.is_empty() { sets.push(Set { mesh: key(self.world, i / LODS, i % LODS), from: items.len() as u32, many: v.len() as u32 }); items.extend(v) } };
        flat(main, &mut self.items, &mut self.sets);
        flat(cast, &mut self.lit, &mut self.lots);
        if !self.lit.is_empty() { self.cast = Some((foot, sun, near)) }
    }
    /// The town shares the moving shadow map and the bone texture, but never the
    /// list of animals that can be followed or ridden.
    pub(super) fn crowd(&mut self, town: &Visit, x: &Explorer, tier: usize, tan: [f64; 2], sun: V3) {
        if town.walkers.is_empty() { return }
        let (Some(l), Some(f)) = (&x.here.land, &x.feet) else { return };
        let (eye, axes) = (x.land_eye(), x.land_axes());
        let foot = f.dir * (l.radius + f.ground);
        let q = &SCOPES[tier.min(3)];
        let near = if f.dir.dot(sun) > -0.02 && (eye - foot).len() < 1.6 * q.shade { q.shade } else { 0.0 };
        let mut main: [Vec<Prop>; 2] = Default::default();
        let first = self.lit.len();
        let up = town.frame.rot(V3::Y);
        for w in &town.walkers {
            let at = town.world(w.at);
            let c = at + up * (0.90 * w.height) - eye;
            let d = c.len();
            let shown = d < 145.0 && seen(c, 1.15, &axes, &tan);
            let casts = near > 0.0 && (at - foot).len() < 1.25 * near;
            if !shown && !casts { continue }
            let n = self.bones.len() / ROW;
            for (rgb, tag) in [(w.cloth, 0.0), (w.skin, 1.0)] {
                let [r, g, b] = rgb.map(|v| m::pow(v, 2.2) as f32);
                self.bones.push([r, g, b, tag]);
            }
            self.bones.extend([[0.0; 4], [0.0, 0.0, 1.0, 0.0]]);
            for (r, t) in w.pose() {
                self.bones.push([r.x, r.y, r.z, r.w].map(|v| v as f32));
                self.bones.push([t.x as f32, t.y as f32, t.z as f32, 1.0]);
            }
            self.bones.resize((n + 1) * ROW, [0.0; 4]);
            let fade = 1.0 - smoothstep(115.0, 145.0, d);
            let mut p = Prop::new(at - eye, town.frame * w.turn, v3(1.0, 1.0, 1.0) * w.height, [128,128,128,(fade*255.0) as u8]);
            p.size[3] = f16(n as f64);
            if shown { main[(d < 13.0 * q.fine) as usize].push(p) }
            if casts { p.pos = (at - foot).f32(); self.lit.push(p) }
        }
        for (i, v) in main.into_iter().enumerate().filter(|(_,v)| !v.is_empty()) {
            self.sets.push(Set { mesh: walker_key(i == 1), from: self.items.len() as u32, many: v.len() as u32 });
            self.items.extend(v);
        }
        if self.lit.len() > first {
            self.lots.push(Set { mesh: walker_key(false), from: first as u32, many: (self.lit.len() - first) as u32 });
            self.cast = Some((foot, sun, near));
        }
    }
    pub fn view(&self) -> Option<wild::Herd<'_>> {
        if self.items.is_empty() && self.lit.is_empty() { return None }
        Some(wild::Herd { items: &self.items, sets: &self.sets, bones: &self.bones, cast: self.cast.map(|(at, sun, range)| Cast { rev: 0, at, sun, range, items: &self.lit, sets: &self.lots }) })
    }
    /// The nearest one that a finger touches. `dir` is the line from the eye.
    pub fn touched(&self, dir: V3, slack: f64) -> Option<usize> {
        self.seen.iter().filter(|(_, c, r)| { let along = c.dot(dir); along > 0.0 && (*c - dir * along).len() < r.max(slack * along) }).min_by(|a, b| a.1.len2().total_cmp(&b.1.len2())).map(|s| s.0)
    }
    /// Animals around, animals in the picture.
    pub fn count(&self) -> [usize; 2] { [self.herd.as_ref().map_or(0, |h| h.beasts.len()), self.seen.len()] }
}
/// The first four vectors of a row: what its hide looks like.
fn hide(out: &mut Vec<[f32; 4]>, f: &Fauna, b: &Beast) {
    let k = &f.kinds[b.kind as usize];
    // No two are quite alike.
    let own = (b.id as f64 * 0.618_034).fract();
    let c = |v: [f64; 3], w: f64| { let v = v.map(|x| (m::pow(x, 2.2) * (0.88 + 0.24 * own)) as f32); [v[0], v[1], v[2], w as f32] };
    out.push(c(k.back, k.hide as u8 as f64));
    out.push(c(k.mark, k.grain));
    out.push(c(k.belly, smoothstep(0.02, 0.35, k.form.coat / k.form.girth) * 0.9 + if b.grown < 0.8 { 0.1 } else { 0.0 }));
    out.push([k.form.shell as f32, own as f32, k.form.girth as f32, 0.0]);
}
/// Where the sun stands, seen from the planet's own frame.
pub fn sun_of(x: &Explorer) -> V3 {
    let (Some(s), Some(b)) = (&x.here.system, x.here.path.body) else { return v3(0.0, 1.0, 0.0) };
    x.spin().conj().rot((s.place(Where::Star(s.sun() as u8), x.years, &x.here.rules) - s.place(b, x.years, &x.here.rules)).norm())
}
/// Weight of things at the ground.
pub fn pull(x: &Explorer) -> f64 { let (Some(s), Some(p)) = (&x.here.system, x.here.planet()) else { return 1.0 }; conditions(s, p, p.a, &x.here.rules).0 }

#[test]
fn a_late_worker_failure_preserves_the_new_herd_request() {
    let mut b = Beasts { world: 31, asked: true, ..Beasts::default() };
    b.lost(17);
    assert!(b.asked);
    b.lost(31);
    assert!(!b.asked);
}
