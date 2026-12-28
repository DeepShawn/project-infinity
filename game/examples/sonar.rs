//! First-arrival records and equivalence classes for an independent checker.
//! Output order is part of the line protocol. No saved game or graphics.
use inf_game::sonar::{Array, Field};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for (stage, turn) in [(0, false), (1, false), (2, false), (2, true)] {
        let f = Field::new(stage, turn).unwrap();
        writeln!(
            out,
            "field {stage} {} {} {} {}",
            u8::from(turn),
            f.traces.len(),
            f.ports(),
            f.budget()
        )?;
        for t in &f.traces {
            write!(out, "at")?;
            for x in t.site {
                write!(out, " {x}")?;
            }
            for x in t.time {
                write!(out, " {x}")?;
            }
            writeln!(out)?;
        }
        for selected in 0..=u8::MAX {
            let a = Array { selected, turn };
            if !f.fits(a) {
                continue;
            }
            let c = f.classify(selected);
            let singles = c.clear.iter().filter(|&&x| x).count();
            writeln!(
                out,
                "set {selected} {} {singles} {}",
                c.groups,
                u8::from(f.solved(a))
            )?;
        }
    }
    out.flush()
}
