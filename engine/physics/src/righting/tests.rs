use super::*;

fn s(i: u8) -> Shape {
    Shape::at(i).unwrap()
}

#[test]
fn a_closed_stroke_turns_and_a_retraced_stroke_does_not() {
    let run = |path: &[u8]| {
        path.iter()
            .fold(Hull::default(), |h, i| h.move_to(s(*i)).unwrap())
    };
    assert_eq!(run(&[1, 6, 5, 0]).degrees(), 4.5);
    assert_eq!(run(&[5, 6, 1, 0]).degrees(), -4.5);
    assert_eq!(run(&[1, 6, 11, 6, 1, 0]), Hull::default());
    assert_eq!(
        run(&[1, 2, 3, 4, 9, 14, 19, 24, 23, 22, 21, 20, 15, 10, 5, 0]).degrees(),
        72.
    );
    assert_eq!(run(&[1, 6, 5, 0, 5, 6, 1, 0]), Hull::default());
}

#[test]
fn every_directed_stroke_conserves_momentum_from_actual_positions() {
    let mut edges = 0;
    for i in 0..POINTS {
        let shape = s(i);
        let hull = Hull {
            shape,
            ticks: i32::from(i) * 7 - 30,
        };
        let neighbours: Vec<_> = shape.neighbours().collect();
        assert_eq!(
            neighbours.len(),
            (0..POINTS).filter(|j| shape.adjacent(s(*j))).count()
        );
        for to in neighbours {
            let end = hull.move_to(to).unwrap();
            edges += 1;
            assert_eq!(end.move_to(shape), Some(hull));
            assert_eq!(hull.sample(to, 0.), Some(hull.stopped()));
            assert_eq!(hull.sample(to, 1.), Some(end.stopped()));
            assert_eq!(end.stopped().kinetic(), 0.);
            for j in 1..32 {
                let t = f64::from(j) / 32.;
                let pose = hull.sample(to, t).unwrap();
                let back = end.sample(shape, 1. - t).unwrap();
                assert!(
                    (pose.arm - back.arm).abs() < 1e-14 && (pose.hull - back.hull).abs() < 1e-14
                );
                assert!((pose.dr + back.dr).abs() < 1e-13);
                assert!(pose.kinetic() > 0.);
                let [a, b] = pose.angular_momentum();
                assert!((a + b).abs() < 1e-14);
                // Independently differentiate the coordinates. Together the
                // two sliders contribute the full cross product at one end.
                let eps = 0.00001;
                let lo = hull.sample(to, t - eps).unwrap();
                let hi = hull.sample(to, t + eps).unwrap();
                let [x, y] = pose.weight();
                let [x1, y1] = lo.weight();
                let [x2, y2] = hi.weight();
                let spin = (hi.hull - lo.hull) / (2. * eps);
                let moment = (x * (y2 - y1) - y * (x2 - x1)) / (2. * eps);
                assert!((spin + moment).abs() < 1e-8);
                let dr = (hi.radius - lo.radius) / (2. * eps);
                assert!((dr - pose.dr).abs() < 1e-8);
                let ke = (spin * spin + ((x2 - x1).powi(2) + (y2 - y1).powi(2)) / (4. * eps * eps))
                    * 0.5;
                assert!((ke - pose.kinetic()).abs() < 1e-8);
            }
        }
    }
    assert_eq!(edges, 80);
}

#[test]
fn no_wrapped_edges_or_invalid_samples() {
    for q in [0, 2, 4, 6, 24] {
        assert_eq!(Hull::default().sample(s(q), 0.5), None);
    }
    assert!(!s(4).adjacent(s(5)));
    assert_eq!(Shape::at(25), None);
    assert_eq!(Hull::default().sample(s(1), f64::NAN), None);
    let high = Hull {
        shape: Shape::HOME,
        ticks: i32::MAX,
    };
    assert_eq!(high.move_to(s(5)), None);
}
