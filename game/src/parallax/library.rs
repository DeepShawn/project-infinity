//! An optical delay line in the history of a city.
//! No table of winning routes or rendered landmarks is stored.
use super::roll::{Phase, Roll};
use super::{AU_PER_LY, Plates, V3, VISITS, Visit};
use crate::explore::Explorer;
use inf_life::{
    folk::{History, MIRROR, STEP, STEPS, Sign, of},
    town::{House, Town},
};
use inf_universe::repeater::{Repeater, RoundTrip};

/// First and last years are inclusive, in units of STEP.
/// The third mission asks for two intervals separated by a real loss.
fn request(site: usize, a: usize, b: usize) -> Option<(u32, usize)> {
    let n = b.checked_sub(a)?;
    match (site, n) {
        (0, 5) | (1, 3) => Some((1 << (n - 1), 1)),
        (2, 11) => Some(((0b111 << 3) | (0b1111 << 7), 2)),
        _ => None,
    }
}

pub fn year(decade: usize) -> f64 {
    decade as f64 * STEP
}

fn has(h: &History, place: usize, tick: usize, craft: u8) -> bool {
    h.know(place, year(tick)) & (1 << craft) != 0
}

pub fn instrument(h: &History, place: usize, tick: usize) -> bool {
    h.folk(place, year(tick)) > 0.
        && has(h, place, tick, of::LENS)
        && Town::at(h, place, year(tick)).and_then(|c| c.plots.first().map(|p| p.house))
            == Some(House::Orrery)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    TooEarly,
    MissingType,
    Lost,
    Kept,
    After,
}

#[derive(Debug)]
pub struct Shelf {
    pub site: usize,
    seed: u64,
    pub visit: Visit,
    pub first: usize,
    pub last: usize,
    pub goal: u32,
    pub beams: usize,
    pub reflector: V3,
    pub light: Vec<RoundTrip>,
}

impl Shelf {
    pub fn focus(site: usize, x: &Explorer, h: &History, p: &Plates, r: Roll) -> Option<Self> {
        let visit = *VISITS.get(site)?;
        if r.phase != Phase::Fixed || !h.signs.is_empty() || r.card(site)?.replay(p)? != r {
            return None;
        }
        let [first, last] = visit.interval(h)?;
        if p.interval != [first, last] || !instrument(h, visit.city, first) {
            return None;
        }
        let (goal, beams) = request(site, first, last)?;
        let pair = r.pair(p)?;
        let reflector = pair.first.meet(pair.second)?;
        let relay = Repeater {
            at: reflector,
            speed: AU_PER_LY,
        };
        let body = x.here.path.body?;
        let dir = h.places.get(visit.city)?.dir;
        let system = x.here.system.as_ref()?;
        let receiver = |t| {
            let up = system.turn(body, t, &x.here.rules).rot(dir).norm();
            system.place(body, t, &x.here.rules) + up * system.radius(body)
        };
        let mut departure = p.nights[0][r.nights[0]].years;
        if (receiver(departure) - pair.first.eye).len() > 1e-9 {
            return None;
        }
        let mut light = Vec::with_capacity(32);
        while light.len() < 32 && departure < year(last) {
            let leg = relay.send(departure, year(STEPS), receiver)?;
            departure = leg.arrival;
            light.push(leg);
        }
        if departure < year(last) || light.len() <= beams {
            return None;
        }
        let q = Self {
            site,
            seed: h.seed,
            visit,
            first,
            last,
            goal,
            beams,
            reflector,
            light,
        };
        if q.detect(h) & q.goal != 0 {
            return None;
        }
        Some(q)
    }

    pub fn span(&self) -> usize {
        self.last - self.first + 1
    }
    pub fn target(&self) -> usize {
        self.first + self.goal.trailing_zeros() as usize
    }

    /// The public controls count round trips from one. The second packet,
    /// if present, must be delivered after the first one.
    pub fn signals(&self, turns: [u8; 2]) -> Option<Vec<Sign>> {
        if self.beams == 1 && turns[1] != 0 || self.beams == 2 && turns[0] >= turns[1] {
            return None;
        }
        turns[..self.beams]
            .iter()
            .map(|&n| {
                let q = self.light.get(usize::from(n.checked_sub(1)?))?;
                Some(Sign {
                    year: q.arrival,
                    place: self.visit.city as u16,
                    kind: MIRROR,
                })
            })
            .collect()
    }
    pub fn detect(&self, history: &History) -> u32 {
        (self.first..=self.last).fold(0u32, |mask, j| {
            mask | (u32::from(instrument(history, self.visit.city, j)) << (j - self.first))
        })
    }
    pub fn receive(&self, h: &History, turns: [u8; 2]) -> Option<Report> {
        let signs = self.signals(turns)?;
        if h.signs != signs || h.places.get(self.visit.city).is_none() || h.seed != self.seed {
            return None;
        }
        let mask = self.detect(h);
        let readings = signs
            .iter()
            .map(|s| {
                let k = History::step(s.year);
                if k <= self.first {
                    Reading::TooEarly
                } else if k >= self.last {
                    Reading::After
                } else if mask & (1 << (k - self.first)) != 0 {
                    Reading::Kept
                } else if !has(h, self.visit.city, k - 1, of::PRINT)
                    || !has(h, self.visit.city, k - 1, of::NUMBER)
                {
                    Reading::MissingType
                } else {
                    Reading::Lost
                }
            })
            .collect();
        Some(Report {
            mask,
            readings,
            won: mask & self.goal == self.goal,
        })
    }
}

#[derive(Debug)]
pub struct Report {
    pub mask: u32,
    pub readings: Vec<Reading>,
    pub won: bool,
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::courier::survey::history;
    use crate::parallax::roll::Card;
    const STARTS: [[u8; 3]; 3] = [[0, 6, 35], [9, 8, 11], [1, 11, 24]];

    #[test]
    fn a_drawing_can_survive_a_gap_or_be_lost_again() {
        for (i, &(correct, wrong)) in [([6, 0], [5, 0]), ([6, 0], [2, 0]), ([7, 15], [7, 12])]
            .iter()
            .enumerate()
        {
            let v = VISITS[i];
            let (x, h, p) = v.reconstruct().unwrap();
            let r = Card {
                site: i,
                record: Some(STARTS[i]),
            }
            .replay(&p)
            .unwrap();
            let shelf = Shelf::focus(i, &x, &h, &p, r).unwrap();
            println!(
                "{} departure {:.9} goals {:012b} baseline {:012b} last {}",
                p.city,
                shelf.light[0].departure,
                shelf.goal,
                shelf.detect(&h),
                shelf.light.len()
            );
            for (j, leg) in shelf.light.iter().enumerate() {
                let t = (j + 1) as f64;
                println!(
                    "return {i} {} {:.12} shiftSeconds {:.5}",
                    j + 1,
                    leg.arrival,
                    (leg.arrival
                        - shelf.light[0].departure
                        - 2. * t * shelf.reflector.len() / AU_PER_LY)
                        * 31557600.
                );
            }
            assert!(
                shelf.signals([0, 0]).is_none()
                    && shelf.signals([2, 2]).is_none()
                    && shelf.signals([33, 0]).is_none()
            );
            assert!(shelf.receive(&h, correct).is_none());
            for turns in [wrong, correct] {
                let signs = shelf.signals(turns).unwrap();
                let branch = history(&x, signs.clone()).unwrap();
                let s = shelf.receive(&branch, turns).unwrap();
                println!(
                    "{} {turns:?} {:012b} {:?} won {}",
                    p.city, s.mask, s.readings, s.won
                );
                assert_eq!(s.won, turns == correct);
                let limit = History::step(signs[0].year);
                for j in 0..limit {
                    assert_eq!(branch.know(v.city, year(j)), h.know(v.city, year(j)));
                    assert_eq!(branch.folk(v.city, year(j)), h.folk(v.city, year(j)));
                }
                if i == 2 {
                    assert!(instrument(&branch, v.city, 1138));
                    assert!(!instrument(&branch, v.city, 1139));
                    assert_eq!(instrument(&branch, v.city, 1140), s.won);
                }
                if i == 0 && !s.won {
                    assert_eq!(s.readings, [Reading::MissingType]);
                }
            }
        }
    }

    #[test]
    fn every_clear_plate_pair_can_save_each_requested_decade() {
        // The history consumes signs once per decade. Find a physical
        // arrival for each pair, then reconstruct the resulting town for
        // every distinct schedule without changing a single sign's type.
        let mut total = 0;
        for (site, visit) in VISITS.into_iter().enumerate() {
            let (x, h, p) = visit.reconstruct().unwrap();
            let mut eras = std::collections::BTreeMap::new();
            for a in 0..super::super::NIGHTS {
                for b in 0..super::super::NIGHTS {
                    let Some(pair) = p.pair(a, b) else { continue };
                    let card = Card {
                        site,
                        record: Some([a as u8, b as u8, (pair.range * 10.).round() as u8]),
                    };
                    let r = card.replay(&p).unwrap();
                    let s = Shelf::focus(site, &x, &h, &p, r).unwrap();
                    let mut turns = [0, 0];
                    let mut epochs = [0; 2];
                    let mut found = 0;
                    for (i, leg) in s.light.iter().enumerate() {
                        let epoch = History::step(leg.arrival);
                        let j = epoch - s.first;
                        let goal = 1 << j;
                        if s.goal & goal != 0
                            && s.goal & (goal >> 1) == 0
                            && (found == 0 || epochs[found - 1] != epoch)
                        {
                            assert!(found < s.beams);
                            turns[found] = i as u8 + 1;
                            epochs[found] = epoch;
                            found += 1;
                        }
                    }
                    assert_eq!(found, s.beams, "{} {} {}", p.city, a, b);
                    let signs = s.signals(turns).unwrap();
                    let result = *eras.entry(epochs).or_insert_with(|| {
                        let branch = history(&x, signs).unwrap();
                        assert!(s.receive(&branch, turns).unwrap().won);
                        s.detect(&branch)
                    });
                    assert_eq!(result & s.goal, s.goal);
                    total += 1;
                }
            }
            assert_eq!(eras.len(), 1);
        }
        assert_eq!(total, 161);
    }
}
