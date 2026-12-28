//! One bipolar knock, two clocks, a different shore in each chamber.
//! Only a bounded, quantized clip passes from the emitter to the receiver.
use crate::ripple::{cell, shore};
use inf_physics::membrane::mirror::{MARGIN, Mirror, SAMPLES, Sounding};

pub const SLOT: &str = "undertow";
pub const EARS: [usize; 2] = [cell(6, 16), cell(6, 7)];
pub const NAMES: [&str; 3] = ["镜中人", "两只钟", "消失的海峡"];
pub const GRID: usize = 35;
pub const REQUIRED: f64 = 0.997;
pub mod duet;
use duet::Channel;
pub const fn site(i: usize) -> usize {
    cell(28 + 4 * (i % 5), 4 + 4 * (i / 5))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tuning {
    pub stereo: bool,
    pub shift: i8,
    pub port: u8,
}
impl Tuning {
    pub fn initial(stage: usize) -> Self {
        Self {
            stereo: stage != 0,
            shift: 0,
            port: u8::from(stage == 2),
        }
    }
    fn legal(self, stage: usize) -> bool {
        self.shift.unsigned_abs() as usize <= MARGIN
            && match stage {
                0 => self.port == 0 && self.shift == 0,
                1 => self.port == 0 && self.stereo,
                2 => (1..=3).contains(&self.port) && self.stereo,
                _ => false,
            }
    }
}

pub fn message(stage: usize) -> Option<Sounding> {
    let (source, bias, mouth) = match stage {
        0 => (cell(36, 8), 0, 0),
        1 => (cell(40, 20), 4, 0),
        2 => (cell(32, 12), -5, 3),
        _ => return None,
    };
    Sounding::record(&shore(stage, mouth)?, source, EARS, bias)
}

/// Reconstruct from a sound file alone. The final index is not tested
/// against a stored answer; an ambiguous result does not count as a fix.
pub struct Receiver {
    stage: usize,
    tune: Tuning,
    field: Mirror,
    channel: Channel,
}
impl Receiver {
    pub fn listen(stage: usize, tune: Tuning, sound: &Sounding) -> Option<Self> {
        tune.legal(stage).then_some(())?;
        let sea = shore(stage, tune.port as usize)?;
        Some(Self {
            stage,
            tune,
            field: Mirror::new(sea, EARS, sound, tune.stereo, tune.shift)?,
            channel: Channel::Single,
        })
    }
    pub fn stage(&self) -> usize {
        self.stage
    }
    pub fn tuning(&self) -> Tuning {
        self.tune
    }
    pub fn sea(&self) -> &Mirror {
        &self.field
    }
    pub fn advance(&mut self, n: usize) {
        self.field.advance(n)
    }
    pub fn confidence(&self, i: usize) -> Option<f64> {
        if i >= GRID {
            return None;
        }
        match &self.channel {
            Channel::Remainder(r) => self.field.ready().then(|| r.fit(i))?.map(|f| f.score),
            _ => self.field.similarity(site(i)),
        }
    }
    pub fn candidates(&self) -> usize {
        (0..GRID).filter(|&i| self.matches(i)).count()
    }
    pub fn identified(&self, i: usize) -> bool {
        self.matches(i) && self.candidates() == 1
    }
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Book([Option<(Tuning, usize)>; 3], [Option<Call>; 3]);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Call {
    round: usize,
    first: usize,
    second: usize,
}
impl Book {
    pub fn count(&self) -> usize {
        self.0.iter().flatten().count()
    }
    pub fn next(&self) -> usize {
        self.0.iter().position(Option::is_none).unwrap_or(0)
    }
    pub fn record(&self, stage: usize) -> Option<(Tuning, usize)> {
        self.0.get(stage).copied().flatten()
    }
    pub fn mark(&mut self, stage: usize, t: Tuning, i: usize) -> bool {
        if i >= GRID || !t.stereo || !t.legal(stage) {
            return false;
        }
        let Some(signal) = message(stage) else {
            return false;
        };
        let Some(mut check) = Receiver::listen(stage, t, &signal) else {
            return false;
        };
        check.advance(SAMPLES);
        if !check.identified(i) {
            return false;
        }
        self.0[stage] = Some((t, i));
        true
    }
    /// A bookmark is the most recent solved pair, not a claim that the
    /// player finished every earlier call. Recheck it against the profile's
    /// seed when restoring. No frame buffers or decoded samples travel.
    pub fn bookmarks(&self) -> usize {
        self.1.iter().flatten().count()
    }
    pub fn next_call(&self, stage: usize) -> usize {
        self.1
            .get(stage)
            .copied()
            .flatten()
            .map_or(0, |c| (c.round + 1) % duet::CALLS)
    }
    pub(crate) fn log_call(&mut self, round: usize, scope: &Receiver, second: usize) -> bool {
        let stage = scope.stage();
        if round >= duet::CALLS
            || self.record(stage).map(|m| m.0) != Some(scope.tuning())
            || !scope.identified(second)
        {
            return false;
        }
        let Some(cut) = scope.after() else {
            return false;
        };
        self.1[stage] = Some(Call {
            round,
            first: cut.anchor,
            second,
        });
        true
    }
    pub fn write(&self) -> Vec<u8> {
        let mut out = vec![0; 7];
        out[0] = 1;
        for (j, v) in self.0.iter().enumerate() {
            if let Some((t, i)) = v {
                out[1 + j * 2] = t.port * 17 + (t.shift + 8) as u8;
                out[2 + j * 2] = *i as u8 + 1;
            }
        }
        if self.1.iter().any(Option::is_some) {
            out[0] = 2;
            for call in self.1 {
                if let Some(c) = call {
                    out.extend_from_slice(&(c.round as u16 + 1).to_le_bytes());
                    out.extend([c.first as u8 + 1, c.second as u8 + 1]);
                } else {
                    out.extend([0; 4]);
                }
            }
        }
        out
    }
    pub fn read(bytes: &[u8], seed: u64) -> Option<Self> {
        if !matches!((bytes.first(), bytes.len()), (Some(1), 7) | (Some(2), 19)) {
            return None;
        }
        let mut book = Self::default();
        for (stage, row) in bytes[1..7].chunks_exact(2).enumerate() {
            if row == [0, 0] {
                continue;
            }
            let tune = Tuning {
                stereo: true,
                shift: (row[0] % 17) as i8 - 8,
                port: row[0] / 17,
            };
            if !book.mark(stage, tune, row[1].checked_sub(1)? as usize) {
                return None;
            }
        }
        for (stage, row) in bytes[7..].chunks_exact(4).enumerate() {
            if row == [0; 4] {
                continue;
            }
            let (tune, _) = book.record(stage)?;
            let round = u16::from_le_bytes([row[0], row[1]]).checked_sub(1)? as usize;
            let first = row[2].checked_sub(1)? as usize;
            let second = row[3].checked_sub(1)? as usize;
            let tape = duet::distress(stage, seed, round)?;
            let mut scope = Receiver::listen_both(stage, tune, &tape)?;
            scope.advance(SAMPLES);
            if !scope.suppress(first) {
                return None;
            }
            scope.advance(SAMPLES);
            if !book.log_call(round, &scope, second) {
                return None;
            }
        }
        (book.write() == bytes).then_some(book)
    }
}
#[cfg(test)]
mod tests;
