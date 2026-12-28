//! Output from the actual Axiom ephemerides and player launch path.
//! Pipe to benchmarks/sling.py for an independent collision and orbit check.
use inf_game::sling::{Aim, Histories, ROOMS, SIDE};
use inf_physics::sling::End;
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let stars = Histories::build().expect("both star histories");
    for (world, field) in stars.0.iter().enumerate() {
        for (tick, [[a, b], [c, d], [e, f]]) in field.sky.iter().enumerate() {
            writeln!(out, "S {world} {tick} {a} {b} {c} {d} {e} {f}")?;
        }
    }
    for room in 0..ROOMS {
        let pair = stars.pair(room).unwrap();
        for cell in 0..SIDE * SIDE {
            let aim = Aim::from_index(cell).unwrap();
            let [x, y] = aim.at();
            let shot = pair.fire(aim);
            assert_eq!(shot.mask, pair.test(aim));
            let mask = shot.mask;
            let solved = u8::from(shot.solved);
            write!(out, "F {room} {x} {y} {mask} {solved}")?;
            for arc in &shot.lines {
                let impact = arc.impact;
                assert_eq!(arc.trail.last(), Some(&impact.at));
                let id = match impact.end {
                    End::Gate(n) => n,
                    End::Hot(n) => 12 + n,
                    End::Drifting => 15,
                };
                let [u, v] = impact.at;
                write!(out, " {id} {} {u} {v}", impact.tick)?;
            }
            writeln!(out)?;
        }
    }
    out.flush()
}
