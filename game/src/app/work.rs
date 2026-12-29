//! Heavy work as plain data, so that a thread, a Web Worker or the main loop can do it.

use crate::{bot::{Bot, Deed}, levels};
use crate::explore::wild::{TURF, conditions};
use inf_core::{Codec, DecodeError, Reader, V3, Writer, codec_struct, mesh::{Mesh, Prop}};
use inf_life::{body, fauna::Fauna, flora::{Flora, LODS, NICHES}, folk::{self, Atlas, Gifts, History, Sign}, grove::{self, Sprout}};
use inf_universe::{planet::{Climate, Site, Tile, TileId, Vert}, rules::Rules, system::{Planet, System}, web::{self, Parcel, Web}};
use std::cell::RefCell;

/// Which piece of ground: a planet of a system, with the places that were levelled for buildings.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground { pub system: u64, pub rules: Rules, pub planet: u16, /** Index of a moon, or 65535. */ pub moon: u16, pub sites: Vec<(V3, f64, f64)> }
codec_struct!(Ground { system, rules, planet, moon, sites });
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    /// Replay the body line of one selected group, recording actual sources.
    Kin(inf_life::fauna::family::Origin),
    Landfall { seed: u64, knot: u16 },
    Web { seed: u64, grid: u32, count: u32 },
    Tiles { at: Ground, ids: Vec<(u8, u8, u32, u32)> },
    /// A local tangent grid in the tidal survey.
    Shore { ids: Vec<(u8, u8)> },
    Chart { at: Ground, width: u32 },
    /// Finds out how a chamber is solved, for the one who asks for a sign.
    Solve { stage: u32 },
    Lesson { stage: u32 },
    /// The face of a world that was made by hand.
    Globe { look: u32, kind: u8, width: u32 },
    /// Lets one kind of plant evolve, and shapes it for every distance.
    Flora { at: Ground, kind: u8 },
    /// What stands on a piece of ground: trees with crowns as wide as `room` says, or, without it, undergrowth and stones.
    Grove { at: Ground, id: (u8, u8, u32, u32), room: Vec<f32> },
    /// Lets the animals of a world evolve among plants of these heights, and shapes them for every distance.
    Fauna { at: Ground, plants: Vec<f32> },
    /// Lets a people live through its whole history, with what somebody from outside has done to it. `map` is the width of a map of its lands, 0 for none.
    Folk { at: Ground, signs: Vec<Sign>, map: u32 },
}
/// A kind of plant as it came out of its evolution.
#[derive(Clone, Debug, PartialEq)]
pub struct Grown { pub title: String, pub high: f64, pub wide: f64, pub leaf: f64, pub wood: f64, /** Fitness of the best of every generation. */ pub fit: Vec<f32>, pub lods: Vec<Mesh> }
pub enum Done { Landfall(Box<crate::prism::Route>), Kin(Box<inf_life::fauna::family::Family>), Web(Web), /** Ground, and the grass on it. */ Tiles(Vec<(Tile, Vec<Prop>)>), Chart(Vec<[u8; 4]>), Solve(Vec<Deed>), Lesson(Vec<u8>), Flora(Grown), Grove(Vec<Sprout>), /** Animals, and the meshes of every kind from near to far. */ Fauna(Box<Fauna>, Vec<Mesh>), Folk(Box<History>, Option<Atlas>), /** The task could not be done. */ Nothing }

impl Codec for Task {
    fn enc(&self, w: &mut Writer) {
        match self {
            Task::Web { seed, grid, count } => { w.u8(0); seed.enc(w); grid.enc(w); count.enc(w) }
            Task::Tiles { at, ids } => { w.u8(1); at.enc(w); ids.enc(w) }
            Task::Chart { at, width } => { w.u8(2); at.enc(w); width.enc(w) }
            Task::Solve { stage } => { w.u8(3); stage.enc(w) }
            Task::Lesson { stage } => { w.u8(12); stage.enc(w) }
            Task::Globe { look, kind, width } => { w.u8(4); look.enc(w); kind.enc(w); width.enc(w) }
            Task::Flora { at, kind } => { w.u8(5); at.enc(w); kind.enc(w) }
            Task::Grove { at, id, room } => { w.u8(6); at.enc(w); id.enc(w); room.enc(w) }
            Task::Fauna { at, plants } => { w.u8(7); at.enc(w); plants.enc(w) }
            Task::Shore { ids } => { w.u8(9); ids.enc(w) }
            Task::Kin(at) => { w.u8(10); at.enc(w) }
            Task::Landfall { seed, knot } => { w.u8(11); seed.enc(w); knot.enc(w) }
            Task::Folk { at, signs, map } => { w.u8(8); at.enc(w); signs.enc(w); map.enc(w) }
        }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        Ok(match r.u8()? {
            0 => Task::Web { seed: Codec::dec(r)?, grid: Codec::dec(r)?, count: Codec::dec(r)? },
            1 => Task::Tiles { at: Codec::dec(r)?, ids: Codec::dec(r)? },
            2 => Task::Chart { at: Codec::dec(r)?, width: Codec::dec(r)? },
            3 => Task::Solve { stage: Codec::dec(r)? },
            12 => Task::Lesson { stage: Codec::dec(r)? },
            4 => Task::Globe { look: Codec::dec(r)?, kind: Codec::dec(r)?, width: Codec::dec(r)? },
            5 => Task::Flora { at: Codec::dec(r)?, kind: Codec::dec(r)? },
            6 => Task::Grove { at: Codec::dec(r)?, id: Codec::dec(r)?, room: Codec::dec(r)? },
            7 => Task::Fauna { at: Codec::dec(r)?, plants: Codec::dec(r)? },
            9 => Task::Shore { ids: Codec::dec(r)? },
            10 => Task::Kin(Codec::dec(r)?),
            11 => Task::Landfall { seed: Codec::dec(r)?, knot: Codec::dec(r)? },
            8 => Task::Folk { at: Codec::dec(r)?, signs: Codec::dec(r)?, map: Codec::dec(r)? },
            _ => return Err(DecodeError::BadValue("任务")),
        })
    }
}
fn raw<T: bytemuck::Pod>(w: &mut Writer, v: &[T]) { w.uint(v.len() as u64); w.buf.extend_from_slice(bytemuck::cast_slice(v)) }
fn cooked<T: bytemuck::Pod>(r: &mut Reader) -> Result<Vec<T>, DecodeError> { let n = r.len(size_of::<T>())?; Ok(bytemuck::pod_collect_to_vec(r.take(n * size_of::<T>())?)) }
fn meshes(w: &mut Writer, v: &[Mesh]) { w.uint(v.len() as u64); for m in v { raw(w, &m.verts); raw(w, &m.index) } }
fn shapes(r: &mut Reader) -> Result<Vec<Mesh>, DecodeError> { let n = r.len(2)?; let mut v = vec![]; for _ in 0..n { v.push(Mesh { verts: cooked(r)?, index: cooked(r)? }) } Ok(v) }
impl Codec for Done {
    fn enc(&self, w: &mut Writer) {
        match self {
            Done::Web(v) => { w.u8(0); raw(w, &v.parcels); v.knots.enc(w); v.now.enc(w) }
            Done::Tiles(t) => { w.u8(1); w.uint(t.len() as u64); for (t, turf) in t { (t.id.face, t.id.level, t.id.x, t.id.y).enc(w); t.center.enc(w); raw(w, &t.verts); t.reach.enc(w); t.span.enc(w); raw(w, turf) } }
            Done::Chart(c) => { w.u8(2); raw(w, c) }
            Done::Solve(d) => { w.u8(3); w.uint(d.len() as u64); for d in d { match d { Deed::Tick(i) => { w.u8(0); i.enc(w) } Deed::Back(n, f) => { w.u8(1); n.enc(w); f.enc(w) } } } }
            Done::Nothing => w.u8(4),
            Done::Lesson(bytes) => { w.u8(12); bytes.enc(w) }
            Done::Flora(g) => { w.u8(5); g.title.enc(w); (g.high, g.wide, g.leaf, g.wood).enc(w); raw(w, &g.fit); meshes(w, &g.lods) }
            Done::Grove(v) => { w.u8(6); raw(w, v) }
            Done::Fauna(f, v) => { w.u8(7); f.enc(w); meshes(w, v) }
            Done::Folk(h, a) => { w.u8(8); h.enc(w); a.enc(w) }
            Done::Kin(k) => { w.u8(10); k.enc(w) }
            Done::Landfall(p) => { w.u8(11); p.enc(w) }
        }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        Ok(match r.u8()? {
            0 => Done::Web(Web { parcels: cooked::<Parcel>(r)?, knots: Codec::dec(r)?, now: Codec::dec(r)? }),
            1 => { let n = r.len(8)?; let mut v = vec![]; for _ in 0..n { let (face, level, x, y) = Codec::dec(r)?; let t = Tile { id: TileId { face, level, x, y }, center: Codec::dec(r)?, verts: cooked::<Vert>(r)?, reach: Codec::dec(r)?, span: Codec::dec(r)? }; v.push((t, cooked::<Prop>(r)?)) } Done::Tiles(v) }
            2 => Done::Chart(cooked(r)?),
            3 => { let n = r.len(2)?; let mut v = vec![]; for _ in 0..n { v.push(if r.u8()? == 0 { Deed::Tick(Codec::dec(r)?) } else { Deed::Back(Codec::dec(r)?, Codec::dec(r)?) }) } Done::Solve(v) }
            5 => { let title = Codec::dec(r)?; let (high, wide, leaf, wood) = Codec::dec(r)?; let fit = cooked(r)?; let lods = shapes(r)?; Done::Flora(Grown { title, high, wide, leaf, wood, fit, lods }) }
            6 => Done::Grove(cooked(r)?),
            7 => Done::Fauna(Box::new(Fauna::dec(r)?), shapes(r)?),
            8 => Done::Folk(Box::new(History::dec(r)?), Codec::dec(r)?),
            10 => Done::Kin(Box::new(Codec::dec(r)?)),
            11 => Done::Landfall(Box::new(Codec::dec(r)?)),
            12 => Done::Lesson(Codec::dec(r)?),
            _ => Done::Nothing,
        })
    }
}
thread_local! { static LAST: RefCell<Option<(u64, Rules, System)>> = const { RefCell::new(None) } }
fn on_land<T>(g: &Ground, f: impl FnOnce(&inf_universe::planet::Land) -> T) -> Option<T> { on_world(g, |p, _, _| f(&p.land)) }
/// The same, with the weight of things there and the strength of its sun.
fn on_world<T>(g: &Ground, f: impl FnOnce(&Planet, f64, f64) -> T) -> Option<T> {
    LAST.with(|l| {
        let mut l = l.borrow_mut();
        if !l.as_ref().is_some_and(|(s, r, _)| *s == g.system && *r == g.rules) { *l = Some((g.system, g.rules, System::new(g.system, &g.rules))) }
        let s = &mut l.as_mut()?.2;
        let p = s.planets.get_mut(g.planet as usize)?;
        let p = if g.moon == u16::MAX { p } else { p.moons.get_mut(g.moon as usize)? };
        p.land.sites = g.sites.iter().map(|(dir, radius, height)| Site { dir: *dir, radius: *radius, height: *height }).collect();
        let p = &*p;
        let a = if g.moon == u16::MAX { p.a } else { l.as_ref()?.2.planets.get(g.planet as usize)?.a };
        let s = &l.as_ref()?.2;
        let p = s.planets.get(g.planet as usize)?;
        let p = if g.moon == u16::MAX { p } else { p.moons.get(g.moon as usize)? };
        let (pull, light) = conditions(s, p, a, &g.rules);
        Some(f(p, pull, light))
    })
}
/// Does the work. The result depends on nothing but the task.
pub fn run(t: &Task) -> Done {
    match t {
        Task::Web { seed, grid, count } => Done::Web(web::grow(*seed, if *grid >= 64 { 64 } else { 32 }, (*count).clamp(1000, 400_000) as usize)),
        Task::Kin(origin) => Done::Kin(Box::new(origin.follow())),
        Task::Lesson { stage } => crate::bot::record_lesson(*stage as usize).map_or(Done::Nothing, Done::Lesson),
        Task::Landfall { seed, knot } => Done::Landfall(Box::new(crate::prism::Route::new(*seed, *knot))),
        Task::Shore { ids } => {
            let at = Ground { system: crate::tide::SYSTEM, rules: Rules::home(), planet: 2, moon: u16::MAX, sites: vec![] };
            on_land(&at, |l| crate::tide::chart::tiles(l, ids)).flatten().map_or(Done::Nothing, Done::Tiles)
        }
        Task::Tiles { at, ids } => on_land(at, |l| ids.iter().map(|(face, level, x, y)| { let mut t = l.tile(TileId { face: (*face).min(5), level: (*level).min(24), x: *x, y: *y }); let g = grove::turf(l, &t, TURF); grove::roof(l, &mut t); (t, g) }).collect()).map_or(Done::Nothing, Done::Tiles),
        Task::Chart { at, width } => on_land(at, |l| l.chart((*width).clamp(16, 2048) as usize)).map_or(Done::Nothing, Done::Chart),
        Task::Globe { look, kind, width } => { use inf_physics::cosmos::BodyKind::*; let k = [Rock, Ocean, Ice, Gas].into_iter().find(|k| *k as u8 == *kind).unwrap_or(Rock); if k == Gas { Done::Nothing } else { Done::Chart(crate::sandbox::view::face(k, *look).chart((*width).clamp(16, 2048) as usize)) } }
        Task::Flora { at, kind } => { let Some(n) = NICHES.get(*kind as usize) else { return Done::Nothing }; on_world(at, |p, g, light| { let l = &p.land; let s = Flora::kind(l, *n, g, light); Grown { title: s.title(), high: s.high, wide: s.wide, leaf: s.leaf, wood: s.wood, fit: s.line.fit.iter().map(|f| *f as f32).collect(), lods: (0..LODS).map(|k| s.mesh(k)).collect() } }).map_or(Done::Nothing, Done::Flora) }
        Task::Grove { at, id, room } => { let id = TileId { face: id.0.min(5), level: id.1.min(24), x: id.2, y: id.3 }; on_land(at, |l| if room.is_empty() { grove::under(l, id) } else if l.climate == Climate::Garden { grove::trees(l, id, room) } else { grove::marks(l, id) }).map_or(Done::Nothing, Done::Grove) }
        Task::Fauna { at, plants } => on_world(at, |p, g, _| if let l = &p.land && l.climate == Climate::Garden { let f = Fauna::of(l, g, plants); let v = f.kinds.iter().flat_map(|k| { let b = k.frame(); (0..body::LODS).map(move |i| b.mesh(i)) }).collect(); Done::Fauna(Box::new(f), v) } else { Done::Nothing }).unwrap_or(Done::Nothing),
        Task::Folk { at, signs, map } => on_world(at, |p, g, _| {
            let l = &p.land;
            if l.climate != Climate::Garden { return Done::Nothing }
            // The first of their towns lies near the place where one comes down.
            let v = folk::places(l, Some(crate::explore::arrive(l, 3)));
            let a = (*map > 0).then(|| Atlas::of(l, &v, (*map).clamp(64, 2048) as usize & !1));
            Done::Folk(Box::new(History::of(l, v, &Gifts::of(l, g, p.moons.len()), &signs[..signs.len().min(64)])), a)
        }).unwrap_or(Done::Nothing),
        Task::Solve { stage } => { let Some(s) = levels::STAGES.get(*stage as usize) else { return Done::Nothing }; let mut b = Bot::new(levels::build(s)); match (s.solve)(&mut b) { Ok(()) => Done::Solve(b.log), Err(_) => Done::Nothing } }
    }
}
/// For the other side of a wire.
pub fn run_bytes(b: &[u8]) -> Vec<u8> { Task::from_bytes(b).map_or(Done::Nothing, |t| run(&t)).to_bytes() }

/// Does everything right here, one task per call. What platforms without threads fall back on.
#[derive(Default)]
pub struct Inline(std::collections::VecDeque<(u64, Task)>);
impl Inline {
    pub fn submit(&mut self, id: u64, t: Task) { self.0.push_back((id, t)) }
    pub fn poll(&mut self) -> Option<(u64, Done)> { let (id, t) = self.0.pop_front()?; Some((id, run(&t))) }
    pub fn waiting(&self) -> usize { self.0.len() }
}
/// Match a single outstanding job exactly once. A late, duplicated or
/// unrelated completion must not cancel a newer request.
pub(super) fn claim(pending: &mut Option<u64>, result: u64) -> bool {
    if *pending != Some(result) { return false }
    *pending = None;
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn completions_cannot_cross_screens_or_overwrite_fresher_requests() {
        let mut sky = Some(13);
        let mut guide = Some(17);
        assert!(!super::claim(&mut sky, 11));
        assert!(!super::claim(&mut guide, 13));
        assert_eq!(guide, Some(17));
        assert!(super::claim(&mut sky, 13));
        assert!(!super::claim(&mut sky, 13));
        assert!(super::claim(&mut guide, 17));
        assert_eq!((sky, guide), (None, None));
    }
    use super::*;
    #[test] fn work_survives_the_wire() {
        let rules = Rules::home();
        let sys = (1..60).find(|s| System::new(*s, &rules).garden().is_some()).unwrap();
        let at = Ground { system: sys, rules, planet: System::new(sys, &rules).garden().unwrap() as u16, moon: u16::MAX, sites: vec![(V3::Y, 300.0, 10.0)] };
        for t in [Task::Shore { ids: vec![(3,4)] }, Task::Web { seed: 3, grid: 32, count: 2000 }, Task::Tiles { at: at.clone(), ids: vec![(2, 3, 1, 5)] }, Task::Chart { at: at.clone(), width: 32 }, Task::Flora { at: at.clone(), kind: 4 }, Task::Folk { at: at.clone(), signs: vec![Sign { year: 900.0, place: 3, kind: 0 }], map: 64 }, Task::Fauna { at: at.clone(), plants: vec![14.0; 7] }, Task::Grove { at, id: (1, 17, 9000, 70000), room: vec![] }, Task::Solve { stage: 7 }, Task::Lesson { stage: 9 }, Task::Globe { look: 9, kind: 2, width: 32 }] {
            assert_eq!(Task::from_bytes(&t.to_bytes()).as_ref(), Ok(&t));
            let a = run(&t).to_bytes();
            assert_eq!(run_bytes(&t.to_bytes()), a);
            let back = Done::from_bytes(&a).unwrap();
            assert!(!matches!(back, Done::Nothing));
            assert_eq!(back.to_bytes(), a);
        }
        assert!(matches!(run(&Task::Solve { stage: 999 }), Done::Nothing));
        assert!(matches!(run(&Task::Lesson { stage: 999 }), Done::Nothing));
    }
}
