use super::*;
fn set(x: i8, n: u8) -> Setting {
    Setting::new(x, n).unwrap()
}

#[test]
fn every_receiver_is_reachable_but_none_starts_solved() {
    let mut counts = [0; 7];
    for x in -42..=42 {
        for n in 32..=80 {
            let all = set(x, n).histories();
            for task in Task::ALL {
                if task != Task::Free && task.possible(&all) == task.limit() {
                    counts[task as usize] += 1
                }
            }
        }
    }
    assert_eq!(counts, [392, 75, 56, 47, 7, 5, 0]);
    let mut d = Desk::open(Ledger::default());
    for task in Task::ALL[..6].iter().copied() {
        d.select(task);
        assert!(!task.solves(d.setting()));
        let k = task.closest(d.setting()).unwrap();
        assert!(task.solves(k));
        let dist =
            k.level().abs_diff(d.setting().level()) + k.ticks().abs_diff(d.setting().ticks());
        assert!(dist > 0);
        for x in -42..=42i8 {
            for t in 32..=80u8 {
                if x.abs_diff(d.setting().level()) + t.abs_diff(d.setting().ticks()) < dist {
                    assert!(!task.solves(set(x, t)));
                }
            }
        }
        assert!(d.shift(k));
        for rank in 0..d.all().len() {
            d.choose(rank);
            d.seek(0.);
            assert_eq!(d.record(), Mark::Wait);
            d.seek(d.selected().duration());
            d.record();
        }
        assert!(d.done());
        assert_eq!(d.page().seal(task), Some(k));
        d.select(task);
        assert!(!d.done() && d.recall() && d.done());
        assert_eq!(d.setting(), k);
    }
    assert_eq!(d.page().count(), 6);
    let bytes = d.page().write();
    assert_eq!(bytes.len(), 21);
    assert_eq!(Ledger::read(&bytes).as_ref(), Some(d.page()));
    for p in 0..bytes.len() {
        assert_eq!(Ledger::read(&bytes[..p]), None)
    }
    let mut broken = bytes.clone();
    broken.push(0);
    assert!(Ledger::read(&broken).is_none());
    for i in 0..6 {
        let mut false_seal = bytes.clone();
        false_seal[9 + i * 2] = 0;
        false_seal[10 + i * 2] = 32;
        assert!(Ledger::read(&false_seal).is_none());
    }
}

#[test]
fn a_recorder_needs_both_sides_of_its_own_passage() {
    let mut d = Desk::open(Ledger::default());
    d.select(Task::Miss);
    d.shift(set(27, 70));
    d.choose(1);
    let [exit, impact, entry, stop] = d.selected().times();
    assert!(exit < impact && impact < stop && stop < entry);
    d.seek(stop);
    assert_eq!(d.record(), Mark::Wait);
    d.seek(entry);
    assert_eq!(d.record(), Mark::Hit);
    assert_eq!(d.record(), Mark::Repeat);
    d.choose(0);
    assert_eq!(d.time(), entry);
    assert_eq!(d.record(), Mark::Hit);
    assert_eq!(d.seen(), 3);
    let mut copy = Desk::open(Ledger::read(&d.page().write()).unwrap());
    assert_eq!(copy.time(), entry);
    assert!(copy.choose(2));
    assert_eq!(copy.record(), Mark::Seal);
    assert_eq!(copy.page().count(), 1);
    copy.shift(set(26, 70));
    assert_eq!(copy.seen(), 0);
    assert_eq!(copy.time(), 0.);
    assert_eq!(copy.record(), Mark::Wait);
    assert!(copy.recall());
    assert!(copy.done());
    let mut bad = d.page().write();
    bad[5] = 7;
    assert!(Ledger::read(&bad).is_none());
}

#[test]
fn no_foreign_ranks_ghost_events_or_unsupported_marks() {
    let mut d = Desk::open(Ledger::default());
    for (i, v) in [
        (0, 2),
        (1, 7),
        (2, 43),
        (3, 31),
        (4, 2),
        (5, 1),
        (6, 255),
        (7, 200),
        (8, 64),
    ] {
        let mut b = d.page().write();
        if i == 6 {
            b[7] = 255
        }
        b[i] = v;
        assert!(Ledger::read(&b).is_none(), "field {i}");
    }
    d.select(Task::Free);
    assert_eq!(d.task().closest(d.setting()), None);
    assert!(!d.choose(3));
    d.seek(f64::INFINITY);
    d.seek(f64::NAN);
    assert_eq!(d.time(), 0.);
    for x in -42..=42 {
        let k = set(x, 63);
        d.shift(k);
        for i in 0..d.all().len() {
            d.choose(i);
            for t in d.selected().times() {
                for dt in [0., 0.00001, -0.00015] {
                    d.seek(t + dt);
                    let copy = Desk::open(Ledger::read(&d.page().write()).unwrap());
                    assert!((copy.time() - d.time()).abs() < 1. / SCALE);
                    if dt == 0. {
                        assert_eq!(d.time(), copy.time())
                    }
                }
            }
        }
    }
}

#[test]
fn two_correct_directions_can_still_fail_the_clock() {
    let r = Task::Chord;
    let good = set(19, 48).histories();
    assert!((interval(&good).unwrap() - 0.0401).abs() < 1e-4);
    assert_eq!(r.possible(&good), 7);
    let mut late = good;
    late[2].final_run.stop += 0.1;
    assert!(interval(&late).unwrap() > 0.1);
    assert_eq!(r.possible(&late), 1);
}
