//! A shape loop can turn a station without thrusters. Endpoints and
//! distances use integers; the physical drawing samples the actual hull.
use crate::armillary::twins::Course;
use inf_physics::righting::{Hull, POINTS, Pose, Shape, TICK};
use std::collections::VecDeque;

mod card;
pub use card::KEY;

pub const LIMIT: usize = 16;
pub const CAPTURE: f64 = 0.4;
pub const CELL: f64 = 3. * TICK;
pub const LEVELS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Level(u8),
    Invite,
    Maker,
    Transfer(Course),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dock {
    kind: Kind,
    closed: u32,
    area: i8,
    budget: u8,
}

impl Dock {
    pub fn level(i: usize) -> Option<Self> {
        let (area, budget, avoid): (_, _, &[u8]) = match i {
            0 => (1, 4, &[]),
            1 => (-2, 6, &[]),
            2 => (5, 10, &[7, 17]),
            3 => (-7, 12, &[3, 6, 12, 19]),
            4 => (11, 16, &[2, 15, 18]),
            _ => return None,
        };
        let closed = avoid.iter().fold(0, |mask, p| mask | (1 << p));
        Some(Self {
            kind: Kind::Level(i as u8),
            closed,
            area,
            budget,
        })
    }
    pub fn maker() -> Self {
        Self {
            kind: Kind::Maker,
            closed: 0,
            area: 0,
            budget: LIMIT as u8,
        }
    }
    /// Align with the *measured* deflection of the outward triangle.
    /// The closest grid area is used only to plan guidance.
    pub fn transfer(c: Course) -> Option<Self> {
        let arc = c.prefix(3)?;
        let angle = arc.route().angle();
        let area = (angle / CELL).round() as i8;
        if !matches!(area, 5 | 7) || (angle - f64::from(area) * CELL).abs() > CAPTURE {
            return None;
        }
        Some(Self {
            kind: Kind::Transfer(arc),
            closed: 0,
            area,
            budget: if area == 5 { 10 } else { 12 },
        })
    }
    pub fn source(self) -> Option<Course> {
        if let Kind::Transfer(c) = self.kind {
            Some(c)
        } else {
            None
        }
    }
    pub fn target(self) -> Option<f64> {
        match self.kind {
            Kind::Maker => None,
            Kind::Transfer(c) => Some(c.route().angle()),
            _ => Some(f64::from(self.area) * CELL),
        }
    }
    pub fn stage(self) -> Option<usize> {
        if let Kind::Level(i) = self.kind {
            Some(i as usize)
        } else {
            None
        }
    }
    pub fn limit(self) -> usize {
        usize::from(self.budget)
    }
    pub fn broken(self) -> u32 {
        self.closed
    }
    pub fn editable(self) -> bool {
        self.kind == Kind::Maker
    }
    pub fn active(self, shape: Shape) -> bool {
        self.closed & (1 << shape.id()) == 0
    }
    pub fn name(self) -> &'static str {
        match self.kind {
            Kind::Level(i) => ["画一格", "反向两格", "缺口", "逆风", "绕桥"][i as usize],
            Kind::Invite => "来信",
            Kind::Maker => "自由画",
            Kind::Transfer(_) => "星港对接",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Track {
    steps: [Shape; LIMIT],
    used: u8,
    hull: Hull,
}

impl Track {
    pub fn hull(self) -> Hull {
        self.hull
    }
    pub fn count(self) -> usize {
        self.used.into()
    }
    pub fn path(&self) -> &[Shape] {
        &self.steps[..self.count()]
    }
    pub fn closed(self) -> bool {
        self.used > 0 && self.hull.shape() == Shape::HOME
    }
    /// The path integral ∫ x dy. The offset from y does not contribute
    /// to a closed path. A repeated or reversed edge counts algebraically.
    pub fn area(self) -> i32 {
        (self.hull.ticks() - 4 * i32::from(self.hull.shape().y())) / 3
    }
    fn add(mut self, to: Shape) -> Option<Self> {
        let n = self.count();
        if n == LIMIT {
            return None;
        }
        self.hull = self.hull.move_to(to)?;
        self.steps[n] = to;
        self.used += 1;
        Some(self)
    }
    pub fn at(self, n: usize) -> Option<Self> {
        self.path()
            .get(..n)?
            .iter()
            .copied()
            .try_fold(Self::default(), Self::add)
    }
    pub fn sample(self, time: f64) -> Option<Pose> {
        if !time.is_finite() || time < 0. || time > f64::from(self.used) {
            return None;
        }
        if time == f64::from(self.used) {
            return Some(self.hull.stopped());
        }
        let n = time as usize;
        self.at(n)?.hull.sample(self.steps[n], time - n as f64)
    }
}

/// Reverse distances in (shape, signed area) space. A single move changes
/// the integral by at most four, so a width of 129 covers every search.
const SPAN: i32 = 4 * LIMIT as i32;
const WIDTH: usize = (2 * SPAN + 1) as usize;
struct Distances(Box<[u8]>);

impl Distances {
    fn index(point: Shape, delta: i32) -> usize {
        debug_assert!(delta.abs() <= SPAN);
        usize::from(point.id()) * WIDTH + (delta + SPAN) as usize
    }
    fn new(dock: Dock) -> Self {
        let mut hops = vec![u8::MAX; WIDTH * usize::from(POINTS)].into_boxed_slice();
        hops[Self::index(Shape::HOME, 0)] = 0;
        let mut queue = VecDeque::from([(Shape::HOME, 0, 0u8)]);
        while let Some((p, a, d)) = queue.pop_front() {
            if d >= dock.budget {
                continue;
            }
            for q in p.neighbours().filter(|q| dock.active(*q)) {
                let next = a + i32::from(p.x()) * (i32::from(q.y()) - i32::from(p.y()));
                let cell = &mut hops[Self::index(q, next)];
                if *cell == u8::MAX {
                    *cell = d + 1;
                    queue.push_back((q, next, d + 1));
                }
            }
        }
        Self(hops)
    }
    fn distance(&self, dock: Dock, track: Track) -> Option<usize> {
        let delta = track.area() - i32::from(dock.area);
        if delta.abs() > SPAN {
            return None;
        }
        let n = usize::from(self.0[Self::index(track.hull.shape(), delta)]);
        (track.count() + n <= dock.limit()).then_some(n)
    }
}

pub struct Flight {
    dock: Dock,
    track: Track,
    guide: Option<Distances>,
}

impl Flight {
    pub fn new(dock: Dock) -> Self {
        let guide = (!dock.editable()).then(|| Distances::new(dock));
        Self {
            dock,
            track: Track::default(),
            guide,
        }
    }
    pub fn dock(&self) -> Dock {
        self.dock
    }
    pub fn track(&self) -> Track {
        self.track
    }
    pub fn reset(&mut self) {
        self.track = Track::default();
    }
    pub fn undo(&mut self) -> bool {
        if let Some(t) = self
            .track
            .count()
            .checked_sub(1)
            .and_then(|n| self.track.at(n))
        {
            self.track = t;
            return true;
        }
        false
    }
    pub fn toggle(&mut self, p: Shape) -> bool {
        if !self.dock.editable() || self.track.count() > 0 || p == Shape::HOME {
            return false;
        }
        self.dock.closed ^= 1 << p.id();
        true
    }
    pub fn solved(&self) -> bool {
        self.track.closed()
            && self
                .dock
                .target()
                .is_some_and(|a| (a - self.track.hull.degrees()).abs() <= CAPTURE)
    }
    pub fn next(&self, p: Shape) -> Option<Track> {
        if self.track.count() == self.dock.limit() || !self.dock.active(p) || self.solved() {
            return None;
        }
        self.track.add(p)
    }
    pub fn step(&mut self, p: Shape) -> bool {
        if let Some(t) = self.next(p) {
            self.track = t;
            return true;
        }
        false
    }
    pub fn remaining(&self) -> Option<usize> {
        self.guide.as_ref()?.distance(self.dock, self.track)
    }
    pub fn suggestion(&self) -> Option<Shape> {
        let table = self.guide.as_ref()?;
        let distance = self.remaining()?.checked_sub(1)?;
        self.track
            .hull
            .shape()
            .neighbours()
            .find(|q| self.next(*q).and_then(|t| table.distance(self.dock, t)) == Some(distance))
    }
}

#[cfg(test)]
mod tests;
