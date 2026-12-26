use super::*;
use crate::sandbox::Eye;

#[test]
fn before_and_after_the_seam_mass_camera_and_time_are_real() {
    for card in MISSIONS {
        let mut f = card.flight().unwrap();
        let mass = f.world.now().total_mass() + f.world.ghost().unwrap().total_mass();
        assert!(f.goal().is_none());
        assert_eq!(f.advance(card.witness.gate() - 1), Some(false));
        let prior = f.sample().state;
        assert_eq!(prior.pos.w, 0.);
        assert_eq!(f.world.many.active, 0);
        assert_eq!(f.advance(1), Some(false));
        assert_eq!(f.world.many.active, 1);
        let hand = f.sample().state;
        assert!((hand.pos - prior.pos).len() < 0.025);
        assert!(hand.pos.w.abs() < 1e-12);
        assert!((hand.vel.len() - prior.vel.len() * card.witness.factor()).abs() < 2e-5);
        assert_eq!(f.world.ghost().unwrap().bodies.len(), 1);
        assert!(
            (f.world.now().total_mass() + f.world.ghost().unwrap().total_mass() - mass).abs()
                < 1e-13
        );
        while !f.advance(7).unwrap() {}
        let goal = f.goal().unwrap();
        let h = f.digest();
        assert_eq!(h, card.objective().unwrap().digest);
        assert!(f.result(goal).unwrap().arrived());
        assert_eq!(goal.needs_w(), card.sky.course == 2);
        assert!((f.world.now().years - STEP * LENGTH as f64).abs() < 1e-11);
        let eye = Eye::new(&f.world.recipe, f.world.now());
        let (mut copy, _) = World::load(&f.world.save(&eye), 0).unwrap();
        assert_eq!(copy.now().hash(), h);
        for t in [
            0,
            card.witness.gate() - 1,
            card.witness.gate(),
            LENGTH,
            4,
            LENGTH,
        ] {
            f.seek(t);
            let sample = f.sample();
            assert_eq!(f.time(), t);
            assert_eq!(State::read(&f.world).unwrap(), sample.state);
            assert_eq!(f.world.now().years, f.world.ghost().unwrap().years);
            assert!(State::read(&f.world).is_some());
            let l = &mut copy.many.lines[sample.line].time;
            l.seek(sample.tick);
            assert_eq!(l.now.cosmos.hash(), f.digest());
        }
        assert_eq!(h, f.digest());
        let initial = Flight::new(card.sky, Dial::FIRST)
            .unwrap()
            .complete()
            .unwrap();
        let miss = initial.result(goal).unwrap();
        eprintln!(
            "{} tick={} goal={:?} offset={:.3} pivot={:.3} digest={:016x}",
            card.sky.title(),
            card.witness.gate(),
            goal.target,
            miss.ratio,
            f.impulse,
            h
        );
        assert!(!miss.arrived());
    }
}

#[test]
fn fourth_axis_is_necessary_even_when_the_screen_centres_line_up() {
    let card = MISSIONS[2];
    let goal = card.objective().unwrap();
    let mut shadow = goal.target;
    shadow.pos.w = 0.;
    shadow.vel.w = 0.;
    assert!(goal.needs_w() && !goal.miss(shadow).arrived());
    for i in [0, 10, 16, 24, 30] {
        let wrong = Flight::new(
            card.sky,
            Dial {
                index: i,
                turn: 0,
                ..card.witness
            },
        )
        .unwrap()
        .complete()
        .unwrap();
        assert_eq!(wrong.last().state.pos.w, 0.);
        assert!(!wrong.result(goal).unwrap().arrived());
    }
    let opposite = Flight::new(
        card.sky,
        Dial {
            turn: -card.witness.turn,
            ..card.witness
        },
    )
    .unwrap()
    .complete()
    .unwrap();
    assert!((opposite.last().state.pos.xyz() - goal.target.pos.xyz()).len() < 1e-9);
    assert!((opposite.last().state.pos.w + goal.target.pos.w).abs() < 1e-9);
    assert!(!opposite.result(goal).unwrap().arrived());
}

#[test]
fn actual_flight_builds_a_playable_shared_card_with_no_foreign_coordinates() {
    let mut f = Flight::new(
        Sky {
            course: 2,
            seed: 143,
        },
        Dial {
            index: 24,
            turn: -6,
            thrust: 1,
        },
    )
    .unwrap();
    assert_eq!(f.advance(50), Some(false));
    assert!(f.goal().is_none());
    f.seek(8);
    assert_eq!(f.sample().tick, 9);
    f.advance(LENGTH).unwrap();
    let goal = f.goal().unwrap();
    let bytes = goal.card.store().encode();
    assert!(bytes.len() <= 64);
    let file = Save::decode(&bytes, &[]).unwrap();
    let code = file.to_code();
    let card = Card::read(&Save::from_code(&code, &[]).unwrap()).unwrap();
    assert_eq!(card, goal.card);
    assert_eq!(card.objective().unwrap().digest, goal.digest);
    for mut c in [card, MISSIONS[0], MISSIONS[1]] {
        c.witness.turn = if c.sky.course == 2 { i8::MIN } else { 3 };
        assert!(Card::read(&c.store()).is_none());
    }
    let mut sketch = file.clone();
    sketch.put(KEY, &(FORMAT + 1, card));
    assert!(Card::read(&sketch).is_none());
    let mut extra = file;
    extra.put(b"MANY", &1u32);
    assert!(Card::read(&extra).is_none());
}

#[test]
fn generated_skies_and_control_limits_are_reachable() {
    for seed in [0, 1, u64::MAX, 0x74696465] {
        for course in 0..3 {
            let sky = Sky { seed, course };
            for index in [0, 15, 30] {
                for sign in [-1i8, 1] {
                    let dial = Dial {
                        index,
                        thrust: if course > 0 { 8 * sign } else { 0 },
                        turn: if course > 1 { 12 * sign } else { 0 },
                    };
                    let f = Flight::new(sky, dial).unwrap().complete().unwrap();
                    let card = f.goal().unwrap();
                    assert!(f.result(card).unwrap().arrived());
                    assert!(f.route.iter().all(|s| s.state.pos.len() < 10.));
                }
            }
        }
    }
}

#[test]
fn an_interrupted_transfer_does_not_advance_beyond_the_last_sample() {
    let mut f = MISSIONS[2].flight().unwrap();
    f.advance(f.dial.gate() - 1).unwrap();
    let old = f.sample();
    f.world.twin = None;
    assert_eq!(f.advance(1), None);
    assert_eq!(old.state, f.sample().state);
    assert_eq!(f.world.tick(), old.tick);
    assert!(f.goal().is_none());
}

#[test]
fn folio_limits_duplicates_and_rejects_trailing_or_oversize_records() {
    let mut f = Folio::default();
    let mut c = MISSIONS[0];
    for seed in 1..=8 {
        c.sky.seed = seed;
        let g = c.objective().unwrap();
        f.retain(g);
        f.retain(g);
    }
    assert_eq!(
        f.0.iter().map(|c| c.sky.seed).collect::<Vec<_>>(),
        [8, 7, 6, 5]
    );
    let bytes = f.store();
    assert_eq!(Folio::read(&bytes), Some(f.clone()));
    assert_eq!(Folio::read(&[bytes, vec![1]].concat()), None);
    f.0[3] = f.0[0];
    assert!(Folio::read(&f.store()).is_none());
    assert!(Folio::read(&[255; 128]).is_none());
    let mut save = c.store();
    save.chunks[0].1.push(42);
    assert_eq!(Card::read(&save), None);
}
