use super::*;
use crate::session::Session;
use inf_spacetime::World;
use std::collections::HashSet;

#[test]
fn all_fifteen_pairings_from_the_gate_world() {
    let set = Catalog::new(DEFAULT).unwrap();
    assert_eq!(set.widths(), [1.25, 2.5, 1.25, 2.5, 1.25, 2.5]);
    let mut seen = HashSet::new();
    for r in set.routes() {
        assert!(seen.insert(r.wire));
        for (i, &v) in r.wire.iter().enumerate() {
            assert_ne!(i, v as usize);
            assert_eq!(r.wire[v as usize], i as u8);
        }
    }
    assert_eq!(seen.len(), 15);
    let r = set.get(FIRST).unwrap();
    assert_eq!(r.path, [0, 2, 4]);
    assert_eq!((r.period, r.ratio), (3, 8.));
    assert!((r.horizon.unwrap() - (4. + (7. + 10. / 2. + 4. / 4.) * 8. / 7.)).abs() < 1e-9);
    assert_eq!(set.get(SEPARATE).unwrap().horizon, Some(12.));
    assert!(set.card(SEPARATE).is_none());
    assert!(set.routes().iter().any(|r| r.horizon.is_none()));
    assert!(set.card(FIRST).is_some());
}

#[test]
fn postcard_hides_the_route_and_requires_a_real_solution() {
    let set = Catalog::new(DEFAULT).unwrap();
    let card = set.card(FIRST).unwrap();
    let posted = card.save().encode();
    assert!(posted.len() < 64);
    let s = Save::bounded(&posted, &[], 64).unwrap();
    assert_eq!(Card::read(&s), Some(card));
    assert_eq!(
        Card::read(&Save::from_code(&s.to_code(), &[]).unwrap()),
        Some(card)
    );
    let mut conflict = s.clone();
    conflict.put(b"LEVL", &card.room());
    assert_eq!(Card::read(&conflict), None);
    for wrong in [
        Card { units: 0, ..card },
        Card {
            units: card.units + 1,
            ..card
        },
        Card {
            lengths: [0, 10, 8],
            ..card
        },
        Card {
            units: 1_200_000,
            ..card
        },
        Card { edition: 2, ..card },
        Card {
            units: u32::MAX,
            ..card
        },
    ] {
        assert_eq!(Card::read(&wrong.save()), None);
    }
    let room = card.room();
    assert_eq!(room.fault(), None);
    let mut b = Bot::new(room);
    b.wait(20);
    let cmd = |c| Input {
        cmds: vec![c],
        ..Input::default()
    };
    b.go(cmd(Cmd::Survey(0)));
    assert_eq!(b.s.now().sheets[0].levers, 0);
    let before = b.s.now().hash();
    for (a, z) in [(0, 3), (2, 5), (4, 1)] {
        b.go(cmd(Cmd::Sew(a, z)))
    }
    b.go(cmd(Cmd::Survey(0)));
    assert_eq!(b.s.now().sheets[0].levers, 1);
    assert_ne!(b.s.now().hash(), before);
    b.wait(7);
    b.finish().unwrap();
    assert!(b.s.now().done);
    assert_eq!(posted.len(), 24);
    assert_eq!(s.to_code(), "4oieQwEWXkRYDQ0BV0VGVAcBBAcKkoxz");
}

#[test]
fn the_full_first_route_has_the_expected_metric_in_the_player_room() {
    for n in MIN..=MAX {
        let lengths = [MIN + MAX - n, n, MAX];
        let set = Catalog::new(lengths).unwrap();
        let [a, b, c] = lengths.map(f64::from);
        let computed = a + (b + c / 2. + a / 4.) * 8. / 7.;
        assert!((set.get(FIRST).unwrap().horizon.unwrap() - computed).abs() < 1e-8);
        for route in set.options() {
            let s = Session::new(set.preview(route.wire).unwrap());
            let c = s.now();
            let station = c.built.stations[0];
            assert!(station.goal.holds(&station.read(c, 0).unwrap()));
        }
    }
}

#[test]
fn every_size_offers_a_puzzle_and_actual_stamp_tolerance_cannot_bypass_it() {
    for a in MIN..=MAX {
        for b in MIN..=MAX {
            for c in MIN..=MAX {
                let set = Catalog::new([a, b, c]).unwrap();
                assert!(set.options().next().is_some(), "{a} {b} {c}");
                for route in set.options() {
                    let card = set.card(route.wire).unwrap();
                    let mut accepted = 0;
                    for q in set.routes() {
                        if q.horizon
                            .is_some_and(|d| (d - card.target()).abs() <= 0.0001)
                        {
                            assert_eq!(q.period, 3);
                            assert_eq!(set.card(q.wire), Some(card));
                            accepted += 1;
                        }
                    }
                    assert_eq!(accepted, set.solutions(card));
                    assert!(accepted > 0);
                }
            }
        }
    }
}
