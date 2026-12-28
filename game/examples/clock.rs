//! Emit actual clock readings and every accepted calibration for an
//! independent solver. No GPU, saved solutions or input data are used.
use inf_core::m;
use inf_game::bezel::{Course, DELAY, Dials, HIGH, ROOMS};
use inf_physics::{echo, photon};

fn emit(key: u16, radius: f64, f: echo::Return) {
    let echo::Return {
        impact,
        arrival,
        proper,
        closest,
        ..
    } = f;
    println!(
        "ray {key} {radius:e} {impact:e} {:e} {:e} {proper:e} {closest:e}",
        arrival.phi, arrival.time
    );
}

fn main() {
    for dial in 1..=HIGH {
        let c = Course::new(0, Dials::new([dial, 1, 0]).unwrap()).unwrap();
        emit(dial, 5., c.beams[0].flight);
        for radius in [1.5, 2., 3., 4.875, c.beams[0].flight.closest + 1e-6] {
            let ring = c.ring(radius).unwrap();
            let rate = ring.rate.unwrap();
            if let Some([first, last]) = ring.crossings[0] {
                println!(
                    "ring {dial} {radius:e} {rate:e} {:e} {:e} {:e} {:e}",
                    first.phi, first.t, last.phi, last.t
                );
            } else {
                println!("ring {dial} {radius:e} {rate:e}");
            }
        }
    }
    for radius in [3., 4., 5., 8., 12., 16.] {
        let limit = radius / m::sqrt(1. - 1. / radius);
        for b in [
            photon::CRITICAL + 1.01e-10,
            photon::CRITICAL + 1.001e-9,
            photon::CRITICAL + 1e-7,
            3.,
            limit * 0.98,
            limit * (1. - 1.01e-6),
        ] {
            emit(0, radius, echo::round_trip(radius, b, |_| {}).unwrap());
        }
    }
    for stage in 0..ROOMS {
        let mut c = Course::new(stage, Dials::new([1, 1, 0]).unwrap()).unwrap();
        for blue in 1..=HIGH {
            c.change(0, i32::from(blue));
            // The clockwise pulse is independent of the other dial and delay.
            if !c.reading.hit[0] {
                continue;
            }
            for orange in 1..=if stage == 0 { 1 } else { HIGH } {
                c.change(1, i32::from(orange));
                for lag in 0..=if stage == 0 { 0 } else { DELAY } {
                    c.change(2, i32::from(lag));
                    if c.reading.solved {
                        assert_eq!(c.dials.raw(), [blue, orange, lag]);
                        println!("accept {stage} {blue} {orange} {lag}");
                    }
                }
            }
        }
    }
}
