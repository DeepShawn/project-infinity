use super::*;
use inf_physics::membrane::mirror::BYTES;

#[test]
fn one_clock_leaves_two_images() {
    let clip = message(0).unwrap();
    let mut rig = Receiver::listen(0, Tuning::initial(0), &clip).unwrap();
    rig.advance(SAMPLES - 1);
    assert!(rig.confidence(7).is_none());
    rig.advance(1);
    assert_eq!(rig.candidates(), 2);
    assert!(!rig.identified(7));
    assert!(rig.confidence(7).unwrap() > 0.9999999 && rig.confidence(27).unwrap() > 0.9999999)
}
#[test]
fn search_every_mouth_and_clock_on_the_received_samples() {
    let mut book = Book::default();
    for (stage, solution) in [(0, (0, 0, 7)), (1, (0, 4, 23)), (2, (3, -5, 11))] {
        let bytes = message(stage).unwrap().bytes();
        assert_eq!(bytes.len(), BYTES);
        let signal = Sounding::read(&bytes).unwrap();
        let mut winners = vec![];
        let mut lower = 0_f64;
        for port in 0..=3 {
            for shift in -8..=8 {
                let tune = Tuning {
                    stereo: true,
                    shift,
                    port,
                };
                let Some(mut rig) = Receiver::listen(stage, tune, &signal) else {
                    continue;
                };
                rig.advance(usize::MAX);
                for i in 0..GRID {
                    let score = rig.confidence(i).unwrap();
                    if !rig.identified(i) {
                        lower = lower.max(score);
                        continue;
                    }
                    assert!(score > 0.9999999);
                    assert!(book.mark(stage, tune, i));
                    winners.push((port, shift, i));
                    let raw = rig.sea().frame(SAMPLES).unwrap();
                    let high = (0..raw.len())
                        .max_by(|&a, &b| raw[a].total_cmp(&raw[b]))
                        .unwrap();
                    println!(
                        "stage {stage} solution {port}/{shift}/{i} raw max {high} goal {} similarity {score}",
                        site(i)
                    );
                    if stage == 2 {
                        assert_ne!(high, site(i))
                    }
                }
            }
        }
        println!("stage {stage} strongest rejected hypothesis {lower}");
        assert!(lower < 0.84);
        assert_eq!(winners, [solution]);
    }
    let proof = book.write();
    assert_eq!(proof, [1, 8, 8, 12, 24, 54, 12]);
    assert_eq!(Book::read(&proof, 7), Some(book));
    for (k, n) in [
        (0, 0),
        (1, 255),
        (1, 7),
        (2, 0),
        (2, 36),
        (3, 13),
        (4, 25),
        (5, 20),
        (5, 53),
        (6, 13),
    ] {
        let mut bad = proof.clone();
        bad[k] = n;
        assert_eq!(Book::read(&bad, 7), None);
    }
    assert!(Book::read(&proof[..6], 7).is_none());
}
#[test]
fn no_answer_is_needed_to_find_a_new_emitter() {
    // An entirely different position and clock. Same stage geometry.
    let coast = shore(2, 2).unwrap();
    let clip = Sounding::record(&coast, site(31), EARS, 6).unwrap();
    let tune = Tuning {
        stereo: true,
        shift: 6,
        port: 2,
    };
    let mut rig = Receiver::listen(2, tune, &clip).unwrap();
    rig.advance(SAMPLES);
    assert!(rig.identified(31));
    assert!(!Book::default().mark(2, tune, 31));
    assert!(message(3).is_none());
}

#[test]
fn a_bookmark_replays_the_last_pair_in_the_right_ocean() {
    let seed = 7;
    let mut log = Book::default();
    assert_eq!(log.next_call(3), 0);
    for (stage, port, shift, single, round) in [
        (0, 0, 0, 7, 0),
        (1, 0, 4, 23, 328),
        (2, 3, -5, 11, duet::CALLS - 1),
    ] {
        let tune = Tuning {
            stereo: true,
            port,
            shift,
        };
        assert!(log.mark(stage, tune, single));
        let tape = duet::distress(stage, seed, round).unwrap();
        let mut scope = Receiver::listen_both(stage, tune, &tape).unwrap();
        scope.advance(SAMPLES);
        let peak = |r: &Receiver| {
            (0..GRID)
                .filter_map(|i| r.confidence(i).map(|q| (i, q)))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap()
                .0
        };
        let first = peak(&scope);
        assert!(!log.log_call(round, &scope, first));
        assert!(scope.suppress(first));
        scope.advance(SAMPLES);
        let second = peak(&scope);
        assert!(!log.log_call(duet::CALLS, &scope, second));
        assert!(!log.log_call(round, &scope, first));
        assert!(log.log_call(round, &scope, second));
        assert_eq!(log.next_call(stage), (round + 1) % duet::CALLS);
        let proof = log.write();
        assert_eq!(proof.len(), 19);
        assert_eq!(Book::read(&proof, seed).as_ref(), Some(&log));
        assert_eq!(Book::read(&proof, seed + 1), None);
        for (j, v) in [
            (0, 1),
            (1, 0),
            (2, 0),
            (7, 0),
            (8, 255),
            (9, 0),
            (9, 36),
            (9, proof[10]),
            (10, 0),
            (10, proof[9]),
        ] {
            let mut altered = proof.clone();
            altered[j] = v;
            assert_eq!(Book::read(&altered, seed), None);
        }
        for len in 0..proof.len() {
            assert_eq!(Book::read(&proof[..len], seed), None);
        }
        let mut empty = proof;
        empty[7..].fill(0);
        assert_eq!(Book::read(&empty, seed), None);
    }
}
