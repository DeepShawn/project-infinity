//! Apparent discs for a body-fixed observer, with topocentric parallax.
//! Angular distances are in radians. Area assumes a uniform luminous disc
//! in a small field, with neither refraction nor a light travel delay.
use crate::{
    rules::Rules,
    system::{AU, System, Where},
};
use inf_core::{V3, m};

mod ground;
pub use ground::{Discs, Sunlight};

/// Fraction of the unit disc occluded by another circle. The large circle
/// can be tens of times wider. Evaluate each circular segment on its own
/// to avoid subtracting a large triangle from an almost equal sector.
pub fn overlap(separation: f64, radius: f64) -> f64 {
    let d = separation.abs();
    let r = radius;
    if !(r > 0. && d < 1. + r) {
        return 0.;
    }
    if d <= (1. - r).abs() {
        return r.min(1.) * r.min(1.);
    }
    fn cap(x: f64) -> f64 {
        let x = x.clamp(-1., 1.);
        let s = m::acos(x);
        if s < 0.01 {
            let s2 = s * s;
            return s * s2 * (2. / 3. + s2 * (-2. / 15. + s2 * (4. / 315.)));
        }
        s - x * m::sqrt((1. - x) * (1. + x))
    }
    let x = ((d - r) * (d + r) + 1.) / (2. * d);
    ((cap(x) + r * r * cap((d - x) / r)) / m::PI).clamp(0., 1.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// In units of the angular radius of the sun. Y points up on the sky.
    pub centre: [f64; 2],
    pub radius: f64,
    pub covered: f64,
    pub sun_radius: f64,
    pub altitude: f64,
}

impl View {
    /// Require the entire stellar disc above the local horizontal.
    pub fn above(self) -> bool {
        self.altitude > self.sun_radius
    }
}

/// Both vectors use the same planet-fixed basis. Units are AU. One set
/// of orbits and one rotation suffice for every station at a given time.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    light: V3,
    shade: V3,
    luminous: f64,
    solid: f64,
}

impl Sky {
    pub fn at(s: &System, rules: &Rules, world: Where, shadow: Where, years: f64) -> Option<Self> {
        let sun = Where::Star(s.sun() as u8);
        if world == shadow || shadow == sun || !years.is_finite() || s.planet(world).is_none() {
            return None;
        }
        let frame = s.turn(world, years, rules).conj();
        let origin = s.place(world, years, rules);
        let solid = s.radius(shadow);
        let luminous = s.radius(sun);
        (solid > 0. && luminous > 0.).then(|| Self {
            light: frame.rot(s.place(sun, years, rules) - origin),
            shade: frame.rot(s.place(shadow, years, rules) - origin),
            luminous,
            solid,
        })
    }

    /// Observer position in metres from the planet centre.
    pub fn observe(self, position: V3) -> Option<View> {
        self.discs(position).map(|d| d.view)
    }

    /// Keep the unit rays in double precision through observer subtraction.
    pub fn discs(self, position: V3) -> Option<Discs> {
        let eye = position * (1. / AU);
        let a = self.light - eye;
        let b = self.shade - eye;
        let (da, db) = (a.len(), b.len());
        if !(eye.len2() > 0. && da > self.luminous && db > self.solid && db < da) {
            return None;
        }
        let zenith = position.norm();
        let (sun, moon) = (a.norm(), b.norm());
        let right = sun.cross(zenith);
        let right = if right.len2() > 1e-20 {
            right.norm()
        } else {
            sun.any_perp()
        };
        let up = right.cross(sun);
        let sr = m::asin(self.luminous / da);
        let radius = m::asin(self.solid / db) / sr;
        let limb = sun.cross(moon).len();
        let separation = m::atan2(limb, sun.dot(moon)) / sr;
        let centre = if limb > 1e-14 {
            let k = separation / limb;
            [moon.dot(right) * k, moon.dot(up) * k]
        } else {
            [separation, 0.]
        };
        Some(Discs {
            sun,
            moon,
            view: View {
                centre,
                radius,
                covered: overlap(separation, radius),
                sun_radius: sr,
                altitude: m::asin(sun.dot(zenith)),
            },
        })
    }
}

#[cfg(test)]
mod tests;
