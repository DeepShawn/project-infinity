use super::*;

#[test]
fn two_rings_are_projection_not_connectivity() {
    let s = chart();
    let mut d = f64::MAX;
    let mut groups = [0; 4];
    for i in 0..PORTS {
        let p = s.point(i).unwrap();
        let [x, y] = diagram(p);
        let z = (i as f64 + if i >= 12 { 0.5 } else { 0. }) * m::PI / 6.;
        let r = if i < 12 {
            1.
        } else {
            std::f64::consts::FRAC_1_SQRT_2
        };
        assert!((x - r * m::cos(z)).abs() < 1e-12 && (y - r * m::sin(z)).abs() < 1e-12);
        groups[usize::from(s.distance_home(i).unwrap())] += 1;
        assert_eq!(s.neighbours(i).count_ones(), 8);
        for j in 0..PORTS {
            if i == j {
                continue;
            }
            let q = s.point(j).unwrap();
            let [u, v] = diagram(q);
            d = d.min(m::sqrt((u - x) * (u - x) + (v - y) * (v - y)));
            assert_eq!(s.linked(i, j), (p.dot(q) - 0.5).abs() < 1e-10);
        }
    }
    assert_eq!(groups, [1, 8, 14, 1]);
    assert!((d - (m::sqrt(3.) - 1.) / 2.).abs() < 1e-12);
    assert!(!s.linked(0, 24) && !s.linked(usize::MAX, 0));
    assert!(s.point(PORTS).is_none());
    assert!(!s.linked(12, 13)); // Touch neighbours are not always linked.
    assert!(s.linked(12, 19));
}
fn walk(t: Test, route: Route, cases: &mut [usize; 2], solutions: &mut Vec<Route>) {
    if route.count() == t.limit() {
        cases[0] += 1;
        cases[1] += usize::from(route.here.port() == 0);
        if route.meets(t) {
            solutions.push(route);
        }
        return;
    }
    let a = route.here;
    let mut viable = 0;
    let start = solutions.len();
    for next in ports(chart().neighbours(a.port())) {
        let Some(child) = route.follow(t, next) else {
            continue;
        };
        let b = child.here;
        let (p, tangent) = a.transit(next, 1.).unwrap();
        assert!((p - chart().point(next).unwrap()).len() < 1e-12);
        assert!((tangent - b.vector()).len() < 1e-12);
        assert_eq!(dot(b.raw(), chart().vertices[next]), 0);
        let length = b.raw().iter().map(|x| i64::from(*x).pow(2)).sum::<i64>();
        assert_eq!(length, 2 * i64::from(b.scale()).pow(2));
        assert_eq!(child.undo(t), Some(route));
        let n = solutions.len();
        walk(t, child, cases, solutions);
        if n != solutions.len() {
            viable |= 1 << next;
        }
    }
    assert_eq!(
        route.guidance(t),
        Guide {
            count: (solutions.len() - start) as u32,
            next: viable
        }
    );
}
#[test]
fn every_hint_agrees_with_exhaustive_forward_transport() {
    for (t, total) in Test::ALL.into_iter().zip([2, 2, 4, 32]) {
        let mut counts = [0; 2];
        let mut all = vec![];
        walk(t, Route::default(), &mut counts, &mut all);
        assert_eq!(all.len(), total);
        assert_eq!(solutions(t), all);
        assert!(all.iter().all(|r| r.error(t) == Some(0.)));
        println!(
            "{t:?} {} walks · {} closed · {} solutions",
            counts[0],
            counts[1],
            all.len()
        );
    }
}
#[test]
fn interchanging_two_triangles_moves_the_pointer() {
    let left = Route::read(Test::Order, &[1, 2, 0, 12, 14, 0]).unwrap();
    let right = Route::read(Test::Order, &[12, 14, 0, 1, 2, 0]).unwrap();
    assert!(left.meets(Test::Order));
    assert!(!right.meets(Test::Order));
    assert!((left.angle() - right.angle()).abs() < 1e-10);
    assert!((right.error(Test::Order).unwrap() - 15.768725691).abs() < 1e-8);
    assert_eq!(right.here().raw(), [-521, 521, -600, -400]);
    assert!(Route::read(Test::Order, &[1, 2, 3]).is_none());
    let home = Route::read(Test::Free, &[2, 3, 4, 5, 6, 7, 6, 5, 4, 3, 2, 0]).unwrap();
    assert_eq!(home.here().port(), 0);
    assert_eq!(home.angle(), 0.);
    assert!(home.here().step(1).is_none());
    assert!(home.follow(Test::Free, 1).is_none());
    assert_eq!(home.here().scale(), 531441);
}
#[test]
fn a_portable_log_only_keeps_replayable_roads() {
    let mut log = Log::default();
    assert!(!log.sail(0) && !log.sail(24) && !log.sail(usize::MAX));
    assert!(!log.recall() && !log.undo() && !log.reset());
    for test in Test::ALL {
        log.select(test);
        if test == Test::Free {
            for k in [1, 0].repeat(6) {
                assert!(log.sail(k))
            }
        } else {
            let solution = solutions(test)[0];
            for &v in solution.hops() {
                assert!(log.sail(usize::from(v)))
            }
            assert_eq!(log.kept(test), Some(solution));
            assert!(log.undo());
            assert_eq!(Log::read(&log.write()), Some(log));
            assert!(log.recall());
        }
    }
    assert_eq!(log.count(), 4);
    let bytes = log.write();
    assert_eq!(bytes.len(), 61);
    assert_eq!(Log::read(&bytes), Some(log));
    for i in 0..bytes.len() {
        assert!(Log::read(&bytes[..i]).is_none());
        let mut altered = bytes.clone();
        altered[i] = 255;
        assert!(Log::read(&altered).is_none());
    }
    // The wrong order of two perfectly legal triangles is not proof.
    let mut forged = bytes;
    forged[48..54].copy_from_slice(&[12, 14, 0, 1, 2, 0]);
    assert!(Log::read(&forged).is_none());
    let mut thin = Log::default();
    for v in [1, 11, 0] {
        assert!(thin.sail(v))
    }
    let mut empty = thin.write();
    empty.drain(11..14);
    empty[10] = 0;
    assert!(Log::read(&empty).is_none());
    assert!(!thin.select(Test::Triangle));
    assert!(thin.reset());
    assert_eq!(thin.count(), 1);
    assert!(thin.recall());
    assert_eq!(thin.route().hops(), [1, 11, 0]);
}

#[test]
fn exchanging_two_closed_triangles_replays_the_connection() {
    let mut l = Log::default();
    assert!(!l.exchange());
    l.select(Test::Order);
    for i in [1, 2, 0, 12, 14, 0] {
        assert!(!l.exchange());
        assert!(l.sail(i));
    }
    let witness = l;
    assert!(l.exchange());
    assert!(!l.route().meets(Test::Order));
    assert_eq!(l.count(), 1);
    assert_eq!(Log::read(&l.write()), Some(l));
    assert!((l.route().angle() - witness.route().angle()).abs() < 1e-8);
    assert!(l.exchange());
    assert_eq!(l, witness);
    l.undo();
    assert!(l.sail(12));
    assert!(!l.exchange());
}
