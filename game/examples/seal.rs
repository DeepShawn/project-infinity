//! Export every detent and sweep, including rejected turns, without the
//! display layer. Read the resulting NDJSON with benchmarks/seal.py.
use inf_dimension::chiral::Frame;
use inf_game::seal::{Desk, Seal, turn};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for site in 0..3 {
        let s = Seal::story(site).unwrap();
        let mut seen = [false; Frame::COUNT];
        let mut frontier = vec![Frame::ID];
        let depth = s.distances(true);
        let spatial = s.distances(false);
        while let Some(f) = frontier.pop() {
            if std::mem::replace(&mut seen[f.index()], true) {
                continue;
            }
            for a in 0..6 {
                let k = turn(a).unwrap();
                let next = f.turn(k);
                frontier.push(next);
                let hit = s.obstructed(f, k).map_or("null".into(), |c| {
                    format!("[{},{},{:.15}]", c.bead, c.obstacle, c.arc.first)
                });
                writeln!(
                    out,
                    r#"["edge",{site},{:?},{a},{:?},{hit},{},{}]"#,
                    f.rows(),
                    next.rows(),
                    depth[f.index()],
                    spatial[f.index()]
                )?;
            }
        }
        for t in Seal::moulds() {
            let puzzle = Seal::new(site, t).unwrap();
            let mut d = Desk::start(puzzle);
            let mut route = Vec::new();
            while !d.solved() {
                let a = d.hint().unwrap();
                route.push(a);
                assert!(route.len() < Frame::COUNT && d.try_turn(a, false));
            }
            writeln!(
                out,
                r#"["puzzle",{site},{:?},{route:?},"{}"]"#,
                t.rows(),
                puzzle.save().to_code()
            )?;
        }
    }
    Ok(())
}
