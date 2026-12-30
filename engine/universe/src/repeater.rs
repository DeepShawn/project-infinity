//! One pulse between a moving transmitter/receiver and a fixed ideal repeater.
//! Use one inertial frame, a single distance unit and a single unit of time.
//! The supplied ephemeris must be continuous and subluminal over the interval.
//! Under that contract the outgoing front meets the receiver at most once.
use inf_core::V3;

#[derive(Debug, Clone, Copy)]
pub struct Repeater {
    pub at: V3,
    pub speed: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct RoundTrip {
    pub departure: f64,
    pub start: V3,
    pub reflection: f64,
    pub arrival: f64,
    pub finish: V3,
}

impl Repeater {
    /// Solve the light cone, not twice the initial range. Cold starts use
    /// fixed-point iteration, very fast receivers fall back to bisection.
    pub fn send(
        self,
        departure: f64,
        until: f64,
        receiver: impl Fn(f64) -> V3,
    ) -> Option<RoundTrip> {
        if !(self.speed.is_finite()
            && self.speed > 0.
            && departure.is_finite()
            && until.is_finite()
            && departure < until)
        {
            return None;
        }
        let start = receiver(departure);
        let out = (self.at - start).len() / self.speed;
        let reflection = departure + out;
        if !(reflection > departure && reflection < until) {
            return None;
        }

        let mut lo = reflection;
        let mut hi = until;
        let mut t = (reflection + out).min(until);
        // Keep the solve in epoch coordinates. At a date of 12000 years,
        // one ULP corresponds to roughly 57 microseconds.
        for i in 0..72 {
            let finish = receiver(t);
            let distance = (finish - self.at).len();
            let when = reflection + distance / self.speed;
            if !(distance.is_finite() && distance > 0. && when.is_finite()) {
                return None;
            }
            let tol = 4. * f64::EPSILON * t.abs().max(reflection.abs()).max(1.);
            if (t - when).abs() <= tol && t > reflection {
                return Some(RoundTrip {
                    departure,
                    start,
                    reflection,
                    arrival: t,
                    finish,
                });
            }
            if t < when {
                if t == until {
                    return None;
                }
                lo = t;
            } else {
                hi = t;
            }
            let next = if i < 8 {
                when.clamp(lo, hi)
            } else {
                lo + (hi - lo) * 0.5
            };
            if next == t {
                return None;
            }
            t = next;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_pulses_keep_absolute_time() {
        let relay = Repeater {
            at: V3::X * 3.25,
            speed: 1.,
        };
        let mut t = 11440.5;
        for i in 1..=32 {
            let q = relay.send(t, 12000., |_| V3::ZERO).unwrap();
            assert_eq!(q.reflection, t + 3.25);
            t = q.arrival;
            assert_eq!(t, 11440.5 + f64::from(i) * 6.5);
        }
    }

    #[test]
    fn moving_away_and_approaching() {
        let station = Repeater {
            at: V3::ZERO,
            speed: 1.,
        };
        for v in [-0.95, -0.2, 0., 0.2, 0.99, 0.9999] {
            let q = station
                .send(1., 30000., |t| V3::Y * (1. + v * (t - 1.)))
                .unwrap();
            let delay = 2. / (1. - v);
            assert!((q.arrival - 1. - delay).abs() < 2e-10 * delay);
            assert_eq!(q.reflection, 2.);
        }
    }

    #[test]
    fn transverse_near_light_speed_and_nonstandard_units() {
        let station = Repeater {
            at: V3::X * 21.,
            speed: 4.,
        };
        let v = 3.99;
        let q = station
            .send(0., 1000., |t| V3::X * 25. + V3::Y * (v * t))
            .unwrap();
        let expected = 2. / (1. - (v / 4.) * (v / 4.));
        assert!((q.arrival - expected).abs() < 1e-9);
        assert!(((q.finish - station.at).len() - 4. * (q.arrival - q.reflection)).abs() < 1e-10);
    }

    #[test]
    fn requires_a_distinct_emitter_and_a_reachable_return() {
        let mut r = Repeater {
            at: V3::X,
            speed: 1.,
        };
        assert!(r.send(0., 2., |_| V3::ZERO).is_some());
        assert!(r.send(0., 1.999999, |_| V3::ZERO).is_none());
        assert!(r.send(0., 3000., |t| V3::X * -t).is_none());
        assert!(r.send(0., 4., |_| V3::X).is_none());
        assert!(r.send(0., 4., |_| V3::X * f64::NAN).is_none());
        for speed in [0., -1., f64::INFINITY, f64::NAN] {
            r.speed = speed;
            assert!(r.send(0., 4., |_| V3::ZERO).is_none());
        }
    }
}
