//! Three legs, one clock. Forecasts and passage both use the same sounding
//! and clearance test. A forecast alone cannot advance the expedition.
use super::*;
use inf_core::save::{Kind, Save};

pub(crate) const SLOT: &str = "crossings";
const RECORD: &[u8; 4] = b"TIDE";
const VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leg {
    Walk,
    Slip,
    Return,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hazard {
    Flood,
    Ground,
    Arch,
    Dark,
    Sun,
}

impl Leg {
    pub const ALL: [Self; 3] = [Self::Walk, Self::Slip, Self::Return];
    pub fn steps(self) -> u16 {
        if self == Self::Return { 120 } else { 60 }
    }
    pub fn minutes(self) -> u16 {
        self.steps() / STEPS
    }
    pub fn index(self, k: u16) -> usize {
        let d = usize::from(k.min(self.steps()));
        match self {
            Self::Walk => d,
            Self::Slip => LENS + d,
            Self::Return => PIER - d,
        }
    }
    pub fn normal(self, coast: &Coast, k: u16) -> V3 {
        let i = self.index(k);
        if self == Self::Return {
            coast.outer[i]
        } else {
            coast.normals[i]
        }
    }
    fn obstacle(self, point: Sounding) -> Option<Hazard> {
        match self {
            Self::Walk if point.depth() > 0. => Some(Hazard::Flood),
            Self::Walk => None,
            _ if point.depth() < DRAUGHT => Some(Hazard::Ground),
            Self::Slip if point.index.abs_diff(ARCH) <= 1 && point.water + HEIGHT > BRIDGE => {
                Some(Hazard::Arch)
            }
            Self::Return if point.index == 0 && point.light < 0. => Some(Hazard::Dark),
            Self::Return if point.index == 0 && point.light > END_SUN => Some(Hazard::Sun),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trip {
    pub leg: Leg,
    pub depart: u16,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    pub step: u16,
    pub point: Sounding,
    pub obstacle: Option<Hazard>,
}

impl Trip {
    pub fn arrival(self) -> u16 {
        self.depart.saturating_add(self.leg.minutes())
    }
    pub fn point(self, coast: &Coast, k: u16) -> Sounding {
        let tick = self
            .depart
            .saturating_mul(STEPS)
            .saturating_add(k.min(self.leg.steps()));
        coast.on_route(tick, self.leg.index(k), self.leg == Leg::Return)
    }
    pub fn check(self, coast: &Coast, k: u16) -> Check {
        let point = self.point(coast, k);
        Check {
            step: k,
            point,
            obstacle: self.leg.obstacle(point),
        }
    }
    pub fn forecast(self, coast: &Coast) -> Check {
        for step in 0..self.leg.steps() {
            let check = self.check(coast, step);
            if check.obstacle.is_some() {
                return check;
            }
        }
        self.check(coast, self.leg.steps())
    }
}

/// A short itinerary. Only completed crossings are retained, and are
/// remeasured on loading. Neither a checkpoint nor a share can set a win.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Log {
    starts: [u16; 3],
}
impl Log {
    pub fn pack(self) -> Vec<u8> {
        let mut save = Save::new(Kind::Profile);
        let [a, b, c] = self.starts;
        save.put(RECORD, &[VERSION, a, b, c]);
        save.encode()
    }
    pub fn unpack(coast: &Coast, bytes: &[u8]) -> Option<Self> {
        let s = Save::bounded(bytes, &[], 64).ok()?;
        let [VERSION, a, b, c] = s.get::<[u16; 4]>(RECORD).ok()?? else {
            return None;
        };
        let log = Self::restore(coast, [a, b, c])?;
        (log.pack() == bytes).then_some(log)
    }
    pub fn next(self) -> Option<Leg> {
        Leg::ALL.get(self.count()).copied()
    }
    pub fn count(self) -> usize {
        self.starts.iter().take_while(|&&t| t != 0).count()
    }
    pub fn get(self, index: usize) -> Option<Trip> {
        let depart = *self.starts.get(index)?;
        (depart != 0).then(|| Trip {
            leg: Leg::ALL[index],
            depart,
        })
    }
    pub fn earliest(self) -> u16 {
        self.count()
            .checked_sub(1)
            .and_then(|i| self.get(i))
            .map_or(FIRST, Trip::arrival)
    }
    pub fn trip(self, depart: u16) -> Option<Trip> {
        let leg = self.next()?;
        (self.earliest()..=LAST - leg.minutes())
            .contains(&depart)
            .then_some(Trip { leg, depart })
    }
    pub fn undo(&mut self) -> Option<Trip> {
        let i = self.count().checked_sub(1)?;
        let old = self.get(i)?;
        self.starts[i] = 0;
        Some(old)
    }
    pub fn starts(self) -> [u16; 3] {
        self.starts
    }
    pub fn restore(coast: &Coast, starts: [u16; 3]) -> Option<Self> {
        let mut log = Self::default();
        for depart in starts.into_iter().take_while(|&d| d != 0) {
            let trip = log.trip(depart)?;
            if trip.forecast(coast).obstacle.is_some() {
                return None;
            }
            log.starts[trip.leg as usize] = depart;
        }
        (log.starts == starts).then_some(log)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    previous: Log,
    trip: Trip,
    step: u16,
    end: Option<Check>,
}
impl Crossing {
    pub fn launch(log: Log, depart: u16) -> Option<Self> {
        Some(Self {
            previous: log,
            trip: log.trip(depart)?,
            step: 0,
            end: None,
        })
    }
    pub fn next_step(self) -> u16 {
        self.step
    }
    pub fn trip(self) -> Trip {
        self.trip
    }
    /// Truncate unfinished motion. Completed legs belong to the log and
    /// can only be undone by taking that exact entry out of it.
    pub fn rewind(&mut self, steps: u16) {
        if self.end.is_none_or(|check| check.obstacle.is_some()) {
            self.step = self.step.saturating_sub(steps);
            self.end = None;
        }
    }
    /// Never skip an intermediate shoal, even if rendering is late.
    pub fn advance(&mut self, coast: &Coast, log: &mut Log, steps: u16) -> Option<Check> {
        if self.end.is_some() {
            return self.end;
        }
        for _ in 0..steps {
            let check = self.trip.check(coast, self.step);
            if check.obstacle.is_some() || self.step == self.trip.leg.steps() {
                if check.obstacle.is_none() && *log == self.previous {
                    log.starts[self.trip.leg as usize] = self.trip.depart;
                }
                self.end = Some(check);
                return self.end;
            }
            self.step += 1;
        }
        None
    }
}
