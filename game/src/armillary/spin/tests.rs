use super::*;
use inf_core::v3;
use std::collections::BTreeSet;

#[test]
fn signs_survive_each_closing_arc_and_match_the_needle() {
    let mut count = 0;
    let mut lifts = BTreeSet::new();
    let mut hits = [0; 3];
    walks(|r| {
        count += 1;
        let mut path = Route::default();
        let mut expected = Quat::ID;
        for &p in r.hops() {
            let to = usize::from(p);
            let arc = Arc3::between(
                chart().point(path.here().port()).unwrap(),
                chart().point(to).unwrap(),
            )
            .unwrap();
            expected = arc.spin(1.).unwrap() * expected;
            let end = Spin::transit(path, to, 1.).unwrap();
            assert!(end.dot(expected) > 1. - 1e-12);
            path = path.follow(Test::Free, to).unwrap();
            let spin = Spin::lift(path);
            let norm: i32 = spin.raw().iter().map(|x| x * x).sum();
            assert_eq!(norm, 4 * 3_i32.pow(path.count() as u32));
            assert!(spin.rotor().dot(expected) > 1. - 1e-12);
            let [x, y, z] = path.here().bearing();
            assert!((expected.rot(v3(1., 0., 0.)) - v3(x, y, z)).len() < 1e-12);
        }
        lifts.insert(Spin::lift(r).raw());
        for (i, n) in hits.iter_mut().enumerate() {
            *n += usize::from(Task::ALL[i].solved(r));
        }
    });
    assert_eq!(count, 11968);
    assert_eq!(lifts.len(), 1328);
    assert_eq!(
        lifts
            .iter()
            .filter(|a| lifts.contains(&a.map(|v| -v)))
            .count(),
        104
    );
    assert_eq!(hits, [8, 16, 6]);
}

#[test]
fn an_ordinary_triad_is_blind_to_the_sign() {
    for task in [Task::Twin, Task::Eclipse] {
        let a = Spin::lift(task.guide_arm()).rotor();
        let b = Spin::lift(answers(task)[0]).rotor();
        assert!(a.dot(b) < -1. + 1e-12);
        for axis in [v3(1., 0., 0.), v3(0., 1., 0.), v3(0., 0., 1.)] {
            assert!((a.rot(axis) - b.rot(axis)).len() < 1e-12);
        }
        for (phase, light) in [(0., 0.), (m::PI / 2., 0.5), (m::PI, 1.)] {
            let [upper, lower] = exits(a, b, phase);
            assert!((upper - light).abs() < 1e-12);
            assert_eq!(upper + lower, 1.);
        }
    }
    for &route in answers(Task::Half) {
        assert!(route.angle() < 1e-10);
        let q = Spin::lift(route).rotor();
        assert!((q.rot(v3(0., 1., 0.)) - v3(0., -1., 0.)).len() < 1e-12);
        assert_eq!(exits(Quat::ID, q, 0.), [0.5; 2]);
    }
}

#[test]
fn a_second_circle_relights_the_lamp_but_must_change_the_plane() {
    let t = Task::Double;
    let first = answers(Task::Eclipse)[0];
    let mut valid = 0;
    for &other in answers(Task::Eclipse) {
        let mut both = first;
        for &b in other.hops() {
            both = t.step(both, usize::from(b)).unwrap()
        }
        assert_eq!(Spin::lift(both).raw(), [1458, 0, 0, 0]);
        assert_eq!(exits(Quat::ID, Spin::lift(both).rotor(), 0.), [1., 0.]);
        if t.solved(both) {
            valid += 1
        }
    }
    assert_eq!(valid, 6);
    assert!(t.load(&[1, 0, 1, 0, 1, 2]).is_none());
    assert!(Task::Twin.load(&[1, 0, 1, 0, 1, 0, 1]).is_none());
}

#[test]
fn guidance_follows_only_paths_with_a_valid_completion() {
    for (i, total) in [8, 16, 6, 48, 0].into_iter().enumerate() {
        let t = Task::ALL[i];
        let valid = answers(t);
        assert_eq!(valid.len(), total);
        let unique: BTreeSet<_> = valid.iter().map(Route::hops).collect();
        assert_eq!(unique.len(), total);
        for &r in valid {
            assert!(t.solved(r));
            let mut q = Route::default();
            for &v in r.hops() {
                let g = t.guidance(q);
                assert_ne!(g.next & (1 << v), 0);
                q = t.step(q, usize::from(v)).unwrap();
            }
            assert_eq!(q, r);
            assert_eq!(t.guidance(q), Guide::default());
        }
    }
    assert!(!Task::Twin.solved(Task::Twin.guide_arm()));
    assert_eq!(
        Task::Twin.guidance(Task::Twin.load(&[1, 0]).unwrap()),
        Guide::default()
    );
}

fn trace(plate: &mut Plate, path: Route) {
    for &index in path.hops() {
        assert!(plate.book.sail(usize::from(index)))
    }
}

#[test]
fn signed_answers_and_the_reference_must_be_replayed() {
    let mut plate = Plate::default();
    assert_eq!(plate.write().len(), 12);
    for task in Task::ALL[..4].iter().copied() {
        plate.book.select(task);
        trace(&mut plate, answers(task)[0]);
        assert!(!plate.replace());
    }
    let task = Task::Bench;
    plate.book.select(task);
    assert!(plate.book.sail(1));
    assert!(!plate.replace());
    plate.book.reset();
    let both = answers(Task::Double)[0];
    trace(&mut plate, both);
    assert!(plate.replace());
    assert_eq!(plate.arm(), both);
    trace(&mut plate, both);
    let full = plate.write();
    assert_eq!(full.len(), 96);
    assert_eq!(Plate::read(&full), Some(plate));
    for i in 0..full.len() {
        assert!(Plate::read(&full[..i]).is_none())
    }
    let mut bad = full.clone();
    bad[12] = 1;
    assert!(Plate::read(&bad).is_none());
    let mut forged = full;
    let n = forged.len();
    // Leave two complete circles on the same plane: still full brightness.
    forged.copy_within(n - 12..n - 6, n - 6);
    assert!(Plate::read(&forged).is_none());
    let mut s = Plate::default();
    s.book.select(Task::Twin);
    trace(&mut s, answers(Task::Twin)[0]);
    s.book.reset();
    trace(&mut s, Task::Twin.guide_arm());
    let mut s = Plate::read(&s.write()).unwrap();
    assert!(!Task::Twin.solved(s.book.route()));
    assert_eq!(s.book.count(), 1);
    assert!(s.book.recall() && Task::Twin.solved(s.book.route()));
    let mut counterfeit = s.write();
    let n = counterfeit.len();
    counterfeit[n - 7..n - 1].copy_from_slice(Task::Twin.guide_arm().hops());
    assert!(Plate::read(&counterfeit).is_none());
}

#[test]
fn exchanging_closed_arms_is_an_involution_at_any_phase() {
    let mut plate = Plate::default();
    assert!(!plate.exchange());
    plate.book.select(Task::Bench);
    trace(&mut plate, Task::Twin.guide_arm());
    let first = plate;
    assert!(plate.exchange());
    assert_eq!(plate.book.route().count(), 0);
    assert!(plate.exchange());
    assert_eq!(plate, first);
    assert!(plate.replace());
    assert!(plate.book.sail(1));
    let open = plate;
    assert!(!plate.exchange());
    assert_eq!(plate, open);
    assert!(plate.book.reset());
    trace(&mut plate, answers(Task::Twin)[0]);
    let both = plate;
    assert!(plate.exchange());
    assert_eq!(plate.arm(), both.book.route());
    assert_eq!(plate.book.route(), both.arm());
    let read = |p: Plate, phase| {
        exits(
            Spin::lift(p.arm()).rotor(),
            Spin::lift(p.book.route()).rotor(),
            phase,
        )
    };
    for i in 0..=80 {
        let phase = f64::from(i) * m::PI / 40.;
        assert_eq!(read(plate, phase), read(both, phase));
    }
    assert_eq!(Plate::read(&plate.write()), Some(plate));
    assert!(plate.exchange());
    assert_eq!(plate, both);
}
