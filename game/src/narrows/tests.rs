use super::*;
use crate::sandbox::realm::Turn;
use crate::sandbox::{Eye, World};
use inf_core::m;
use inf_physics::cosmos::{BodyKind, Input};
use inf_physics::jacobi::End;

fn b(s: u8, h: u8) -> Burn {
    Burn::new(s, h).unwrap()
}

#[test]
fn practice_starts_on_the_wrong_side_of_the_gap() {
    for m in Mission::ALL {
        assert_eq!(m.delivery(&Flight::trace(m.initial())), None);
    }
    // Even a good route does not count if it misses its fuel budget.
    let fast = Flight::trace(b(90, 1));
    assert!(fast.log.near > 0.);
    assert_eq!(Mission::Gate.delivery(&fast), None);
    assert_eq!(Mission::Flung.delivery(&fast), Some(fast.log.right));
    assert_eq!(Mission::Free.delivery(&fast), None);
}
#[test]
fn data_is_bounded_and_replayed_before_counting() {
    let mut d = Desk::open(Ledger::default());
    assert_eq!(d.page().write().len(), 8);
    for (i, k) in [b(70, 4), b(88, 2), b(86, 1), b(118, 18), b(120, 19)]
        .into_iter()
        .enumerate()
    {
        d.select(Mission::ALL[i]);
        assert!(d.set(k));
        let t = d.mission().delivery(d.arc()).unwrap();
        assert!(!d.seek(t - 1e-6));
        assert!(d.seek(t));
        assert!(!d.seek(t));
        assert_eq!(d.page().count(), i + 1);
        assert!(d.is_delivered());
        assert_eq!(d.page().stamp(Mission::ALL[i]), Some(k));
        assert!(d.set(b(60, 3)));
        let bytes = d.page().write();
        let mut copy = Desk::open(Ledger::read(&bytes).unwrap());
        assert!(copy.recall());
        assert_eq!(copy.arc().burn, k);
    }
    d.pin();
    d.flip();
    d.seek(4.);
    let raw = d.page().write();
    assert_eq!(raw.len(), 20);
    assert_eq!(&Ledger::read(&raw).unwrap(), d.page());
    for i in 0..raw.len() {
        assert_eq!(Ledger::read(&raw[..i]), None);
        let mut wrong = raw.clone();
        wrong[i] = 255;
        if i != 5 {
            assert_eq!(Ledger::read(&wrong), None, "offset {i}")
        }
    }
    for (i, v) in [(8, 84), (11, 4), (13, 2), (14, 112), (17, 18)] {
        let mut bad = raw.clone();
        bad[i] = v;
        assert_eq!(Ledger::read(&bad), None, "offset {i}");
    }
    let mut too_long = raw;
    too_long.push(0);
    assert_eq!(Ledger::read(&too_long), None);
}
#[test]
fn current_flight_can_be_rewound_independently_of_best() {
    let mut d = Desk::open(Ledger::default());
    for (speed, new) in [(72, true), (74, false), (70, true), (72, false)] {
        d.set(b(speed, 4));
        assert_eq!(d.seek(DURATION), new);
        assert!(d.is_delivered());
        let cached = d.page().write();
        let again = Desk::open(Ledger::read(&cached).unwrap());
        assert_eq!(again.time(), d.arc().duration);
        assert!(!d.seek(0.));
        assert!(!d.is_delivered());
    }
    assert_eq!(d.page().stamp(Mission::Gate), Some(b(70, 4)));
    d.pin();
    d.select(Mission::Return);
    assert_eq!(d.twin().unwrap().burn, b(72, 4));
    d.seek(1.5);
    assert!(!d.parallel());
    assert_eq!(d.sandbox(0).unwrap().twin, None);
}
#[test]
fn two_coincident_flashes_make_independent_inertial_histories() {
    let mut d = Desk::open(Ledger::default());
    d.select(Mission::Return);
    d.pin();
    d.set(b(86, 1));
    assert_eq!(d.twin().unwrap().end, End::Moon);
    assert_eq!(d.arc().end, End::Sun);
    d.seek(0.703125);
    let w = d.sandbox(0).unwrap();
    let eye = Eye::new(&w.recipe, w.now());
    let (mut w, _) = World::load(&w.save(&eye), 0).unwrap();
    assert_eq!(w.twin, Some(1));
    let q = d.arc().at(d.time()).inertial(d.time());
    let now = &w.now().bodies;
    assert_eq!(now.len(), 3);
    assert_eq!(now[2].kind, BodyKind::Ice);
    assert_eq!(now[2].pos.x, q.x);
    assert_eq!(now[2].pos.z, -q.y);
    assert_eq!(now[2].vel.x, q.u * m::TAU);
    assert_eq!(now[2].vel.z, -q.v * m::TAU);
    assert_eq!(&now[..2], &w.many.lines[1].time.now.cosmos.bodies[..2]);
    assert_ne!(now[2].pos, w.many.lines[1].time.now.cosmos.bodies[2].pos);
    let dt = 0.00001;
    let initial = now.clone();
    let line = w.many.cur_mut();
    line.step(Turn {
        matter: Input { dt, cmds: vec![] },
        ..Turn::default()
    });
    let y = d.time() + dt * m::TAU;
    let z = d.arc().at(y).inertial(y);
    let p = line.now.cosmos.bodies[2].pos;
    assert!((p.x - z.x).abs().max((p.z + z.y).abs()) < 1e-9);
    line.seek(1);
    assert_eq!(line.now.cosmos.bodies, initial);
}
#[test]
fn crossing_tags_restore_the_exact_event_without_rounding_a_miss_up() {
    let mut d = Desk::open(Ledger::default());
    d.select(Mission::Return);
    d.set(b(86, 1));
    let end = d.arc().duration;
    let a = d.arc().log;
    for t in [a.inner, a.near, a.back, end] {
        assert_eq!(d.next_mark(), t);
        d.seek(t - 1e-6);
        let note = Ledger::read(&d.page().write()).unwrap();
        let pre = Desk::open(note);
        assert!(pre.time() < t);
        assert_eq!(pre.next_mark(), t);
        d.seek(t);
        let replay = Desk::open(Ledger::read(&d.page().write()).unwrap());
        assert_eq!(replay.time(), t);
        assert_eq!(d.arc().at(t), replay.arc().at(t));
        assert_eq!(replay.is_delivered(), t >= a.back);
    }
    assert_eq!(d.next_mark(), 0.);
    let mut no_mark = d.page().write();
    no_mark.truncate(8);
    no_mark[7] = 0;
    assert_eq!(Ledger::read(&no_mark), None);
    let mut unknown = d.page().write();
    unknown[5..7].copy_from_slice(&0x8005u16.to_le_bytes());
    assert_eq!(Ledger::read(&unknown), None);
}

/// Re-judge every mission against the independent inertial solver's
/// crossing times. The CSV exists only in this host-side test binary.
#[test]
fn orders_and_budgets_agree_with_every_inertial_crossing() {
    let csv = include_str!("../../../benchmarks/jacobi.csv");
    let mut departures = csv.lines().skip(1);
    let mut totals = [0; 5];
    let mut cheapest = [u8::MAX; 5];
    for speed in (60..=124).step_by(2) {
        for heading in 0..72 {
            let row: Vec<f64> = departures
                .next()
                .unwrap()
                .split(',')
                .map(|x| x.parse().unwrap())
                .collect();
            assert_eq!(row.len(), 14);
            assert_eq!(row[0], f64::from(speed));
            assert_eq!(row[1], f64::from(heading) * 5.);
            let (gate, fly, right, left, back, lagoon) =
                (row[4], row[5], row[6], row[7], row[8], row[9]);
            let close = gate > 0. && fly > gate;
            let expected = [
                (speed <= 74 && close).then_some(fly),
                (speed <= 94 && close && right > fly).then_some(right),
                (speed <= 94 && close && back > fly).then_some(back),
                (speed <= 120 && lagoon > 0.).then_some(lagoon),
                (lagoon > 0. && left > lagoon).then_some(left),
                None,
            ];
            let f = Flight::trace(b(speed, heading));
            for (i, mission) in Mission::ALL.iter().copied().enumerate() {
                let result = mission.delivery(&f);
                assert_eq!(
                    result.is_some(),
                    expected[i].is_some(),
                    "{speed} {heading} {mission:?}"
                );
                if let Some(goal) = result {
                    assert!((goal - expected[i].unwrap()).abs() < 1e-8);
                    assert_eq!(Ledger::moment(&f, goal).1, goal);
                    assert!(Ledger::moment(&f, goal - 1e-7).1 < goal);
                    totals[i] += 1;
                    cheapest[i] = cheapest[i].min(speed);
                }
            }
        }
    }
    assert_eq!(departures.next(), None);
    assert_eq!(totals, [14, 10, 4, 3, 3]);
    assert_eq!(cheapest, [70, 88, 86, 118, 120]);
}
