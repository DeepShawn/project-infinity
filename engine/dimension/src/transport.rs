//! Geodesics and parallel transport on a unit 3-sphere embedded in R⁴.
//!
//! A transported tangent has zero covariant derivative. Its ambient
//! derivative along a great circle is radial, so only the component in
//! the plane of that circle rotates. Normalising an interpolated chord
//! would not give the same speed along the curve.
use inf_core::{V4, m};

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
    use inf_core::v4;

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
