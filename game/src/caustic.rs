//! A binary gravitational lens as an optical delay line.
//! Two clocks are involved. The vessel emits in flight time. The plate
//! receives each flash once per image, in increasing Fermat time.
use inf_physics::{
    caustic::{Exposure, Source},
    jacobi::{Burn, Flight},
};

mod film;
pub use film::{Desk, Ledger, Photograph};

pub const SLOT: &str = "caustic";
/// Choose a lens mass such that 4 GM (1 + z_L) / c^3 is 4 clock seconds.
pub const SECONDS: f64 = 4.;
const EPS: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Five,
    Pair,
    Three,
    Tide,
    Boat,
    Free,
}
impl Task {
    pub const ALL: [Self; 6] = [
        Self::Five,
        Self::Pair,
        Self::Three,
        Self::Tide,
        Self::Boat,
        Self::Free,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Five => "五影",
            Self::Pair => "对时",
            Self::Three => "三闪",
            Self::Tide => "星潮",
            Self::Boat => "同船",
            Self::Free => "自由",
        }
    }
    pub fn start(self) -> Source {
        let (span, x, y) = match self {
            Self::Five => (1, 15, 12),
            Self::Pair => (2, 7, 1),
            Self::Three => (1, -3, 6),
            Self::Tide => (0, 3, 3),
            Self::Boat => (1, 6, 7),
            Self::Free => (2, 8, 1),
        };
        Source::new(span, x, y).unwrap()
    }
    pub fn example(self) -> Option<Source> {
        let (span, x, y) = match self {
            Self::Five => (1, 5, 6),
            Self::Pair => (2, 7, 0),
            Self::Three => (1, -1, 9),
            Self::Tide => (0, 0, 2),
            Self::Boat => (1, 5, 8),
            Self::Free => return None,
        };
        Source::new(span, x, y)
    }
    pub fn vessel(self) -> Option<Burn> {
        if self == Self::Boat {
            Burn::new(86, 1)
        } else {
            None
        }
    }
    /// Exposure ends at the cursor. A long exposure opens at launch.
    pub fn width(self) -> Option<f64> {
        match self {
            Self::Five => None,
            Self::Pair => Some(0.01),
            Self::Tide => Some(0.1),
            Self::Three | Self::Boat | Self::Free => Some(0.12),
        }
    }
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
    pub fn target(self) -> usize {
        match self {
            Self::Five => 5,
            Self::Pair | Self::Tide => 2,
            Self::Three | Self::Boat => 3,
            Self::Free => 0,
        }
    }
    pub fn accepts(self, echo: &Echo, gain: f64) -> bool {
        match self {
            Self::Pair => gain > 0.,
            Self::Three => gain < 0. && echo.arrival + EPS >= 1.8,
            Self::Tide => gain.abs() + EPS >= 5.,
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulse {
    /// Slot in the flight's event log. 6 is launch, 7 an isolated star.
    pub tag: u8,
    pub time: f64,
}
impl Pulse {
    pub fn name(self) -> &'static str {
        match self.tag {
            0 => "进门",
            1 => "近月",
            2 => "右口",
            3 => "左口",
            4 => "回门",
            5 => "驻点",
            6 => "起飞",
            _ => "星闪",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub burn: Option<Burn>,
    pulses: Vec<Pulse>,
}
impl Signal {
    /// Carry just the ignition command from another desk. Reconstruct
    /// the ordered light pulses from the shared restricted three-body solver.
    pub fn new(burn: Option<Burn>) -> Self {
        let mut pulses = Vec::with_capacity(6);
        if let Some(key) = burn {
            for (i, time) in Flight::trace(key).log.times().into_iter().enumerate() {
                if time > 0. {
                    pulses.push(Pulse { tag: i as u8, time })
                }
            }
            pulses.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        if pulses.is_empty() {
            pulses.push(Pulse {
                tag: if burn.is_some() { 6 } else { 7 },
                time: 0.,
            })
        }
        Self { burn, pulses }
    }
    pub fn pulses(&self) -> &[Pulse] {
        &self.pulses
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Echo {
    pub path: usize,
    pub pulse: usize,
    pub arrival: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plate {
    pub sky: Exposure,
    pub signal: Signal,
    echoes: Vec<Echo>,
}

impl Plate {
    pub fn expose(source: Source, signal: Signal) -> Option<Self> {
        let sky = source.expose()?;
        let mut echoes = Vec::with_capacity(sky.images().len() * signal.pulses.len());
        for (pulse, p) in signal.pulses.iter().enumerate() {
            for (path, image) in sky.images().iter().enumerate() {
                echoes.push(Echo {
                    path,
                    pulse,
                    arrival: p.time + SECONDS * image.delay,
                })
            }
        }
        echoes.sort_by(|a, b| a.arrival.total_cmp(&b.arrival));
        Some(Self {
            sky,
            signal,
            echoes,
        })
    }
    pub fn echoes(&self) -> &[Echo] {
        &self.echoes
    }
    pub fn end(&self) -> f64 {
        self.echoes.last().unwrap().arrival
    }
    pub fn next(&self, t: f64) -> f64 {
        self.echoes
            .iter()
            .find(|e| e.arrival > t + EPS)
            .map_or(0., |e| e.arrival)
    }
    pub fn closed(&self, task: Task, t: f64) -> &[Echo] {
        let start = task.width().map_or(0., |w| t - w);
        let i = self.echoes.partition_point(|e| e.arrival + EPS < start);
        let j = self.echoes.partition_point(|e| e.arrival <= t + EPS);
        &self.echoes[i..j]
    }
    /// Count a bright reversed image and a bright upright one separately.
    /// In the boat challenge adjacent emissions are farther apart than
    /// the shutter width. Separate pulses must use different light paths.
    pub fn score(&self, task: Task, t: f64) -> usize {
        let mut mask = 0u32;
        for e in self.closed(task, t) {
            let g = self.sky.images()[e.path].gain;
            if task.accepts(e, g) {
                let bit = match task {
                    Task::Boat => e.pulse,
                    Task::Tide => usize::from(g > 0.),
                    Task::Free => e.path * 6 + e.pulse,
                    _ => e.path,
                };
                mask |= 1 << bit;
            }
        }
        mask.count_ones() as usize
    }
    pub fn qualifies(&self, task: Task, t: f64) -> bool {
        task != Task::Free
            && self.signal.burn == task.vessel()
            && self.score(task, t) == task.target()
    }
    /// A hit first becomes possible at a real arrival. No raster search.
    pub fn solution(&self, task: Task) -> Option<f64> {
        self.echoes
            .iter()
            .map(|e| e.arrival)
            .find(|&t| self.qualifies(task, t))
    }
}
#[cfg(test)]
mod tests;
