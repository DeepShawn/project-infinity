//! Hold to test the entire cell under the cursor. Each launch is independent.
//! Never consult an interpolated pixel, a previous mark or the atlas.
use super::{Aim, Arc, End, Histories, LAST, Pair};

pub struct Drop {
    /// Signed displacement from the cursor, in eighths of one input step.
    pub offset: [i8; 2],
    pub lines: [Arc; 2],
    hits: u8,
}
impl Drop {
    /// Only count the arrivals that have actually happened by this time.
    pub fn mask_at(&self, tick: f64) -> u8 {
        let mut mask = 0;
        for (i, line) in self.lines.iter().enumerate() {
            if line.impact.tick <= tick {
                mask |= 1 << i;
            }
        }
        mask & self.hits
    }
}

pub struct Burst {
    room: usize,
    centre: Aim,
    targets: Vec<[i8; 2]>,
    drops: Vec<Drop>,
    last: f64,
}
impl Burst {
    pub fn new(pair: Pair<'_>, centre: Aim) -> Self {
        let [x, y] = centre.at();
        let inside = |p: u8, d: i8| (0..=LAST * 8).contains(&(i32::from(p) * 8 + i32::from(d)));
        let mut targets = Vec::with_capacity(81);
        for dy in -4..=4 {
            for dx in -4..=4 {
                if inside(x, dx) && inside(y, dy) {
                    targets.push([dx, dy]);
                }
            }
        }
        Self {
            room: pair.room,
            centre,
            drops: Vec::with_capacity(targets.len()),
            targets,
            last: 0.,
        }
    }
    /// Budget limits work per frame, never the final sample count. Drop
    /// partial work by dropping the entire burst on a change of input.
    pub fn advance(&mut self, histories: &Histories, budget: usize) {
        let Some(pair) = histories.pair(self.room) else {
            return;
        };
        let [x, y] = self.centre.at();
        for &[dx, dy] in self.targets[self.drops.len()..].iter().take(budget) {
            let speed = Aim::speed(
                f64::from(x) + f64::from(dx) / 8.,
                f64::from(y) + f64::from(dy) / 8.,
            );
            let mut hits = 0;
            let lines = std::array::from_fn(|i| {
                let line = pair.trace(speed, i);
                self.last = self.last.max(line.impact.tick);
                if line.impact.end == End::Gate(pair.goals[i]) {
                    hits |= 1 << i;
                }
                line
            });
            self.drops.push(Drop {
                offset: [dx, dy],
                lines,
                hits,
            });
        }
    }
    pub fn drops(&self) -> &[Drop] {
        &self.drops
    }
    pub fn total(&self) -> usize {
        self.targets.len()
    }
    pub fn ready(&self) -> bool {
        self.total() == self.drops.len()
    }
    pub fn duration(&self) -> f64 {
        self.last
    }
    /// Hits in A, in B and in both by the *same* initial velocity.
    pub fn counts(&self, tick: f64) -> [usize; 3] {
        let mut n = [0; 3];
        for d in &self.drops {
            let mask = d.mask_at(tick);
            n[0] += usize::from(mask & 1 != 0);
            n[1] += usize::from(mask & 2 != 0);
            n[2] += usize::from(mask == 3);
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sling::{ROOMS, TICKS};
    fn build(stars: &Histories, room: usize, x: i32, y: i32, budget: usize) -> Burst {
        let mut b = Burst::new(stars.pair(room).unwrap(), Aim::new(x, y).unwrap());
        b.advance(stars, 0);
        assert!(b.drops().is_empty());
        while !b.ready() {
            let n = b.drops().len();
            b.advance(stars, budget);
            assert_eq!(b.drops().len(), n + budget.min(b.total() - n));
        }
        b.advance(stars, usize::MAX);
        assert_eq!(b.drops().len(), b.total());
        b
    }
    #[test]
    fn one_gate_each_is_not_a_pair() {
        let stars = Histories::build().unwrap();
        // On this fault line every launch reaches at least one target.
        // The 36+36 off-axis successes must not be paired with each other.
        let rain = build(&stars, 2, 25, 17, 9);
        assert_eq!(rain.counts(0.), [0, 0, 0]);
        assert_eq!(rain.counts(rain.duration()), [45, 45, 9]);
        assert_eq!(rain.total(), 81);
        assert!((rain.duration() - 87.94).abs() < 0.01);
        let wide = build(&stars, 2, 21, 35, 81);
        assert_eq!(wide.counts(wide.duration()), [81; 3]);
        assert_eq!(rain.counts(0.), [0; 3]);
        for drop in &wide.drops {
            let t = drop.lines[0].impact.tick.max(drop.lines[1].impact.tick);
            assert_ne!(drop.mask_at(t - 1e-9), 3);
            assert_eq!(drop.mask_at(t), 3);
            for line in &drop.lines {
                assert_eq!(line.at(TICKS as f64), line.impact.at);
                assert_eq!(line.at(0.), line.trail[0]);
                assert!(line.trail.len() <= TICKS + 1);
            }
        }
    }
    #[test]
    fn edges_do_not_repeat_and_the_centre_is_the_real_launch() {
        let stars = Histories::build().unwrap();
        for room in 0..ROOMS {
            let pair = stars.pair(room).unwrap();
            for (x, y, total) in [
                (0, 0, 25),
                (0, 40, 25),
                (40, 0, 25),
                (40, 40, 25),
                (40, 5, 45),
                (29, 20, 81),
                (16, 4, 81),
            ] {
                let slow = build(&stars, room, x, y, 1);
                let fast = build(&stars, room, x, y, usize::MAX);
                assert_eq!(slow.total(), total);
                assert_eq!(slow.duration(), fast.duration());
                let mut seen = std::collections::BTreeSet::new();
                for (a, b) in slow.drops.iter().zip(&fast.drops) {
                    assert!(seen.insert(a.offset));
                    for (q, d) in [x, y].into_iter().zip(a.offset) {
                        assert!((0..=LAST * 8).contains(&(q * 8 + i32::from(d))));
                    }
                    assert_eq!(a.offset, b.offset);
                    assert_eq!(a.hits, b.hits);
                    for i in 0..2 {
                        assert_eq!(a.lines[i].impact, b.lines[i].impact);
                        assert_eq!(a.lines[i].trail, b.lines[i].trail);
                    }
                }
                let c = slow.drops.iter().find(|d| d.offset == [0, 0]).unwrap();
                let alone = pair.fire(Aim::new(x, y).unwrap());
                assert_eq!(c.hits, alone.mask);
                for i in 0..2 {
                    assert_eq!(c.lines[i].impact, alone.lines[i].impact);
                    assert_eq!(c.lines[i].trail, alone.lines[i].trail);
                }
            }
        }
    }
    #[test]
    fn drifting_probe_stays_in_the_denominator() {
        let stars = Histories::build().unwrap();
        let b = build(&stars, 1, 16, 4, 7);
        assert_eq!(b.duration(), TICKS as f64);
        assert_eq!(b.counts(b.duration()), [70, 23, 23]);
        assert!(
            b.drops
                .iter()
                .any(|d| d.lines.iter().any(|l| l.impact.end == End::Drifting))
        );
    }
}
