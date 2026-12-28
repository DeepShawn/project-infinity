//! The hot disc is a radiative approximation. Its normal and the fraction
//! of ordered motion come from the current three-dimensional projection of
//! the actual, equal-weight tracers. Never infer rotation from the image.
use inf_core::{V3, smoothstep, v3};
use inf_physics::cosmos::{Body, Dust};

pub struct Flow {
    pub axis: V3,
    pub strength: f32,
}

pub fn measure(d: &Dust, lens: &Body, horizon: f64) -> Flow {
    let p = lens.pos.xyz();
    let v = lens.vel.xyz();
    let h2 = horizon * horizon;
    let mut sum = V3::ZERO;
    let (mut norm, mut fill) = (0., 0.);
    for i in 0..d.len() {
        let r = v3(d.x[i] as f64, d.y[i] as f64, d.z[i] as f64) - p;
        let r2 = r.len2();
        if r2 <= h2 || r2 >= 400. * h2 {
            continue;
        }
        // Taper the feeding region instead of switching the axis the moment
        // an individual tracer crosses the outer edge of the luminous disc.
        let weight = 1. - smoothstep(169. * h2, 400. * h2, r2);
        let relative = v3(d.u[i] as f64, d.v[i] as f64, d.s[i] as f64) - v;
        let l = r.cross(relative) * weight;
        sum += l;
        norm += l.len();
        fill += weight;
    }
    let length = sum.len();
    if norm <= 1e-100 || length <= norm * 1e-6 {
        return Flow {
            axis: V3::Y,
            strength: 0.,
        };
    }
    let aligned = (length / norm).min(1.);
    Flow {
        axis: sum / length,
        strength: (aligned * fill / (fill + 48.)) as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sandbox::scenes::{Recipe, find};
    use inf_physics::cosmos::BodyKind;
    #[test]
    fn orientation_comes_from_matter_relative_to_the_hole() {
        let h = Body::new(BodyKind::Hole, 40., 1.)
            .at(v3(50., 25., -3.).ext(0.), v3(-31., 9., 7.).ext(0.));
        let mut d = Dust::default();
        let grain = |d: &mut Dust, p: V3, v: V3| d.push(h.pos + p.ext(0.), h.vel + v.ext(0.), 0);
        for i in 0..256 {
            let s = if i % 2 == 0 { 1. } else { -1. };
            grain(&mut d, V3::Y * (3. * s), V3::Z * s);
        }
        // A rapid but distant cloud and particles under the horizon
        // should have no influence.
        grain(&mut d, V3::X * 24., V3::Z * 1e6);
        grain(&mut d, V3::X * 0.5, V3::Y * 1e6);
        let flow = measure(&d, &h, 1.);
        assert_eq!(flow.axis, V3::X);
        assert!(flow.strength > 0.8 && flow.strength < 1.);
        for _ in 0..256 {
            grain(&mut d, V3::Y * 3., -V3::Z)
        }
        assert_eq!(measure(&d, &h, 1.).strength, 0.);
        grain(&mut d, V3::Y * 3., -V3::Z);
        assert_eq!(measure(&d, &h, 1.).axis, -V3::X);
        assert_eq!(measure(&Dust::default(), &h, 1.).strength, 0.);
    }
    #[test]
    fn feast_has_a_luminous_disc_at_every_quality() {
        for count in crate::sandbox::GRAINS {
            let c = Recipe::new(find("feast").unwrap(), 73, count).build();
            let b = &c.bodies[0];
            let gas = measure(&c.dust, b, c.laws.schwarzschild(b.mass));
            assert!(gas.axis.dot(V3::Y) > 0.9999);
            assert!(gas.strength > 0.90);
        }
    }
}
