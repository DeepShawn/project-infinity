use super::*;

#[test]
fn every_target_is_optical_not_a_hard_coded_position() {
    let mut hits = [[0; 4]; 5];
    let star = Signal::new(None);
    let ship = Signal::new(Task::Boat.vessel());
    for span in 0..4 {
        for x in -32..=32 {
            for y in -24..=24 {
                let source = Source::new(span, x, y).unwrap();
                let a = Plate::expose(source, star.clone()).unwrap();
                let b = Plate::expose(source, ship.clone()).unwrap();
                assert!(b.end() < 25.);
                for (i, &task) in Task::ALL[..5].iter().enumerate() {
                    let p = if task == Task::Boat { &b } else { &a };
                    if p.solution(task).is_some() {
                        assert_ne!(task.start(), source);
                        hits[i][span as usize] += 1
                    }
                }
            }
        }
    }
    assert_eq!(
        hits,
        [
            [26, 325, 224, 13],
            [8, 19, 40, 7],
            [0, 6, 0, 0],
            [13, 12, 16, 11],
            [0, 28, 0, 0]
        ]
    );
}

#[test]
fn three_non_simultaneous_signals_from_one_real_return_are_together_in_one_frame() {
    let mut d = Desk::open(Ledger::default());
    d.select(Task::Boat);
    d.shift(Task::Boat.example().unwrap());
    let p = d.plate();
    assert_eq!(p.echoes().len(), 15);
    let u = p.signal.pulses();
    assert_eq!(u.iter().map(|f| f.tag).collect::<Vec<_>>(), [0, 1, 4]);
    for (a, b) in u
        .iter()
        .zip([0.35063594639905205, 0.7206724171392125, 2.178820052957235])
    {
        assert!((a.time - b).abs() < 1e-12)
    }
    let t = p.solution(Task::Boat).unwrap();
    let set = p.closed(Task::Boat, t);
    for k in 0..3 {
        assert!(set.iter().any(|e| e.pulse == k));
        for e in set.iter().filter(|e| e.pulse == k) {
            assert!((e.arrival - u[k].time - 4. * p.sky.images()[e.path].delay).abs() < 1e-12)
        }
    }
    assert!(!p.qualifies(Task::Boat, t - 1e-6));
    assert!(!p.qualifies(Task::Boat, t + 0.121));
    assert_eq!(p.score(Task::Boat, t), 3);
    assert_eq!(p.score(Task::Free, t), set.len());
    assert!(!p.qualifies(Task::Free, t));
    assert!(!d.guest(None));
}

#[test]
fn advance_catches_equal_time_images_and_wraps_to_zero() {
    let mut d = Desk::open(Ledger::default());
    d.select(Task::Pair);
    assert!(!d.record());
    d.shift(Task::Pair.example().unwrap());
    assert!(d.record());
    let exact = d.page().clone();
    assert_eq!(d.plate().closed(Task::Pair, 0.).len(), 2);
    for _ in 0..3 {
        d.advance();
        assert!(!d.ready())
    }
    d.advance();
    assert_eq!(&exact, d.page());
    let mut b = d.page().write();
    b[5] = 0xc1; // noncanonical second copy of the simultaneous pulse
    assert_eq!(Ledger::read(&b), None);
}

#[test]
fn exposed_film_rebuilds_optics_and_rejects_invalid_shutters() {
    let mut d = Desk::open(Ledger::default());
    for task in Task::ALL[..5].iter().copied() {
        d.select(task);
        assert!(!d.ready());
        d.shift(task.example().unwrap());
        let t = d.plate().solution(task).unwrap();
        d.seek(t + 0.000001);
        assert!(d.record());
        d.shift(task.start());
        assert!(d.recall());
        assert!(d.ready());
        assert!(d.time() + EPS >= t);
        let b = d.page().write();
        let r = Desk::open(Ledger::read(&b).unwrap());
        assert_eq!(d.page(), r.page());
        assert_eq!(d.plate(), r.plate());
        assert_eq!(d.time(), r.time());
        assert!(r.ready());
        assert_eq!(r.page().count(), task as usize + 1);
    }
    let b = d.page().write();
    assert_eq!(b.len(), 35);
    for i in 0..b.len() {
        assert!(Ledger::read(&b[..i]).is_none())
    }
    for (i, byte) in [
        (0, 2),
        (1, 6),
        (2, 4),
        (3, 33),
        (4, 231),
        (6, 192),
        (7, 60),
        (8, 1),
        (9, 32),
        (10, 4),
        (11, 36),
        (12, 25),
        (13, 1),
        (14, 192),
    ] {
        let mut bad = b.clone();
        bad[i] = byte;
        assert!(Ledger::read(&bad).is_none(), "{i}");
    }
    let mut trailing = b.clone();
    trailing.push(0);
    assert_eq!(Ledger::read(&trailing), None);
    let mut forged = b;
    forged[15..20].copy_from_slice(&[1, 7, 8, 192, 255]);
    assert_eq!(Ledger::read(&forged), None);
}

#[test]
fn invited_ship_is_a_copy_and_every_arrival_restores_exactly() {
    let mut d = Desk::open(Ledger::default());
    d.select(Task::Free);
    assert!(d.guest(Burn::new(86, 1)));
    assert!(!d.record());
    for e in d.plate().echoes().to_vec() {
        d.seek(e.arrival);
        let b = d.page().write();
        let copy = Desk::open(Ledger::read(&b).unwrap());
        assert_eq!(copy.time(), e.arrival);
        assert_eq!(copy.plate(), d.plate());
    }
    d.seek(0.174321);
    let b = d.page().write();
    assert!((Desk::open(Ledger::read(&b).unwrap()).time() - d.time()).abs() < 1. / 2048.);
    assert!(d.guest(None));
    assert_eq!(d.plate().signal.pulses()[0].tag, 7);
    d.seek(f64::NAN);
    assert_eq!(d.time(), 0.);
}
