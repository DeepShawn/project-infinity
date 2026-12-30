//! A bounded log of submitted pictures, with no assumptions about the
//! display refresh rate, the simulation clock, or wall time while hidden.
//! Each picture after the first one ends one measured frame interval.
//! The second labelled k counts endpoints in ((k-1)s, ks].
use std::collections::VecDeque;
pub const HORIZON: usize = 30 * 60;
const SECOND: u64 = 1_000_000;

/// Only small category codes, never filenames, player input or device names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Sample {
    pub scene: u8,
    pub backend: u8,
    pub quality: u8,
    pub pressure: u8,
    pub width: u16,
    pub height: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Second {
    pub frames: u32,
    /// Longest interval *ending* within this second, including the time
    /// spent in an earlier empty bucket. Do not average the peaks as FPS.
    pub worst_us: u64,
    pub slow: u32,
    pub same_clock: u32,
    /// State at the last measured submission, also for a stall with no frames.
    pub last: Sample,
    pub tier_changes: u32,
    pub alerts: u32,
}
impl Second {
    fn add(&mut self, dt: u64, sample: Sample, change: bool) {
        self.frames = self.frames.saturating_add(1);
        self.worst_us = self.worst_us.max(dt);
        self.slow = self.slow.saturating_add(u32::from(dt > 100_000));
        self.same_clock = self.same_clock.saturating_add(u32::from(dt == 0));
        self.tier_changes = self.tier_changes.saturating_add(u32::from(change));
        self.last = sample;
    }
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Log {
    elapsed: u64,
    prev: Option<(u64, Sample)>,
    open: Second,
    completed: VecDeque<Second>,
    alerts: u32,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub seconds: usize,
    pub pictures: u64,
    pub median: u32,
    pub fifth: u32,
    pub peak_gap_us: u64,
    pub slow: u64,
    pub changes: u64,
    pub alerts: u64,
}

impl Log {
    /// Restore complete bins only. The first submission in the new session
    /// is an anchor and must never include time spent outside the game.
    pub fn from_completed(last_second: u64, completed: VecDeque<Second>) -> Option<Self> {
        let elapsed = last_second.checked_mul(SECOND)?;
        if completed.len() as u64 != last_second.min(HORIZON as u64) {
            return None;
        }
        let offset = last_second - completed.len() as u64;
        for (i, s) in completed.iter().enumerate() {
            let last = (offset + 1 + i as u64) * SECOND;
            if s.tier_changes > s.frames
                || s.same_clock.checked_add(s.slow)? > s.frames
                || (s.worst_us == 0) != (s.frames == s.same_clock)
                || (s.slow > 0) != (s.worst_us > 100_000)
                || s.worst_us > last
                || (s.frames == 0 && s.alerts != 0)
            {
                return None;
            }
        }
        Some(Self {
            elapsed,
            completed,
            ..Self::default()
        })
    }

    pub fn elapsed_us(&self) -> u64 {
        self.elapsed
    }
    pub fn seconds(&self) -> &VecDeque<Second> {
        &self.completed
    }
    /// Called on pause, hide, return to the meter, and a clock discontinuity.
    /// The next picture re-establishes the time origin, with no invented frame.
    pub fn cut(&mut self) {
        self.prev = None
    }
    pub fn warning(&mut self) {
        self.alerts = self.alerts.saturating_add(1)
    }
    fn close(&mut self, fallback: Sample) {
        if self.completed.len() == HORIZON {
            self.completed.pop_front();
        }
        let new = Second {
            last: fallback,
            ..Second::default()
        };
        self.completed
            .push_back(std::mem::replace(&mut self.open, new));
    }
    pub fn submit(&mut self, now_us: u64, state: Sample) {
        let Some((last, old)) = self.prev.replace((now_us, state)) else {
            if self.open.frames == 0 {
                self.open.last = state
            }
            return;
        };
        let Some(gap) = now_us.checked_sub(last) else {
            return;
        };
        let Some(end) = self.elapsed.checked_add(gap) else {
            self.cut();
            return;
        };
        let switched = old.quality != state.quality;
        let alerts = std::mem::take(&mut self.alerts);
        // Some privacy settings coarsen the timer. Keep the actual count of
        // submissions even if several share a timestamp on the second boundary.
        if gap == 0
            && self.elapsed.is_multiple_of(SECOND)
            && let Some(s) = self.completed.back_mut()
        {
            s.add(0, state, switched);
            s.alerts = s.alerts.saturating_add(alerts);
            return;
        }
        let before = end.saturating_sub(1) / SECOND;
        let completed = self.elapsed / SECOND;
        let whole = before.saturating_sub(completed);
        if whole > HORIZON as u64 {
            // A gap longer than the whole window cannot justify O(gap) work.
            self.completed.clear();
            self.open = Second {
                last: old,
                ..Second::default()
            };
        }
        for _ in 0..whole.min(HORIZON as u64) {
            self.close(old)
        }
        self.open.add(gap, state, switched);
        self.open.alerts = self.open.alerts.saturating_add(alerts);
        self.elapsed = end;
        if gap > 0 && end.is_multiple_of(SECOND) {
            self.close(state)
        }
    }
    /// Nearest-rank percentiles of complete seconds only.
    pub fn reading(&self) -> Option<Reading> {
        let seconds = self.completed.len();
        if seconds == 0 {
            return None;
        }
        let mut rates = Vec::with_capacity(seconds);
        let mut out = Reading {
            seconds,
            ..Reading::default()
        };
        for s in &self.completed {
            rates.push(s.frames);
            out.pictures += u64::from(s.frames);
            out.peak_gap_us = out.peak_gap_us.max(s.worst_us);
            out.slow += u64::from(s.slow);
            out.alerts += u64::from(s.alerts);
            out.changes += u64::from(s.tier_changes);
        }
        rates.sort_unstable();
        out.median = rates[seconds.div_ceil(2) - 1];
        out.fifth = rates[seconds.div_ceil(20) - 1];
        Some(out)
    }
}

#[cfg(test)]
mod tests;
