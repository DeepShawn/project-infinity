//! A chronometer built from two null rays and the horizon of one hole.
//! The optical bench is suspended at r=5. Its clock is the one shown to
//! the player. The receiver orbits in coordinate time in the last room.
use inf_core::m;
use inf_physics::{echo, photon};

/// Rs / c in seconds, in the time units of the source sandbox.
pub fn tick_seconds(horizon: f64, speed: f64, year: f64) -> f64 {
    horizon / speed * year * 31_557_600.
}

pub const SLOT: &str = "bezel";
pub const ROOMS: usize = 3;
pub const RAD: f64 = 5.;
pub const HIGH: u16 = 320;
pub const DELAY: u16 = 144;
pub const GATE: f64 = 0.08;
pub const SYNC: f64 = 0.125;
pub const STEP: f64 = 0.25;
const DEC: f64 = 48.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dials([u16; 3]);
impl Dials {
    pub fn new([a, b, d]: [u16; 3]) -> Option<Self> {
        ((1..=HIGH).contains(&a) && (1..=HIGH).contains(&b) && d <= DELAY)
            .then_some(Self([a, b, d]))
    }
    pub fn begin(stage: usize) -> Self {
        Self(match stage {
            0 => [48, 1, 0],
            1 => [99, 70, 0],
            _ => [165, 33, 60],
        })
    }
    pub fn raw(self) -> [u16; 3] {
        self.0
    }
    pub fn change(self, field: usize, value: i32) -> Self {
        let mut t = self.0;
        match field {
            0 | 1 => t[field] = value.clamp(1, i32::from(HIGH)) as u16,
            2 => t[2] = value.clamp(0, i32::from(DELAY)) as u16,
            _ => (),
        }
        Self(t)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Dot {
    pub phi: f64,
    pub r: f64,
    pub t: f64,
}
impl Dot {
    pub fn xy(self, sign: f64) -> [f64; 2] {
        let (s, c) = m::sincos(self.phi);
        [self.r * sign * s, -self.r * c]
    }
}
#[derive(Debug)]
pub struct Beam {
    pub path: Vec<Dot>,
    pub flight: echo::Return,
    inbound: echo::Inbound,
}
fn lapse() -> f64 {
    m::sqrt(1. - 1. / RAD)
}

impl Beam {
    fn build(dial: u16) -> Option<Self> {
        let gap = RAD / lapse() - photon::CRITICAL;
        let b = photon::CRITICAL + gap * m::pow(10., -f64::from(dial) / DEC);
        let mut path = Vec::with_capacity(400);
        let mut count = 0usize;
        let (flight, inbound) = echo::Inbound::record(RAD, b, |p| {
            if count.is_multiple_of(4) {
                path.push(Dot {
                    phi: p.phi,
                    r: p.radius,
                    t: lapse() * p.time,
                });
            }
            count += 1;
        })?;
        if path.last()?.t < flight.proper {
            path.push(Dot {
                phi: flight.arrival.phi,
                r: RAD,
                t: flight.proper,
            });
        }
        Some(Self {
            path,
            flight,
            inbound,
        })
    }
    pub fn at(&self, t: f64) -> Dot {
        let n = self.path.partition_point(|p| p.t < t);
        if n == 0 || n >= self.path.len() {
            return self.path[n.min(self.path.len() - 1)];
        }
        let (a, b) = (self.path[n - 1], self.path[n]);
        let q = (t - a.t) / (b.t - a.t);
        Dot {
            phi: a.phi + q * (b.phi - a.phi),
            r: a.r + q * (b.r - a.r),
            t,
        }
    }
}
pub fn receiver(stage: usize, clock: f64) -> f64 {
    match stage {
        0 => 0.,
        1 => m::PI,
        _ => clock / lapse() * echo::orbital_rate(RAD).unwrap(),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub times: [f64; 2],
    pub errors: [f64; 2],
    pub delta: f64,
    pub hit: [bool; 2],
    pub solved: bool,
    pub last: f64,
}
impl Reading {
    fn from(stage: usize, first: echo::Return, second: echo::Return, delay: u16) -> Self {
        let pair = stage != 0;
        let a = first.proper;
        let b = if pair {
            second.proper + STEP * f64::from(delay)
        } else {
            a
        };
        // Keep the winding numbers. Merely landing on the right bearing
        // after a different number of turns cannot solve these rooms.
        let goal = if stage == 2 { 2. * m::TAU } else { m::TAU };
        let e = first.arrival.phi - goal - receiver(stage, a);
        let f = if pair {
            second.arrival.phi - m::TAU + receiver(stage, b)
        } else {
            0.
        };
        let hit = [e.abs() <= GATE, f.abs() <= GATE];
        let delta = a - b;
        let solved = hit[0] && hit[1] && delta.abs() <= SYNC;
        Self {
            times: [a, b],
            errors: [e, f],
            delta,
            hit,
            solved,
            last: a.max(b),
        }
    }
}

pub struct Course {
    pub stage: usize,
    pub dials: Dials,
    pub beams: [Beam; 2],
    pub reading: Reading,
}
impl Course {
    pub fn new(stage: usize, dials: Dials) -> Option<Self> {
        let [a, b, d] = dials.0;
        if stage >= ROOMS || (stage == 0 && (b != 1 || d != 0)) {
            return None;
        }
        let beams = [Beam::build(a)?, Beam::build(b)?];
        let reading = Reading::from(stage, beams[0].flight, beams[1].flight, d);
        Some(Self {
            stage,
            dials,
            beams,
            reading,
        })
    }
    pub fn change(&mut self, field: usize, value: i32) -> bool {
        if self.stage == 0 && field > 0 {
            return false;
        }
        let next = self.dials.change(field, value);
        if next == self.dials {
            return false;
        }
        if field < 2 {
            let Some(path) = Beam::build(next.0[field]) else {
                return false;
            };
            self.beams[field] = path;
        }
        self.dials = next;
        self.reading = Reading::from(
            self.stage,
            self.beams[0].flight,
            self.beams[1].flight,
            next.0[2],
        );
        true
    }
    pub fn delay(&self, i: usize) -> f64 {
        if i == 1 {
            STEP * f64::from(self.dials.0[2])
        } else {
            0.
        }
    }
    pub fn count(&self) -> usize {
        if self.stage == 0 { 1 } else { 2 }
    }
}

/// A circular array of static clocks, synchronised with the transmitter
/// at coordinate time zero. Both passages use this clock rate, including
/// any delay before the orange pulse is launched. These are stationary
/// observers, not clocks travelling with the light.
#[derive(Debug, Clone, Copy)]
pub struct Ring {
    pub radius: f64,
    pub rate: Option<f64>,
    pub crossings: [Option<[Dot; 2]>; 2],
}

impl Course {
    /// A held finger is allowed to pass over the horizon. There is no
    /// static clock at or inside it. A valid ring may have no crossings.
    pub fn ring(&self, radius: f64) -> Option<Ring> {
        if !(0.0..=RAD).contains(&radius) {
            return None;
        }
        let rate = (radius > 1.).then(|| m::sqrt((radius - 1.) / radius) / lapse());
        let crossings = std::array::from_fn(|j| {
            if j >= self.count() {
                return None;
            }
            let speed = rate?;
            let beam = &self.beams[j];
            let contact = beam.inbound.crossing(radius)?;
            let t = contact.time * lapse();
            let at = |phi: f64, time: f64| Dot {
                phi,
                r: radius,
                t: (self.delay(j) + time) * speed,
            };
            Some([
                at(contact.phi, t),
                at(
                    beam.flight.arrival.phi - contact.phi,
                    beam.flight.proper - t,
                ),
            ])
        });
        Some(Ring {
            radius,
            rate,
            crossings,
        })
    }
}

#[derive(Debug, PartialEq, Eq, Default)]
pub struct Book([Option<Dials>; ROOMS]);
impl Book {
    pub fn count(&self) -> usize {
        self.0.iter().flatten().count()
    }
    pub fn next(&self) -> usize {
        self.0.iter().position(Option::is_none).unwrap_or(0)
    }
    pub fn record(&self, r: usize) -> Option<Dials> {
        self.0.get(r).copied().flatten()
    }
    pub fn mark(&mut self, course: &Course) -> bool {
        if !course.reading.solved {
            return false;
        }
        self.0[course.stage] = Some(course.dials);
        true
    }
    pub fn write(&self) -> [u8; 16] {
        let mut data = [0; 16];
        data[0] = 1;
        for (row, d) in data[1..].chunks_exact_mut(5).zip(self.0) {
            if let Some(Dials([a, b, lag])) = d {
                row[..2].copy_from_slice(&a.to_le_bytes());
                row[2..4].copy_from_slice(&b.to_le_bytes());
                row[4] = lag as u8;
            }
        }
        data
    }
    pub fn read(d: &[u8]) -> Option<Self> {
        if d.len() != 16 || d[0] != 1 {
            return None;
        }
        let mut book = Self::default();
        for (stage, row) in d[1..].chunks_exact(5).enumerate() {
            if row == [0; 5] {
                continue;
            }
            let settings = Dials::new([
                u16::from_le_bytes([row[0], row[1]]),
                u16::from_le_bytes([row[2], row[3]]),
                u16::from(row[4]),
            ])?;
            if !book.mark(&Course::new(stage, settings)?) {
                return None;
            }
        }
        Some(book)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_arrivals_have_an_ordered_clock_and_solvable_windows() {
        let rays: Vec<_> = (1..=HIGH)
            .map(|i| {
                let beam = Beam::build(i).unwrap();
                let arrival = beam.flight;
                assert!(beam.path.len() < 600);
                assert!(
                    beam.path
                        .windows(2)
                        .all(|q| q[1].t > q[0].t && q[1].phi > q[0].phi)
                );
                assert!((beam.at(0.).r - RAD).abs() < 1e-12);
                assert_eq!(beam.at(1e5).phi, arrival.arrival.phi);
                let midway = beam.at(arrival.proper * 0.5);
                assert!((midway.r - arrival.closest).abs() < 0.002);
                assert!((midway.phi - 0.5 * arrival.arrival.phi).abs() < 0.001);
                arrival
            })
            .collect();
        assert!(
            rays.windows(2)
                .all(|q| q[1].angle < q[0].angle && q[1].proper > q[0].proper)
        );
        let mut count = [0; 3];
        for (s, n) in count.iter_mut().enumerate() {
            for &a in &rays {
                if !Reading::from(s, a, rays[0], 0).hit[0] {
                    continue;
                }
                for &b in &rays[..if s == 0 { 1 } else { rays.len() }] {
                    for lag in 0..=if s == 0 { 0 } else { DELAY } {
                        let test = Reading::from(s, a, b, lag);
                        *n += usize::from(test.solved);
                    }
                }
            }
        }
        println!("accepted dials {count:?}");
        assert_eq!(count, [3, 9, 12]);
    }

    #[test]
    fn ring_clocks_include_delay_and_do_not_change_a_calibration() {
        let c = Course::new(2, Dials::new([292, 35, 116]).unwrap()).unwrap();
        let dials = c.dials;
        for radius in [-1., f64::NAN, f64::INFINITY, 5.1] {
            assert!(c.ring(radius).is_none());
        }
        for radius in [0., 0.75, 1.] {
            let horizon = c.ring(radius).unwrap();
            assert!(horizon.rate.is_none() && horizon.crossings.iter().all(Option::is_none));
        }
        let empty = c.ring(1.5).unwrap();
        assert!((empty.rate.unwrap() - m::sqrt(5. / 12.)).abs() < 1e-12);
        assert!(empty.crossings.iter().all(Option::is_none));
        for i in 0..2 {
            let a = c.beams[i].flight;
            let edge = c.ring(RAD).unwrap();
            assert_eq!(edge.rate, Some(1.));
            let [first, last] = edge.crossings[i].unwrap();
            assert_eq!(first.t, c.delay(i));
            assert_eq!(last.t, c.reading.times[i]);
            let turn = c.ring(a.closest).unwrap();
            let [x, y] = turn.crossings[i].unwrap();
            assert!((x.t - y.t).abs() < 1e-12 && (x.phi - y.phi).abs() < 1e-12);
            assert!(c.ring(a.closest - 1e-8).unwrap().crossings[i].is_none());
            for j in 1..100 {
                let radius = a.closest + (RAD - a.closest) * j as f64 / 100.;
                let ring = c.ring(radius).unwrap();
                let rate = ring.rate.unwrap();
                let [inward, outward] = ring.crossings[i].unwrap();
                assert!(inward.t < outward.t && inward.phi < outward.phi);
                assert!((inward.phi + outward.phi - a.arrival.phi).abs() < 1e-12);
                assert!(
                    ((inward.t + outward.t) / rate - (2. * c.delay(i) + a.proper)).abs() < 1e-10
                );
            }
        }
        assert!(c.reading.solved && c.dials == dials);
        let single = Course::new(0, Dials::begin(0)).unwrap().ring(RAD).unwrap();
        assert!(single.crossings[0].is_some() && single.crossings[1].is_none());
    }

    #[test]
    fn three_settings_recreate_all_arrivals() {
        let mut book = Book::default();
        for (i, dials) in [[99, 1, 0], [165, 32, 61], [292, 35, 116]]
            .into_iter()
            .enumerate()
        {
            let mut c = Course::new(i, Dials::begin(i)).unwrap();
            assert!(!book.mark(&c));
            for (j, d) in dials.into_iter().enumerate() {
                c.change(j, d);
            }
            assert!(book.mark(&c));
            if i > 0 {
                assert!(c.change(2, dials[2] + 1));
                assert!(c.reading.hit.into_iter().all(|v| v));
                assert!(!book.mark(&c));
            }
        }
        assert_eq!(book.count(), 3);
        let data = book.write();
        assert_eq!(Book::read(&data), Some(book));
        for size in 0..16 {
            assert!(Book::read(&data[..size]).is_none());
        }
        for i in [0, 2, 3, 4, 5, 9, 10, 15] {
            let mut bad = data;
            bad[i] = 255;
            assert!(Book::read(&bad).is_none());
        }
        assert!(Course::new(3, Dials::begin(0)).is_none());
    }
}
