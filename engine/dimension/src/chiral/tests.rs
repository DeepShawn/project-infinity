use super::*;
use inf_core::v4;
use std::collections::VecDeque;

fn actions() -> [Quarter; 6] {
    [(0, 1), (1, 2), (0, 3)]
        .into_iter()
        .flat_map(|(i, j)| {
            let a = Quarter::new(i, j, true).unwrap();
            [a, a.inverse()]
        })
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

#[test]
fn only_proper_signed_frames_have_a_unique_index() {
    assert!(Quarter::new(2, 2, true).is_none());
    assert!(Quarter::new(0, 4, true).is_none());
    assert!(Frame::from_rows([1, 2, 3, -4]).is_none());
    assert!(Frame::from_rows([1, 0, 3, 4]).is_none());
    assert!(Frame::from_rows([1, -128, 3, 4]).is_none());
    assert!(Frame::from_rows([1, 1, -1, -1]).is_none());
    let mut seen = [false; Frame::COUNT];
    let mut q = VecDeque::from([Frame::ID]);
    let mut n = [0; 3];
    let turns = actions();
    while let Some(f) = q.pop_front() {
        if seen[f.index()] {
            continue;
        }
        seen[f.index()] = true;
        assert_eq!(Frame::from_rows(f.rows()), Some(f));
        assert_eq!(f.matrix().det(), 1.);
        n[(f.hand() + 1) as usize] += 1;
        for t in turns {
            let g = f.turn(t);
            assert_eq!(g.turn(t.inverse()), f);
            for v in V4::AXES {
                assert!((t.at(1.).apply(f.apply(v)) - g.apply(v)).len() < 1e-12);
                assert_eq!(f.matrix().mul_v(v), f.apply(v));
            }
            q.push_back(g);
        }
    }
    assert!(seen.into_iter().all(|x| x));
    assert_eq!(n, [24, 144, 24]);
}

#[test]
fn the_two_safe_detents_can_have_an_obstacle_between_them() {
    let p = v4(5., 1., -1., 0.);
    let goal = v4(0., 1., -1., 5.);
    let q = v4(3., 1., -1., 4.);
    let t = Quarter::new(0, 3, true).unwrap();
    assert!((p - q).len() > 1.5 && (goal - q).len() > 1.5);
    let h = t.sweep(p, q, 1.5).unwrap();
    println!(
        "first touch {:.9} deg, closest {:.9} deg",
        90. * h.first,
        90. * h.closest
    );
    assert!((h.distance - 0.).abs() < 1e-8);
    assert!(h.first > 0. && h.first < h.closest && h.closest < 1.);
    assert!(((t.at(h.first).apply(p) - q).len() - 1.5).abs() < 1e-10);
    assert!((t.at(h.closest).apply(p) - q).len() < 1e-10);
    assert!(t.inverse().sweep(p, q, 1.5).is_none());
    assert!(t.inverse().sweep(goal, q, 1.5).is_some());
}

#[test]
fn tangency_stationary_axes_and_negative_projections() {
    let t = Quarter::new(0, 1, true).unwrap();
    let q = v4(3., 4., 1., 0.);
    let tangent = t.sweep(V4::X * 5., q, 1.).unwrap();
    assert!((tangent.first - tangent.closest).abs() < 1e-11);
    assert_eq!(tangent.distance, 1.);
    assert!(t.sweep(V4::X * 5., q, 0.99999).is_none());
    assert!(t.sweep(V4::Z, V4::Z, -1.).is_none());
    assert!(t.sweep(V4::Z, V4::W, 1.).is_none());
    assert_eq!(t.sweep(V4::Z, V4::Z, 0.).unwrap().first, 0.);
    let q = v4(-2., -0.1, 0., 0.);
    let h = t.sweep(V4::X, q, 2.4).unwrap();
    assert!(h.first > 0. && h.first < 1.);
    assert_eq!(h.closest, 1.);
    assert!(((t.at(h.first).apply(V4::X) - q).len() - 2.4).abs() < 1e-12);
}

#[test]
fn compare_against_a_sampled_circle_in_each_of_the_six_planes() {
    let p = v4(5., 1., -1., 2.);
    let mut hits = 0;
    for i in 0..4 {
        for j in i + 1..4 {
            for positive in [false, true] {
                let qtr = Quarter::new(i, j, positive).unwrap();
                for k in 0..=16 {
                    let centre = k as f64 / 16.;
                    let q = qtr.at(centre).apply(p);
                    for radius in [0.25, 1., 2.] {
                        let h = qtr.sweep(p, q, radius).unwrap();
                        assert!((h.closest - centre).abs() < 1e-10);
                        assert!(h.first <= h.closest + 1e-10);
                        let cut = |t: f64| (qtr.at(t).apply(p) - q).len();
                        assert!(cut(h.first) <= radius + 1e-9);
                        if h.first > 1e-4 {
                            assert!(cut(h.first - 1e-4) > radius)
                        }
                        hits += 1;
                    }
                }
            }
        }
    }
    assert_eq!(hits, 612);
}

#[test]
fn changing_units_cannot_hide_an_intermediate_contact() {
    let k = Quarter::new(0, 3, true).unwrap();
    let p = v4(5., 1., -1., 0.);
    let q = v4(3., 1., -1., 4.);
    let expected = k.sweep(p, q, 1.5).unwrap();
    for scale in [1e-220, 1e-98, 1e-30, 1., 1e50, 1e92, 1e223] {
        let hit = k.sweep(p * scale, q * scale, 1.5 * scale).unwrap();
        assert!(
            (hit.first - expected.first).abs() < 1e-10,
            "{scale:e} gave {hit:?}"
        );
        assert!((hit.closest - expected.closest).abs() < 1e-10);
        assert!(
            k.sweep(p * scale, (q + V4::Y * 2.) * scale, 1.5 * scale)
                .is_none()
        );
    }
    for v in [f64::INFINITY, f64::NAN] {
        assert!(k.sweep(v4(v, 0., 0., 0.), q, 1.).is_none());
        assert!(k.sweep(p, v4(0., v, 0., 0.), 1.).is_none());
    }
}
