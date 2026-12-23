//! Orbits: elements from a state, states from elements.

use inf_core::{V3, V4, m, v3};

#[derive(Clone, Copy, Debug)]
pub struct Elements { /// Semi-major axis (negative for a hyperbola).
    pub a: f64, pub e: f64, pub inc: f64, pub period: f64, pub peri: V3, pub normal: V3 }

/// Kepler elements of relative position `r` and velocity `v` around `mu = G(M+m)`.
pub fn elements(r: V3, v: V3, mu: f64) -> Elements {
    let h = r.cross(v);
    let rl = r.len();
    let ev = v.cross(h) / mu - r / rl;
    let a = 1.0 / (2.0 / rl - v.len2() / mu);
    let e = ev.len();
    Elements { a, e, inc: m::acos(h.y / h.len().max(1e-300)), period: if a > 0.0 { m::TAU * (a * a * a / mu).sqrt() } else { f64::INFINITY }, peri: if e > 1e-9 { ev / e } else { r / rl }, normal: h.norm() }
}
/// Position and velocity for an orbit in a plane tilted by `inc` about the x-axis direction `node`.
pub fn state(a: f64, e: f64, inc: f64, node: f64, arg: f64, mean: f64, mu: f64) -> (V3, V3) {
    // Newton's method for Kepler's equation; the starting guess is safe for e < 1.
    let mut ea = mean + e * m::sin(mean);
    for _ in 0..12 { let (s, c) = m::sincos(ea); ea -= (ea - e * s - mean) / (1.0 - e * c) }
    let (s, c) = m::sincos(ea);
    let b = (1.0 - e * e).max(0.0).sqrt();
    let (x, y) = (a * (c - e), a * b * s);
    let n = (mu / (a * a * a)).sqrt() / (1.0 - e * c);
    let (vx, vy) = (-a * s * n, a * b * c * n);
    let (sa, ca) = m::sincos(arg);
    let (si, ci) = m::sincos(inc);
    let (sn, cn) = m::sincos(node);
    // The reference plane is xz, with y up; orbits run counter-clockwise seen from above.
    let f = |x: f64, y: f64| {
        let (p, q) = (x * ca - y * sa, x * sa + y * ca);
        let (u, up, w) = (p, q * si, q * ci);
        v3(u * cn - w * sn, up, -(u * sn + w * cn))
    };
    (f(x, y), f(vx, vy))
}
/// Speed of a circular orbit at distance `r` when the pull of the centre is `accel`.
pub fn circular_speed(r: f64, accel: f64) -> f64 { (r * accel.max(0.0)).sqrt() }
/// A direction perpendicular to `d`, going around +y the way everything else does.
pub fn prograde(d: V4) -> V4 { let t = V3::Y.cross(d.xyz()); if t.len2() > 1e-18 { t.norm().ext(0.0) } else { V4::X } }

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::Rng;
    #[test] fn elements_and_states_are_inverse() {
        let mut r = Rng::new(1);
        for _ in 0..300 {
            let (a, e, i) = (r.range(0.3, 40.0), r.range(0.0, 0.93), r.range(0.0, 1.5));
            let mu = 39.478;
            let (p, v) = state(a, e, i, r.range(0.0, 6.0), r.range(0.0, 6.0), r.range(0.0, 6.0), mu);
            let q = elements(p, v, mu);
            assert!((q.a / a - 1.0).abs() < 1e-9 && (q.e - e).abs() < 1e-9 && (q.inc - i).abs() < 1e-7, "{q:?} {a} {e} {i}");
        }
    }
    #[test] fn prograde_agrees_with_generated_orbits() {
        let (p, v) = state(1.0, 0.0, 0.0, 0.3, 0.0, 0.7, 1.0);
        assert!(prograde(p.ext(0.0)).xyz().dot(v.norm()) > 0.999);
    }
}
