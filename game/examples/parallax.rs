//! Feed a second implementation the nights, the measured double rays,
//! all pair classifications and the focus control, without a platform.
use inf_game::parallax::{
    NIGHTS, VISITS,
    roll::{Card, MAX, MIN},
};
use inf_universe::parallax::Sight;
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for (i, visit) in VISITS.into_iter().enumerate() {
        let (x, h, p) = visit.reconstruct().expect("working square");
        let at = x.here.system.as_ref().unwrap();
        let land = x.here.path.body.unwrap();
        let dir = h.places[visit.city].dir;
        let [a, b] = p.interval;
        writeln!(
            out,
            "SITE {i} {} {} {a} {b} {} {} {} {} {} {} {}",
            p.city,
            p.name,
            p.target.x,
            p.target.y,
            p.target.z,
            at.radius(land),
            dir.x,
            dir.y,
            dir.z
        )?;
        for (era, set) in p.nights.iter().enumerate() {
            for (j, n) in set.iter().enumerate() {
                let centre = at.place(land, n.years, &x.here.rules);
                let ray = Sight::at(n.eye, p.target).ray;
                write!(
                    out,
                    "N {era} {j} {} {} {} {}",
                    n.years,
                    n.sun,
                    n.altitude(p.target),
                    u8::from(n.clear(p.target))
                )?;
                for v in [centre, n.eye, n.up, ray] {
                    write!(out, " {} {} {}", v.x, v.y, v.z)?;
                }
                for k in 0..at.stars.len() {
                    let v = at.place(
                        inf_universe::system::Where::Star(k as u8),
                        n.years,
                        &x.here.rules,
                    );
                    write!(out, " {} {} {}", v.x, v.y, v.z)?;
                }
                writeln!(out)?;
            }
        }
        for a in 0..NIGHTS {
            for b in 0..NIGHTS {
                let Some(pair) = p.pair(a, b) else {
                    writeln!(out, "X {a} {b}")?;
                    continue;
                };
                write!(out, "P {a} {b} {} {}", pair.angle, pair.range)?;
                for d in MIN..=MAX {
                    let reply = Card {
                        site: i,
                        record: Some([a as u8, b as u8, d]),
                    };
                    let shift = pair.shift(f64::from(d) / 10.).unwrap();
                    write!(out, " {} {}", u8::from(reply.replay(&p).is_some()), shift)?;
                }
                writeln!(out)?;
            }
        }
    }
    out.flush()
}
