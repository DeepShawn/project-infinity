//! Angular silhouettes seen from a moving eye. Use the most obscuring
//! companion, tie-breaking by the nearest apparent limb, then body order.
use super::{AU, Rules, Sky, System, View, Where};
use inf_core::{V3, m};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Discs {
    pub sun: V3,
    pub moon: V3,
    pub view: View,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sunlight {
    pub sun: V3,
    pub radius: f64,
    pub shade: Option<(Where, Discs)>,
}

impl Sunlight {
    /// Sample in the planet's rotating frame from a point in metres.
    /// The parent can occult the star on a moon. On a planet, consider
    /// the planet's own satellites. Distant planets and rings are omitted.
    pub fn at(system: &System, rules: &Rules, body: Where, years: f64, eye: V3) -> Option<Self> {
        let planet = system.planet(body)?;
        if !years.is_finite() || !eye.is_finite() || eye.len2() <= 0. {
            return None;
        }
        let source = Where::Star(system.sun() as u8);
        let frame = system.turn(body, years, rules).conj();
        let origin = system.place(body, years, rules);
        let local = |target| frame.rot(system.place(target, years, rules) - origin);
        let light = local(source);
        let luminous = system.radius(source);
        let ray = light - eye * (1. / AU);
        let distance = ray.len();
        if luminous <= 0. || !distance.is_finite() || distance <= luminous {
            return None;
        }
        let mut output = Self {
            sun: ray.norm(),
            radius: m::asin(luminous / distance),
            shade: None,
        };
        let mut best = (-1., f64::NEG_INFINITY);
        let mut consider = |target: Where| {
            let sky = Sky {
                light,
                luminous,
                shade: local(target),
                solid: system.radius(target),
            };
            if sky.solid <= 0. {
                return;
            }
            if let Some(discs) = sky.discs(eye) {
                let v = discs.view;
                let [x, y] = v.centre;
                let score = (v.covered, v.radius - m::sqrt(x * x + y * y));
                if score > best {
                    best = score;
                    output.shade = Some((target, discs))
                }
            }
        };
        match body {
            Where::Planet(i) => {
                for k in 0..planet.moons.len() {
                    consider(Where::Moon(i, k as u8))
                }
            }
            Where::Moon(i, _) => consider(Where::Planet(i)),
            Where::Star(_) => return None,
        }
        Some(output)
    }

    pub fn remaining(self) -> f64 {
        self.shade.map_or(1., |(_, d)| 1. - d.view.covered)
    }

    pub fn chords(self) -> (f64, V3, f64) {
        let chord = |a| 2. * m::sin(a * 0.5);
        let (moon, edge) = self.shade.map_or((V3::ZERO, 0.), |(_, d)| {
            (d.moon, chord(d.view.radius * d.view.sun_radius))
        });
        (chord(self.radius), moon, edge)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::v3;

    fn system() -> (System, Rules) {
        let rules = Rules::home();
        (System::new(860016082737780607, &rules), rules)
    }
    #[test]
    fn the_plate_and_the_sky_share_the_same_eye() {
        let (s, r) = system();
        let (a, b) = (Where::Planet(2), Where::Moon(2, 0));
        for (world, satellite) in [(a, b), (b, a)] {
            let radius = s.planet(world).unwrap().radius();
            for delta in (0..=720).step_by(37) {
                let t = 11760. + (3181200. + delta as f64) / 31557600.;
                let original = Sky::at(&s, &r, world, satellite, t).unwrap();
                for dir in [V3::X, V3::Y, V3::Z, v3(1., -2., 0.7).norm()] {
                    let eye = dir * (radius + 1.6);
                    let live = Sunlight::at(&s, &r, world, t, eye).unwrap();
                    let (who, discs) = live.shade.unwrap();
                    let plate = original.observe(eye).unwrap();
                    assert_eq!((who, discs.view), (satellite, plate));
                    assert_eq!(live.sun, discs.sun);
                    assert_eq!(live.radius, plate.sun_radius);
                    assert_eq!(live.remaining(), 1. - plate.covered);
                    let (edge, moon, limb) = live.chords();
                    assert!((live.sun.len() - 1.).abs() < 1e-12);
                    assert!((moon.len() - 1.).abs() < 1e-12);
                    assert!((1. - 0.5 * edge * edge - m::cos(live.radius)).abs() < 1e-13);
                    assert!(
                        (1. - 0.5 * limb * limb - m::cos(plate.sun_radius * plate.radius)).abs()
                            < 1e-13
                    );
                }
            }
        }
    }

    #[test]
    fn no_satellite_still_uses_the_stars_true_angle() {
        let (mut s, r) = system();
        let body = Where::Planet(2);
        s.planets[2].moons.clear();
        let at = V3::X * s.planets[2].radius();
        let only = Sunlight::at(&s, &r, body, 0., at).unwrap();
        assert!(only.shade.is_none());
        assert_eq!(only.chords().2, 0.);
        assert_eq!(only.remaining(), 1.);
        let mut track = vec![];
        for days in [0., 90., 180., 270.] {
            let light = Sunlight::at(&s, &r, body, days / 365.25, at).unwrap();
            track.push(light.radius);
        }
        assert!(track.windows(2).any(|w| (w[0] - w[1]).abs() > 1e-8));
        assert!(Sunlight::at(&s, &r, body, f64::NAN, at).is_none());
        assert!(Sunlight::at(&s, &r, body, 0., V3::ZERO).is_none());
        assert!(Sunlight::at(&s, &r, Where::Planet(252), 0., at).is_none());
    }

    #[test]
    fn chord_distance_resolves_a_tiny_star_despite_a_rounded_dot() {
        let theta = 0.0001;
        let v = v3(m::sin(theta), 0., m::cos(theta));
        assert_eq!(v.dot(V3::Z) as f32, 1.);
        assert!(((v - V3::Z).len() - theta).abs() < 1e-12);
    }
}
