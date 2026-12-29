use super::*;

const SOURCE: [u8; 6] = [1, 3, 4, 16, 21, 0];
const ONE: [u8; 6] = [21, 9, 8, 22, 1, 0];
const OTHER: [u8; 6] = [1, 22, 8, 9, 21, 0];

fn flight(path: &[u8]) -> Route {
    Route::read(Test::Free, path).unwrap()
}

#[test]
fn the_broken_route_is_never_a_reply() {
    let book = Seal::new(flight(&SOURCE), 3).unwrap();
    assert!(!book.accepts(book.original()));
    assert_eq!(book.signature(), [0, -24, -6, -48]);
    let a = flight(&ONE);
    let b = flight(&OTHER);
    assert_eq!(a.here(), b.here());
    assert_eq!(Spin::lift(a).raw(), Spin::lift(b).raw().map(|x| -x));
    assert!(book.answer(a).is_some());
    assert!(book.answer(b).is_none());
    let mut r = Route::default();
    for k in ONE {
        let g = moves(r, Some(book), true);
        assert_eq!(
            g,
            Guide {
                next: 1 << k,
                count: 1
            }
        );
        r = advance(r, k.into(), Some(book)).unwrap();
    }
    assert_eq!(a, r);
    assert_eq!(moves(b, Some(book), true), Guide::default());
    assert_eq!(moves(a, Some(book), true), Guide { count: 1, next: 0 });
    assert!(advance(a, 1, Some(book)).is_none());
}

#[test]
fn the_station_must_break_the_source_and_leave_a_solution() {
    let r = flight(&[1, 2, 14, 12, 10, 0]);
    assert!(circuit(r));
    assert!(Seal::new(r, 2).is_none());
    assert!(
        Seal::new(r, 0).is_none()
            && Seal::new(r, PORTS).is_none()
            && Seal::new(r, usize::MAX).is_none()
    );
    assert!(Seal::new(r, 7).is_none());
    assert!(Seal::new(flight(&[1, 0, 1, 0, 1, 0]), 1).is_none());
    assert!(advance(flight(&[1]), 0, None).is_none());
    assert!(advance(flight(&[1]), usize::MAX, None).is_none());
    let question = Seal::new(flight(&SOURCE), 3);
    assert!(advance(flight(&[1]), 3, question).is_none());
    assert_eq!(moves(Route::default(), None, false).count, 3560);
}

#[test]
fn the_envelope_can_neither_claim_a_win_nor_hide_a_chunk() {
    let seal = Seal::new(flight(&SOURCE), 3).unwrap();
    let blank = seal.card();
    let answered = seal.answer(flight(&ONE)).unwrap();
    for card in [blank, answered] {
        let s = card.save();
        let b = s.encode();
        assert!(b.len() <= 64);
        assert_eq!(Card::read(&Save::bounded(&b, &[], 64).unwrap()), Some(card));
        assert_eq!(
            Card::read(&Save::from_code(&s.to_code(), &[]).unwrap()),
            Some(card)
        );
        let mut foreign = s.clone();
        foreign.kind = Kind::Chamber;
        assert!(Card::read(&foreign).is_none());
        let mut extra = s.clone();
        extra.put(b"PLUS", &0u8);
        assert!(Card::read(&extra).is_none());
        for i in 0..12 {
            let mut short = s.clone();
            short.chunks[0].1.truncate(i);
            assert!(Card::read(&short).is_none());
            let mut bad = s.clone();
            bad.chunks[0].1[i] = 254;
            assert!(Card::read(&bad).is_none());
        }
        let mut long = s.clone();
        long.chunks[0].1.push(0);
        assert!(Card::read(&long).is_none());
        for forged in [OTHER, SOURCE] {
            let mut bad = s.clone();
            bad.chunks[0].1[7..].copy_from_slice(&forged[..5]);
            assert!(Card::read(&bad).is_none());
        }
    }
}

#[test]
fn every_simple_six_step_circuit_can_be_sent() {
    use std::collections::BTreeSet;
    let rows = atlas();
    let mut distribution = [0; 3];
    let mut pair_count = 0u32;
    assert_eq!(rows.len(), 3560);
    assert_eq!(
        rows.iter().map(|q| q.signal).collect::<BTreeSet<_>>().len(),
        991
    );
    for q in rows {
        let r = flight(&q.path);
        let ways = closures(r);
        assert!(ways.iter().any(|n| *n > 0));
        for &dark in &q.path[..5] {
            let n = ways[usize::from(dark)];
            distribution[usize::from(n.min(2))] += 1;
            pair_count += u32::from(n);
        }
    }
    assert_eq!(distribution, [968, 6720, 10112]);
    assert_eq!(pair_count, 97536);
}

#[test]
fn visiting_a_puzzle_preserves_both_separate_histories() {
    let mut local = Desk::default();
    for v in SOURCE {
        assert!(local.tap(usize::from(v)));
        assert_eq!(Desk::read(&local.write(), false), Some(local));
    }
    assert!(local.selecting());
    assert!(local.fail_at(3));
    let proposed = local.outgoing().unwrap();
    assert!(proposed.reply().is_none());
    let mut guest = Desk::open(proposed);
    assert!(!guest.edit() && !guest.fail_at(1));
    assert!(local.test());
    for d in [&mut guest, &mut local] {
        let incoming = d.received().is_some();
        for (attempt, right) in [(OTHER, false), (ONE, true)] {
            d.reset();
            for v in attempt {
                assert!(d.tap(usize::from(v)));
                assert_eq!(Desk::read(&d.write(), incoming).as_ref(), Some(&*d));
            }
            assert_eq!(d.solved(), right);
            assert_eq!(d.outgoing().is_some(), right);
        }
        let before = *d;
        assert!(d.undo());
        assert!(d.outgoing().is_none());
        assert!(d.recall());
        assert_eq!(*d, before);
    }
    let reply = guest.outgoing().unwrap();
    assert_eq!(reply, local.outgoing().unwrap());
    assert!(local.edit());
    assert_eq!(local.outgoing(), Some(proposed));
    let mut letter = Desk::open(reply);
    assert_eq!(letter.route(), flight(&ONE));
    letter.reset();
    assert_eq!(letter.received().unwrap().reply(), Some(flight(&ONE)));
    assert_eq!(letter.marked(), Some(flight(&ONE)));
    assert_eq!(Desk::read(&letter.write(), true), Some(letter));
    assert!(local.undo());
    assert!(local.marked().is_none() && local.seal().is_none());
}

#[test]
fn a_stale_or_untrusted_checkpoint_cannot_unlock_a_different_route() {
    let seal = Seal::new(flight(&SOURCE), 3).unwrap();
    let visitor = Desk::open(seal.answer(flight(&ONE)).unwrap());
    let full = visitor.write();
    assert_eq!(full.len(), 32);
    assert_eq!(Desk::read(&full, true), Some(visitor));
    assert_eq!(Desk::read(&full, false), None);
    for i in 0..full.len() {
        let mut b = full.clone();
        b[i] = 243;
        assert!(Desk::read(&b, true).is_none());
        assert!(Desk::read(&full[..i], true).is_none());
    }
    let mut forged = full.clone();
    forged[19..25].copy_from_slice(&OTHER);
    assert!(Desk::read(&forged, true).is_none());
    let mut bad = full.clone();
    bad[3] = 0;
    assert!(Desk::read(&bad, true).is_none());
    let mut replay = full.clone();
    replay[12..18].copy_from_slice(&SOURCE);
    assert!(Desk::read(&replay, true).is_none());
    assert!(Desk::read(&[1, 0, 0, 255, 2, 1, 0, 0, 0, 0], false).is_none());
}
