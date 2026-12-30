use super::*;

#[test]
fn only_w_can_fit_a_reversed_triad() {
    let moulds = Seal::moulds();
    for (i, &target) in moulds.iter().enumerate() {
        assert!(!moulds[..i].contains(&target));
        assert_eq!(target.hand(), -1);
        for p in BEADS {
            assert_eq!(target.apply(p).w, 0.);
        }
        for site in 0..3 {
            let seal = Seal::new(site, target).unwrap();
            assert_eq!(seal.distances(false)[Frame::ID.index()], u8::MAX);
            let d = seal.distances(true);
            assert!(!d.contains(&u8::MAX));
            let mut desk = Desk::start(seal);
            let n = desk.rest();
            assert!(n >= 2);
            let mut w = false;
            for remain in (1..=n).rev() {
                assert_eq!(desk.rest(), remain);
                let a = desk.hint().unwrap();
                w |= a >= 4;
                assert!(desk.try_turn(a, false));
            }
            assert!(w && desk.solved());
            assert_eq!(desk.steps(), n as usize);
            assert_eq!(desk.matched(), 3);
            assert!(desk.hint().is_none());
            while let Some(a) = desk.undo() {
                assert!(desk.try_turn(a, true));
            }
            assert_eq!((desk.steps(), desk.frame()), (0, Frame::ID));
            let text = seal.save().to_code();
            let parsed = Save::from_code(&text, &[]).unwrap();
            assert_eq!(Seal::read(&parsed), Some(seal));
        }
    }
}

#[test]
fn pegs_block_both_shortcuts_between_clear_stops() {
    let s = Seal::story(1).unwrap();
    let mut d = Desk::start(s);
    assert!(d.undo().is_none());
    for (a, obstacle) in [(4, 0), (5, 1)] {
        let k = turn(a).unwrap();
        let hit = s.obstructed(d.frame(), k).unwrap();
        assert_eq!((hit.bead, hit.obstacle), (0, obstacle));
        assert!((90. * hit.arc.first - 35.876249237).abs() < 1e-7);
        assert!((90. * hit.arc.closest - 53.130102354).abs() < 1e-7);
        assert!(hit.arc.distance < 1e-6);
        assert!(!d.try_turn(a, false));
        assert_eq!((d.frame(), d.steps(), d.rest()), (Frame::ID, 0, 4));
    }
    for a in [0, 4, 4, 0] {
        assert!(d.try_turn(a, false));
    }
    assert!(d.solved());
    assert!(!d.try_turn(2, true));
    assert!(d.try_turn(1, true));
    assert_eq!((d.rest(), d.steps()), (1, 3));
}

#[test]
fn shortest_routes_and_bounded_undo() {
    for (i, n) in [2, 4, 9].into_iter().enumerate() {
        let s = Seal::story(i).unwrap();
        assert_eq!(s.site(), i);
        let d = Desk::start(s);
        assert_eq!(d.rest(), n);
        assert_eq!(s.target().hand(), -1);
    }
    let mut d = Desk::start(Seal::story(0).unwrap());
    assert!(!d.try_turn(usize::MAX, false));
    for i in 0..71 {
        assert!(d.try_turn(i % 6, false));
    }
    for _ in 0..64 {
        assert!(d.try_turn(d.undo().unwrap(), true));
    }
    assert_eq!(d.steps(), 7);
    assert!(d.undo().is_none());
}

#[test]
fn reject_wrong_hands_coordinates_and_metadata() {
    let s = Seal::story(0).unwrap();
    assert_eq!(s.save().to_code(), "4oieVwE8RA62DAwBSEFORAYBAP8CA_w");
    assert!(Seal::story(3).is_none());
    assert!(Seal::new(1, Frame::ID).is_none());
    let mut x = s.save();
    x.kind = Kind::Chamber;
    assert!(Seal::read(&x).is_none());
    let mut x = s.save();
    x.chunks.push((tag(b"TEXT"), vec![]));
    assert!(Seal::read(&x).is_none());
    for bytes in [
        vec![],
        vec![1, 0, 255, 2, 3],
        vec![1, 0, 255, 2, 3, 252, 0],
        vec![0, 0, 255, 2, 3, 252],
        vec![1, 3, 255, 2, 3, 252],
        vec![1, 1, 255, 2, 0, 252],
        vec![1, 2, 255, 1, 3, 252],
        vec![1, 1, 1, 2, 3, 4],
        vec![1, 1, 1, 2, 4, 253],
        vec![1, 0, 128, 2, 3, 252],
    ] {
        let mut x = s.save();
        x.chunks[0].1 = bytes;
        assert!(Seal::read(&x).is_none());
    }
}
