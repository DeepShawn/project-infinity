//! Emit real two-channel records and blind rescues for the independent
//! forward reference in benchmarks/undertow.py. The exercise labels only
//! affect the emitter, never the rank, second selection or scoring.
use inf_game::{
    ripple::shore,
    undertow::{EARS, GRID, Receiver, Tuning, message, site},
};
use inf_physics::membrane::mirror::{SAMPLES, Sounding};
use std::fmt::Write;

fn bytes(signal: &Sounding) -> String {
    let mut s = String::with_capacity(1280);
    for byte in signal.bytes() {
        write!(s, "{byte:02x}").unwrap();
    }
    s
}

fn rescue(stage: usize, tune: Tuning, signal: &Sounding) {
    let mut rx = Receiver::listen_both(stage, tune, signal).unwrap();
    rx.advance(SAMPLES);
    assert_eq!(rx.candidates(), 0);
    let mut order: [usize; GRID] = std::array::from_fn(|i| i);
    order.sort_by(|&a, &b| {
        rx.confidence(b)
            .unwrap()
            .total_cmp(&rx.confidence(a).unwrap())
    });
    let anchor = order[0];
    let a = rx.confidence(anchor).unwrap();
    assert!(rx.suppress(anchor));
    assert!(!rx.sea().ready());
    rx.advance(SAMPLES);
    assert_eq!(rx.candidates(), 1);
    let faint = (0..GRID).find(|&j| rx.identified(j)).unwrap();
    let after = rx.after().unwrap();
    let rank = 1 + order.iter().position(|&i| i == faint).unwrap();
    let f = after.fit(faint).unwrap();
    let b = after.original(faint).unwrap();
    assert!(f.positive());
    let second = rx.sea().similarity(site(faint)).unwrap();
    // Both sites came from the recording. Swap their order of cancellation
    // and reconstruct a fresh sea, as when a player restores the original.
    let mut swap = Receiver::listen_both(stage, tune, signal).unwrap();
    swap.advance(SAMPLES);
    assert!(swap.suppress(faint));
    swap.advance(SAMPLES);
    assert!(swap.identified(anchor));
    let other = swap.after().unwrap();
    let back = other.fit(anchor).unwrap();
    let replayed = swap.sea().similarity(site(anchor)).unwrap();
    println!(
        "pair {stage} {anchor} {faint} {rank} {a:.16e} {b:.16e} {:.16e} {:.16e} {:.16e} {second:.16e} {:.16e} {:.16e} {:.16e} {replayed:.16e} {}",
        after.remaining(),
        f.score,
        f.second / f.first,
        other.remaining(),
        back.score,
        back.second / back.first,
        bytes(signal)
    );
}

fn main() {
    for (stage, port, shift) in [(0, 0, 0), (1, 0, 4), (2, 3, -5)] {
        let stereo = Tuning {
            stereo: true,
            port,
            shift,
        };
        let call = message(stage).unwrap();
        println!("single {stage} {}", bytes(&call));
        let ports = if stage == 2 { 1..=3 } else { 0..=0 };
        for gate in ports {
            let trials: Vec<_> = if stage == 0 {
                vec![(false, 0), (true, 0)]
            } else {
                (-8..=8).map(|s| (true, s)).collect()
            };
            for (both, late) in trials {
                let tuning = Tuning {
                    stereo: both,
                    port: gate,
                    shift: late,
                };
                let mut rx = Receiver::listen(stage, tuning, &call).unwrap();
                rx.advance(SAMPLES);
                print!("trial {gate} {} {late} {}", u8::from(both), rx.candidates());
                for i in 0..GRID {
                    print!(" {:.16e}", rx.confidence(i).unwrap());
                }
                println!();
            }
        }
        let water = shore(stage, port as usize).unwrap();
        for strong in 0..GRID {
            for weak in 0..GRID {
                if strong == weak {
                    continue;
                }
                let clip =
                    Sounding::duet(&water, [site(strong), site(weak)], 0.25, EARS, shift).unwrap();
                rescue(stage, stereo, &Sounding::read(&clip.bytes()).unwrap());
            }
        }
    }
}
