//! Raw time tags, reference ground truth and computed results. The checker
//! does not need the chamber's station construction or a game installation.
use inf_game::{
    fix::{Call, Pair, VARIANTS},
    parallax::VISITS,
};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for (site, v) in VISITS.into_iter().enumerate() {
        let (x, h, _) = v.reconstruct().unwrap();
        let l = x.here.land.as_ref().unwrap();
        let pair = Pair::find(site, l.seed, l.radius, &h).unwrap();
        writeln!(
            out,
            "S {site} {:.17e} {} {}",
            pair.radius, pair.names[0], pair.names[1]
        )?;
        for dir in pair.directions {
            writeln!(out, "P {:.17e} {:.17e} {:.17e}", dir.x, dir.y, dir.z)?;
        }
        for array in 0..VARIANTS {
            for from in 0..2 {
                let call = Call { site, array, from };
                let save = call.save().unwrap();
                let signal = pair.record(Call::read(&save).unwrap()).unwrap();
                writeln!(out, "C {array} {from} {}", save.to_code())?;
                for event in signal.four.into_iter().chain(signal.roots) {
                    let p = event.at;
                    writeln!(
                        out,
                        "E {:.17e} {:.17e} {:.17e} {:.17e}",
                        p.x, p.y, p.z, event.time
                    )?;
                }
                for (i, r) in signal.posts.iter().enumerate() {
                    let [a, b] = signal.predictions(i).unwrap();
                    writeln!(
                        out,
                        "R {:.17e} {:.17e} {:.17e} {} {a} {b} {}",
                        r.at.x,
                        r.at.y,
                        r.at.z,
                        r.tick,
                        signal.mask(i)
                    )?;
                }
            }
        }
    }
    Ok(())
}
