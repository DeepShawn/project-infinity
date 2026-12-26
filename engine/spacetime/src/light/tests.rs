use super::*;

fn at(t: f64, x: f64) -> Event {
    Event::new(t, V4::X * x)
}
fn query(focus: Event, c: f64, d: Direction, path: &[Event]) -> Vec<Contact> {
    Cone::new(focus, c, d).unwrap().contacts(path).unwrap()
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-11, "{a} vs {b}");
}

#[test]
fn one_station_can_receive_in_either_order_or_at_the_same_instant() {
    let a = at(0., 5.);
    let b = at(1., 3.);
    let station = [at(0., 0.), at(10., 0.)];
    let delay = |e, c| query(e, c, Direction::Future, &station)[0].first.t;
    close(delay(a, 1.), 5.);
    close(delay(b, 1.), 4.);
    close(delay(a, 2.), delay(b, 2.));
    assert!(delay(a, 4.) < delay(b, 4.));
    assert_eq!(
        query(at(2.5, 0.), 2., Direction::Past, &[a, b]),
        vec![Contact { first: a, last: b }]
    );
}

#[test]
fn two_hits_inside_one_segment_and_the_inverse_problem() {
    // x = 3(t-2), so the receiver enters at 1.5 and exits at 3.
    let path = [at(0., -6.), at(5., 9.)];
    let q = query(at(0., 0.), 1., Direction::Future, &path);
    assert_eq!(q.len(), 2);
    for (hit, time) in q.iter().zip([1.5, 3.0]) {
        close(hit.first.t, time);
        close(hit.last.x.len(), time);
        let from = query(hit.first, 1., Direction::Past, &[at(-2., 0.), at(7., 0.)]);
        assert_eq!(from.len(), 1);
        close(from[0].first.t, 0.);
    }
    let past = query(at(4., 0.), 1., Direction::Past, &path);
    assert_eq!(past.len(), 2);
    close(past[0].first.t, 1.);
    close(past[1].first.t, 2.5);
}

#[test]
fn tangent_is_one_contact_and_the_fourth_dimension_changes_it() {
    // x = sqrt(2)t - sqrt(2), w = sqrt(2). Radius = t, grazing at t=2.
    let trace = |w| {
        [0., 4.].map(|t| {
            Event::new(
                t,
                V4::X * (core::f64::consts::SQRT_2 * (t - 1.)) + V4::W * w,
            )
        })
    };
    let focus = at(0., 0.);
    let hit = query(
        focus,
        1.,
        Direction::Future,
        &trace(core::f64::consts::SQRT_2),
    );
    assert_eq!(hit.len(), 1);
    close(hit[0].first.t, 2.);
    assert!(
        query(
            focus,
            1.,
            Direction::Future,
            &trace(core::f64::consts::SQRT_2 + 0.0001)
        )
        .is_empty()
    );
    assert_eq!(query(focus, 1., Direction::Future, &trace(0.)).len(), 2);
}

#[test]
fn exact_endpoints_riding_a_cone_and_linear_roots() {
    let path = [at(-2., -2.), at(-1., -1.), at(1., 1.), at(2., 2.)];
    let zero = at(0., 0.);
    assert_eq!(
        query(zero, 1., Direction::Past, &path),
        vec![Contact {
            first: path[0],
            last: zero
        }]
    );
    assert_eq!(
        query(zero, 1., Direction::Future, &path),
        vec![Contact {
            first: zero,
            last: path[3]
        }]
    );
    let path = [at(0., 2.), at(1., 1.), at(2., 0.)];
    assert_eq!(
        query(zero, 1., Direction::Future, &path),
        vec![Contact::point(path[1])]
    );
    assert_eq!(
        query(zero, 1., Direction::Future, &[zero]),
        vec![Contact::point(zero)]
    );
    assert!(query(at(1., 0.), 1., Direction::Past, &[at(2., 1.)]).is_empty());
}

#[test]
fn origin_and_unit_scale_are_free_choices() {
    for origin in [0., 1e12] {
        for unit in [1., 1e180, 1e-180] {
            let station = [at(origin, origin * unit), at(origin + 5., origin * unit)];
            let e = at(origin + 1., origin * unit + 2. * unit);
            let hit = query(e, unit, Direction::Future, &station);
            assert_eq!(hit.len(), 1);
            let err = (hit[0].first.t - origin - 3.).abs();
            assert!(err <= (origin + 1.) * f64::EPSILON * 4., "{err}");
        }
    }
}

#[test]
fn a_nearby_body_remains_visible_on_both_sides_of_the_clock_origin() {
    let focus = at(1., 0.);
    for distance in [0., 1e-10, 1e-6, 0.1] {
        let track = [at(0., distance), at(2., distance)];
        for (dir, sign) in [(Direction::Past, -1.), (Direction::Future, 1.)] {
            let q = query(focus, 1., dir, &track);
            assert_eq!(q.len(), 1, "distance {distance}, {dir:?}");
            close(q[0].first.t, 1. + sign * distance);
        }
    }
}

#[test]
fn invalid_paths_are_not_valid_darkness() {
    for bad in [-1., 0., f64::INFINITY, f64::NAN] {
        assert!(Cone::new(at(0., 0.), bad, Direction::Past).is_none());
    }
    let cone = Cone::new(at(0., 0.), 1., Direction::Past).unwrap();
    assert!(cone.contacts(&[at(-1., 2.), at(-1., 1.)]).is_none());
    assert!(cone.contacts(&[at(-1., f64::NAN)]).is_none());
    assert!(cone.contacts(&[at(-1., 1.), at(-2., 1.)]).is_none());
    assert_eq!(cone.contacts(&[]), Some(Vec::new()));
}

#[test]
fn known_contacts_in_random_four_dimensional_motion_survive_reversal() {
    use inf_core::{Rng, v4};
    let mut rng = Rng::new(0xbcb2_55b0);
    let vector = |rng: &mut Rng| {
        v4(
            rng.range(-1., 1.),
            rng.range(-1., 1.),
            rng.range(-1., 1.),
            rng.range(-1., 1.),
        )
    };
    for i in 0..4096 {
        let x = vector(&mut rng);
        let dx = vector(&mut rng);
        let start = (i % 60) as f64;
        let u = match i % 16 {
            0 => 0.,
            1 => 1.,
            _ => rng.range(0., 1.),
        };
        let c = rng.range(0.01, 2.5);
        let lag = rng.range(0.025, 3.);
        let path = [Event::new(start, x), Event::new(start + 1., x + dx)];
        let witness = Event::new(start + u, x + dx * u);
        let focus = witness.x + vector(&mut rng).norm() * (c * lag);
        for (direction, dt) in [(Direction::Past, lag), (Direction::Future, -lag)] {
            let apex = Event::new(witness.t + dt, focus);
            let q = query(apex, c, direction, &path);
            assert!(
                q.iter().any(|s| (s.first.t - witness.t).abs() < 1e-8),
                "case {i} {u} {direction:?} {q:?} expected {witness:?}, apex {apex:?}, path {path:?}, speed {c}"
            );
            for hit in &q {
                close(
                    (hit.first.x - focus).len(),
                    (hit.first.t - apex.t).abs() * c,
                );
                assert!(hit.first.t >= start && hit.first.t <= start + 1.);
            }
            assert!(q.windows(2).all(|s| s[0].last.t < s[1].first.t));
        }
    }
}
