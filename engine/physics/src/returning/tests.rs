use super::*;

fn close(a: V4, b: V4) {
    assert!((a - b).len() < 3e-11, "{a:?} vs {b:?}");
}

// The closest separation of two straight runs occurs at the orthogonal
// projection or an endpoint. A sampled movie could miss a brief overlap.
fn no_overlap(a: Run, b: Run) {
    let l = a.start.max(b.start);
    let r = a.stop.min(b.stop);
    if l > r {
        return;
    }
    let v = a.velocity - b.velocity;
    let dt = if v.len2() == 0. {
        0.
    } else {
        (-(a.at(l) - b.at(l)).dot(v) / v.len2()).clamp(0., r - l)
    };
    assert!((a.at(l + dt) - b.at(l + dt)).len() >= D - 1e-10);
}

#[test]
fn each_allowed_history_closes_without_interpenetration() {
    let mut counts = [0; 4];
    let mut collisions = 0;
    for k in -42..=42 {
        for t in 32..=80 {
            let set = Setting::new(k, t).unwrap();
            let [a, b] = set.gates();
            let map = a.map_to(&b);
            let cases = set.histories();
            counts[cases.len()] += 1;
            let mut previous = -1.;
            for h in cases {
                let parts = h.segments();
                let first = parts[0].unwrap();
                assert_eq!(first.from, START);
                assert_eq!(first.velocity, V4::X);
                assert_eq!(h.at(0.), [Some(START), None]);
                assert_eq!(h.at(h.duration() + 1e-4), [None, None]);
                assert!(h.angle().abs() <= 180.);
                for run in parts.iter().flatten() {
                    assert!(run.start >= 0. && run.start < run.stop && run.stop <= h.duration());
                    assert!(run.from.len() <= RADIUS + 1e-11 && run.last().len() <= RADIUS + 1e-11);
                }
                for young in parts[..2].iter().flatten() {
                    for old in parts[2..].iter().flatten() {
                        no_overlap(*young, *old);
                    }
                }
                assert!((h.final_run.last().len() - RADIUS).abs() < 1e-11);
                assert!((h.final_run.velocity.len() - 1.).abs() < 1e-11);
                assert!(a.enter(h.final_run.from, h.final_run.last()).is_none());
                if let Some(g) = h.trip {
                    let young = parts[1].unwrap_or(first);
                    let old = parts[2].unwrap_or(h.final_run);
                    assert!(a.inside(a.local(g.entrance), 0.));
                    assert!((a.local(g.entrance).z).abs() < 1e-12);
                    assert!((g.entry - g.exit - set.delay()).abs() < 1e-12);
                    assert_eq!(g.entry, young.stop);
                    assert_eq!(g.exit, old.start);
                    close(young.last(), g.entrance);
                    close(map.point(young.last()), old.from);
                    close(map.vector(young.velocity), old.velocity);
                    close(h.at(g.exit)[1].unwrap(), old.from);
                    close(h.at(g.entry)[0].unwrap(), g.entrance);
                } else {
                    assert!(h.event.is_none() && (set.height() + OFFSET).abs() > APERTURE);
                }
                if let Some(e) = h.event {
                    collisions += 1;
                    assert!(e.normal.z > previous);
                    previous = e.normal.z;
                    assert!(e.normal.x < 0. && e.normal.z.abs() < 1.);
                    let [y, o] = h.at(e.impact);
                    close(y.unwrap() - o.unwrap(), e.normal * D);
                    close(first.last(), e.young);
                    close(parts[2].unwrap().last(), e.old);
                    close(parts[1].unwrap().from, e.young);
                    close(h.final_run.from, e.old);
                    let (u, v) = (first.velocity, e.from_future);
                    let (q, w) = (e.outgoing, h.final_run.velocity);
                    close(u + v, q + w);
                    assert!((u.len2() + v.len2() - q.len2() - w.len2()).abs() < 1e-11);
                    let approach = (u - v).dot(e.normal);
                    assert!(approach < 0.);
                    assert!(((q - w).dot(e.normal) + approach).abs() < 1e-11);
                    close(q, u - e.normal * approach);
                }
            }
        }
    }
    assert_eq!(counts, [0, 1838, 2152, 175]);
    assert_eq!(collisions, 3041);
}

#[test]
fn changing_only_the_history_can_create_its_own_passage() {
    let setting = Setting::new(27, 70).unwrap();
    let paths = setting.histories();
    assert_eq!(paths.len(), 3);
    assert!(paths[0].trip.is_none() && paths[0].angle() == 0.);
    let h = paths[1];
    let [exit, collision, entry, stop] = h.times();
    assert_eq!(h.next(0.), exit);
    assert_eq!(h.next(exit), collision);
    assert_eq!(h.next(collision), stop);
    assert_eq!(h.next(stop), entry);
    assert_eq!(h.next(entry), 0.);
    assert!((h.angle() + 48.653).abs() < 0.01 && (paths[2].angle() + 114.406).abs() < 0.01);
    assert_eq!(h.at((entry + stop) / 2.)[1], None);
    assert!(h.at(stop).iter().all(Option::is_some));
    assert!(h.at(entry)[0].is_some());
    assert_eq!(h.duration(), entry);
}

#[test]
fn tangencies_count_once_and_mouth_edges_are_closed() {
    for sign in [-1, 1] {
        for ticks in 32..=80 {
            let cases = Setting::new(sign * 6, ticks).unwrap().histories();
            assert!(cases[0].event.is_none() && cases[0].trip.is_some());
            assert_eq!(cases.iter().filter(|c| c.event.is_none()).count(), 1);
            assert!(
                Setting::new(sign * 5, ticks)
                    .unwrap()
                    .histories()
                    .iter()
                    .all(|c| c.event.is_some())
            );
        }
    }
    for k in [-40, 20] {
        assert!(Setting::new(k, 48).unwrap().histories()[0].trip.is_some());
    }
    for k in [-41, 21] {
        assert!(Setting::new(k, 48).unwrap().histories()[0].trip.is_none());
    }
    for (k, t) in [(-43, 40), (43, 40), (0, 31), (0, 81)] {
        assert!(Setting::new(k, t).is_none());
    }
}
