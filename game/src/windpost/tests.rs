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
