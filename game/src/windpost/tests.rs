use super::*;
use crate::parallax::VISITS;

fn world(n: usize) -> Wind {
    let (x, h, _) = VISITS[n].reconstruct().unwrap();
    let land = x.here.land.as_ref().unwrap();
    let pair = Pair::find(n, land.seed, land.radius, &h).unwrap();
    let towns = Crossings::at(&pair, &h).unwrap();
    Wind::new(Street::pair(&pair, &towns))
}

fn run(w: &mut Wind, phase: Phase) {
    for _ in 0..TURN {
        assert_eq!(w.phase(), phase);
        let before = w.time();
        assert!(w.tick());
        assert_eq!(w.time().abs_diff(before), 1);
        assert_eq!(
            w.mass(),
            w.slots().iter().map(|b| b.count_ones()).sum::<u32>()
        );
    }
    assert!(!w.tick());
}

#[test]
fn replay_a_mistake_to_recover_the_unmodified_turnaround() {
    for i in 0..VISITS.len() {
        let mut w = world(i);
        assert_ne!(w.pair[0].solid, w.pair[1].solid);
        for side in 0..2 {
            assert_eq!(w.side(), side);
            assert!(w.street().solid.iter().any(|&v| v));
            assert!(w.send());
            let start = w.slots().to_vec();
            run(&mut w, Phase::Outward);
            let read = w.read();
            let turn = w.slots().to_vec();
            assert_ne!(turn, start);
            assert!(read.paper.iter().all(|&v| v > 0));
            assert!(w.invert());
            run(&mut w, Phase::Return);
            assert!(!w.solved());
            assert!(w.recovered() < w.mass() / 2);
            assert!(w.retry());
            run(&mut w, Phase::Retry);
            assert_eq!(w.slots(), turn);
            assert_eq!(w.read(), read);
            let mut guesses = Vec::new();
            for k in 0..MARKS {
                assert!(w.set(k));
                if w.aligned() == read.paper {
                    guesses.push(k);
                }
            }
            assert_eq!(guesses, [w.street().route]);
            assert!(w.set(guesses[0]));
            assert!(w.invert());
            run(&mut w, Phase::Return);
            assert_eq!(w.slots(), start);
            assert!(w.solved());
            assert_eq!(w.trials(), 2);
            assert!(!w.retry());
            w.reset();
            assert_eq!(w.trials(), 0);
            assert!(w.other());
        }
    }
}

#[test]
fn blank_invalid_and_midflight_operations_do_not_disturb_the_wind() {
    let mut w = world(0);
    assert!(!w.invert() && !w.retry() && !w.set(3) && !w.tick());
    w.clear();
    assert!(!w.send());
    assert!(!w.stroke([0, 0], [WIDTH, 0]));
    assert!(!w.stroke([1, ROWS], [0, 0]));
    assert_eq!(w.mass(), 0);
    assert!(w.stroke([WIDTH - 1, ROWS - 1], [0, 0]));
    assert!(
        w.slots()
            .chunks_exact(WIDTH)
            .all(|r| r.iter().any(|&b| b != 0))
    );
    let saved = w.slots().to_vec();
    let size = w.mass();
    assert!(w.stroke([0, 0], [WIDTH - 1, ROWS - 1]));
    assert_eq!(size, w.mass());
    assert!(w.send());
    assert!(!w.other() && !w.send() && !w.stroke([1, 1], [2, 2]) && !w.set(0));
    run(&mut w, Phase::Outward);
    assert!(!w.set(MARKS) && !w.other());
    assert!(w.set(w.street().route) && w.invert());
    assert!(!w.set(0) && !w.retry() && !w.invert());
    assert!(w.tick());
    assert!(!w.solved());
    w.reset();
    assert_eq!(w.phase(), Phase::Draw);
    assert_eq!(w.slots(), saved);
    assert_eq!(w.read(), Passing::default());
}

#[test]
fn a_dab_and_a_whole_page_can_both_go_home() {
    let mut w = world(0);
    for full in [false, true] {
        w.clear();
        if full {
            for r in 0..ROWS {
                assert!(w.stroke([0, r], [WIDTH - 1, r]));
            }
            assert_eq!(w.mass(), 3 * PAGE as u32);
        } else {
            assert!(w.stroke([0, 0], [0, 0]));
            assert_eq!(w.mass(), 12);
        }
        assert!(w.send());
        run(&mut w, Phase::Outward);
        assert!(w.read().paper.iter().sum::<u32>() > 0);
        assert!(w.set(w.street().route));
        assert_eq!(w.aligned(), w.read().paper);
        assert!(w.invert());
        run(&mut w, Phase::Return);
        assert!(w.solved());
    }
}
use super::airmail::{KEY as CARD, Postcard};
use inf_core::save::{Kind, Save};

#[test]
fn an_ink_exchange_reopens_at_the_same_gate_in_all_six_streets() {
    for n in 0..VISITS.len() {
        for side in 0..2 {
            let mut w = world(n);
            if side == 1 {
                assert!(w.other())
            }
            let q = w.postcard().unwrap();
            let s = q.save();
            let code = s.to_code();
            assert!(code.len() <= 768);
            assert_eq!(
                q,
                Postcard::read(&Save::from_code(&code, &[]).unwrap()).unwrap()
            );
            assert_eq!(
                q,
                Postcard::read(&Save::decode(&s.encode(), &[]).unwrap()).unwrap()
            );
            assert_eq!(q.call().site, n);
            assert!(q.unfold(world((n + 1) % 3).pair).is_none());
            let mut other = q.unfold(world(n).pair).unwrap();
            assert!(w.send());
            assert!(w.postcard().is_none());
            run(&mut w, Phase::Outward);
            run(&mut other, Phase::Outward);
            assert_eq!(other.slots(), w.slots());
            assert_eq!(other.read(), w.read());
            assert_eq!(other.side(), side);
            assert!(other.postcard().is_none() && !other.reply());
        }
    }
}

#[test]
fn two_people_can_use_the_same_cell_without_replacing_one_another() {
    let mut w = world(0);
    let gold = w.drawing.clone();
    let start = w.mass();
    let one = w.postcard().unwrap();
    assert!(w.send());
    run(&mut w, Phase::Outward);
    assert!(w.set(w.street().route) && w.invert());
    run(&mut w, Phase::Return);
    assert_eq!(w.postcard().unwrap(), one);
    assert!(w.reply());
    assert_eq!(w.side(), 1);
    assert!(!w.send() && w.postcard().is_none());
    w.signature();
    assert_eq!((w.blue(), w.mass()), (start, 2 * start));
    assert!(w.slots().iter().all(|&k| k == 0 || k == 63));
    w.clear();
    assert_eq!(w.drawing, gold);
    assert_eq!(w.mass(), start);
    assert_eq!(w.blue(), 0);
    assert!(w.stroke([1, 2], [37, 22]));
    let pair = w.postcard().unwrap();
    let mut remote = pair.unfold(world(0).pair).unwrap();
    assert_eq!(remote.drawing, w.drawing);
    assert_eq!(remote.second, w.second);
    assert!(w.send());
    run(&mut w, Phase::Outward);
    run(&mut remote, Phase::Outward);
    assert_eq!(remote.slots(), w.slots());
    assert_eq!(remote.dye(), w.dye());
    assert!(remote.invert());
    run(&mut remote, Phase::Return);
    assert!(!remote.solved() && remote.postcard().is_none());
    assert!(remote.retry());
    run(&mut remote, Phase::Retry);
    assert_eq!(remote.dye(), w.dye());
    assert!(remote.set(remote.street().route) && remote.invert());
    run(&mut remote, Phase::Return);
    assert!(remote.solved() && !remote.reply());
    assert_eq!(remote.postcard(), Some(pair));
    assert_eq!(remote.dye().unwrap()[..PAGE], w.second);
    assert!(
        remote
            .slots()
            .iter()
            .zip(remote.dye().unwrap())
            .zip(gold)
            .all(|((&q, &other), v)| q ^ other == v)
    );
}

#[test]
fn do_not_accept_empty_letters_extra_data_or_unknown_steps() {
    let s = world(0).postcard().unwrap().save();
    assert_eq!(s.raw(CARD).unwrap().len(), 531);
    let mut bad = s.clone();
    bad.kind = Kind::Replay;
    assert!(Postcard::read(&bad).is_none());
    let mut bad = s.clone();
    bad.version = 99;
    assert!(Postcard::read(&bad).is_none());
    let mut bad = s.clone();
    bad.chunks.push((u32::MAX, vec![]));
    assert!(Postcard::read(&bad).is_none());
    for fill in [0, 170] {
        let mut bad = s.clone();
        bad.chunks[0].1[3..].fill(fill);
        assert!(Postcard::read(&bad).is_none());
    }
    for (i, v) in [(0, 0), (0, 2), (1, 3), (2, 2)] {
        let mut bad = s.clone();
        bad.chunks[0].1[i] = v;
        assert!(Postcard::read(&bad).is_none());
    }
    let mut bad = s.clone();
    bad.chunks[0].1.push(0);
    assert!(Postcard::read(&bad).is_none());
    for _ in 0..2 {
        bad.chunks[0].1.pop();
    }
    assert!(Postcard::read(&bad).is_none());
}
