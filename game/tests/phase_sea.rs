//! Directly forced scalar reference, recomputed by benchmarks/phase_sea.py.
use inf_game::ripple::{Bench, ROOMS, Setting};
use inf_physics::membrane::{END, PERIOD};
use std::fmt::Write;

#[test]
fn both_towers_match_direct_forcing_at_every_phase() {
    let mut output = String::from("room,port,degrees,dark,bright\n");
    for room in 0..ROOMS {
        for port in 0..4 {
            let Some(mut b) = Bench::new(room, Setting { port, phase: 0 }) else {
                continue;
            };
            b.sea.advance(END);
            for phase in 0..PERIOD {
                let [a, c] = b
                    .lights()
                    .map(|v| v.map_or_else(|| "-".into(), |n| n.to_string()));
                writeln!(output, "{room},{port},{},{a},{c}", phase * 360 / PERIOD).unwrap();
                b.turn(1);
            }
        }
    }
    let expected = include_str!("../../tests/phase-sea.csv");
    assert_eq!(expected.lines().count(), 145);
    assert_eq!(output.lines().count(), expected.lines().count());
    for (actual, direct) in output.lines().zip(expected.lines()) {
        assert_eq!(actual, direct, "room,port,degrees,dark,bright");
    }
}
