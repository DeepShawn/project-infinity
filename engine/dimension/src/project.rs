//! Seeing all of a 4D shape at once: central and stereographic projection to three dimensions.

use inf_core::{M4, V3, V4};

/// Perspective from an eye on the ana axis at distance `eye` (> circumradius): nearer cells look
/// larger, which is why a tesseract appears as a cube inside a cube. Also returns the depth.
pub fn perspective(frame: &M4, eye: f64, p: V4) -> (V3, f64) {
    let q = frame.tmul_v(p);
    (q.xyz() * (eye / (eye - q.w).max(1e-3)), q.w)
}
/// Conformal projection of the unit 3-sphere from its ana pole; straight edges become circles.
pub fn stereographic(frame: &M4, p: V4) -> (V3, f64) {
    let q = frame.tmul_v(p).norm();
    (q.xyz() / (1.0 - q.w).max(1e-3), q.w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::{Rng, v4};
    #[test] fn a_tesseract_shows_a_cube_inside_a_cube() {
        let near = perspective(&M4::ID, 3.0, v4(1.0, 1.0, 1.0, 1.0)).0.x;
        let far = perspective(&M4::ID, 3.0, v4(1.0, 1.0, 1.0, -1.0)).0.x;
        assert!((near / far - 2.0).abs() < 1e-12);
    }
    #[test] fn stereographic_projection_keeps_angles() {
        let mut r = Rng::new(3);
        for _ in 0..50 {
            let p = r.unit4();
            if p.w > 0.7 { continue }
            let t = |r: &mut Rng| { let v = r.unit4(); (v - p * v.dot(p)).norm() };
            let (a, b) = (t(&mut r), t(&mut r));
            let h = 1e-6;
            let f = |v: V4| (stereographic(&M4::ID, p + v * h).0 - stereographic(&M4::ID, p - v * h).0).norm();
            assert!((f(a).dot(f(b)) - a.dot(b)).abs() < 1e-6);
        }
    }
}
