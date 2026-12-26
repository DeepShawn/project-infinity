use super::*;
use inf_core::Rng;

const R: f64 = 6_371_000.;
const D: f64 = 384_400_000.;
const MASS_RATIO: f64 = 0.0123;

fn near(left: f64, right: f64, tolerance: f64) {
    assert!(
        (left - right).abs() <= tolerance,
        "{left:e} != {right:e} at {tolerance:e}"
    );
}

#[test]
fn earth_moon_and_non_newtonian_distance_law() {
    let moon = crest(R, MASS_RATIO, D, 2.).unwrap();
    near(moon, 0.356_767_59, 1e-8);
    let sun = crest(R, 332_946., AU, 2.).unwrap();
    near(sun, 0.165, 0.002);
    for power in [1.5, 2., 2.5] {
        let one = crest(R, MASS_RATIO, D, power).unwrap();
        let two = crest(R, MASS_RATIO, 2. * D, power).unwrap();
        let ratio = match power {
            1.5 => 4. * 2f64.sqrt(),
            2. => 8.,
            _ => 8. * 2f64.sqrt(),
        };
        near(one / two, ratio, 1e-11);
    }
    let mut f = Field::default();
    f.add(V3::Y, moon);
    near(f.height(V3::Y), moon, 1e-15);
    near(f.height(-V3::Y), moon, 1e-15);
    near(f.height(V3::Z), -0.5 * moon, 1e-15);
    near(f.height(V3::splat(1.).norm()), 0., 1e-15);
    f.add(V3::X, sun);
    near(f.height(V3::X), sun - moon / 2., 1e-15);
    near(f.height(V3::Z), -0.5 * (sun + moon), 1e-15);
}

#[test]
fn far_field_follows_independent_differential_newtonian_potential() {
    let a = v3(3., -4., 5.).norm();
    let mut rng = Rng::new(238);
    for distance in [D, D * 3., D * 10.] {
        let high = crest(R, MASS_RATIO, distance, 2.).unwrap();
        let mut f = Field::default();
        f.add(a, high);
        for _ in 0..500 {
            let n = rng.unit3();
            let pull = a * distance;
            // Exact external potential (self gravity divided out) after
            // removing the spatial constant and uniform acceleration.
            let offset = n * R;
            let exact = MASS_RATIO
                * R
                * R
                * ((pull - offset).len().recip()
                    - distance.recip()
                    - offset.dot(a) / (distance * distance));
            // Sum of all Legendre terms of order >= 3, using |P_l| <= 1.
            near(f.height(n), exact, high * R / (distance - R) + 1e-11);
        }
    }
}

#[test]
fn shader_quadratic_and_spherical_mean() {
    let mut rng = Rng::new(492);
    let mut f = Field::default();
    for _ in 0..32 {
        f.add(rng.unit3(), rng.range(0.1, 4.));
    }
    let mean = (f.height(V3::X) + f.height(V3::Y) + f.height(V3::Z)) / 3.;
    near(mean, 0., 1e-14);
    let [[a, b, c], [e, g, k]] = f.coefficients();
    for _ in 0..1000 {
        let n = rng.unit3();
        let [x, y, z] = n.f32();
        let gpu = a * x * x + b * y * y + c * z * z + e * x * y + g * y * z + k * z * x;
        near(f.height(n), f64::from(gpu), f.bound() * 1e-6);
        assert!(f.height(n).abs() <= f.bound() + 1e-10);
        near(f.height(n), f.height(-n), 1e-14);
    }
}

#[test]
fn reversing_the_clock_recovers_the_field_and_all_constituents() {
    let rules = Rules::home();
    let mut checked = 0;
    let mut double = false;
    for seed in 0..30 {
        let s = System::new(seed, &rules);
        let Some(i) = s.planets.iter().position(|p| !p.moons.is_empty()) else {
            continue;
        };
        let w = Where::Planet(i as u8);
        let p = &s.planets[i];
        let n = v3(-4., 1., 8.).norm();
        let at = |years| Tide::at(&s, w, years, &rules).unwrap();
        let midnight = at(0.);
        assert_ne!(at(p.day / 4. / 8766.).field, midnight.field);
        for date in [0.25, 0.125, -1., 0.] {
            let t = at(date);
            let mut sum = 0.;
            let up = s.turn(w, date, &rules).rot(n);
            let c = s.place(w, date, &rules);
            for body in s.all().into_iter().filter(|b| *b != w) {
                let d = (s.place(body, date, &rules) - c) * AU;
                let q = p.radius() / d.len();
                let z = up.dot(d.norm());
                sum +=
                    mass(&s, body).unwrap() / p.mass * p.radius() * q * q * q * (3. * z * z - 1.)
                        / 2.;
            }
            assert_eq!(t.sources.len() + 1, s.all().len());
            let eps = 1e-10 * t.field.bound().max(1.);
            near(t.field.height(n), sum, eps);
            near(t.sources.iter().map(|v| v.height(n)).sum(), sum, eps);
        }
        assert_eq!(at(0.), midnight);
        checked += 1;
        double |= s.stars.len() > 1;
    }
    assert!(checked > 10 && double);
}

#[test]
fn exclude_bad_references_invalid_rules_and_strong_tides() {
    let r = Rules::home();
    let mut s = System::new(0, &r);
    for w in [Where::Star(0), Where::Moon(255, 255), Where::Planet(255)] {
        assert!(Tide::at(&s, w, 0., &r).is_none());
    }
    let w = Where::Planet(0);
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(Tide::at(&s, w, x, &r).is_none());
        assert!(Tide::at(&s, w, 0., &Rules { power: x, ..r }).is_none());
    }
    assert!(crest(R, 1., 2.99 * R, 2.).is_none());
    s.planets[0].mass *= 1e-12;
    assert!(Tide::at(&s, w, 0., &r).is_none());
}
