//! Locate a flash from time-tagged receptions in a common inertial frame.
//! Distances and time use the same unit (the signal speed is one).
//! This solver knows neither a planet's radius nor any candidate cities.
use inf_core::V3;

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub at: V3,
    pub time: f64,
}

impl Event {
    pub fn arrival(self, station: V3) -> f64 {
        self.time + (self.at - station).len()
    }
    pub fn offset(self, received: Event) -> f64 {
        self.arrival(received.at) - received.time
    }
}

/// Subtract three pairs of squared light-cone equations. The remaining
/// possible events lie on an affine line in spacetime. Its slope is NOT
/// a ship velocity. The past half of the first cone still has to be met.
#[derive(Clone, Copy, Debug)]
pub struct ClockLine {
    ticks: [Event; 4],
    anchor: V3,
    slope: V3,
    scale: f64,
}

impl ClockLine {
    pub fn through(ticks: [Event; 4]) -> Option<Self> {
        if ticks
            .iter()
            .any(|p| !p.at.is_finite() || !p.time.is_finite())
        {
            return None;
        }
        let first = ticks[0];
        let [u, v, w] = [1, 2, 3].map(|i| ticks[i].at - first.at);
        let scale = u.len().max(v.len()).max(w.len());
        let volume = u.dot(v.cross(w));
        let size = u.len() * v.len() * w.len();
        if !size.is_finite() || size <= 0. || !volume.is_finite() || volume.abs() <= 1e-8 * size {
            return None;
        }
        for (i, p) in ticks.iter().enumerate() {
            for q in &ticks[..i] {
                if (p.time - q.time).abs() > (p.at - q.at).len() + scale * 1e-10 {
                    return None;
                }
            }
        }
        let solve = |x, y, z| (v.cross(w) * x + w.cross(u) * y + u.cross(v) * z) / volume;
        let [i, j, k] = [1, 2, 3].map(|n| ticks[n].time - first.time);
        let anchor = solve(u.len2() - i * i, v.len2() - j * j, w.len2() - k * k) * 0.5;
        let slope = solve(i, j, k);
        (anchor.is_finite() && slope.is_finite()).then_some(Self {
            ticks,
            anchor,
            slope,
            scale,
        })
    }

    /// Evaluate a player's proposed time without rounding it to a known root.
    pub fn at(&self, time: f64) -> Event {
        let origin = self.ticks[0];
        Event {
            at: origin.at + (self.anchor + self.slope * (time - origin.time)),
            time,
        }
    }
    pub fn errors(&self, event: Event) -> [f64; 4] {
        self.ticks.map(|r| event.offset(r))
    }
    pub fn latest(&self) -> f64 {
        self.ticks
            .iter()
            .map(|r| r.time)
            .fold(f64::INFINITY, f64::min)
    }

    /// In increasing emission time. Reject roots on the *future* cone even if
    /// the squared equations have zero residual. Coalesce a tangent only once.
    pub fn sources(&self) -> [Option<Event>; 2] {
        let a = self.slope.len2() - 1.;
        let b = self.anchor.dot(self.slope);
        let c = self.anchor.len2();
        let mut roots = [f64::NAN; 2];
        if a.abs() <= 32. * f64::EPSILON {
            if b != 0. {
                roots[0] = -c / (2. * b);
            }
        } else {
            let det = b * b - a * c;
            let tol = 128. * f64::EPSILON * (b * b + (a * c).abs());
            if det.abs() <= tol {
                roots[0] = -b / a;
            } else if det > 0. {
                let q = -b - det.sqrt().copysign(b);
                roots = [q / a, c / q];
                if roots[1] < roots[0] {
                    roots.swap(0, 1);
                }
            }
        }
        let mut out = [None; 2];
        let mut count = 0;
        let tol = self.scale * 1e-8;
        for dt in roots {
            let t = self.ticks[0].time + dt;
            if !t.is_finite() || t > self.latest() + tol {
                continue;
            }
            let event = self.at(t);
            if !event.at.is_finite()
                || self
                    .errors(event)
                    .iter()
                    .any(|d| !d.is_finite() || d.abs() > tol)
            {
                continue;
            }
            if count == 0 || (out[0].is_some_and(|p: Event| t - p.time > tol)) {
                out[count] = Some(event);
                count += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::v3;

    fn receive(sender: Event, at: V3) -> Event {
        Event {
            at,
            time: sender.arrival(at),
        }
    }
    fn near(a: Event, b: Event, tol: f64) {
        assert!(
            (a.time - b.time).abs() < tol && (a.at - b.at).len() < tol,
            "{a:?} != {b:?}"
        );
    }
    #[test]
    fn four_clocks_two_origins_and_a_fifth_clock() {
        // The receivers lie on x^2/9 - (y^2+z^2)/16 = 1.
        // The two emission points are 10 apart, the time difference is 6.
        let earlier = Event {
            at: v3(-5., 0., 0.),
            time: -4.,
        };
        let later = Event {
            at: v3(5., 0., 0.),
            time: 2.,
        };
        let aerials = [
            v3(3., 0., 0.),
            v3(5., 16. / 3., 0.),
            v3(5., 0., 16. / 3.),
            v3(5., -16. / 3., 0.),
        ];
        for shift in [V3::ZERO, v3(9000., -7.5e4, 5.0e5)] {
            for size in [0.125, 1., 256.] {
                let a = Event {
                    at: earlier.at * size + shift,
                    time: earlier.time * size + 17.,
                };
                let b = Event {
                    at: later.at * size + shift,
                    time: later.time * size + 17.,
                };
                let ticks = aerials.map(|s| receive(a, s * size + shift));
                for tick in ticks {
                    assert!(b.offset(tick).abs() < 1e-8);
                }
                for (i, first) in ticks.into_iter().enumerate() {
                    for j in 0..4 {
                        if i == j {
                            continue;
                        }
                        let rest: Vec<_> = (0..4)
                            .filter(|&t| t != i && t != j)
                            .map(|m| ticks[m])
                            .collect();
                        for k in 0..2 {
                            let line = ClockLine::through([first, ticks[j], rest[k], rest[1 - k]])
                                .unwrap();
                            let [Some(one), Some(two)] = line.sources() else {
                                panic!()
                            };
                            near(one, a, 1e-7 * size);
                            near(two, b, 1e-7 * size);
                            let fifth = receive(b, shift + V3::Y * size);
                            assert!(one.offset(fifth).abs() > size);
                            assert!(two.offset(fifth).abs() < 1e-7 * size);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn two_roots_meet_then_disappear_despite_all_pair_bounds() {
        let clocks = |d: f64| {
            let mut i = 0;
            ClockLine::through([V3::ZERO, V3::X, V3::Y, V3::Z].map(|at| {
                let time = [0., d, d, -d][i];
                i += 1;
                Event { at, time }
            }))
            .unwrap()
        };
        // Discriminant = ((1-d²)/2)² (3 - 8d²).
        let d = (3_f64 / 8.).sqrt();
        assert!(clocks(d - 1e-8).sources().iter().all(Option::is_some));
        let line = clocks(d);
        let [Some(only), None] = line.sources() else {
            panic!()
        };
        assert!((only.time + 2.5 * d).abs() < 1e-12);
        assert!(line.errors(only).iter().all(|e| e.abs() < 1e-12));
        assert!(clocks(d + 1e-8).sources().iter().all(Option::is_none));
    }
    #[test]
    fn future_cone_is_not_an_emission() {
        let a = Event {
            at: V3::ZERO,
            time: 0.,
        };
        let four = [V3::X, V3::Y, V3::Z, -V3::X].map(|p| receive(a, p));
        let line = ClockLine::through(four).unwrap();
        let [Some(one), None] = line.sources() else {
            panic!()
        };
        near(a, one, 1e-12);
        assert_eq!(line.latest(), 1.);
        assert_eq!(line.errors(line.at(2.)), [2.; 4]);
    }
    #[test]
    fn line_limit_rank_and_flight_time() {
        let station = [V3::ZERO, V3::X, V3::Y, V3::Z];
        // b = (1,0,0) in the affine parameterisation. An offset is
        // required along this axis, so use different transverse baselines.
        let clocks = [V3::ZERO, v3(-1., 2., 0.), v3(1., 0., 2.), v3(0., 1., -1.)];
        let ticks = clocks.map(|at| Event {
            at,
            time: at.x + 9.,
        });
        let l = ClockLine::through(ticks).unwrap();
        let [Some(p), None] = l.sources() else {
            panic!()
        };
        assert!(p.time < l.latest() && l.errors(p).iter().all(|r| r.abs() < 1e-11));
        let mut reads = station.map(|at| Event { at, time: 1. });
        reads[3].at = v3(1., 1., 0.);
        assert!(ClockLine::through(reads).is_none());
        reads[3].at.z = 1e-12;
        assert!(ClockLine::through(reads).is_none());
        reads[3].at.z = f64::NAN;
        assert!(ClockLine::through(reads).is_none());
        reads[3].at = V3::Z;
        for t in [f64::INFINITY, f64::NAN, 2.01] {
            reads[3].time = t;
            assert!(ClockLine::through(reads).is_none());
        }
    }
}
