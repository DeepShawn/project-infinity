//! The dial shows the sky over the site. North points to the local pole.
//! Project only the visible hemisphere. A marker on the rim is a bearing.
use super::{Night, Plates};
use inf_core::{V3, m};

#[derive(Clone, Copy, Debug)]
pub struct Zenith {
    pub up: V3,
    pub north: V3,
    pub east: V3,
    pub eye: V3,
}

impl Zenith {
    pub fn new(n: Night, axis: V3) -> Self {
        let east = axis.cross(n.up);
        let east = if east.len() > 1e-9 {
            east.norm()
        } else {
            n.up.any_perp()
        };
        Self {
            up: n.up,
            north: n.up.cross(east).norm(),
            east,
            eye: n.eye,
        }
    }

    /// Equidistant azimuthal chart in screen coordinates, east on the left
    /// as when holding the chart overhead with north up.
    pub fn plot(self, target: V3) -> ([f32; 2], f64) {
        let ray = (target - self.eye).norm();
        let az = m::atan2(ray.dot(self.east), ray.dot(self.north));
        let altitude = m::asin(ray.dot(self.up));
        let radius = (1. - altitude * 2. / m::PI).clamp(0., 1.);
        let (s, c) = m::sincos(az);
        (
            [(-s * radius) as f32, (-c * radius) as f32],
            altitude.to_degrees(),
        )
    }
}

impl Plates {
    pub fn chart(&self, night: Night) -> Zenith {
        Zenith::new(night, self.axis)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_horizon_is_a_circle_and_north_is_up() {
        let n = Night {
            years: 0.,
            eye: V3::ZERO,
            up: V3::Y,
            sun: -30.,
        };
        let z = Zenith::new(n, V3::Z);
        assert_eq!(z.plot(V3::Y), ([0., 0.], 90.));
        assert_eq!(z.plot(V3::Z), ([0., -1.], 0.));
        assert!((z.plot(-V3::X).0[0] + 1.).abs() < 1e-5);
        let (pt, alt) = z.plot(V3::Z - V3::Y);
        assert_eq!(pt, [0., -1.]);
        assert!((alt + 45.).abs() < 1e-10);
    }
}
