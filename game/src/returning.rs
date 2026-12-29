//! One launch is shared by several admissible biographies. Only a
//! complete set of witnessed signals at one fixed setting earns a seal.
use inf_physics::returning::{History, Setting};

pub const SLOT: &str = "returning";
const EVENT: u16 = 0xfff0;
const SCALE: f64 = 1024.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Direct,
    Twin,
    Early,
    Miss,
    North,
    Chord,
    Free,
}
impl Task {
    pub const ALL: [Self; 7] = [
        Self::Direct,
        Self::Twin,
        Self::Early,
        Self::Miss,
        Self::North,
        Self::Chord,
        Self::Free,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Direct => "直门",
            Self::Twin => "双像",
            Self::Early => "先果",
            Self::Miss => "空门",
            Self::North => "北斗",
            Self::Chord => "同刻",
            Self::Free => "自由",
        }
    }
    pub fn start(self) -> Setting {
        let (k, t) = match self {
            Self::Direct => (10, 40),
            Self::Twin => (0, 43),
            Self::Early => (22, 56),
            Self::Miss => (27, 63),
            Self::North => (-28, 63),
            Self::Chord => (18, 49),
            Self::Free => (27, 70),
        };
        Setting::new(k, t).unwrap()
    }
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
    /// Centre and allowed error for each receiver in degrees.
    pub fn targets(self) -> &'static [(i16, i16)] {
        match self {
            Self::Direct => &[(165, 4)],
            Self::Twin => &[(164, 4), (-164, 4)],
            Self::Early => &[(-45, 5)],
            Self::Miss => &[(0, 5), (-49, 6), (-114, 6)],
            Self::North => &[(-151, 4), (90, 5), (70, 5)],
            Self::Chord => &[(162, 5), (-57, 7), (-92, 7)],
            Self::Free => &[],
        }
    }
    pub fn limit(self) -> u8 {
        (1 << self.targets().len()) - 1
    }
    pub fn signal(self, all: &[History], rank: usize) -> Option<usize> {
        let h = *all.get(rank)?;
        let i = self
            .targets()
            .iter()
            .position(|&(angle, tol)| (h.angle() - f64::from(angle)).abs() <= f64::from(tol))?;
        match self {
            Self::Direct if h.event.is_some() || h.trip.is_none() => None,
            Self::Early if h.final_run.stop >= h.trip?.entry => None,
            Self::Chord if i > 0 && interval(all)? >= 0.1 => None,
            _ => Some(i),
        }
    }
    fn possible(self, all: &[History]) -> u8 {
        (0..all.len())
            .filter_map(|i| self.signal(all, i))
            .fold(0, |m, s| m | (1 << s))
    }
    pub fn solves(self, k: Setting) -> bool {
        self != Self::Free && self.possible(&k.histories()) == self.limit()
    }
    /// Search outward only on demand. Distance counts individual taps.
    pub fn closest(self, from: Setting) -> Option<Setting> {
        if self == Self::Free {
            return None;
        }
        for radius in 0i16..=132 {
            for dx in -radius..=radius {
                let dy = radius - dx.abs();
                for offset in [-dy, dy] {
                    let x = i16::from(from.level()) + dx;
                    let y = i16::from(from.ticks()) + offset;
                    if (-42..=42).contains(&x)
                        && (32..=80).contains(&y)
                        && let Some(s) = Setting::new(x as i8, y as u8)
                        && self.solves(s)
                    {
                        return Some(s);
                    }
                    if dy == 0 {
                        break;
                    }
                }
            }
        }
        None
    }
}

/// Time separation of the two scattered arrivals, measured at the rim.
pub fn interval(all: &[History]) -> Option<f64> {
    let mut hits = all.iter().filter(|h| h.event.is_some());
    Some((hits.next()?.final_run.stop - hits.next()?.final_run.stop).abs())
}

fn end(all: &[History]) -> f64 {
    all.iter().map(|h| h.duration()).fold(0., f64::max)
}

// The clock belongs to the whole table. Switching histories preserves it,
// including an exact event on a branch that is no longer selected.
fn key(all: &[History], t: f64) -> u16 {
    if t > 0.
        && let Some(i) = all.iter().flat_map(|h| h.times()).position(|v| v == t)
    {
        return EVENT + i as u16;
    }
    let step = (t * SCALE).floor() as u16;
    if step > 0
        && let Some(i) = all
            .iter()
            .flat_map(|h| h.times())
            .position(|v| v == f64::from(step) / SCALE)
    {
        return EVENT + i as u16;
    }
    step
}
fn moment(all: &[History], clock: u16) -> Option<f64> {
    let t = if clock >= EVENT {
        all.iter()
            .flat_map(|h| h.times())
            .nth((clock - EVENT) as usize)?
    } else {
        f64::from(clock) / SCALE
    };
    (t <= end(all) && key(all, t) == clock).then_some(t)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ledger {
    task: Task,
    setting: Setting,
    rank: u8,
    seen: u8,
    clock: u16,
    seals: [Option<Setting>; 6],
}
impl Default for Ledger {
    fn default() -> Self {
        Self {
            task: Task::Direct,
            setting: Task::Direct.start(),
            rank: 0,
            seen: 0,
            clock: 0,
            seals: [None; 6],
        }
    }
}
impl Ledger {
    pub fn read(b: &[u8]) -> Option<Self> {
        let &[
            1,
            mission,
            height,
            delay,
            rank,
            seen,
            a,
            b,
            mask,
            ref tail @ ..,
        ] = b
        else {
            return None;
        };
        if mask & 0xc0 != 0 || tail.len() != 2 * mask.count_ones() as usize {
            return None;
        }
        let task = *Task::ALL.get(mission as usize)?;
        let setting = Setting::new(height as i8, delay)?;
        let all = setting.histories();
        all.get(rank as usize)?;
        if seen & !task.possible(&all) != 0 {
            return None;
        }
        let clock = u16::from_le_bytes([a, b]);
        moment(&all, clock)?;
        let mut pairs = tail.chunks_exact(2);
        let mut seals = [None; 6];
        for (i, seal) in seals.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                let pair = pairs.next()?;
                let k = Setting::new(pair[0] as i8, pair[1])?;
                if !Task::ALL[i].solves(k) {
                    return None;
                }
                *seal = Some(k);
            }
        }
        if seen != 0 && seen == task.limit() && seals[mission as usize] != Some(setting) {
            return None;
        }
        Some(Self {
            task,
            setting,
            rank,
            seen,
            clock,
            seals,
        })
    }
    pub fn write(&self) -> Vec<u8> {
        let [a, b] = self.clock.to_le_bytes();
        let mut data = vec![
            1,
            self.task as u8,
            self.setting.level() as u8,
            self.setting.ticks(),
            self.rank,
            self.seen,
            a,
            b,
            0,
        ];
        for (i, seal) in self.seals.iter().enumerate() {
            if let Some(s) = seal {
                data[8] |= 1 << i;
                data.extend([s.level() as u8, s.ticks()]);
            }
        }
        data
    }
    pub fn seal(&self, task: Task) -> Option<Setting> {
        self.seals.get(task as usize).copied().flatten()
    }
    pub fn count(&self) -> usize {
        self.seals.iter().flatten().count()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Wait,
    Miss,
    Repeat,
    Hit,
    Seal,
}

pub struct Desk {
    page: Ledger,
    all: Vec<History>,
    time: f64,
}
impl Desk {
    pub fn open(page: Ledger) -> Self {
        let all = page.setting.histories();
        let time = moment(&all, page.clock).unwrap();
        Self { page, all, time }
    }
    pub fn page(&self) -> &Ledger {
        &self.page
    }
    pub fn task(&self) -> Task {
        self.page.task
    }
    pub fn setting(&self) -> Setting {
        self.page.setting
    }
    pub fn time(&self) -> f64 {
        self.time
    }
    pub fn all(&self) -> &[History] {
        &self.all
    }
    pub fn rank(&self) -> usize {
        self.page.rank as usize
    }
    pub fn selected(&self) -> History {
        self.all[self.rank()]
    }
    pub fn horizon(&self) -> f64 {
        end(&self.all)
    }
    pub fn done(&self) -> bool {
        self.page.seen != 0 && self.page.seen == self.task().limit()
    }
    pub fn seen(&self) -> u8 {
        self.page.seen
    }
    pub fn target(&self) -> Option<usize> {
        self.task().signal(self.all(), self.rank())
    }
    pub fn choose(&mut self, rank: usize) -> bool {
        if rank == self.rank() || rank >= self.all.len() {
            return false;
        }
        self.page.rank = rank as u8;
        true
    }
    pub fn seek(&mut self, t: f64) {
        if !t.is_finite() {
            return;
        }
        self.time = t.clamp(0., self.horizon());
        self.page.clock = key(&self.all, self.time);
    }
    pub fn shift(&mut self, k: Setting) -> bool {
        if k == self.setting() {
            return false;
        }
        self.page.setting = k;
        self.page.seen = 0;
        self.all = k.histories();
        self.page.rank = self.page.rank.min(self.all.len() as u8 - 1);
        self.seek(0.);
        true
    }
    pub fn select(&mut self, task: Task) {
        self.page.task = task;
        self.shift(task.start());
        self.page.seen = 0;
        self.page.rank = 0;
        self.seek(0.);
    }
    pub fn recall(&mut self) -> bool {
        let Some(k) = self.page.seal(self.task()) else {
            return false;
        };
        self.shift(k);
        self.page.rank = 0;
        self.page.seen = self.task().limit();
        self.seek(0.);
        true
    }
    pub fn record(&mut self) -> Mark {
        if self.time < self.selected().duration() {
            return Mark::Wait;
        }
        let Some(target) = self.target() else {
            return Mark::Miss;
        };
        let bit = 1 << target;
        if self.page.seen & bit != 0 {
            return Mark::Repeat;
        }
        self.page.seen |= bit;
        if self.done() {
            self.page.seals[self.task() as usize] = Some(self.setting());
            Mark::Seal
        } else {
            Mark::Hit
        }
    }
}

#[cfg(test)]
mod tests;
