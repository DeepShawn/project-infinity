//! Output from the actual Axiom ephemerides and player launch path.
//! Pipe to benchmarks/sling.py for an independent collision and orbit check.
use inf_game::sling::{Aim, Burst, Histories, ROOMS, SIDE};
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
    // The anchor list includes a corner, an edge, a drifting member
    // and both sides of a narrow fault in the paired gate map.
    for (room, x, y) in [
        (0, 29, 20),
        (0, 34, 26),
        (0, 39, 39),
        (0, 33, 36),
        (0, 0, 40),
        (1, 14, 20),
        (1, 16, 4),
        (1, 13, 28),
        (1, 0, 0),
        (2, 25, 17),
        (2, 21, 35),
        (2, 17, 18),
        (2, 21, 34),
        (2, 40, 5),
    ] {
        let mut burst = Burst::new(stars.pair(room).unwrap(), Aim::new(x, y).unwrap());
        while !burst.ready() {
            burst.advance(&stars, 9);
        }
        for drop in burst.drops() {
            let [dx, dy] = drop.offset;
            write!(
                out,
                "R {room} {x} {y} {dx} {dy} {} {} {}",
                burst.duration(),
                drop.mask_at(burst.duration() * 0.5),
                drop.mask_at(burst.duration())
            )?;
            for line in &drop.lines {
                let p = line.impact;
                let code = match p.end {
                    End::Gate(n) => n,
                    End::Hot(n) => 12 + n,
                    End::Drifting => 15,
                };
                let [u, v] = p.at;
                write!(out, " {code} {} {u} {v}", p.tick)?;
            }
            writeln!(out)?;
        }
    }
    out.flush()
}
