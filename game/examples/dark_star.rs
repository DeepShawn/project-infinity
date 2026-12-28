//! Emit every actually reachable camera exposure for the independent
//! inverse-problem check. The consumer also checks the full arrangement.
use inf_game::dark_star::{Flight, Guess, Instrument, Stage};

fn main() {
    use Instrument::*;
    for (s, stage) in Stage::ALL.into_iter().enumerate() {
        for x in -4..=4 {
            for z in -4..=4 {
                for mass in 0..5 {
                    for side in -1..=1 {
                        let k = Guess { x, z, mass, side };
                        if !k.valid(stage) {
                            continue;
                        }
                        for (sensor, instrument) in [
                            Camera,
                            Spectrograph,
                            PushY(0),
                            PushY(1),
                            PushY(2),
                            PushW(0),
                            PushW(1),
                            PushW(2),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if !instrument.valid(stage) {
                                continue;
                            }
                            let shot = Flight::trace(stage, k, instrument).expect("valid exposure");
                            let mut line = format!("{s} {x} {z} {mass} {side} {sensor}");
                            use std::fmt::Write as _;
                            for r in shot.plate.iter().flatten() {
                                write!(line, " {} {}", r.xy[0], r.xy[1]).unwrap();
                                if sensor == 1 {
                                    write!(line, " {}", r.redshift).unwrap();
                                }
                            }
                            println!("{line}");
                        }
                    }
                }
            }
        }
    }
}
