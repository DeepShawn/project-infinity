//! Degree-two equilibrium tide in the body-fixed frame, in metres.
//!
//! Remove the uniform acceleration of the host and the spherical mean of
//! the quadratic potential. This is a static approximation for a spherical
//! ocean. It has no hydrodynamic lag, coastal resonances or solid-body tide.
use crate::{
    rules::Rules,
    system::{AU, System, Where},
};
use inf_core::{V3, m, v3};

/// Symmetric tensor. `mixed` includes the factor of two in the quadratic form.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Field {
    diagonal: V3,
    mixed: V3,
    bound: f64,
}

impl Field {
    /// Sum independent equilibrium responses in body coordinates.
    fn add(&mut self, axis: V3, high: f64) {
        self.diagonal += (axis.mul_v(axis) * 1.5 - V3::splat(0.5)) * high;
        self.mixed += v3(axis.x * axis.y, axis.y * axis.z, axis.z * axis.x) * (3. * high);
        self.bound += high;
    }

    /// Height above the mean sea level, for a *unit* surface normal.
    pub fn height(self, n: V3) -> f64 {
        self.diagonal.dot(n.mul_v(n)) + self.mixed.dot(v3(n.x * n.y, n.y * n.z, n.z * n.x))
    }

    /// Absolute upper bound, including constructive alignment of every source.
    pub fn bound(self) -> f64 {
        self.bound
    }

    /// Body-space shader parameters. Components correspond to x², y², z²
    /// and xy, yz, zx. Do not feed the GPU result back into the simulation.
    pub fn coefficients(self) -> [[f32; 3]; 2] {
        [self.diagonal.f32(), self.mixed.f32()]
    }
}

/// One tidal constituent. An observer directly under the source or at its
/// antipode sees the positive value `high`. A point 90° away sees -high/2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub body: Where,
    pub axis: V3,
    pub high: f64,
}
impl Source {
    pub fn height(self, n: V3) -> f64 {
        let z = self.axis.dot(n);
        self.high * (1.5 * z * z - 0.5)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tide {
    pub field: Field,
    pub sources: Vec<Source>,
}

/// The distance and radius must be in metres. The solar mass unit cancels.
/// For a force proportional to r^-p the quadrupolar part of the integrated
/// acceleration, divided by surface gravity, gains the factor (p + 1) / 3.
fn crest(radius: f64, ratio: f64, distance: f64, power: f64) -> Option<f64> {
    if !radius.is_finite()
        || !ratio.is_finite()
        || !distance.is_finite()
        || !(1.2..=2.9).contains(&power)
        || radius <= 0.
        || ratio <= 0.
        || distance < 3. * radius
    {
        return None;
    }
    let value = radius * ratio * ((power + 1.) / 3.) * m::pow(radius / distance, power + 1.);
    (value.is_finite() && value > 0.).then_some(value)
}

fn mass(sys: &System, w: Where) -> Option<f64> {
    match w {
        Where::Star(i) => Some(sys.stars.get(i as usize)?.mass),
        _ => Some(sys.planet(w)?.mass),
    }
}

impl Tide {
    /// Rebuild from the procedural ephemeris at an absolute date. No session
    /// cache or integration order is required to run the clock backwards.
    /// Dry planets can be sampled as a hypothetical ocean. The caller must
    /// check for real surface water before using the result to flood terrain.
    pub fn at(sys: &System, host: Where, years: f64, rules: &Rules) -> Option<Self> {
        if !rules.sane() || !years.is_finite() || sys.stars.is_empty() {
            return None;
        }
        let world = sys.planet(host)?;
        let r = world.radius();
        let origin = sys.place(host, years, rules);
        let local = sys.turn(host, years, rules).conj();
        let mut field = Field::default();
        let mut sources = Vec::new();
        for body in sys.all() {
            if body == host {
                continue;
            }
            let offset = sys.place(body, years, rules) - origin;
            let d = offset.len();
            if d <= r / AU + sys.radius(body) {
                return None;
            }
            let high = crest(r, mass(sys, body)? / world.mass, d * AU, rules.power)?;
            let axis = local.rot(offset / d);
            if (axis.len2() - 1.).abs() > 1e-9 || !axis.len2().is_finite() {
                return None;
            }
            field.add(axis, high);
            sources.push(Source { body, axis, high });
        }
        // Our linearised solution cannot describe a Roche disruption.
        (field.bound() < 0.01 * r).then_some(Self { field, sources })
    }
}

#[cfg(test)]
mod tests;
