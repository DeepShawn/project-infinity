//! Light sent from a static station and crossing its orbital radius again.
//! Clocks are measured in horizon light-crossing times (r_s/c). Coordinate
//! time equals that of a clock at infinity. The station ticks more slowly.
use crate::photon::{self, End, Sample};
use inf_core::m;

#[derive(Clone, Copy, Debug, Default)]
pub struct Fix {
    pub radius: f64,
    pub phi: f64,
    pub time: f64,
    /// Local inward component of the direction, dw/dphi for w = b/r.
    pub inward: f64,
}
#[derive(Debug, Clone, Copy)]
pub struct Return {
    pub impact: f64,
    pub angle: f64,
    pub arrival: Fix,
    /// Proper elapsed time on the clock of the static transmitter.
    pub proper: f64,
    pub closest: f64,
}

/// Local quintic Hermite interpolant of w=b/r. The bending equation
/// gives both endpoint curvatures for free. This also resolves a turn
/// and a return that happen inside the first step of a grazing launch.
fn between(x: f64, v: f64, y: f64, u: f64, h: f64, b: f64) -> impl Fn(f64) -> f64 {
    let gap = y - x;
    let slope0 = v * h;
    let slope1 = u * h;
    let half_curve = |w: f64| 0.5 * h * h * w * (1.5 * w / b - 1.);
    let a = half_curve(x) - 3. * gap + 2. * slope0 + slope1;
    let d = half_curve(y) + 3. * gap - slope0 - 2. * slope1;
    move |t| {
        let q = 1. - t;
        let blend = q * t;
        let cubic = q * (slope0 - gap) - t * (slope1 - gap);
        x + (t * gap + blend * (cubic + blend * (q * a + t * d)))
    }
}

// Integrate dt/dphi = r² / [b (1 - 1/r)] in Schwarzschild coordinates.
// Three-point Gauss–Legendre avoids overweighting the endpoints when
// the time derivative varies rapidly at a distant station.
fn elapsed(b: f64, step: f64, value: &impl Fn(f64) -> f64, fraction: f64) -> f64 {
    let clock = |x: f64| b / (x * x * (1. - x / b));
    let mid = 0.5 * fraction;
    let offset = mid * m::sqrt(3. / 5.);
    step * fraction / 18.
        * (5. * clock(value(mid - offset))
            + 8. * clock(value(mid))
            + 5. * clock(value(mid + offset)))
}

/// The inward half of one turn-and-return orbit, in decreasing order of
/// radius. A moving reader needs a binary search and one partial interval,
/// not a fresh orbit integration or a guess from the rendered polyline.
#[derive(Debug)]
pub struct Inbound {
    samples: Vec<Fix>,
    b: f64,
}

impl Inbound {
    pub fn record(observer: f64, b: f64, mut visit: impl FnMut(Fix)) -> Option<(Return, Self)> {
        let mut samples = Vec::with_capacity(128);
        let path = round_trip(observer, b, |p| {
            if p.inward > 0. {
                samples.push(p);
            }
            visit(p);
        })?;
        let turn = Fix {
            radius: path.closest,
            time: 0.5 * path.arrival.time,
            phi: 0.5 * path.arrival.phi,
            inward: 0.,
        };
        while samples
            .last()
            .is_some_and(|p| p.phi >= turn.phi || p.radius <= turn.radius)
        {
            samples.pop();
        }
        samples.push(turn);
        Some((path, Self { samples, b }))
    }

    /// Read the first crossing of a stationary detector ring. For the second,
    /// subtract this time and azimuth from the full round trip by symmetry.
    /// At periapsis the two crossings coincide, forming one grazing contact.
    pub fn crossing(&self, radius: f64) -> Option<Fix> {
        if !radius.is_finite() {
            return None;
        }
        let hi = self.samples.partition_point(|p| p.radius > radius);
        let &right = self.samples.get(hi)?;
        if radius == right.radius {
            return Some(right);
        }
        let &left = self.samples.get(hi.checked_sub(1)?)?;
        let b = self.b;
        let step = right.phi - left.phi;
        let value = between(
            b / left.radius,
            left.inward,
            b / right.radius,
            right.inward,
            step,
            b,
        );
        let target = b / radius;
        let (mut l, mut r) = (0., 1.);
        for _ in 0..36 {
            let t = 0.5 * (l + r);
            if value(t) < target { l = t } else { r = t }
        }
        let t = 0.5 * (l + r);
        Some(Fix {
            time: left.time + elapsed(b, step, &value, t),
            radius,
            phi: left.phi + step * t,
            inward: m::sqrt((1. - target * target * (1. - 1. / radius)).max(0.)),
        })
    }
}

/// Inward ray with an impact parameter above critical and below the
/// tangential value. Stop at the outward crossing, before tracing to infinity.
/// The callback includes launch and arrival, samples the true clock axis,
/// and is independent of rendering frequency.
pub fn round_trip(observer: f64, b: f64, mut visit: impl FnMut(Fix)) -> Option<Return> {
    if !(3.0..=16.).contains(&observer) || !b.is_finite() {
        return None;
    }
    let lapse = m::sqrt(1. - 1. / observer);
    let sin = b * lapse / observer;
    // Reject an unresolved grazing contact and rays too close to
    // the critical curve for the time integration to certify.
    if b <= photon::CRITICAL + 1e-10 || sin >= 1. - 1e-6 {
        return None;
    }
    let angle = m::asin(sin);
    let mut previous = None::<Sample>;
    let mut time = 0.;
    let mut closest = observer;
    let mut arrival = None;
    let start = b / observer;
    let flight = photon::from_impact(observer, b, |p| {
        if arrival.is_some() {
            return;
        }
        if let Some(q) = previous {
            let (x, y) = (q.inverse * b, p.inverse * b);
            let step = p.phi - q.phi;
            let value = between(x, q.inward, y, p.inward, step, b);
            if q.inward >= 0. && p.inward < 0. {
                let t = q.inward / (q.inward - p.inward);
                closest = closest.min(b / value(t));
            }
            let crossing = p.inward < 0. && y <= start;
            let fraction = if crossing {
                let (mut l, mut r) = (0., 1.);
                for _ in 0..36 {
                    let t = 0.5 * (l + r);
                    if value(t) > start {
                        l = t;
                    } else {
                        r = t;
                    }
                }
                0.5 * (l + r)
            } else {
                1.
            };
            let h = step * fraction;
            time += elapsed(b, step, &value, fraction);
            if crossing {
                let last = Fix {
                    radius: observer,
                    phi: q.phi + h,
                    inward: -m::sqrt((1. - sin) * (1. + sin)),
                    time,
                };
                visit(last);
                arrival = Some(last);
                return;
            }
        }
        previous = Some(p);
        let radius = 1. / p.inverse;
        closest = closest.min(radius);
        visit(Fix {
            radius,
            phi: p.phi,
            inward: p.inward,
            time,
        });
    })?;
    if flight.end != End::Infinity || !time.is_finite() {
        return None;
    }
    Some(Return {
        impact: b,
        angle,
        arrival: arrival?,
        proper: lapse * time,
        closest,
    })
}

/// Angular velocity in Schwarzschild coordinates of a stable prograde
/// circular geodesic. A station at the ISCO (r=3) is marginally stable.
pub fn orbital_rate(r: f64) -> Option<f64> {
    if !r.is_finite() || r < 3. {
        return None;
    }
    Some(m::sqrt(0.5 / r) / r)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Second method. Eliminate the radial turning-point singularity
    // analytically and compute azimuth, coordinate time and periapsis
    // without using the trajectory or its clock samples.
    fn reference(r: f64, b: f64) -> [f64; 3] {
        let (mut lo, mut hi) = (1., m::sqrt(3.));
        for _ in 0..64 {
            let x = 0.5 * (lo + hi);
            if x * x * (1. - x / b) < 1. {
                lo = x;
            } else {
                hi = x;
            }
        }
        let d = m::sqrt(1. - b / (r * lo)) / 8192.;
        let (mut phi, mut time) = (0., 0.);
        for j in 0..=8192 {
            let t = d * j as f64;
            let z = 1. - t * t;
            let w = z * lo;
            let p = 4. / m::sqrt(1. + z - lo / b * (1. + z + z * z));
            let weight = if j == 0 || j == 8192 {
                1.
            } else if j % 2 == 0 {
                2.
            } else {
                4.
            };
            phi += weight * p;
            time += weight * p * b / (w * w * (1. - w / b));
        }
        [phi * d / 3., time * d / 3., b / lo]
    }

    #[test]
    fn the_clock_agrees_with_a_second_integration() {
        let mut worst = [0.0_f64; 3];
        for r in [3., 4., 5., 8., 12., 16.] {
            let limit = r / m::sqrt(1. - 1. / r);
            for pos in [1, 3, 24, 60, 70, 141, 217, 302, 370, 384] {
                let b = photon::CRITICAL
                    + (limit - photon::CRITICAL) * m::pow(10., -(pos as f64) / 48.);
                let mut last = None;
                let mut idx = 0;
                let path = round_trip(r, b, |p| {
                    if let Some(prev) = last {
                        assert!(prev < p.time)
                    }
                    assert!(p.radius <= r + 1e-9 && p.radius > 1.5);
                    idx += 1;
                    last = Some(p.time);
                })
                .unwrap();
                assert!(idx > 2);
                assert_eq!(last, Some(path.arrival.time));
                let real = reference(r, b);
                for (i, value) in [path.arrival.phi, path.arrival.time, path.closest]
                    .into_iter()
                    .enumerate()
                {
                    worst[i] = worst[i].max((value - real[i]).abs());
                }
                assert!(path.proper < path.arrival.time);
            }
        }
        println!("60 flights, worst [azimuth, clock, periapsis] {worst:?}");
        assert!(worst[0] < 1e-6 && worst[1] < 4e-6 && worst[2] < 1e-8);
    }

    #[test]
    fn boundary_and_time_delay_identity() {
        for r in [f64::NAN, 0., 1., 1.5, 2.999] {
            assert!(orbital_rate(r).is_none());
            assert!(round_trip(r, 3., |_| panic!()).is_none());
        }
        assert!(orbital_rate(f64::INFINITY).is_none());
        for b in [f64::NAN, -2., 0., photon::CRITICAL, 6., 1e8] {
            assert!(round_trip(5., b, |_| panic!()).is_none());
        }
        // For fixed radial endpoints Fermat's principle gives dT/dφ=b.
        for b in [2.60, 2.7, 3., 4., 5.] {
            let a = round_trip(5., b - 1e-5, |_| {}).unwrap().arrival;
            let d = round_trip(5., b + 1e-5, |_| {}).unwrap().arrival;
            let ratio = (a.time - d.time) / (a.phi - d.phi);
            assert!((ratio - b).abs() < 2e-6, "{b} {ratio}");
        }
    }
}
