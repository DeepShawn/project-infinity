//! Rescue two lighthouses using only a recording of the interference.
//! The emitter and the receiver are separated by a 640-byte clip.
use super::{EARS, GRID, REQUIRED, Receiver, SAMPLES, Sounding, Tuning, shore, site};
use inf_core::{Rng, mix64};
use inf_physics::membrane::mirror::{Fit, Mirror, Separation};

pub const CALLS: usize = GRID * (GRID - 1) / 2;
pub const LIMIT: f64 = 0.9999;
const LEVEL: f64 = 0.25;

fn stations(stage: usize, seed: u64, round: usize) -> Option<[usize; 2]> {
    if stage >= 3 || round >= CALLS {
        return None;
    }
    let mut deck = [(0_u8, 0_u8); CALLS];
    let mut k = 0;
    let mut rng = Rng::new(seed ^ mix64(0xbec0_0000 + stage as u64));
    for high in 1..GRID {
        for low in 0..high {
            let (a, b) = (low as u8, high as u8);
            deck[k] = if rng.below(2) == 0 { (a, b) } else { (b, a) };
            k += 1;
        }
    }
    rng.shuffle(&mut deck);
    let (a, b) = deck[round];
    Some([a as usize, b as usize])
}

/// Independent calls after calibrating the current coast. A new seed
/// changes the order but each unordered pair occurs exactly once in a deck.
pub fn distress(stage: usize, seed: u64, round: usize) -> Option<Sounding> {
    let pair = stations(stage, seed, round)?;
    let (route, delay) = match stage {
        0 => (0, 0),
        1 => (0, 4),
        2 => (3, -5),
        _ => return None,
    };
    let tape = Sounding::duet(&shore(stage, route)?, pair.map(site), LEVEL, EARS, delay)?;
    Sounding::read(&tape.bytes())
}

pub(super) enum Channel {
    Single,
    Mixed,
    Remainder(Box<After>),
}
pub struct After {
    pub anchor: usize,
    original: [Option<f64>; GRID],
    split: Separation,
}
impl After {
    pub fn original(&self, i: usize) -> Option<f64> {
        self.original.get(i).copied().flatten()
    }
    pub fn remaining(&self) -> f64 {
        self.split.remaining
    }
    pub fn fit(&self, i: usize) -> Option<Fit> {
        if i >= GRID {
            return None;
        }
        self.split.fit(site(i))
    }
}

impl Receiver {
    /// A two-source reading should never be confirmed by the ordinary
    /// threshold, even if the weaker knock is almost inaudible.
    pub fn listen_both(stage: usize, tune: Tuning, tape: &Sounding) -> Option<Self> {
        if !tune.stereo {
            return None;
        }
        let mut result = Self::listen(stage, tune, tape)?;
        let towers: [usize; GRID] = std::array::from_fn(site);
        result.field.watch(&towers).then_some(())?;
        result.channel = Channel::Mixed;
        Some(result)
    }
    pub fn paired(&self) -> bool {
        !matches!(self.channel, Channel::Single)
    }
    pub fn after(&self) -> Option<&After> {
        if let Channel::Remainder(result) = &self.channel {
            Some(result)
        } else {
            None
        }
    }
    pub fn matches(&self, i: usize) -> bool {
        let Some(score) = self.confidence(i) else {
            return false;
        };
        match &self.channel {
            Channel::Single => score >= REQUIRED,
            Channel::Mixed => false,
            Channel::Remainder(r) => score >= LIMIT && r.fit(i).is_some_and(Fit::positive),
        }
    }
    fn source<'a>(&'a self, original: &'a Sounding) -> (&'a Sounding, i8) {
        if let Some(r) = self.after() {
            (&r.split.remainder, 0)
        } else {
            (original, self.tune.shift)
        }
    }
    pub fn replay(&self, original: &Sounding) -> [[f64; 2]; SAMPLES] {
        let (tape, shift) = self.source(original);
        tape.window(shift).expect("bounded time offset")
    }
    pub fn audition(&self, original: &Sounding) -> inf_audio::Hydrophones {
        let (tape, shift) = self.source(original);
        let mut out = tape.aligned(shift).expect("bounded time offset");
        if !self.tune.stereo {
            for row in &mut out {
                row[1] = row[0];
            }
        }
        out
    }
    /// Only commit when the cancellation is possible. Never keep old
    /// wave frames while showing the new tape.
    pub fn suppress(&mut self, index: usize) -> bool {
        if index >= GRID || !matches!(self.channel, Channel::Mixed) {
            return false;
        }
        let Some(split) = self.field.separate(site(index)) else {
            return false;
        };
        let Some(field) = Mirror::new(self.field.shore.clone(), EARS, &split.remainder, true, 0)
        else {
            return false;
        };
        let original = std::array::from_fn(|i| self.confidence(i));
        self.channel = Channel::Remainder(Box::new(After {
            anchor: index,
            original,
            split,
        }));
        self.field = field;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_physics::membrane::mirror::BYTES;
    use std::collections::BTreeSet;

    #[test]
    fn each_coast_has_a_reproducible_full_deck_with_no_duplicate_or_self_calls() {
        for stage in 0..3 {
            let mut seen = BTreeSet::new();
            let mut different = 0;
            for n in 0..CALLS {
                let mut pair = stations(stage, 42, n).unwrap();
                assert_eq!(Some(pair), stations(stage, 42, n));
                different += usize::from(stations(stage, 43, n) != Some(pair));
                pair.sort();
                assert!(pair[0] < pair[1] && pair[1] < GRID && seen.insert(pair));
            }
            assert_eq!(seen.len(), 595);
            assert!(different > 550);
        }
        assert!(distress(3, 0, 0).is_none());
        assert!(distress(2, 0, CALLS).is_none());
    }

    #[test]
    fn solve_both_ways_from_the_wire_data_even_when_the_faint_tower_ranks_last() {
        for (stage, source, delay, port) in [
            (0, [10, 11], 0, 0),
            (1, [18, 23], 4, 0),
            (2, [30, 0], -5, 3),
        ] {
            let tuning = Tuning {
                stereo: true,
                shift: delay,
                port,
            };
            let sea = shore(stage, port as usize).unwrap();
            let packet = Sounding::duet(&sea, source.map(site), 0.25, EARS, delay)
                .unwrap()
                .bytes();
            assert_eq!(packet.len(), BYTES);
            let received = Sounding::read(&packet).unwrap();
            assert!(
                Receiver::listen_both(
                    stage,
                    Tuning {
                        stereo: false,
                        ..tuning
                    },
                    &received
                )
                .is_none()
            );
            for (a, b, ratio) in [(source[0], source[1], 0.25), (source[1], source[0], 4.)] {
                let mut rx = Receiver::listen_both(stage, tuning, &received).unwrap();
                assert!(rx.paired() && rx.after().is_none());
                rx.advance(SAMPLES - 1);
                assert!(!rx.suppress(a));
                rx.advance(1);
                let strong = rx.confidence(source[0]).unwrap();
                let weak = rx.confidence(source[1]).unwrap();
                assert_eq!(
                    (0..GRID)
                        .filter(|&i| rx.confidence(i).unwrap() < weak)
                        .count(),
                    0
                );
                assert_eq!(
                    (0..GRID)
                        .filter(|&i| rx.confidence(i).unwrap() > strong)
                        .count(),
                    0
                );
                assert_eq!(rx.candidates(), 0);
                assert!(!rx.suppress(GRID));
                let tape = rx.replay(&received);
                assert!(rx.suppress(a));
                assert!(
                    rx.sea().frame(1).is_none() && rx.confidence(b).is_none() && !rx.identified(b)
                );
                assert_ne!(rx.replay(&received), tape);
                assert!(!rx.suppress(b));
                rx.advance(SAMPLES);
                assert!(rx.identified(b));
                let cut = rx.after().unwrap();
                assert_eq!(cut.original(source[1]), Some(weak));
                assert!(cut.remaining() > 0. && cut.remaining() < 1.);
                assert!(cut.fit(a).is_none() && cut.fit(usize::MAX).is_none());
                let fit = cut.fit(b).unwrap();
                println!(
                    "{stage} cancel {a} select {b} -> {:.10} ratio {:.8}",
                    fit.score,
                    fit.second / fit.first
                );
                assert!((fit.second / fit.first - ratio).abs() < 0.0004);
            }
            let mut rx = Receiver::listen_both(stage, tuning, &received).unwrap();
            rx.advance(SAMPLES);
            assert!(rx.suppress(17));
            rx.advance(SAMPLES);
            assert_eq!(rx.candidates(), 0);
        }
    }
}
