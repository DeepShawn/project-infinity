//! One velocity, two histories. The diagram is a survey of inputs, not
//! a second set of rules. A launch and a saved proof always reintegrate.
use crate::axiom::{self, Flight, Point};
use inf_physics::{
    cosmos::G0,
    sling::{self, End, Landing, Sky, Xz},
};
mod rain;
pub use rain::{Burst, Drop};

pub const SLOT: &str = "sling";
pub const ROOMS: usize = 3;
pub const SIDE: usize = 41;
pub const LAST: i32 = SIDE as i32 - 1;
pub const TICKS: usize = 180;
pub const STARS: [usize; 2] = [24, 21];
pub const DELAYS: [usize; ROOMS] = [0, 30, 45];
pub const GOALS: [[u8; 2]; ROOMS] = [[2, 2], [10, 11], [11, 1]];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Aim([u8; 2]);
impl Default for Aim {
    fn default() -> Self {
        Self([20, 20])
    }
}
impl Aim {
    pub fn new(x: i32, y: i32) -> Option<Self> {
        ((0..=LAST).contains(&x) && (0..=LAST).contains(&y)).then_some(Self([x as u8, y as u8]))
    }
    pub fn at(self) -> [u8; 2] {
        self.0
    }
    pub fn offset(self, dx: i32, dy: i32) -> Option<Self> {
        let [x, y] = self.0;
        Self::new((x as i32).checked_add(dx)?, (y as i32).checked_add(dy)?)
    }
    pub fn velocity(self) -> Xz {
        let [x, y] = self.0;
        Self::speed(f64::from(x), f64::from(y))
    }
    fn speed(x: f64, y: f64) -> Xz {
        [(x - 20.) * 0.55, 1. + y * 0.425]
    }
    pub fn index(self) -> usize {
        self.0[1] as usize * SIDE + self.0[0] as usize
    }
    pub fn from_index(i: usize) -> Option<Self> {
        (i < SIDE * SIDE).then_some(Self([(i % SIDE) as u8, (i / SIDE) as u8]))
    }
}

pub struct Field {
    pub sky: Vec<Sky>,
    pub gm: f64,
}
impl Field {
    fn from_point(index: usize) -> Option<Self> {
        let point = Point::new(index)?;
        let mut orbit = Flight::begin(point);
        let facts = orbit.advance(axiom::TICKS)?;
        if facts.stars != 3 {
            return None;
        }
        let mut sky = Vec::with_capacity(axiom::TICKS + 1);
        let ids = orbit.samples.first()?.ids;
        for s in &orbit.samples {
            let mut stars = [[0.; 2]; 3];
            for (r, id) in stars.iter_mut().zip(ids) {
                let p = s.at(id)?;
                *r = [p.x, p.z];
            }
            sky.push(stars)
        }
        Some(Self {
            sky,
            gm: G0 * (f64::from(point.gravity()) / 100.),
        })
    }
}
pub struct Histories(pub [Field; 2]);
impl Histories {
    pub fn build() -> Option<Self> {
        Some(Self([
            Field::from_point(STARS[0])?,
            Field::from_point(STARS[1])?,
        ]))
    }
    pub fn pair(&self, room: usize) -> Option<Pair<'_>> {
        let delay = *DELAYS.get(room)?;
        Some(Pair {
            room,
            sky: [
                self.0[0].sky.get(..=TICKS)?,
                self.0[1].sky.get(delay..=delay + TICKS)?,
            ],
            gm: [self.0[0].gm, self.0[1].gm],
            goals: GOALS[room],
        })
    }
}
#[derive(Clone, Copy)]
pub struct Pair<'a> {
    pub room: usize,
    pub sky: [&'a [Sky]; 2],
    pub gm: [f64; 2],
    pub goals: [u8; 2],
}
pub struct Arc {
    pub trail: Vec<Xz>,
    pub impact: Landing,
}
/// The terminal segment may be only part of a tick. Stops are local:
/// in the other history a probe can still be moving for many more ticks.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reading {
    pub tick: f64,
    pub probe: Xz,
    pub stars: Sky,
    pub nearest: usize,
    pub distance: f64,
}

pub(crate) fn stars_at(sky: &[Sky], elapsed: f64) -> Sky {
    let tick = elapsed.clamp(0., (sky.len() - 1) as f64);
    let index = tick.floor() as usize;
    let fraction = tick.fract();
    let next = (index + 1).min(sky.len() - 1);
    std::array::from_fn(|j| {
        std::array::from_fn(|d| {
            let a = sky[index][j][d];
            a + (sky[next][j][d] - a) * fraction
        })
    })
}

impl Arc {
    /// The final drift is shortened, sometimes to a small fraction of a step.
    pub fn at(&self, elapsed: f64) -> Xz {
        let tick = elapsed.clamp(0., self.impact.tick);
        let index = tick.floor() as usize;
        let fraction = tick.fract();
        if tick >= self.impact.tick {
            self.impact.at
        } else {
            let progress = fraction / (self.impact.tick - index as f64).min(1.);
            let a = self.trail[index];
            let b = self.trail[index + 1];
            std::array::from_fn(|d| a[d] + progress * (b[d] - a[d]))
        }
    }
    pub(crate) fn observe(&self, sky: &[Sky], elapsed: f64) -> Reading {
        let tick = elapsed.clamp(0., self.impact.tick);
        let stars = stars_at(sky, tick);
        let probe = self.at(tick);
        let mut nearest = 0;
        let mut square = f64::INFINITY;
        for (i, [x, z]) in stars.iter().copied().enumerate() {
            let dx = x - probe[0];
            let dz = z - probe[1];
            let d2 = dx * dx + dz * dz;
            if d2 < square {
                nearest = i;
                square = d2;
            }
        }
        Reading {
            tick,
            stars,
            probe,
            nearest,
            distance: inf_core::m::sqrt(square),
        }
    }
}

pub struct Shot {
    pub aim: Aim,
    pub lines: [Arc; 2],
    pub mask: u8,
    pub neighbours: [bool; 4],
    pub solved: bool,
}
impl Shot {
    pub fn duration(&self) -> f64 {
        self.lines[0].impact.tick.max(self.lines[1].impact.tick)
    }
}
pub const EDGES: [[i32; 2]; 4] = [[-1, 0], [1, 0], [0, -1], [0, 1]];
impl Pair<'_> {
    fn probe(self, speed: Xz, i: usize, visit: impl FnMut(Xz)) -> Landing {
        sling::shoot(self.sky[i], axiom::DT, self.gm[i], speed, visit)
    }
    fn trace(self, speed: Xz, i: usize) -> Arc {
        let mut trail = Vec::with_capacity(TICKS + 1);
        let impact = self.probe(speed, i, |p| trail.push(p));
        Arc { trail, impact }
    }
    pub fn test(self, aim: Aim) -> u8 {
        let mut mask = 0;
        for i in 0..2 {
            if self.probe(aim.velocity(), i, |_| {}).end == End::Gate(self.goals[i]) {
                mask |= 1 << i;
            }
        }
        mask
    }
    /// Five distinct velocities must pass. Inputs beyond the plot are
    /// unavailable, never clamped back to the middle of a cross.
    pub fn fire(self, aim: Aim) -> Shot {
        let mut mask = 0;
        let lines = std::array::from_fn(|i| {
            let line = self.trace(aim.velocity(), i);
            if line.impact.end == End::Gate(self.goals[i]) {
                mask |= 1 << i;
            }
            line
        });
        let neighbours = EDGES.map(|[dx, dy]| {
            self.room != 2 || aim.offset(dx, dy).is_some_and(|q| self.test(q) == 3)
        });
        Shot {
            aim,
            lines,
            mask,
            neighbours,
            solved: mask == 3 && neighbours.iter().all(|q| *q),
        }
    }
}
/// An incremental, independent map. Surveying inputs is optional and
/// never delays a shot. A different tide needs a fresh map.
pub struct Atlas {
    room: usize,
    cells: Vec<u8>,
}
impl Atlas {
    pub fn new(room: usize) -> Self {
        Self {
            room,
            cells: Vec::with_capacity(SIDE * SIDE),
        }
    }
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }
    pub fn advance(&mut self, pair: Pair<'_>, budget: usize) {
        if self.room != pair.room {
            return;
        }
        let end = (self.cells.len() + budget.min(SIDE * SIDE)).min(SIDE * SIDE);
        while self.cells.len() < end {
            let q = Aim::from_index(self.cells.len()).expect("inside the plot");
            self.cells.push(pair.test(q));
        }
    }
    pub fn complete(&self) -> bool {
        self.cells.len() == SIDE * SIDE
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book([Option<Aim>; ROOMS]);
impl Book {
    pub fn mark(&mut self, pair: Pair<'_>, aim: Aim) -> bool {
        if !pair.fire(aim).solved {
            return false;
        }
        self.0[pair.room] = Some(aim);
        true
    }
    pub fn read(d: &[u8], stars: &Histories) -> Option<Self> {
        if d.len() != ROOMS * 2 + 1 || d[0] != 1 {
            return None;
        }
        let mut b = Self::default();
        for (i, q) in d[1..].chunks_exact(2).enumerate() {
            if q == [255, 255] {
                continue;
            }
            let a = Aim::new(q[0] as i32, q[1] as i32)?;
            if !b.mark(stars.pair(i)?, a) {
                return None;
            }
        }
        Some(b)
    }
    pub fn write(&self) -> [u8; 7] {
        let mut b = [255; 7];
        b[0] = 1;
        for (p, q) in self.0.iter().zip(b[1..].chunks_exact_mut(2)) {
            if let Some(a) = p {
                q.copy_from_slice(&a.0);
            }
        }
        b
    }
    pub fn mark_at(&self, room: usize) -> Option<Aim> {
        self.0.get(room).copied().flatten()
    }
    pub fn count(&self) -> usize {
        self.0.iter().flatten().count()
    }
    pub fn next(&self) -> usize {
        self.0.iter().position(Option::is_none).unwrap_or(0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_respects_fractional_stops_and_two_separate_clocks() {
        let stars = Histories::build().unwrap();
        let mut fractional = 0;
        let mut stopped_first = 0;
        for room in 0..ROOMS {
            let pair = stars.pair(room).unwrap();
            for cell in (0..SIDE * SIDE).step_by(7) {
                let shot = pair.fire(Aim::from_index(cell).unwrap());
                for (index, arc) in shot.lines.iter().enumerate() {
                    let sky = pair.sky[index];
                    let last = arc.impact.tick;
                    let start = arc.observe(sky, 0.);
                    assert_eq!(start.probe, sling::LAUNCH);
                    assert_eq!(start.stars, sky[0]);
                    let complete = arc.observe(sky, shot.duration());
                    assert_eq!(complete.tick, last);
                    assert_eq!(complete.probe, arc.impact.at);
                    if last < shot.duration() {
                        stopped_first += 1;
                    }
                    if let End::Hot(n) = arc.impact.end {
                        assert_eq!(complete.nearest, n as usize);
                        assert!((complete.distance - sling::LIMIT).abs() < 1e-10);
                    }
                    if last.fract() > 1e-6 {
                        fractional += 1;
                        let at = last.floor() as usize;
                        let mid = arc.observe(sky, last.floor() + 0.5 * last.fract());
                        for axis in 0..2 {
                            let expected = 0.5 * (arc.trail[at][axis] + arc.impact.at[axis]);
                            assert!((mid.probe[axis] - expected).abs() < 1e-11);
                            for n in 0..3 {
                                let a = sky[at][n][axis];
                                let b = sky[at + 1][n][axis];
                                assert!(
                                    (mid.stars[n][axis] - (a + 0.5 * last.fract() * (b - a))).abs()
                                        < 1e-12
                                );
                            }
                        }
                    }
                    // Seeking to the right edge and then back to launch is read-only.
                    assert_eq!(arc.observe(sky, 0.).probe, start.probe);
                }
            }
        }
        assert!(fractional > 1000 && stopped_first > 500);
    }

    #[test]
    fn every_solution_is_a_real_flight() {
        let stars = Histories::build().unwrap();
        let mut book = Book::default();
        for i in 0..ROOMS {
            let q = stars.pair(i).unwrap();
            let mut map = Atlas::new(i);
            map.advance(stars.pair((i + 1) % 3).unwrap(), usize::MAX);
            assert!(map.cells().is_empty());
            while !map.complete() {
                map.advance(q, 19);
            }
            let mut counts = [0; 4];
            let mut solved = Vec::new();
            for (n, &m) in map.cells().iter().enumerate() {
                let a = Aim::from_index(n).unwrap();
                counts[m as usize] += 1;
                assert_eq!(a.index(), n);
                if m != 3 {
                    continue;
                }
                let shot = q.fire(a);
                let expected = i != 2
                    || EDGES
                        .iter()
                        .all(|&[x, y]| a.offset(x, y).is_some_and(|v| map.cells()[v.index()] == 3));
                assert_eq!(shot.solved, expected);
                assert_eq!(shot.mask, m);
                if shot.solved {
                    solved.push(a);
                }
            }
            solved.sort_by_key(|a| a.0[0].abs_diff(20) + a.0[1].abs_diff(20));
            eprintln!(
                "sling {i}: {counts:?} {} {:?}",
                solved.len(),
                &solved[..solved.len().min(9)]
            );
            assert_eq!(counts[3], [126, 41, 37][i]);
            assert_eq!(solved.len(), [126, 41, 6][i]);
            assert!(book.mark(q, solved[0]));
            assert_eq!(Book::read(&book.write(), &stars), Some(book.clone()));
        }
        assert_eq!(book.count(), ROOMS);
        assert!(Book::read(&[1, 255, 0, 255, 255, 255, 255], &stars).is_none());
        assert!(Book::read(&[1, 0, 0, 0, 0, 0, 0], &stars).is_none());
        assert!(Aim::from_index(usize::MAX).is_none());
        assert!(Aim::default().offset(i32::MAX, 0).is_none());
        assert!(stars.pair(ROOMS).is_none());
    }
}
