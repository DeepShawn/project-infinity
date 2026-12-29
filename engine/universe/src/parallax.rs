//! Two positions on an orbit, one stationary source, a small angle.
//! Work entirely in the observer system's frame, in AU, before projection.
use inf_core::{V3, m};

pub const ARCSEC: f64 = 180. * 3600. / m::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub eye: V3,
    pub ray: V3,
}

impl Sight {
    pub fn at(eye: V3, target: V3) -> Self {
        Self {
            eye,
            ray: (target - eye).norm(),
        }
    }

    /// Unsigned separation in arcseconds. acos(dot) loses small angles.
    pub fn angle(self, other: Self) -> f64 {
        m::atan2(self.ray.cross(other.ray).len(), self.ray.dot(other.ray)) * ARCSEC
    }

    /// Position on the first sight line under a proposed distance from
    /// the origin. We only use this for objects outside the observer orbit.
    pub fn predict(self, radius: f64) -> Option<V3> {
        let u = self.ray.norm();
        let r2 = radius * radius;
        if !(radius > 0. && r2.is_finite() && r2 > self.eye.len2() && u.len2() > 0.) {
            return None;
        }
        let along = self.eye.dot(u);
        let range = (along * along + (r2 - self.eye.len2())).sqrt() - along;
        Some(self.eye + u * range)
    }

    /// Triangulate the intersection in space without the cancellation in
    /// 1 - cos²(theta). Reject backwards rays and inconsistent sight lines.
    pub fn meet(self, other: Self) -> Option<V3> {
        let u = self.ray.norm();
        let v = other.ray.norm();
        let n = u.cross(v);
        let scale = n.len2();
        if scale < 1e-20 {
            return None;
        }
        let b = other.eye - self.eye;
        let t = b.cross(v).dot(n) / scale;
        let s = b.cross(u).dot(n) / scale;
        if !(t > 0. && s > 0. && t.is_finite() && s.is_finite()) {
            return None;
        }
        let p = u * t;
        let q = b + v * s;
        // Allow round-off over the entire light-year range, not a false intersection.
        if (p - q).len() > 1e-12 * t.max(s) {
            return None;
        }
        Some(self.eye + (p + q) * 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::v3;

    #[test]
    fn a_parsec_from_one_au() {
        let source = V3::Z / m::tan(1. / ARCSEC);
        let first = Sight::at(V3::X, source);
        let last = Sight::at(-V3::X, source);
        assert!((first.angle(last) - 2.).abs() < 1e-12);
        for (a, b) in [(first, last), (last, first)] {
            assert!((a.meet(b).unwrap() - source).len() < 1e-8);
            let guess = a.predict(source.len()).unwrap();
            assert!((guess - source).len() < 1e-8);
            assert!((b.angle(Sight::at(b.eye, guess))) < 1e-9);
            assert!(b.angle(Sight::at(b.eye, a.predict(source.len() * 0.5).unwrap())) > 1.99);
        }
    }

    #[test]
    fn tiny_angle_with_a_large_radial_component() {
        let target = v3(537_000., -901_000., 19_000.);
        let a = Sight::at(v3(1., 2., -3.), target);
        let b = Sight::at(a.eye + target.norm() * 3. + v3(0., 0., 0.035), target);
        assert!(a.angle(b) > 0.006 && a.angle(b) < 0.008);
        assert!((a.meet(b).unwrap() - target).len() < 0.01);
        assert!((b.predict(target.len()).unwrap() - target).len() < 1e-8);
    }

    #[test]
    fn no_false_fix() {
        let a = Sight::at(V3::X, V3::ZERO);
        for b in [
            a,
            Sight::at(-V3::X, V3::ZERO),
            Sight::at(V3::Y, V3::Y * 2.),
            Sight::at(V3::Y, V3::Y),
            Sight::at(V3::Y + V3::Z, V3::Z),
            Sight::at(V3::Y, V3::splat(f64::NAN)),
        ] {
            assert_eq!(a.meet(b), None);
        }
        for radius in [0., -2., 0.3, 1., f64::INFINITY, f64::NAN] {
            assert_eq!(a.predict(radius), None);
        }
    }
}
