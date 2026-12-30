//! Recalculate the game tracks from each quality profile. The audit uses
//! an independent real-valued intersection, not the game's integer search.
use inf_core::V3;
use inf_universe::web::{
    grow,
    infall::{Infall, Trace, sample},
};
use std::io::{self, Write};

fn abc(v: V3) -> String {
    format!("{:.16e} {:.16e} {:.16e}", v.x, v.y, v.z)
}
fn grains(w: &mut impl Write, tag: &str, tracks: &[Trace]) -> io::Result<()> {
    for t in tracks {
        write!(w, "{tag}")?;
        for x in t.q.into_iter().chain(t.psi) {
            write!(w, " {:.16e}", f64::from(x))?
        }
        writeln!(w)?;
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut sink = io::BufWriter::new(io::stdout().lock());
    for &(grid, count) in &[(32, 24000), (64, 60000), (64, 110000), (64, 220000)] {
        for seed in [7, 1, 42, 771, 119, 13, 26, 89, 55, 307, 1081, 40918] {
            let w = grow(seed, grid, count);
            let v = sample(&w.parcels);
            let full = seed == 7 && count == 24000;
            writeln!(
                sink,
                "W {seed} {grid} {count} {} {} {}",
                w.parcels.len(),
                w.knots.len(),
                v.len()
            )?;
            if full {
                grains(&mut sink, "P", &v)?
            }
            for (k, &centre) in w.knots.iter().enumerate() {
                if let Some(s) = Infall::find(&v, centre) {
                    writeln!(sink, "K {k} {} {}", abc(s.centre), s.radius)?;
                    for (j, current) in s.currents.iter().enumerate() {
                        let [a, b] = current.window();
                        write!(
                            sink,
                            "A {a} {b} {} {} {} {}",
                            s.counts(a - 1)[j],
                            s.counts(a)[j],
                            s.counts(b)[j],
                            s.counts(b + 1)[j]
                        )?;
                        for i in current.events {
                            write!(sink, " {i}")?
                        }
                        writeln!(sink)?;
                        grains(&mut sink, "T", &current.grains)?;
                    }
                    let [[a, b], [c, d]] = s.currents.each_ref().map(|f| f.window());
                    let t = (a.max(c) + b.min(d)) / 2;
                    let proof = match s.evidence(t) {
                        Some(inf_universe::web::infall::Proof::Together) => 1,
                        Some(inf_universe::web::infall::Proof::Apart) => 2,
                        None => 0,
                    };
                    writeln!(sink, "E {t} {proof}")?;
                } else {
                    writeln!(sink, "X {k} {}", abc(centre))?
                }
            }
        }
    }
    sink.flush()
}
