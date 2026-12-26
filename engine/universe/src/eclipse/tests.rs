use super::*;
use inf_core::v3;

#[test]
fn disjoint_total_annular_and_equal_circles() {
    for r in [0.01, 0.25, 1., 2., 30., 450.] {
        assert_eq!(overlap(0., r), (r * r).min(1.));
        assert_eq!(overlap(1. + r, r), 0.);
        assert_eq!(overlap((r - 1.).abs(), r), (r * r).min(1.));
        let mut last = 1.;
        for k in 0..=1000 {
            let d = (1. + r) * k as f64 * 0.001;
            let next = overlap(d, r);
            assert!(next <= last + 1e-10 && next >= 0.);
            last = next;
        }
    }
    assert!((overlap(1., 1.) - (2. / 3. - m::sqrt(3.) / (2. * m::PI))).abs() < 1e-12);
    assert!(overlap(36. - 1e-6, 35.) > 0.);
    assert!((overlap(100., 100.) - 0.5).abs() < 0.002);
}

#[test]
fn analytic_shadow_matches_an_independent_strip_integral() {
    for r in [0.03_f64, 0.6, 1.0, 4.9, 35.] {
        for offset in [-0.98, -0.33, 0., 0.2, 0.97] {
            let d = (r + offset).abs();
            let mut area = 0.;
            let steps = 32768;
            for j in 0..steps {
                let x = (2 * j + 1) as f64 / steps as f64 - 1.;
                let h = (1. - x * x).min(r * r - (x - d) * (x - d));
                area += m::sqrt(h.max(0.));
            }
            assert!((overlap(d, r) - area * (4. / m::PI) / steps as f64).abs() < 1e-6);
        }
    }
}

#[test]
fn parallax_separates_nearby_stations_and_the_horizon_matters() {
    let sky = Sky {
        light: V3::Z * 10.,
        shade: V3::Z * 0.1,
        luminous: 0.01,
        solid: 0.0003,
    };
    let centre = sky.observe(V3::Z * AU * 0.001).unwrap();
    assert!(centre.above() && centre.covered == 1.);
    let side = sky.observe(v3(0.001, 0., 0.001) * AU).unwrap();
    assert!(side.above() && side.covered == 0.);
    let far = sky.observe(-V3::Z * AU * 0.001).unwrap();
    assert!(!far.above() && far.covered == 1.);
    assert!(sky.observe(V3::ZERO).is_none());
    assert!(sky.observe(sky.shade * AU).is_none());
    assert!(
        Sky {
            shade: V3::Z * 11.,
            ..sky
        }
        .observe(V3::Z)
        .is_none()
    );
    let behind = Sky {
        shade: -sky.shade,
        ..sky
    }
    .observe(V3::Z)
    .unwrap();
    assert_eq!(behind.covered, 0.);
    assert!(behind.centre[0] * behind.sun_radius > 3.);
}
