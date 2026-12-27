//! The chime is driven by fixed room ticks. Each sheet carries its own elapsed
//! time, so grafting a future room onto an earlier moment preserves its phase.
use crate::{
    chamber::{Sheet, Trail},
    level::{Level, power},
};

pub const REST: u8 = u8::MAX;
const MAX_VOICES: usize = 4;
const LIMIT: u64 = 1 << 52;

/// Periods and the receiving aperture, in beats. The first N signals come
/// from N real switches. Signal N is the aperture itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Score {
    pub periods: Vec<u8>,
    pub ticks: u8,
    pub measure: u8,
    pub target: u8,
}

/// The first word is the elapsed tick count plus one, zero if idle. Each
/// remaining voice stores one plus the beat of its last strike. This fixed
/// 64-byte record follows optical delay lines, only in opt-in chambers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock(Trail);

impl Score {
    pub fn parse(l: &Level) -> Option<Self> {
        if l.powers & power::CHIME == 0 {
            return Some(Self::default());
        }
        if l.powers & power::SURVEY != 0
            || l.script.len() > 256
            || !(2..=MAX_VOICES).contains(&l.levers.len())
        {
            return None;
        }
        let mut lines = l
            .script
            .lines()
            .filter(|q| !q.trim().is_empty())
            .map(str::trim);
        if lines.next()? != "合唱 1" {
            return None;
        }
        let mut strip = lines.next()?.split_whitespace();
        let mut byte = || strip.next()?.parse::<u8>().ok();
        let (ticks, measure, target) = (byte()?, byte()?, byte()?);
        if !(8..=24).contains(&ticks)
            || !(4..=60).contains(&measure)
            || target >= measure
            || strip.next().is_some()
        {
            return None;
        }
        let periods = lines
            .next()?
            .split_whitespace()
            .map(str::parse::<u8>)
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        if periods.len() != l.levers.len()
            || lines.next().is_some()
            || periods
                .iter()
                .any(|p| !(2..=12).contains(p) || !measure.is_multiple_of(*p))
        {
            return None;
        }
        // No other device can counterfeit an echo or bypass the receiver.
        if l.levers
            .iter()
            .enumerate()
            .any(|(i, q)| q.once || q.lock.is_some() || q.signal as usize != i)
            || l.plates
                .iter()
                .map(|q| q.signal)
                .chain(l.sensors.iter().map(|q| q.signal))
                .chain(l.pulses.iter().map(|q| q.signal))
                .any(|x| x as usize <= periods.len())
        {
            return None;
        }
        Some(Self {
            periods,
            ticks,
            measure,
            target,
        })
    }
    pub fn active(&self) -> bool {
        !self.periods.is_empty()
    }
    pub fn accepts(&self, key: u8) -> bool {
        self.active() && (key == REST || (key as usize) < self.periods.len())
    }
    pub fn all(&self) -> u64 {
        (2u64 << self.periods.len()) - 1
    }
    pub fn clock(&self, sheet: &Sheet) -> Option<Clock> {
        if !self.active() {
            return None;
        }
        Some(Clock(*sheet.trails.last()?))
    }
    pub(crate) fn sane(&self, sheet: &Sheet, lasers: usize) -> bool {
        if sheet.trails.len() != lasers + usize::from(self.active()) {
            return false;
        }
        let Some(c) = self.clock(sheet) else {
            return true;
        };
        let n = self.periods.len();
        if c.0[0] > LIMIT || c.0[n + 1..].iter().any(|v| *v != 0) {
            return false;
        }
        for i in 1..=n {
            let v = c.0[i];
            if v > 0 && (!c.started() || v - 1 > c.beat(self) || c.0[1..i].contains(&v)) {
                return false;
            }
        }
        true
    }
    /// Only the first valid key in a beat is recorded. Both the physical
    /// switch and the console call this method, including from past lives.
    pub(crate) fn strike(&self, sheet: &mut Sheet, key: u8) -> bool {
        if !self.accepts(key) {
            return false;
        }
        let Some(t) = sheet.trails.last_mut() else {
            return false;
        };
        if t[0] == 0 {
            t[0] = 1
        }
        if key == REST {
            return true;
        }
        let now = Clock(*t).beat(self) + 1;
        if t[1..].contains(&now) {
            return false;
        }
        t[1 + key as usize] = now;
        true
    }
    pub(crate) fn update(&self, sheet: &mut Sheet, step: bool) -> u64 {
        if !self.active() {
            return 0;
        }
        let Some(t) = sheet.trails.last_mut() else {
            return 0;
        };
        if t[0] != 0 && step {
            t[0] = t[0].saturating_add(1).min(LIMIT)
        }
        let c = Clock(*t);
        let active = c.signals(self, c.beat(self));
        sheet.levers = active & (self.all() >> 1);
        active
    }
}

impl Clock {
    pub fn started(self) -> bool {
        self.0[0] != 0
    }
    pub fn elapsed(self) -> u64 {
        self.0[0].saturating_sub(1)
    }
    pub fn beat(self, s: &Score) -> u64 {
        self.elapsed() / u64::from(s.ticks.max(1))
    }
    pub fn to_next(self, s: &Score) -> u8 {
        let q = s.ticks.max(1);
        q - (self.elapsed() % q as u64) as u8
    }
    pub fn strike(self, i: usize) -> Option<u64> {
        if i >= MAX_VOICES {
            return None;
        }
        self.0[i + 1].checked_sub(1)
    }
    pub fn rings(self, s: &Score, i: usize, beat: u64) -> bool {
        let Some(hit) = self.strike(i) else {
            return false;
        };
        let Some(&p) = s.periods.get(i) else {
            return false;
        };
        beat > hit && (beat - hit).is_multiple_of(p as u64)
    }
    pub fn signals(self, s: &Score, beat: u64) -> u64 {
        if !self.started() || !s.active() {
            return 0;
        }
        let mut mask = 0;
        for i in 0..s.periods.len() {
            if self.rings(s, i, beat) {
                mask |= 1 << i
            }
        }
        if beat % s.measure as u64 == s.target as u64 {
            mask |= 1 << s.periods.len()
        }
        mask
    }
    /// Predicts a common return using arithmetic only. Never used to open
    /// the door. Each period divides one complete revolution.
    pub fn next_window(self, s: &Score) -> u64 {
        if !s.active() {
            return 0;
        }
        let n = s.measure as u64;
        let at = self.beat(s);
        at + (n + s.target as u64 - at % n) % n
    }
    pub fn in_phase(self, s: &Score, i: usize) -> bool {
        self.strike(i)
            .zip(s.periods.get(i))
            .is_some_and(|(b, &p)| b % p as u64 == (s.target % p) as u64)
    }
    pub fn meeting(self, s: &Score) -> Option<u64> {
        if !self.started() || !s.active() || !(0..s.periods.len()).all(|i| self.in_phase(s, i)) {
            return None;
        }
        let window = self.next_window(s);
        let hit_now = (0..s.periods.len()).any(|i| self.strike(i) == Some(window));
        Some(window + if hit_now { s.measure as u64 } else { 0 })
    }
}

#[cfg(test)]
mod tests;
