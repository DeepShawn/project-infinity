//! A dispatch from the narrowest point in a binary. Everything on the
//! chart, including previous answers, comes from retracing a launch.
#[cfg(test)]
use inf_physics::jacobi::DURATION;
use inf_physics::jacobi::{Burn, Flight};

pub const SLOT: &str = "narrows";
const FRACTIONS: f64 = 4096.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mission {
    Gate,
    Flung,
    Return,
    Lagoon,
    Long,
    Free,
}
impl Mission {
    pub const ALL: [Self; 6] = [
        Self::Gate,
        Self::Flung,
        Self::Return,
        Self::Lagoon,
        Self::Long,
        Self::Free,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Gate => "窄门",
            Self::Flung => "借力",
            Self::Return => "返航",
            Self::Lagoon => "静海",
            Self::Long => "远渡",
            Self::Free => "自由",
        }
    }
    pub fn initial(self) -> Burn {
        let (s, h) = match self {
            Self::Gate => (66, 3),
            Self::Flung => (84, 2),
            Self::Return => (86, 2),
            Self::Lagoon => (114, 18),
            Self::Long => (118, 18),
            Self::Free => (82, 70),
        };
        Burn::new(s, h).unwrap()
    }
    pub fn budget(self) -> u8 {
        match self {
            Self::Gate => 74,
            Self::Flung | Self::Return => 94,
            Self::Lagoon => 120,
            Self::Long | Self::Free => 124,
        }
    }
    /// A record is a delivery at the instant of the last crossing.
    /// What happens to the empty vehicle afterwards is still observable.
    pub fn delivery(self, f: &Flight) -> Option<f64> {
        if f.burn.speed() > self.budget() {
            return None;
        }
        let a = f.log;
        match self {
            Self::Gate if a.near > 0. => Some(a.near),
            Self::Flung if a.near > 0. && a.right > a.near => Some(a.right),
            Self::Return if a.near > 0. && a.back > a.near => Some(a.back),
            Self::Lagoon if a.lagoon > 0. => Some(a.lagoon),
            Self::Long if a.lagoon > 0. && a.left > a.lagoon => Some(a.left),
            _ => None,
        }
    }
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

/// Every burn has exactly two bytes. Only the certificates need replay
/// during import. There can be at most five. No cached coordinates travel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ledger {
    mission: Mission,
    burn: Burn,
    pinned: Option<Burn>,
    inertial: bool,
    clock: u16,
    solved: [Option<Burn>; 5],
}

impl Default for Ledger {
    fn default() -> Self {
        let mission = Mission::Gate;
        Self {
            mission,
            burn: mission.initial(),
            pinned: None,
            inertial: false,
            clock: 0,
            solved: [None; 5],
        }
    }
}
impl Ledger {
    pub fn read(b: &[u8]) -> Option<Self> {
        let &[1, m, s, h, frame @ 0..=1, t, u, mask, ref tail @ ..] = b else {
            return None;
        };
        if mask & 0xc0 != 0 || tail.len() != 2 * mask.count_ones() as usize {
            return None;
        }
        let mission = *Mission::ALL.get(m as usize)?;
        let burn = Burn::new(s, h)?;
        let clock = u16::from_le_bytes([t, u]);
        let flight = Flight::trace(burn);
        let time = Self::restore(&flight, clock)?;
        let mut rest = tail.chunks_exact(2);
        let mut solved = [None; 5];
        for (i, item) in solved.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                let q = rest.next()?;
                let hit = Burn::new(q[0], q[1])?;
                Mission::ALL[i].delivery(&Flight::trace(hit))?;
                *item = Some(hit);
            }
        }
        // A file cannot claim to have reached the last section while
        // simultaneously omitting this or a cheaper delivery certificate.
        if mission.delivery(&flight).is_some_and(|goal| time >= goal)
            && solved.get(mission as usize)?.as_ref()?.speed() > burn.speed()
        {
            return None;
        }
        let pinned = if mask & 32 != 0 {
            let x = rest.next()?;
            Some(Burn::new(x[0], x[1])?)
        } else {
            None
        };
        Some(Self {
            mission,
            burn,
            pinned,
            inertial: frame == 1,
            clock,
            solved,
        })
    }
    pub fn write(&self) -> Vec<u8> {
        let [t, u] = self.clock.to_le_bytes();
        let mut a = vec![
            1,
            self.mission as u8,
            self.burn.speed(),
            self.burn.heading(),
            self.inertial as u8,
            t,
            u,
            0,
        ];
        for (i, burn) in self.solved.iter().chain([&self.pinned]).enumerate() {
            if let Some(k) = burn {
                a[7] |= 1 << i;
                a.extend([k.speed(), k.heading()]);
            }
        }
        a
    }
    // Reserve exact tags for the seven different event surfaces. A
    // regular clock interval may never move the probe across a section
    // merely because the player reloaded the game.
    fn moment(f: &Flight, t: f64) -> (u16, f64) {
        if t >= f.duration {
            return (0x8006, f.duration);
        }
        let ticks = (t * FRACTIONS).floor() as u16;
        let mut now = f64::from(ticks) / FRACTIONS;
        let mut clock = ticks;
        for (i, z) in f.log.times().into_iter().enumerate() {
            if z > now && z <= t {
                clock = 0x8000 + i as u16;
                now = z;
            }
        }
        (clock, now)
    }
    fn restore(f: &Flight, key: u16) -> Option<f64> {
        let time = match key {
            0x8006 => f.duration,
            0x8000..=0x8005 => f.log.times()[(key - 0x8000) as usize],
            _ => f64::from(key) / FRACTIONS,
        };
        (Self::moment(f, time).0 == key).then_some(time)
    }
    pub fn count(&self) -> usize {
        self.solved.iter().flatten().count()
    }
    pub fn command(&self) -> Burn {
        self.burn
    }
    pub fn stamp(&self, m: Mission) -> Option<Burn> {
        self.solved.get(m as usize).copied().flatten()
    }
}

pub struct Desk {
    page: Ledger,
    arc: Flight,
    twin: Option<Flight>,
    time: f64,
}
impl Desk {
    pub fn open(page: Ledger) -> Self {
        let arc = Flight::trace(page.burn);
        let twin = page.pinned.map(Flight::trace);
        let time = Ledger::restore(&arc, page.clock).unwrap_or(0.);
        Self {
            page,
            arc,
            twin,
            time,
        }
    }
    pub fn mission(&self) -> Mission {
        self.page.mission
    }
    pub fn page(&self) -> &Ledger {
        &self.page
    }
    pub fn arc(&self) -> &Flight {
        &self.arc
    }
    pub fn twin(&self) -> Option<&Flight> {
        self.twin.as_ref()
    }
    pub fn inertial(&self) -> bool {
        self.page.inertial
    }
    pub fn time(&self) -> f64 {
        self.time
    }
    pub fn flip(&mut self) {
        self.page.inertial = !self.page.inertial
    }
    pub fn pin(&mut self) {
        if self.page.pinned == Some(self.page.burn) {
            self.clear()
        } else {
            self.page.pinned = Some(self.page.burn);
            self.twin = Some(self.arc.clone());
        }
    }
    pub fn clear(&mut self) {
        self.twin = None;
        self.page.pinned = None
    }
    pub fn select(&mut self, m: Mission) {
        self.page.mission = m;
        let burn = self.page.stamp(m).unwrap_or_else(|| m.initial());
        self.set(burn);
        self.seek(0.);
    }
    pub fn set(&mut self, k: Burn) -> bool {
        if k == self.page.burn {
            return false;
        }
        self.page.burn = k;
        self.arc = Flight::trace(k);
        self.seek(0.);
        true
    }
    pub fn recall(&mut self) -> bool {
        if let Some(k) = self.page.stamp(self.mission()) {
            self.set(k);
            self.seek(0.);
            true
        } else {
            false
        }
    }
    pub fn next_mark(&self) -> f64 {
        self.arc
            .log
            .times()
            .into_iter()
            .filter(|&t| t > self.time)
            .fold(
                if self.time >= self.arc.duration {
                    0.
                } else {
                    self.arc.duration
                },
                f64::min,
            )
    }
    pub fn is_delivered(&self) -> bool {
        self.mission()
            .delivery(&self.arc)
            .is_some_and(|t| t <= self.time)
    }
    /// Scrubbing can deliver too. A record is a witnessed crossing,
    /// independent of refresh rate, playback speed or the active axes.
    pub fn seek(&mut self, t: f64) -> bool {
        (self.page.clock, self.time) = Ledger::moment(&self.arc, t.max(0.));
        if self.is_delivered() {
            let i = self.mission() as usize;
            let k = self.page.burn;
            // Retain the least expensive delivered trajectory.
            if self.page.solved[i].is_none_or(|b| k.speed() < b.speed()) {
                self.page.solved[i] = Some(k);
                return true;
            }
        }
        false
    }
}

mod sandbox;
#[cfg(test)]
mod tests;
