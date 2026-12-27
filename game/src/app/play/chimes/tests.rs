use super::*;
use inf_spacetime::World;

fn play(s: &mut Session, key: Option<u8>, record: &mut Vec<u64>) {
    let mut panel = Console::default();
    let mut input = Input::default();
    let state = Readout::new(s).unwrap();
    panel.schedule(state.c, state.score, key, &mut input.cmds);
    while panel.busy() {
        let frame = panel.take_ticks();
        assert!((1..=12).contains(&frame));
        for _ in 0..frame {
            s.step(std::mem::take(&mut input));
            record.push(s.now().hash())
        }
    }
}

// The one-press window search must restore exactly the same state as
// tapping rests one at a time. Compare intermediate history too. This
// catches lost plate contacts, mismatched echoes and off-by-one strikes.
#[test]
fn through_the_window_reproduces_every_intermediate_tick() {
    for (room, score, end, unlocked) in [
        ("chime", &[0, 1][..], 10, true),
        ("chime", &[1, 0][..], 10, false),
        ("tower", &[0, REST, 1, REST, 2][..], 21, false),
    ] {
        let run = |jump: bool| {
            let mut s = Session::new(levels::build(levels::stage(room).unwrap()));
            let mut log = Vec::new();
            for &k in score {
                play(&mut s, Some(k), &mut log);
            }
            if jump {
                play(&mut s, None, &mut log);
            } else {
                for _ in score.len()..end {
                    play(&mut s, Some(REST), &mut log);
                }
            }
            let state = Readout::new(&s).unwrap();
            assert_eq!(state.beat(), end as u64);
            assert_eq!(state.open, unlocked);
            assert_eq!(log.len(), end * 18);
            if room == "tower" {
                assert!(state.can_repeat);
                let clock = state.c;
                assert!(Console::reprise(&mut s, clock));
                assert_eq!(s.now().tick, 1);
                assert!(s.me().is_some());
                let first = Readout::new(&s).unwrap();
                assert!(first.echo && !first.can_repeat);
                assert_eq!(first.c.elapsed(), 1);
                if jump {
                    play(&mut s, None, &mut log);
                } else {
                    for _ in 0..end {
                        play(&mut s, Some(REST), &mut log);
                    }
                }
                let r = Readout::new(&s).unwrap();
                assert!(r.echo);
                assert_eq!(r.c.strike(2), Some(4));
                assert!(!r.open);
                assert_eq!(r.beat(), end as u64);
                assert_eq!(log.len(), 2 * end * 18 - 1);
            }
            log
        };
        let a = run(true);
        let b = run(false);
        for (i, (fast, manual)) in a.iter().zip(&b).enumerate() {
            assert_eq!(fast, manual, "{room} tick {i}");
        }
    }
}

#[test]
fn window_starts_the_clock_and_can_run_across_multiple_measures() {
    let mut s = Session::new(levels::build(levels::stage("chime").unwrap()));
    let mut buf = Vec::new();
    for b in [10, 22, 34] {
        play(&mut s, None, &mut buf);
        let r = Readout::new(&s).unwrap();
        assert_eq!(r.beat(), b);
        assert!(!r.open);
        assert_eq!(r.c.strike(0), None);
        assert_eq!(r.c.strike(1), None);
    }
}
