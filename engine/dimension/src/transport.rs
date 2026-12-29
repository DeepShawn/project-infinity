//! Geodesics and parallel transport on a unit 3-sphere embedded in R⁴.
//!
//! A transported tangent has zero covariant derivative. Its ambient
//! derivative along a great circle is radial, so only the component in
//! the plane of that circle rotates. Normalising an interpolated chord
//! would not give the same speed along the curve.
use inf_core::{Quat, V4, m, v3, v4};

/// A smooth tangent frame on the 3-sphere, including both poles. Here
/// the four coordinates are (real,i,j,k), and the frame is p*i,p*j,p*k.
pub fn compass(p: V4, tangent: V4) -> [f64; 3] {
    let (r, i, j, k) = (p.x, p.y, p.z, p.w);
    [v4(-i, r, k, -j), v4(-j, -k, r, i), v4(-k, j, -i, r)].map(|v| tangent.dot(v))
}

#[derive(Clone, Copy, Debug)]
pub struct Arc3 {
    origin: V4,
    along: V4,
    angle: f64,
}

impl Arc3 {
    /// The shorter great-circle arc. Antipodes have no canonical choice
    /// of plane. Near that singularity the caller must add a waypoint.
    pub fn between(from: V4, to: V4) -> Option<Self> {
        let (a, b) = (from.norm(), to.norm());
        if !(a.len2() > 0.99 && b.len2() > 0.99) {
            return None;
        }
        let d = a.dot(b);
        let u = b - a * d;
        let r = u.len();
        if r < 1e-10 {
            return (d > 0.).then_some(Self {
                origin: a,
                along: V4::ZERO,
                angle: 0.,
            });
        }
        // Re-orthogonalise when the two directions are nearly parallel.
        let u = u / r;
        Some(Self {
            origin: a,
            along: (u - a * u.dot(a)).norm(),
            angle: m::atan2(r, d),
        })
    }

    /// Angular length in radians on the unit sphere.
    pub fn angle(self) -> f64 {
        self.angle
    }

    /// Continuous spin lift from the identity in the left-invariant
    /// frame p*i, p*j, p*k. On p exp(tA) a parallel vector v satisfies
    /// v' = -[A,v]/2. The rotor is exp(-tA/2), including its sign.
    /// Left multiply earlier rotors. Never canonicalise the sign when
    /// comparing coherent paths, even if the final axes are identical.
    pub fn spin(self, fraction: f64) -> Option<Quat> {
        if !(0.0..=1.0).contains(&fraction) {
            return None;
        }
        if self.angle == 0. {
            return Some(Quat::ID);
        }
        let [i, j, k] = compass(self.origin, self.along);
        Some(Quat::axis_angle(v3(i, j, k), -fraction * self.angle))
    }

    /// Position and transported tangent at a fraction of the arc length.
    /// Preserve the length of the input tangent, including zero.
    pub fn sample(self, tangent: V4, fraction: f64) -> Option<(V4, V4)> {
        let length = tangent.len();
        if !(0.0..=1.0).contains(&fraction)
            || !length.is_finite()
            || tangent.dot(self.origin).abs() > 1e-9 * length
        {
            return None;
        }
        let (s, c) = m::sincos(fraction * self.angle);
        let point = self.origin * c + self.along * s;
        let velocity = self.along * c - self.origin * s;
        let arrow = tangent + (velocity - self.along) * tangent.dot(self.along);
        Some((point, arrow))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, Polytope};
    #[test]
    fn the_lift_agrees_with_all_three_transported_axes_off_the_lattice() {
        for p in [V4::Y, V4::W, v4(-5., 1., 6., 8.).norm()] {
            for q in [V4::Z, -V4::X, v4(0., -3., -3., 2.).norm()] {
                let forward = Arc3::between(p, q).unwrap();
                let reverse = Arc3::between(q, p).unwrap();
                let both = reverse.spin(1.).unwrap() * forward.spin(1.).unwrap();
                assert!(both.dot(Quat::ID) > 1. - 1e-13);
                for raw in [V4::Z, V4::X, V4::Y, V4::W] {
                    let v = raw - p * p.dot(raw);
                    let [x, y, z] = compass(p, v);
                    for step in 0..=13 {
                        let t = f64::from(step) / 13.;
                        let (a, b) = forward.sample(v, t).unwrap();
                        let [i, j, k] = compass(a, b);
                        let lifted = forward.spin(t).unwrap().rot(v3(x, y, z));
                        assert!((lifted - v3(i, j, k)).len() < 2e-13);
                    }
                }
            }
        }
        let flat = Arc3::between(V4::X, V4::X).unwrap();
        assert_eq!(flat.spin(0.3).unwrap().w, 1.);
        assert!(flat.spin(f64::NAN).is_none() && flat.spin(-0.01).is_none());
    }

    #[test]
    fn a_great_circle_restores_the_axes_and_reverses_the_spin() {
        let mut previous = V4::X;
        let mut spin = Quat::ID;
        for wanted in [-1., 1.] {
            for next in [V4::Y, -V4::X, -V4::Y, V4::X] {
                spin = Arc3::between(previous, next).unwrap().spin(1.).unwrap() * spin;
                previous = next;
            }
            assert!((spin.w - wanted).abs() < 1e-13);
            assert!((spin.rot(v3(0., 0., 1.)) - v3(0., 0., 1.)).len() < 1e-13);
        }
    }

    #[test]
    fn ambiguous_and_degenerate_paths_are_explicit() {
        assert!(Arc3::between(V4::X, -V4::X).is_none());
        assert!(Arc3::between(V4::X, -V4::X + V4::Y * 1e-12).is_none());
        assert!(Arc3::between(V4::ZERO, V4::Z).is_none());
        assert!(Arc3::between(V4::W, V4::splat(f64::NAN)).is_none());
        let here = Arc3::between(V4::W, V4::W * 3.).unwrap();
        assert_eq!(here.angle(), 0.);
        assert_eq!(here.sample(V4::X, 0.6), Some((V4::W, V4::X)));
        assert!(here.sample(V4::W, 0.).is_none());
        assert!(here.sample(V4::X, -1.).is_none());
        assert!(here.sample(V4::X, f64::NAN).is_none());
        assert!(here.sample(V4::X * f64::INFINITY, 1.).is_none());
        let short = Arc3::between(V4::W, -V4::W + V4::X * 1e-7).unwrap();
        let (q, t) = short.sample(V4::X, 1.).unwrap();
        assert!((q + V4::W - V4::X * 1e-7).len() < 1e-13);
        assert!(t.dot(q).abs() < 1e-12 && t.x < -0.999);
    }

    #[test]
    fn geodesic_transport_keeps_norm_and_reverses_on_every_edge() {
        let cell = Polytope::new(Kind::Cell24);
        for [a, b] in cell.edges {
            let p = cell.verts[usize::from(a)];
            let q = cell.verts[usize::from(b)];
            let arc = Arc3::between(p, q).unwrap();
            assert!((arc.angle() - m::PI / 3.).abs() < 1e-12);
            for axis in V4::AXES {
                let arrow = (axis - p * p.dot(axis)) * 5.2;
                for i in 0..=16 {
                    let t = f64::from(i) / 16.;
                    let (x, y) = arc.sample(arrow, t).unwrap();
                    assert!((x.len() - 1.).abs() < 1e-13);
                    assert!(x.dot(y).abs() < 1e-13);
                    assert!((y.len() - arrow.len()).abs() < 1e-13);
                    assert!((x.dot(p) - m::cos(t * arc.angle())).abs() < 1e-13);
                    // Closed form on the unit sphere, independent of the
                    // angular parametrisation used in sample().
                    let expected = arrow - (p + x) * (x.dot(arrow) / (1. + p.dot(x)));
                    assert!((y - expected).len() < 1e-12);
                    let (back, z) = Arc3::between(x, p).unwrap().sample(y, 1.).unwrap();
                    assert!((p - back).len() < 1e-12 && (arrow - z).len() < 1e-12);
                }
            }
        }
    }

    #[test]
    fn angle_after_a_triangle_equals_its_spherical_excess() {
        let (p, q, r) = (v4(1., 1., 0., 0.), v4(1., 0., 1., 0.), v4(0., 1., 1., 0.));
        let start = v4(-1., 1., 0., 0.).norm();
        let mut y = start;
        for (a, b) in [(p, q), (q, r), (r, p)] {
            (_, y) = Arc3::between(a, b).unwrap().sample(y, 1.).unwrap();
        }
        assert!((m::acos(y.dot(start)) - (3. * m::acos(1. / 3.) - m::PI)).abs() < 1e-12);
    }
}
