//! A blind trial stores only the records from the live microphones.
//! Selecting a point asks a forward question. No inverse or hidden index is
//! needed for scoring, feedback or audition.
use super::{Array, Field, SOCKETS, Stamp, Trace};
use inf_core::{Rng, mix64};

impl Trace {
    pub(crate) fn heard(&self, mask: u8) -> Stamp {
        std::array::from_fn(|i| {
            if mask & (1 << i) != 0 {
                self.time[i]
            } else {
                0
            }
        })
    }
}

pub(crate) struct Hunt {
    signals: Vec<Stamp>,
    selected: u8,
    round: usize,
    cursor: usize,
    filter: Option<usize>,
    attempts: u16,
    verdict: Option<bool>,
}

impl Hunt {
    pub(crate) fn start(field: &Field, array: Array, seed: u64) -> Option<Self> {
        if !field.solved(array) {
            return None;
        }
        // Include the physical setup in the deal. No wall clock, frame count
        // or platform input rate participates in choosing a signal.
        let layout =
            array.selected as u64 | ((field.stage as u64) << 8) | ((field.turn as u64) << 16);
        let mut rng = Rng::new(seed ^ mix64(layout));
        let mut signals: Vec<_> = field
            .traces
            .iter()
            .map(|t| t.heard(array.selected))
            .collect();
        rng.shuffle(&mut signals);
        Some(Self {
            selected: array.selected,
            round: 0,
            cursor: signals.len() / 2,
            signals,
            filter: None,
            attempts: 0,
            verdict: None,
        })
    }
    pub(crate) fn number(&self) -> usize {
        self.round + 1
    }
    pub(crate) fn cursor(&self) -> usize {
        self.cursor
    }
    pub(crate) fn signal(&self) -> Stamp {
        self.signals[self.round]
    }
    pub(crate) fn attempts(&self) -> u16 {
        self.attempts
    }
    pub(crate) fn verdict(&self) -> Option<bool> {
        self.verdict
    }
    pub(crate) fn filter(&self) -> Option<usize> {
        self.filter
    }
    pub(crate) fn lit(&self, t: &Trace) -> bool {
        self.filter.is_none_or(|i| t.time[i] == self.signal()[i])
    }
    pub(crate) fn focus(&mut self, i: usize) {
        if i < SOCKETS && self.selected & (1 << i) != 0 {
            self.filter = if self.filter == Some(i) {
                None
            } else {
                Some(i)
            };
        }
    }
    pub(crate) fn choose(&mut self, index: usize) -> bool {
        if self.verdict == Some(true) || index >= self.signals.len() || index == self.cursor {
            return false;
        }
        self.cursor = index;
        self.verdict = None;
        true
    }
    pub(crate) fn step(&mut self, field: &Field, axis: usize, dir: i8) -> bool {
        let flat = field.stage == 0;
        if axis >= if flat { 2 } else { 4 } || !matches!(dir, -1 | 1) {
            return false;
        }
        let mut pos = field.traces[self.cursor].site;
        let h = if flat { 2 } else { 1 };
        pos[axis] = (pos[axis] + h + dir).rem_euclid(2 * h + 1) - h;
        field
            .traces
            .iter()
            .position(|t| t.site == pos)
            .is_some_and(|i| self.choose(i))
    }
    pub(crate) fn check(&mut self, field: &Field) -> bool {
        if let Some(same) = self.verdict {
            return same;
        }
        self.attempts = self.attempts.saturating_add(1);
        let same = self.signal() == field.traces[self.cursor].heard(self.selected);
        self.verdict = Some(same);
        same
    }
    pub(crate) fn advance(&mut self) -> bool {
        if self.verdict != Some(true) || self.round + 1 >= self.signals.len() {
            return false;
        }
        self.round += 1;
        self.attempts = 0;
        self.verdict = None;
        self.filter = None;
        // Keep the previous answer as the next starting point. Solved
        // arrays have no duplicate signals, so it cannot be right twice.
        true
    }
}
