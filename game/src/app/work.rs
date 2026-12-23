//! Heavy work as plain data, so that a thread, a Web Worker or the main loop can do it.

use crate::{bot::{Bot, Deed}, levels};
use inf_core::{Codec, DecodeError, Reader, V3, Writer, codec_struct};
use inf_universe::{planet::{Site, Tile, TileId, Vert}, rules::Rules, system::System, web::{self, Parcel, Web}};
use std::cell::RefCell;

/// Which piece of ground: a planet of a system, with the places that were levelled for buildings.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground { pub system: u64, pub rules: Rules, pub planet: u16, /** Index of a moon, or 65535. */ pub moon: u16, pub sites: Vec<(V3, f64, f64)> }
codec_struct!(Ground { system, rules, planet, moon, sites });
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    Web { seed: u64, grid: u32, count: u32 },
    Tiles { at: Ground, ids: Vec<(u8, u8, u32, u32)> },
    Chart { at: Ground, width: u32 },
    /// Finds out how a chamber is solved, for the one who asks for a sign.
    Solve { stage: u32 },
    /// The face of a world that was made by hand.
    Globe { look: u32, kind: u8, width: u32 },
}
pub enum Done { Web(Web), Tiles(Vec<Tile>), Chart(Vec<[u8; 4]>), Solve(Vec<Deed>), /** The task could not be done. */ Nothing }

impl Codec for Task {
    fn enc(&self, w: &mut Writer) {
        match self {
            Task::Web { seed, grid, count } => { w.u8(0); seed.enc(w); grid.enc(w); count.enc(w) }
            Task::Tiles { at, ids } => { w.u8(1); at.enc(w); ids.enc(w) }
            Task::Chart { at, width } => { w.u8(2); at.enc(w); width.enc(w) }
            Task::Solve { stage } => { w.u8(3); stage.enc(w) }
            Task::Globe { look, kind, width } => { w.u8(4); look.enc(w); kind.enc(w); width.enc(w) }
        }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        Ok(match r.u8()? {
            0 => Task::Web { seed: Codec::dec(r)?, grid: Codec::dec(r)?, count: Codec::dec(r)? },
            1 => Task::Tiles { at: Codec::dec(r)?, ids: Codec::dec(r)? },
            2 => Task::Chart { at: Codec::dec(r)?, width: Codec::dec(r)? },
            3 => Task::Solve { stage: Codec::dec(r)? },
            4 => Task::Globe { look: Codec::dec(r)?, kind: Codec::dec(r)?, width: Codec::dec(r)? },
            _ => return Err(DecodeError::BadValue("任务")),
        })
    }
}
fn raw<T: bytemuck::Pod>(w: &mut Writer, v: &[T]) { w.uint(v.len() as u64); w.buf.extend_from_slice(bytemuck::cast_slice(v)) }
fn cooked<T: bytemuck::Pod>(r: &mut Reader) -> Result<Vec<T>, DecodeError> { let n = r.len(size_of::<T>())?; Ok(bytemuck::pod_collect_to_vec(r.take(n * size_of::<T>())?)) }
impl Codec for Done {
    fn enc(&self, w: &mut Writer) {
        match self {
            Done::Web(v) => { w.u8(0); raw(w, &v.parcels); v.knots.enc(w); v.now.enc(w) }
            Done::Tiles(t) => { w.u8(1); w.uint(t.len() as u64); for t in t { (t.id.face, t.id.level, t.id.x, t.id.y).enc(w); t.center.enc(w); raw(w, &t.verts); t.reach.enc(w); t.span.enc(w) } }
            Done::Chart(c) => { w.u8(2); raw(w, c) }
            Done::Solve(d) => { w.u8(3); w.uint(d.len() as u64); for d in d { match d { Deed::Tick(i) => { w.u8(0); i.enc(w) } Deed::Back(n, f) => { w.u8(1); n.enc(w); f.enc(w) } } } }
            Done::Nothing => w.u8(4),
        }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        Ok(match r.u8()? {
            0 => Done::Web(Web { parcels: cooked::<Parcel>(r)?, knots: Codec::dec(r)?, now: Codec::dec(r)? }),
            1 => { let n = r.len(8)?; let mut v = vec![]; for _ in 0..n { let (face, level, x, y) = Codec::dec(r)?; v.push(Tile { id: TileId { face, level, x, y }, center: Codec::dec(r)?, verts: cooked::<Vert>(r)?, reach: Codec::dec(r)?, span: Codec::dec(r)? }) } Done::Tiles(v) }
            2 => Done::Chart(cooked(r)?),
            3 => { let n = r.len(2)?; let mut v = vec![]; for _ in 0..n { v.push(if r.u8()? == 0 { Deed::Tick(Codec::dec(r)?) } else { Deed::Back(Codec::dec(r)?, Codec::dec(r)?) }) } Done::Solve(v) }
            _ => Done::Nothing,
        })
    }
}
thread_local! { static LAST: RefCell<Option<(u64, Rules, System)>> = const { RefCell::new(None) } }
fn on_land<T>(g: &Ground, f: impl FnOnce(&inf_universe::planet::Land) -> T) -> Option<T> {
    LAST.with(|l| {
        let mut l = l.borrow_mut();
        if !l.as_ref().is_some_and(|(s, r, _)| *s == g.system && *r == g.rules) { *l = Some((g.system, g.rules, System::new(g.system, &g.rules))) }
        let s = &mut l.as_mut()?.2;
        let p = s.planets.get_mut(g.planet as usize)?;
        let p = if g.moon == u16::MAX { p } else { p.moons.get_mut(g.moon as usize)? };
        p.land.sites = g.sites.iter().map(|(dir, radius, height)| Site { dir: *dir, radius: *radius, height: *height }).collect();
        Some(f(&p.land))
    })
}
/// Does the work. The result depends on nothing but the task.
pub fn run(t: &Task) -> Done {
    match t {
        Task::Web { seed, grid, count } => Done::Web(web::grow(*seed, if *grid >= 64 { 64 } else { 32 }, (*count).clamp(1000, 400_000) as usize)),
        Task::Tiles { at, ids } => on_land(at, |l| ids.iter().map(|(face, level, x, y)| l.tile(TileId { face: (*face).min(5), level: (*level).min(24), x: *x, y: *y })).collect()).map_or(Done::Nothing, Done::Tiles),
        Task::Chart { at, width } => on_land(at, |l| l.chart((*width).clamp(16, 2048) as usize)).map_or(Done::Nothing, Done::Chart),
        Task::Globe { look, kind, width } => { use inf_physics::cosmos::BodyKind::*; let k = [Rock, Ocean, Ice, Gas].into_iter().find(|k| *k as u8 == *kind).unwrap_or(Rock); if k == Gas { Done::Nothing } else { Done::Chart(crate::sandbox::view::face(k, *look).chart((*width).clamp(16, 2048) as usize)) } }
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn work_survives_the_wire() {
        let rules = Rules::home();
        let sys = (1..60).find(|s| System::new(*s, &rules).garden().is_some()).unwrap();
        let at = Ground { system: sys, rules, planet: System::new(sys, &rules).garden().unwrap() as u16, moon: u16::MAX, sites: vec![(V3::Y, 300.0, 10.0)] };
        for t in [Task::Web { seed: 3, grid: 32, count: 2000 }, Task::Tiles { at: at.clone(), ids: vec![(2, 3, 1, 5)] }, Task::Chart { at, width: 32 }, Task::Solve { stage: 7 }, Task::Globe { look: 9, kind: 2, width: 32 }] {
            assert_eq!(Task::from_bytes(&t.to_bytes()).as_ref(), Ok(&t));
            let a = run(&t).to_bytes();
            assert_eq!(run_bytes(&t.to_bytes()), a);
            let back = Done::from_bytes(&a).unwrap();
            assert!(!matches!(back, Done::Nothing));
            assert_eq!(back.to_bytes(), a);
        }
        assert!(matches!(run(&Task::Solve { stage: 999 }), Done::Nothing));
    }
}
