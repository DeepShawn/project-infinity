//! Exhaustive independent check, streamed to benchmarks/armillary.py.
use inf_game::armillary::{PORTS, Route, Test, chart, diagram, ports};
use std::io::{self, Write};

fn visit(out: &mut impl Write, t: Test, route: Route, code: usize) -> io::Result<()> {
    let n = route.here();
    if route.count() == t.limit() {
        let [a, b, c, d] = n.raw();
        return writeln!(out, "R {code} {a} {b} {c} {d} {}", u8::from(route.meets(t)));
    }
    let g = route.guidance(t);
    writeln!(out, "G {} {code} {} {}", route.count(), g.next, g.count)?;
    for i in ports(chart().neighbours(n.port())) {
        if let Some(next) = route.follow(t, i) {
            visit(out, t, next, code * PORTS + i)?;
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for i in 0..PORTS {
        let q = chart().point(i).unwrap();
        let [x, y] = diagram(q);
        writeln!(
            out,
            "P {i} {} {} {} {} {} {x} {y}",
            chart().neighbours(i),
            q.x,
            q.y,
            q.z,
            q.w
        )?;
    }
    for t in Test::ALL.into_iter().take(4) {
        writeln!(out, "T {} {}", t as u8, t.limit())?;
        visit(&mut out, t, Route::default(), 0)?;
    }
    out.flush()
}
