//! A player can revisit a solved sky and run a different experiment.
//! Keep a witness for the solved observation while editing another one.
use super::{
    Bend, Evidence, Flight, Guess, Instrument, Measurement, Plate, Scale, Stage, Verdict, World,
    sandbox,
};

/// The first voyage deliberately includes one sky for which two of the
/// three stars cannot separate mirror universes. Later ones are seeded.
/// The target is used only to expose plates. No comparison sees this key.
fn photograph(seed: u64, stage: Stage, lens: Instrument) -> Option<Evidence> {
    let hidden = if seed == 0 {
        match stage {
            Stage::Plane => Guess {
                x: -2,
                z: 2,
                mass: 2,
                side: 0,
            },
            Stage::Spectrum => Guess {
                x: 3,
                z: -2,
                mass: 3,
                side: -1,
            },
            Stage::Fourth => Guess {
                x: -2,
                z: 4,
                mass: 2,
                side: -1,
            },
        }
    } else {
        let key = inf_core::hash::seed(seed, 0x6461726b0000 + stage as u64);
        let size = if stage == Stage::Plane { 81 } else { 405 };
        let mut cell = key % size;
        // A new field should never arrive solved, or only need a sign.
        if cell == if stage == Stage::Plane { 40 } else { 202 } {
            cell += if key >> 63 == 0 { 1 } else { 9 }
        }
        Guess {
            x: (cell % 9) as i8 - 4,
            z: (cell / 9 % 9) as i8 - 4,
            mass: if stage == Stage::Plane {
                2
            } else {
                (cell / 81) as u8
            },
            side: if stage == Stage::Plane {
                0
            } else if (key >> 32) & 1 == 1 {
                1
            } else {
                -1
            },
        }
    };
    Evidence::record(stage, hidden, lens)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    West,
    East,
    Down,
    Up,
    Lighter,
    Heavier,
}

impl Step {
    pub const ALL: [Self; 6] = [
        Self::West,
        Self::East,
        Self::Down,
        Self::Up,
        Self::Lighter,
        Self::Heavier,
    ];
    pub fn apply(self, k: Guess, stage: Stage) -> Option<Guess> {
        if !k.valid(stage) {
            return None;
        }
        let mut n = k;
        match self {
            Self::West => n.x -= 1,
            Self::East => n.x += 1,
            Self::Down => n.z -= 1,
            Self::Up => n.z += 1,
            Self::Lighter => n.mass = n.mass.checked_sub(1)?,
            Self::Heavier => n.mass += 1,
        }
        n.valid(stage).then_some(n)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attempt {
    pub guess: Guess,
    pub instrument: Instrument,
}

impl Attempt {
    fn start(stage: Stage) -> Self {
        Self {
            guess: stage.initial(),
            instrument: Instrument::Camera,
        }
    }
    fn test(self, seed: u64, stage: Stage) -> Option<Verdict> {
        Some(
            photograph(seed, stage, self.instrument)?
                .measure(self.guess)?
                .verdict(),
        )
    }
    fn encode(self) -> [u8; 5] {
        let g = self.guess;
        let op = match self.instrument {
            Instrument::Camera => 0,
            Instrument::Spectrograph => 1,
            Instrument::PushY(i) => i + 2,
            Instrument::PushW(i) => i + 5,
        };
        [
            (g.x + 4) as u8,
            (g.z + 4) as u8,
            g.mass,
            (g.side + 1) as u8,
            op,
        ]
    }
    fn decode(stage: Stage, bytes: &[u8]) -> Option<Self> {
        let &[x @ 0..=8, z @ 0..=8, mass, side @ 0..=2, sensor] = bytes else {
            return None;
        };
        let guess = Guess {
            x: x as i8 - 4,
            z: z as i8 - 4,
            mass,
            side: side as i8 - 1,
        };
        let instrument = match sensor {
            0 => Instrument::Camera,
            1 => Instrument::Spectrograph,
            2..=4 => Instrument::PushY(sensor - 2),
            5..=7 => Instrument::PushW(sensor - 5),
            _ => return None,
        };
        (guess.valid(stage) && instrument.valid(stage)).then_some(Self { guess, instrument })
    }
}

pub const SLOT: &str = "dark-star";
/// One observation per stage and the most recent successful one. Scores,
/// guessed positions of the invisible mass and mutable pixels are never
/// trusted on import. Restore a win only by reproducing both histories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Log {
    seed: u64,
    stage: Stage,
    shots: [Attempt; 3],
    receipts: [Option<Attempt>; 3],
    aim: u8,
    epoch: u8,
}
impl Log {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            stage: Stage::Plane,
            shots: Stage::ALL.map(Attempt::start),
            receipts: [None; 3],
            aim: 0,
            epoch: 5,
        }
    }
    pub fn seed(&self) -> u64 {
        self.seed
    }
    pub fn active(&self) -> Stage {
        self.stage
    }
    pub fn receipt(&self, stage: Stage) -> Option<Attempt> {
        self.receipts[stage as usize]
    }
    pub fn count(&self) -> usize {
        self.receipts.iter().flatten().count()
    }
    pub fn shot(&self) -> Attempt {
        self.shots[self.stage as usize]
    }
    pub fn aim(&self) -> u8 {
        self.aim
    }
    pub fn epoch(&self) -> u8 {
        self.epoch
    }
    pub fn write(&self) -> Vec<u8> {
        let mut data = vec![1, self.stage as u8, self.aim, self.epoch];
        data.extend_from_slice(&self.seed.to_le_bytes());
        for a in self.shots {
            data.extend_from_slice(&a.encode())
        }
        for a in self.receipts {
            data.extend_from_slice(&a.map_or([255; 5], Attempt::encode))
        }
        data
    }
    pub fn read(data: &[u8]) -> Option<Self> {
        if data.len() != 42 || data[0] != 1 || data[2] > 2 || data[3] > 5 {
            return None;
        }
        let mut log = Self::new(u64::from_le_bytes(data[4..12].try_into().ok()?));
        log.stage = *Stage::ALL.get(usize::from(data[1]))?;
        log.aim = data[2];
        log.epoch = data[3];
        for (i, stage) in Stage::ALL.iter().copied().enumerate() {
            let offset = 12 + i * 5;
            log.shots[i] = Attempt::decode(stage, &data[offset..offset + 5])?;
            if let Instrument::PushY(i) | Instrument::PushW(i) = log.shots[i].instrument
                && i != log.aim
            {
                return None;
            }
            let cert = &data[offset + 15..offset + 20];
            if cert != [255; 5] {
                let shot = Attempt::decode(stage, cert)?;
                if shot.test(log.seed, stage)? != Verdict::Resolved {
                    return None;
                }
                log.receipts[i] = Some(shot)
            }
        }
        Some(log)
    }
}

/// Interactive state. Moving the model recomputes its orbits, never the
/// observed sky. Only changing the intervention can expose a new plate.
pub struct Balance {
    log: Log,
    evidence: Evidence,
    model: Measurement,
    scale: Scale,
    target: Bend,
    miss: u16,
}

impl Balance {
    pub fn open(log: Log) -> Self {
        let attempt = log.shot();
        let evidence = photograph(log.seed, log.stage, attempt.instrument).expect("validated lens");
        let model = evidence
            .measure(attempt.guess)
            .expect("validated hypothesis");
        let scale = Scale::new(log.stage);
        let target = scale.bend(&evidence.before);
        let miss = target.distance(&scale.bend(&model.old.plate));
        let mut balance = Self {
            log,
            evidence,
            model,
            scale,
            target,
            miss,
        };
        balance.seal();
        balance
    }
    pub fn log(&self) -> &Log {
        &self.log
    }
    pub fn evidence(&self) -> &Evidence {
        &self.evidence
    }
    pub fn model(&self) -> &Measurement {
        &self.model
    }
    pub fn scale(&self) -> &Scale {
        &self.scale
    }
    pub fn miss(&self) -> u16 {
        self.miss
    }
    pub fn stage(&self) -> Stage {
        self.log.stage
    }
    pub fn guess(&self) -> Guess {
        self.log.shot().guess
    }
    pub fn verdict(&self) -> Verdict {
        self.model.verdict()
    }
    fn seal(&mut self) {
        if self.verdict() == Verdict::Resolved {
            self.log.receipts[self.stage() as usize] = Some(self.log.shot())
        }
    }
    pub fn visit(&mut self, stage: Stage) -> bool {
        if self.stage() == stage {
            return false;
        }
        self.log.stage = stage;
        self.log.epoch = 5;
        *self = Self::open(self.log.clone());
        true
    }
    pub fn aim(&mut self, star: u8) -> bool {
        if star >= 3 || star == self.log.aim {
            return false;
        }
        if self.stage() != Stage::Fourth {
            return false;
        }
        // Select a new target without silently launching a fresh pulse.
        self.expose(Instrument::Camera);
        self.log.aim = star;
        true
    }
    pub fn epoch(&mut self, epoch: u8) -> bool {
        if epoch >= 6 || epoch == self.log.epoch {
            return false;
        }
        self.log.epoch = epoch;
        true
    }
    pub fn try_guess(&mut self, k: Guess) -> bool {
        if self.guess() == k {
            return false;
        }
        let Some(model) = self.evidence.measure(k) else {
            return false;
        };
        self.model = model;
        self.log.shots[self.stage() as usize].guess = k;
        self.miss = self
            .target
            .distance(&self.scale.bend(&self.model.old.plate));
        self.seal();
        true
    }
    pub fn step(&mut self, direction: Step) -> bool {
        direction
            .apply(self.guess(), self.stage())
            .is_some_and(|next| self.try_guess(next))
    }
    pub fn expose(&mut self, lens: Instrument) -> bool {
        if lens == self.evidence.instrument {
            return false;
        }
        let Some(evidence) = photograph(self.log.seed, self.stage(), lens) else {
            return false;
        };
        if let Instrument::PushY(i) | Instrument::PushW(i) = lens {
            self.log.aim = i
        }
        self.log.shots[self.stage() as usize].instrument = lens;
        self.model = evidence.measure(self.guess()).expect("valid guess");
        self.evidence = evidence;
        self.seal();
        true
    }
    /// A local measurement, on demand. No access to the source parameters.
    pub fn hint(&self) -> Option<(Step, u16)> {
        if self.model.passive.energy == 0 {
            return None;
        }
        Step::ALL
            .into_iter()
            .filter_map(|step| {
                let candidate = step.apply(self.guess(), self.stage())?;
                let model = Flight::trace(self.stage(), candidate, Instrument::Camera)?;
                let value = self.target.distance(&self.scale.bend(&model.plate));
                (value < self.miss).then_some((step, value))
            })
            .min_by_key(|&(_, cost)| cost)
    }
    pub fn recall(&mut self) -> bool {
        let Some(stamp) = self.log.receipt(self.stage()) else {
            return false;
        };
        if self.log.shot() == stamp {
            return false;
        }
        if let Instrument::PushY(i) | Instrument::PushW(i) = stamp.instrument {
            self.log.aim = i
        }
        self.log.shots[self.stage() as usize] = stamp;
        *self = Self::open(self.log.clone());
        true
    }
    pub fn universe(&self, tier: usize) -> Option<World> {
        if self.verdict() != Verdict::Resolved {
            return None;
        }
        sandbox(self.stage(), self.guess(), self.evidence.instrument, tier)
    }
    /// The most useful single reading at one selected epoch. Compare the
    /// unmodified arcs first, then exhibit how to tell the mirrors apart.
    pub fn detail(&self, epoch: usize) -> Option<Detail> {
        let tracks = self.verdict() == Verdict::Track || self.stage() == Stage::Plane;
        let (observed, computed, opposite) = if tracks {
            (
                &self.evidence.before,
                &self.model.old.plate,
                &self.model.old.plate,
            )
        } else {
            (
                &self.evidence.after,
                &self.model.trial.plate,
                &self.model.mirror,
            )
        };
        let mut best = None;
        for star in 0..3 {
            let read = |plate: &Plate| {
                let r = plate[epoch][star];
                [r.xy[0], r.xy[1], r.redshift]
            };
            if epoch >= observed.len() {
                return None;
            }
            let seen = read(observed);
            let predicted = read(computed);
            let mirror = read(opposite);
            for axis in 0..if !tracks && self.evidence.instrument == Instrument::Spectrograph {
                3
            } else {
                2
            } {
                let value = Detail {
                    epoch,
                    star,
                    axis,
                    seen: seen[axis],
                    predicted: predicted[axis],
                    mirror: mirror[axis],
                };
                if best
                    .as_ref()
                    .is_none_or(|b: &Detail| value.strength() > b.strength())
                {
                    best = Some(value)
                }
            }
        }
        best
    }
    pub fn strongest(&self) -> Detail {
        (0..6)
            .filter_map(|epoch| self.detail(epoch))
            .max_by_key(Detail::strength)
            .expect("six exposures")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Detail {
    pub epoch: usize,
    pub star: usize,
    pub axis: usize,
    pub seen: i16,
    pub predicted: i16,
    pub mirror: i16,
}
impl Detail {
    pub fn strength(&self) -> u16 {
        self.seen
            .abs_diff(self.predicted)
            .max(self.mirror.abs_diff(self.predicted))
    }
}
