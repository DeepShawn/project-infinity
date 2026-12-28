//! Null geodesics seen from a static observer outside a Schwarzschild horizon.
//! Lengths are in Schwarzschild radii. The orbit lies in the plane of the
//! observer, the hole and the initial ray. Phi is azimuth in this plane;
//! it is **not** the elapsed time of flight.
use inf_core::m;
mod precise;

/// Critical impact parameter for an observer at infinity.
pub const CRITICAL: f64 = 2.598_076_211_353_316;

/// A finite precision observation may stop short of the exit. In particular
/// a ray asymptotic to the photon sphere never crosses either boundary.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum End {
    Horizon,
    Infinity,
    Unresolved,
}

#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub phi: f64,
    /// Inverse radius. 0 is infinity, 1 the horizon.
    pub inverse: f64,
    /// Radial component of the unit local direction, positive towards the hole.
    pub inward: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Flight {
    pub impact: f64,
    pub end: End,
    pub last: Sample,
}

/// Angular radius of the shadow, measured from the inward direction in
/// the rest frame of the observer. Below r = 1.5 it exceeds a hemisphere.
pub fn shadow(observer: f64) -> Option<f64> {
    if !(observer.is_finite() && observer > 1.) {
        return None;
    }
    // 1 - b_c² (r - 1)/r³ = (r - 3/2)² (r + 3)/r³. Avoid losing the
    // sign and precision of the cosine just above and below the light ring.
    let u = 1. / observer;
    let s = CRITICAL * u * m::sqrt((observer - 1.) / observer);
    let c = ((observer - 1.5) / observer) * m::sqrt(1. + 3. * u);
    Some(m::atan2(s, c))
}

/// Fourth-order Runge–Kutta–Nyström step for w = b/r, w' = v.
/// w'' = -w + 3 w² / (2 b). No division by the vanishing radial
/// speed at the periapsis.
#[inline]
fn advance(x: f64, v: f64, k: f64, h: f64) -> (f64, f64) {
    let acc = |w| w * (k * w - 1.);
    let a = acc(x);
    let mid = acc(x + 0.5 * h * (v + 0.25 * h * a));
    let far = acc(x + h * (v + 0.5 * h * mid));
    (
        x + h * (v + h / 6. * (a + 2. * mid)),
        v + h / 6. * (a + 4. * mid + far),
    )
}

// Track the displacement from the exact incoming critical ray. For
// u=1/r and f=(u-2/3)*sqrt(u+1/3), the geodesic equation is u''=f*f'.
// The coordinate z=u'+f obeys z'=f'*z. A tiny positive displacement
// cannot change into a negative one through subtraction at the turn.
fn rim_step(u: f64, z: f64, h: f64) -> (f64, f64) {
    let slope = |u: f64, z: f64| {
        let r = m::sqrt(1. / 3. + u);
        (z - (u - 2. / 3.) * r, 1.5 * u * z / r)
    };
    let (a, b) = slope(u, z);
    let (c, d) = slope(u + 0.5 * h * a, z + 0.5 * h * b);
    let (e, f) = slope(u + 0.5 * h * c, z + 0.5 * h * d);
    let (g, j) = slope(u + h * e, z + h * f);
    (
        u + h / 6. * (a + 2. * (c + e) + g),
        z + h / 6. * (b + 2. * (d + f) + j),
    )
}

fn along_rim(mut s: Sample, b: f64, mut z: f64, mut visit: impl FnMut(Sample)) -> Flight {
    let step = |u: f64, z: f64, h: f64| {
        let (a, c) = rim_step(u, z, 0.5 * h);
        rim_step(a, c, 0.5 * h)
    };
    let h = 1. / 128.;
    for _ in 0..5120 {
        let (u, next) = step(s.inverse, z, h);
        if u <= 0. || u >= 1. {
            let hit = u >= 1.;
            let mut lo = 0.;
            let mut hi = h;
            for _ in 0..32 {
                let mid = 0.5 * (lo + hi);
                if (0.0..1.).contains(&step(s.inverse, z, mid).0) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            s = Sample {
                phi: s.phi + 0.5 * (lo + hi),
                inverse: if hit { 1. } else { 0. },
                inward: if hit { 1. } else { -1. },
            };
            visit(s);
            return Flight {
                last: s,
                impact: b,
                end: if hit { End::Horizon } else { End::Infinity },
            };
        }
        z = next;
        s = Sample {
            phi: s.phi + h,
            inverse: u,
            inward: b * (z - (u - 2. / 3.) * m::sqrt(u + 1. / 3.)),
        };
        visit(s);
        if z == 0. && (u - 2. / 3.).abs() < 1e-7 {
            break;
        }
    }
    Flight {
        last: s,
        impact: b,
        end: End::Unresolved,
    }
}

/// Trace in the positive azimuthal direction, including both endpoints.
/// The local launch angle is measured from the inward radial in [0, π].
/// The callback need not keep the path. There are at most 5,122 samples.
/// The representable value returned by [shadow] denotes the critical
/// ray itself. Supply an offset with [trace_offset] to resolve finer gaps.
pub fn trace(observer: f64, angle: f64, visit: impl FnMut(Sample)) -> Option<Flight> {
    launch(observer, angle, None, visit)
}

/// Launch at a signed angular distance from the critical cone. Keeping
/// this small number separate prevents rounding it away against the
/// absolute direction. Positive offsets are on the escaping side.
pub fn trace_offset(observer: f64, offset: f64, visit: impl FnMut(Sample)) -> Option<Flight> {
    launch(observer, shadow(observer)? + offset, Some(offset), visit)
}

fn launch(
    observer: f64,
    angle: f64,
    offset: Option<f64>,
    mut visit: impl FnMut(Sample),
) -> Option<Flight> {
    if !(1.000_001..=1e12).contains(&observer) || !(0.0..=m::PI).contains(&angle) {
        return None;
    }
    let (s, v) = m::sincos(angle);
    let b = observer * s / m::sqrt((observer - 1.) / observer);
    let mut last = Sample {
        phi: 0.,
        inverse: 1. / observer,
        inward: v,
    };
    visit(last);
    if b < 1e-12 || angle == m::PI {
        let falling = v > 0.;
        last.inverse = if falling { 1. } else { 0. };
        visit(last);
        return Some(Flight {
            impact: if angle == m::PI { 0. } else { b },
            end: if falling { End::Horizon } else { End::Infinity },
            last,
        });
    }
    // z=cos(a)/b - cos(shadow)/CRITICAL. The sine difference retains
    // the sign and size even when both terms would round to the same value.
    let delta = match offset {
        Some(d) => -d,
        None => shadow(observer)? - angle,
    };
    let sine = if offset.is_none() && delta != 0. && delta.abs() < 1e-4 {
        precise::difference(observer, angle)
    } else {
        m::sin(delta)
    };
    let z = sine / (CRITICAL * s);
    Some(propagate(observer, b, z, last, visit))
}

/// Launch inwards from an exterior station with the actual binary64
/// impact parameter. Passing through asin first can discard a substantial
/// fraction of the distance to the separatrix on a many-turn trajectory.
pub(super) fn from_impact(observer: f64, b: f64, mut visit: impl FnMut(Sample)) -> Option<Flight> {
    if !(3.0..=16.).contains(&observer) || !b.is_finite() || b <= CRITICAL {
        return None;
    }
    let u = 1. / observer;
    let s = b * m::sqrt(1. - u) / observer;
    if s >= 1. {
        return None;
    }
    let v = m::sqrt((1. - s) * (1. + s));
    let first = Sample {
        phi: 0.,
        inverse: u,
        inward: v,
    };
    // z = v/b - cos(shadow)/b_c. Multiply by the conjugate so the
    // small difference is confined to a single fused multiply-add.
    let sum = v / b + (2. / 3. - u) * m::sqrt(u + 1. / 3.);
    let z = (-4. * b).mul_add(b, 27.) / (27. * b * b * sum);
    visit(first);
    Some(propagate(observer, b, z, first, visit))
}

fn propagate(
    observer: f64,
    b: f64,
    z: f64,
    mut last: Sample,
    mut visit: impl FnMut(Sample),
) -> Flight {
    if z.abs() < 0.001 {
        return along_rim(last, b, z, visit);
    }
    let mut v = last.inward;
    let mut x = b / observer;
    let k = 1.5 / b;
    let h = (1.0_f64 / 128.).min(b / 32.);
    let bc = (CRITICAL - b) * (CRITICAL + b) * (4. / 27.);
    for _ in 0..5120 {
        let (y, u) = advance(x, v, k, h);
        if y <= 0. || y >= b {
            // Resolve the last fraction of the step against the same ODE.
            let hit = y >= b;
            let mut lo = 0.;
            let mut hi = h;
            for _ in 0..32 {
                let dt = 0.5 * (lo + hi);
                let (w, _) = advance(x, v, k, dt);
                if (0.0..b).contains(&w) {
                    lo = dt;
                } else {
                    hi = dt;
                }
            }
            last = Sample {
                phi: last.phi + 0.5 * (lo + hi),
                inverse: if hit { 1. } else { 0. },
                inward: if hit { 1. } else { -1. },
            };
            visit(last);
            return Flight {
                impact: b,
                end: if hit { End::Horizon } else { End::Infinity },
                last,
            };
        }
        x = y;
        v = u;
        // Project once per step onto the energy integral while approaching
        // the unstable orbit. Near an ordinary turning point evolve the
        // signed velocity directly, with no square-root branch switch.
        let d = x - (2. / 3.) * b;
        if b < 4. && u.abs() > 0.002 {
            v = m::sqrt((bc + d * d * (x / b + 1. / 3.)).max(0.)).copysign(u);
        }
        last = Sample {
            phi: last.phi + h,
            inverse: x / b,
            inward: v,
        };
        visit(last);
    }
    Flight {
        impact: b,
        end: End::Unresolved,
        last,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A second method with no ODE stepper. Locate the outer turning radius,
    // factor the cubic and set w = w_turn (1 - t²) to remove the singularity.
    // Integrate each leg separately, right out to infinity.
    fn quadrature(b: f64, observer: f64) -> f64 {
        let (mut lo, mut hi) = (1., m::sqrt(3.));
        for _ in 0..60 {
            let w = 0.5 * (lo + hi);
            if w * w * (1. - w / b) < 1. {
                lo = w;
            } else {
                hi = w;
            }
        }
        let eval = |t: f64| {
            let z = 1. - t * t;
            2. / m::sqrt(1. + z - lo / b * (1. + z * (1. + z)))
        };
        let leg = |span: f64| {
            let dx = span / 2048.;
            let mut total = eval(0.) + eval(span);
            for i in 1..2048 {
                total += (if i % 2 == 0 { 2. } else { 4. }) * eval(dx * i as f64);
            }
            total * dx / 3.
        };
        leg(1.) + leg(m::sqrt(1. - b / (observer * lo)))
    }

    #[test]
    fn quadrature_down_to_one_millionth_above_the_critical_ring() {
        let mut worst: f64 = 0.;
        let mut count = 0;
        for r in [1.65, 2., 3., 5., 75., 800., 1e6] {
            let scale = m::sqrt(1. - 1. / r) / r;
            for b in [
                CRITICAL * 1.000_001,
                CRITICAL * 1.00001,
                CRITICAL * 1.001,
                2.60,
                3.,
                4.,
                5.,
                16.,
                28.,
                200.,
            ] {
                if scale * b >= 1. {
                    continue;
                }
                let mut n = 0;
                let t = trace(r, m::asin(b * scale), |s| {
                    n += 1;
                    assert!((0.0..=1.).contains(&s.inverse));
                    let x = b * s.inverse;
                    let invariant = s.inward * s.inward + x * x * (1. - s.inverse);
                    assert!((invariant - 1.).abs() < 2e-8, "{r} {b} {invariant}");
                })
                .unwrap();
                assert!(n <= 5122);
                assert_eq!(t.end, End::Infinity, "{t:?}");
                let ref_phi = quadrature(b, r);
                let abs = (ref_phi - t.last.phi).abs();
                worst = worst.max(abs);
                count += 1;
                assert!(abs < 2e-7, "{r} {b} {ref_phi} {abs:e} {t:?}");
            }
        }
        println!("{count} escaping rays, worst angular error {worst:e}");
    }

    #[test]
    fn shadow_on_both_sides_of_the_photon_sphere() {
        for r in [
            1.000_01, 1.04, 1.21, 1.49, 1.49999, 1.5, 1.50001, 1.51, 2., 5., 34., 80., 1e6,
        ] {
            let a = shadow(r).unwrap();
            let d = a.min(m::PI - a) * 1e-5;
            for (angle, expected) in [
                (0., End::Horizon),
                (a - d, End::Horizon),
                (a, End::Unresolved),
                (a + d, End::Infinity),
                (m::PI, End::Infinity),
            ] {
                let flight = trace(r, angle, |_| {}).unwrap();
                assert_eq!(flight.end, expected, "{r} {angle} {flight:?}");
            }
        }
    }

    #[test]
    fn absolute_and_relative_launch_angles_have_distinct_precision() {
        let r = 1.000001;
        let rim = shadow(r).unwrap();
        let micro = 1e-18;
        assert_eq!(rim + micro, rim);
        assert_eq!(trace(r, rim, |_| {}).unwrap().end, End::Unresolved);
        for (sign, end) in [(-1., End::Horizon), (1., End::Infinity)] {
            let ray = trace_offset(r, sign * micro, |_| {}).unwrap();
            assert_eq!(ray.end, end);
            assert!(ray.last.phi > 5. * m::TAU);
        }
        assert!(trace_offset(r, f64::NAN, |_| panic!()).is_none());
        assert!(trace_offset(1., 0., |_| panic!()).is_none());
        assert!(trace_offset(r, m::PI, |_| panic!()).is_none());
    }

    #[test]
    fn the_two_sides_of_the_critical_orbit_do_not_exchange_rays() {
        let mut count = 0_u32;
        let mut worst = 0.0_f64;
        for j in 0..512 {
            let f = j as f64 / 512.;
            let delta = m::pow(10., -14. + 13.5 * f);
            for r in [1. + m::pow(10., -6. + 18. * f), 1.5 - delta, 1.5 + delta] {
                let rim = shadow(r).unwrap();
                for i in -14_i32..=14 {
                    let d = m::pow(10., -f64::from(i.abs())) * rim.min(m::PI - rim);
                    let a = rim + f64::from(i.signum()) * d;
                    // At a few distances just outside the horizon even
                    // the next chosen angle rounds to the same f64.
                    let expected = if a == rim {
                        End::Unresolved
                    } else if a < rim {
                        End::Horizon
                    } else {
                        End::Infinity
                    };
                    let b = r * m::sin(a) / m::sqrt((r - 1.) / r);
                    let t = trace(r, a, |s| {
                        let x = b * s.inverse;
                        let invariant = s.inward * s.inward + x * x * (1. - s.inverse);
                        assert!(invariant.is_finite() && (0.0..=1.).contains(&s.inverse));
                        worst = worst.max((invariant - 1.).abs());
                    })
                    .unwrap();
                    assert_eq!(t.end, expected, "r={r} angle={a} offset={i} {t:?}");
                    count += 1;
                }
            }
        }
        eprintln!("rim: {count} rays, worst energy residual {worst:e}");
        assert_eq!(count, 44544);
        assert!(worst < 2e-8);
    }

    #[test]
    fn far_observer_recovers_einstein_deflection_and_radial_limits() {
        for b in [1e3, 1e4, 1e5] {
            let a = m::asin(b / 1e12 * m::sqrt(1. - 1e-12));
            let t = trace(1e12, a, |_| {}).unwrap();
            let ratio = (t.last.phi + a - m::PI) * b / 2.;
            assert!((ratio - 1.).abs() < 0.002, "{b} {ratio}");
        }
        for (r, a) in [
            (f64::NAN, 0.),
            (1., 0.5),
            (0., 1.),
            (2., -1.),
            (2., f64::INFINITY),
            (2., m::PI + 0.01),
        ] {
            assert!(trace(r, a, |_| panic!()).is_none());
        }
        assert!(shadow(1.).is_none());
        assert!(shadow(f64::INFINITY).is_none());
    }
}
