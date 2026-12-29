//! Print each prefix just once. The benchmark reconstructs all admissible
//! walks in global coordinates, including prefixes without a solution.
use inf_game::armillary::{PORTS, ports, twins::Course};
use std::io::{self, Write};

fn visit(c: Course, w: &mut impl Write) -> io::Result<()> {
    let here = c.route().here();
    let [a, b, d, e] = here.raw();
    let corner = c.corner(c.here()).unwrap_or_default();
    let [x, y, z] = corner;
    writeln!(
        w,
        "{} {} {} {} {} {} {a} {b} {d} {e} {x} {y} {z} {}",
        c.here(),
        c.choices(),
        c.blocked(),
        c.clue().unwrap_or(PORTS),
        u8::from(c.solved()),
        here.scale(),
        c.route().angle()
    )?;
    for q in ports(c.choices()) {
        visit(c.step(q).unwrap(), w)?;
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut w = io::BufWriter::new(io::stdout().lock());
    for i in 0..PORTS {
        visit(Course::new(i).unwrap(), &mut w)?;
    }
    w.flush()
}
