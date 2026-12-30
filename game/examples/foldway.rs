use inf_game::{
    fix::Pair,
    foldway::{Crossings, measure},
    parallax::VISITS,
};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for (site, v) in VISITS.into_iter().enumerate() {
        let (x, h, _) = v.reconstruct().unwrap();
        let land = x.here.land.as_ref().unwrap();
        let p = Pair::find(site, land.seed, land.radius, &h).unwrap();
        let towns = Crossings::at(&p, &h).unwrap();
        for home in 0..2 {
            let (l, r) = towns.bridge(&p, home).unwrap();
            let [a, b] = &r.names;
            let [u, v] = r.homes;
            writeln!(
                out,
                "S {site} {home} {a} {b} {u} {v} {} {} {}",
                r.km,
                r.limit,
                l.blocks.len()
            )?;
            for entry in &l.portals {
                let g = &entry.gate;
                writeln!(
                    out,
                    "G {} {} {:.17e} {:.17e}",
                    g.space,
                    g.link.unwrap(),
                    g.half.x,
                    g.half.y
                )?;
            }
            for s in measure(l, &r).unwrap() {
                writeln!(
                    out,
                    "T {} {} {:.17e} {} {:.17e} {} {} {}",
                    s.tick,
                    s.person,
                    s.scale,
                    s.seal,
                    s.mass,
                    u8::from(s.held),
                    u8::from(s.latched),
                    u8::from(s.done)
                )?;
            }
        }
    }
    Ok(())
}
