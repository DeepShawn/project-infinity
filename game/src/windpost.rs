//! Send a drawing into a street as a gas. The journey back contains no
//! replay data: each tick really undoes one permutation of velocity slots.
pub mod airmail;
pub mod walk;
use crate::{fix::Pair, foldway::Crossings};
use inf_core::V3;
use inf_life::town::Town;
use inf_physics::ink::{Gas, MARKS, PAGE, Passing, ROWS, WIDTH};

#[cfg(test)]
mod tests;

/// Each leg uses this many steps. Reversing also reverses the collision clock.
pub const TURN: u32 = 120;
pub const PITCH: f64 = 2.5;

pub struct Street {
    site: usize,
    pub name: String,
    pub year: u32,
    pub homes: usize,
    pub solid: Vec<bool>,
    route: usize,
}

impl Street {
    pub fn pair(p: &Pair, c: &Crossings) -> [Self; 2] {
        std::array::from_fn(|i| {
            let t = &c.cities[i];
            Self {
                site: p.site,
                name: p.names[i].clone(),
                year: p.cities[i].decade as u32 * 10,
                homes: t.homes,
                solid: raster(t),
                // Neither a centred gate nor a fixed answer. Whichever
                // letter the player receives, looking here cannot spoil it.
                route: (t.seed % (MARKS as u64 - 1)) as usize + 1,
            }
        })
    }
}

fn raster(t: &Town) -> Vec<bool> {
    let mut field = vec![false; PAGE];
    for p in &t.plots {
        let half = p.bounds();
        let axes = [p.turn.rot(V3::X), p.turn.rot(V3::Z)];
        let height = PITCH * inf_core::m::sqrt(0.75);
        let radius = half.x + half.z;
        // Sample the horizontal footprint in the same coordinates as
        // street collision. The top and bottom two rows form clear quays.
        for y in 2..ROWS - 2 {
            let dz = (y as f64 + 0.5 - ROWS as f64 / 2.) * height - p.at.z;
            if dz.abs() > radius {
                continue;
            }
            for x in 0..WIDTH {
                let dx =
                    (x as f64 + 0.25 + (y & 1) as f64 * 0.5 - WIDTH as f64 / 2.) * PITCH - p.at.x;
                if dx.abs() > radius {
                    continue;
                }
                let on = |a: V3| (a.x * dx + a.z * dz).abs();
                if on(axes[0]) <= half.x && on(axes[1]) <= half.z {
                    field[x + WIDTH * y] = true;
                }
            }
        }
    }
    field
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Draw,
    Outward,
    Lock,
    Return,
    Result,
    Retry,
}

pub struct Wind {
    pair: [Street; 2],
    side: usize,
    stage: Phase,
    drawing: Vec<u8>,
    second: Vec<u8>,
    blue: u32,
    add: bool,
    mass: u32,
    gate: usize,
    gas: Gas,
    receipts: Passing,
    trials: u32,
}
impl Wind {
    pub fn new(pair: [Street; 2]) -> Self {
        let drawing = vec![0; PAGE];
        let gas = Gas::new(&drawing, &pair[0].solid).expect("city raster");
        let mut me = Self {
            pair,
            side: 0,
            stage: Phase::Draw,
            drawing,
            second: vec![0; PAGE],
            blue: 0,
            add: false,
            mass: 0,
            gate: 0,
            gas,
            receipts: Passing::default(),
            trials: 0,
        };
        me.signature();
        me
    }
    pub fn street(&self) -> &Street {
        &self.pair[self.side]
    }
    pub fn side(&self) -> usize {
        self.side
    }
    pub fn phase(&self) -> Phase {
        self.stage
    }
    pub fn time(&self) -> u32 {
        self.gas.time()
    }
    pub fn gate(&self) -> usize {
        self.gate
    }
    pub fn read(&self) -> Passing {
        self.receipts
    }
    pub fn mass(&self) -> u32 {
        self.mass
    }
    pub fn trials(&self) -> u32 {
        self.trials
    }
    pub fn slots(&self) -> &[u8] {
        if self.stage == Phase::Draw {
            &self.drawing
        } else {
            self.gas.cells()
        }
    }
    pub fn recovered(&self) -> u32 {
        if self.stage == Phase::Draw {
            self.mass
        } else if self.blue > 0 {
            self.gas
                .returned(&self.drawing, &self.second)
                .expect("two valid layers")
        } else {
            self.gas.overlap(&self.drawing).expect("legal drawing")
        }
    }
    pub fn solved(&self) -> bool {
        self.stage == Phase::Result && self.mass != 0 && self.recovered() == self.mass
    }
    pub fn other(&mut self) -> bool {
        if self.stage != Phase::Draw {
            return false;
        }
        self.side ^= 1;
        true
    }
    pub fn reset(&mut self) {
        self.stage = Phase::Draw;
        self.gate = 0;
        self.receipts = Passing::default();
        self.trials = 0;
        self.gas = if self.blue == 0 {
            Gas::new(&self.drawing, &self.street().solid)
        } else {
            Gas::tinted(&self.drawing, &self.second, &self.street().solid)
        }
        .expect("prepared city")
    }
    pub fn clear(&mut self) {
        if self.add {
            self.reset_blue();
            return;
        }
        self.second.fill(0);
        self.blue = 0;
        self.drawing.fill(0);
        self.mass = 0;
        self.reset()
    }
    pub fn signature(&mut self) {
        self.clear();
        let path = [
            [7, 22],
            [8, 17],
            [11, 14],
            [15, 13],
            [20, 17],
            [27, 25],
            [32, 30],
            [36, 30],
            [40, 26],
            [41, 22],
            [40, 17],
            [36, 13],
            [32, 13],
            [27, 17],
            [20, 25],
            [15, 30],
            [11, 29],
            [8, 26],
            [7, 22],
        ];
        for q in path.windows(2) {
            self.stroke(q[0], q[1]);
        }
    }
    pub fn stroke(&mut self, start: [usize; 2], end: [usize; 2]) -> bool {
        if self.stage != Phase::Draw || [start, end].iter().any(|&[x, y]| x >= WIDTH || y >= ROWS) {
            return false;
        }
        let dx = end[0].abs_diff(start[0]);
        let dy = end[1].abs_diff(start[1]);
        let n = dx.max(dy).max(1);
        for k in 0..=n {
            let [x, y] = [0, 1].map(|j| (start[j] * (n - k) + end[j] * k + n / 2) / n);
            for r in y.saturating_sub(1)..=(y + 1).min(ROWS - 1) {
                for c in x.saturating_sub(1)..=(x + 1).min(WIDTH - 1) {
                    self.dot(c + r * WIDTH, self.add);
                }
            }
        }
        true
    }
    pub fn send(&mut self) -> bool {
        if self.stage != Phase::Draw || !self.ready() {
            return false;
        }
        self.reset();
        self.stage = Phase::Outward;
        true
    }
    pub fn set(&mut self, n: usize) -> bool {
        if self.stage != Phase::Lock || n >= MARKS {
            return false;
        }
        self.gate = n;
        true
    }
    /// Given a track on the south side, rotate its readout back by the
    /// user's proposal. The counters come from the crossing events only.
    pub fn aligned(&self) -> [u32; MARKS] {
        std::array::from_fn(|i| self.receipts.street[(i + self.gate) % MARKS])
    }
    pub fn invert(&mut self) -> bool {
        if self.stage != Phase::Lock {
            return false;
        }
        self.trials = self.trials.saturating_add(1);
        self.stage = Phase::Return;
        true
    }
    /// Undo an unsuccessful return by sending its actual scrambled state
    /// back through the same wrong opening. No saved turnaround image.
    pub fn retry(&mut self) -> bool {
        if self.stage != Phase::Result || self.solved() {
            return false;
        }
        self.stage = Phase::Retry;
        true
    }
    pub fn tick(&mut self) -> bool {
        match self.stage {
            Phase::Outward => {
                let p = self.gas.advance(self.street().route).expect("valid seam");
                for k in 0..MARKS {
                    self.receipts.paper[k] += p.paper[k];
                    self.receipts.street[k] += p.street[k];
                }
            }
            Phase::Retry => {
                self.gas.advance(self.gate).expect("valid seam");
            }
            Phase::Return => {
                let ok = self.gas.back(self.gate);
                assert!(ok);
                if self.time() == 0 {
                    self.stage = Phase::Result
                }
                return true;
            }
            _ => return false,
        }
        if self.time() == TURN {
            self.stage = Phase::Lock
        }
        true
    }
}
