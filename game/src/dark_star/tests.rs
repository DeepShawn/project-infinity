use super::*;

fn follow(b: &mut Balance) -> u8 {
    let mut moves = 0;
    while let Some((step, cost)) = b.hint() {
        assert!(cost + 3 <= b.miss());
        assert!(b.step(step));
        assert_eq!(b.miss(), cost);
        moves += 1;
        assert!(moves <= 20);
    }
    assert_eq!(b.miss(), 0);
    assert_eq!(b.model().passive.energy, 0);
    moves
}

#[test]
fn the_ruler_alone_cannot_certify_a_side() {
    let mut b = Balance::open(Log::new(0));
    assert_eq!(follow(&mut b), 4);
    assert_eq!(b.log().count(), 1);
    assert_eq!(
        b.guess(),
        Guess {
            x: -2,
            z: 2,
            mass: 2,
            side: 0
        }
    );
    assert!(!b.expose(Instrument::Spectrograph));
    assert!(b.visit(Stage::Spectrum));
    assert_eq!(follow(&mut b), 6);
    assert_eq!(b.verdict(), Verdict::Ambiguous);
    assert!(b.universe(0).is_none());
    assert!(b.try_guess(b.guess().mirror()));
    // A lucky guess still leaves both universes possible.
    assert_eq!(b.verdict(), Verdict::Ambiguous);
    assert!(b.expose(Instrument::Spectrograph));
    let spect = b.strongest();
    assert_eq!((spect.axis, spect.seen, spect.mirror), (2, 34, -34));
    assert_eq!(b.verdict(), Verdict::Resolved);
    assert!(b.try_guess(b.guess().mirror()));
    assert_eq!(b.verdict(), Verdict::OtherSide);
    assert!(b.universe(3).is_none());
    assert!(b.recall());
    assert_eq!(b.verdict(), Verdict::Resolved);
    assert_eq!(b.log().count(), 2);

    assert!(b.visit(Stage::Fourth));
    assert_eq!(follow(&mut b), 6);
    assert_eq!(b.verdict(), Verdict::Ambiguous);
    for i in 0..3 {
        assert!(b.aim(i) || i == 0);
        assert!(b.expose(Instrument::PushY(i)));
        assert_eq!(b.model().separation.energy, 0);
        assert_eq!(b.verdict(), Verdict::Ambiguous);
        assert!(b.expose(Instrument::PushW(i)));
        assert_eq!(b.model().separation.pixels, [1, 1, 43][i as usize]);
        assert_eq!(
            b.verdict(),
            if i == 2 {
                Verdict::OtherSide
            } else {
                Verdict::Ambiguous
            }
        );
        assert!(b.universe(0).is_none());
    }
    assert!(b.try_guess(b.guess().mirror()));
    let detail = b.strongest();
    assert_eq!(
        (
            detail.epoch,
            detail.star,
            detail.axis,
            detail.seen,
            detail.predicted,
            detail.mirror
        ),
        (5, 2, 1, 990, 990, 947)
    );
    assert_eq!(b.log().count(), 3);
    let before = b.log().clone();
    assert!(b.expose(Instrument::Camera));
    assert_eq!(b.verdict(), Verdict::Ambiguous);
    assert!(b.recall());
    assert_eq!(b.log(), &before);
    assert_eq!(Log::read(&b.log().write()).unwrap(), before);
}

#[test]
fn solve_only_when_the_integer_plates_agree() {
    let stage = Stage::Fourth;
    let k = Guess {
        x: -2,
        z: 4,
        mass: 2,
        side: -1,
    };
    let mut plate = Evidence::record(stage, k, Instrument::PushW(2)).unwrap();
    let trip = plate.measure(k).unwrap();
    assert_eq!(trip.verdict(), Verdict::Resolved);
    assert_eq!(trip.trial.path[..=PULSE_DAY], trip.old.path[..=PULSE_DAY]);
    assert_ne!(trip.trial.path[PULSE_DAY + 1], trip.old.path[PULSE_DAY + 1]);
    plate.after[5][1].xy[0] += 1;
    assert_ne!(plate.measure(k).unwrap().verdict(), Verdict::Resolved);
    plate.before[0][0].xy[1] += 1;
    assert_eq!(plate.measure(k).unwrap().verdict(), Verdict::Track);
    assert!(Flight::trace(stage, k, Instrument::PushW(3)).is_none());
}

#[test]
fn untrusted_log_replays_receipts_and_checks_every_bound() {
    let mut b = Balance::open(Log::new(0));
    follow(&mut b);
    let bytes = b.log().write();
    for n in 0..bytes.len() {
        assert!(Log::read(&bytes[..n]).is_none())
    }
    assert!(Log::read(&[bytes.clone(), vec![0]].concat()).is_none());
    for (index, wrong) in [
        (0, 0),
        (1, 3),
        (2, 3),
        (3, 6),
        (12, 9),
        (13, 9),
        (14, 0),
        (15, 0),
        (16, 1),
        (21, 2),
        (26, 8),
        (27, 3),
        (30, 2),
        (35, 1),
    ] {
        let mut bad = bytes.clone();
        bad[index] = wrong;
        assert!(Log::read(&bad).is_none(), "byte {index}");
    }
    for i in i8::MIN..=i8::MAX {
        let k = Guess {
            x: i,
            z: i,
            mass: i as u8,
            side: i,
        };
        assert!(!k.valid(Stage::Plane));
        assert!(!k.mirror().valid(Stage::Plane));
        assert!(!b.try_guess(k));
    }
    assert!(!b.aim(3));
    assert!(!b.epoch(6));
    assert!(b.detail(usize::MAX).is_none());
    assert_eq!(b.log().write(), bytes);
}

#[test]
fn revisit_after_changing_device() {
    for seed in [1, 2, u32::MAX as u64, 1 << 40, u64::MAX] {
        let mut b = Balance::open(Log::new(seed));
        for stage in Stage::ALL {
            b.visit(stage);
            assert_eq!(b.verdict(), Verdict::Track);
            assert!(follow(&mut b) > 0);
            if stage == Stage::Spectrum {
                b.expose(Instrument::Spectrograph);
            }
            if stage == Stage::Fourth {
                for i in 0..3 {
                    b.expose(Instrument::PushW(i));
                    if b.verdict() != Verdict::Ambiguous {
                        break;
                    }
                }
            }
            if b.verdict() == Verdict::OtherSide {
                b.try_guess(b.guess().mirror());
            }
            assert_eq!(b.verdict(), Verdict::Resolved);
            b = Balance::open(Log::read(&b.log().write()).unwrap());
            assert_eq!(b.verdict(), Verdict::Resolved);
        }
        assert_eq!(b.log().count(), 3);
        assert_eq!(b.log().seed(), seed)
    }
}

/// Sweep all 333,720 directed source/model pairs. Only the six adjacent
/// axis moves are legal. The metric must admit a strictly improving move
/// at every unsolved point, including the boundary of the search box.
#[test]
fn the_local_hint_never_traps_the_player() {
    for stage in Stage::ALL {
        let guide = Scale::new(stage);
        let mut grids = Vec::new();
        for x in -4..=4 {
            for z in -4..=4 {
                for mass in 0..5 {
                    let k = Guess {
                        x,
                        z,
                        mass,
                        ..stage.initial()
                    };
                    if k.valid(stage) {
                        let p = Flight::trace(stage, k, Instrument::Camera).unwrap().plate;
                        grids.push((k, guide.bend(&p)));
                    }
                }
            }
        }
        let around: Vec<Vec<_>> = grids
            .iter()
            .map(|(a, _)| {
                Step::ALL
                    .into_iter()
                    .filter_map(|step| step.apply(*a, stage))
                    .map(|k| grids.iter().position(|(q, _)| *q == k).unwrap())
                    .collect()
            })
            .collect();
        let mut far = 0;
        let mut nearest = u16::MAX;
        let mut gap = u16::MAX;
        let mut checked = 0;
        let mut max_path = 0;
        for (t, (_, target)) in grids.iter().enumerate() {
            let costs: Vec<_> = grids.iter().map(|(_, r)| target.distance(r)).collect();
            let mut order: Vec<_> = (0..costs.len()).collect();
            order.sort_by_key(|i| costs[*i]);
            let mut steps = vec![0; costs.len()];
            for i in order {
                if i == t {
                    assert_eq!(costs[i], 0);
                    continue;
                }
                let best = *around[i].iter().min_by_key(|j| costs[**j]).unwrap();
                assert!(costs[best] < costs[i]);
                steps[i] = 1 + steps[best];
                max_path = max_path.max(steps[i]);
                checked += 1;
                gap = gap.min(costs[i] - costs[best]);
                far = far.max(costs[i]);
                nearest = nearest.min(costs[i]);
            }
        }
        assert_eq!(checked, if stage == Stage::Plane { 6480 } else { 163620 });
        assert!(gap >= 3 && max_path <= 20);
        println!(
            "{stage:?} charts {} checked {checked} range {nearest}..{far} gap {gap} steps {max_path}",
            grids.len()
        );
    }
}
/// Check each day again after serializing, including a cache-cold seek
/// back through the instant of the intervention in either history.
#[test]
fn the_saved_universe_traces_every_point_on_the_detector() {
    for stage in Stage::ALL {
        let k = Guess {
            x: 1,
            z: -2,
            ..stage.initial()
        };
        for sensor in [
            Instrument::Camera,
            Instrument::Spectrograph,
            Instrument::PushW(2),
            Instrument::PushY(0),
        ] {
            if !sensor.valid(stage) {
                continue;
            }
            let a = Flight::trace(stage, k, sensor).unwrap();
            let b = Flight::trace(stage, k, Instrument::Camera).unwrap();
            for tier in [0, 3] {
                let w = super::sandbox(stage, k, sensor, tier).unwrap();
                let eye = crate::sandbox::Eye::new(&w.recipe, w.now());
                let (mut w, _) = crate::sandbox::World::load(&w.save(&eye), tier).unwrap();
                assert_eq!(w.tick(), 61);
                if matches!(sensor, Instrument::PushY(_) | Instrument::PushW(_)) {
                    assert_eq!(w.twin, Some(1));
                    assert_eq!(w.many.lines[1].born, 17);
                } else {
                    assert_eq!(w.twin, None)
                }
                for (j, line) in w.many.lines.iter_mut().enumerate() {
                    let refpath = if j == 0 { &a.path } else { &b.path };
                    for day in (line.time.start()..=line.time.end()).rev() {
                        line.time.seek(day);
                        if day == 0 {
                            continue;
                        }
                        let c = &line.time.now.cosmos;
                        for i in 0..4 {
                            assert_eq!(refpath[day as usize - 1][i], c.bodies[i].pos)
                        }
                    }
                }
            }
        }
    }
}
