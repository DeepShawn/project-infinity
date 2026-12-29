//! Write each possible closure, including impossible cuts, then walk the
//! hint tree in station order. The independent matrix oracle uses neither
//! the engine's prefix index nor its formula for the spin of an edge.
use inf_game::armillary::{
    Route,
    detour::{self, Seal},
    ports,
    spin::walks,
};
use std::io::{self, Write};

fn address(r: Route) -> u32 {
    r.hops().iter().fold(0, |d, &p| d * 24 + u32::from(p))
}
fn traverse(out: &mut impl Write, r: Route, seal: Seal) -> io::Result<()> {
    let puzzle = Some(seal);
    let g = detour::moves(r, puzzle, true);
    assert!(g.count > 0);
    let legal = detour::moves(r, puzzle, false);
    assert_eq!(g.next & !legal.next, 0);
    writeln!(out, "P {} {} {} {}", r.count(), address(r), g.count, g.next)?;
    if r.count() == 6 {
        assert_eq!(g.count, 1);
        assert!(seal.accepts(r));
    }
    for to in ports(g.next) {
        traverse(out, detour::advance(r, to, puzzle).unwrap(), seal)?;
    }
    Ok(())
}
fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut source = Vec::new();
    walks(|r| {
        if detour::circuit(r) {
            source.push(r)
        }
    });
    source.sort_by_key(|r| address(*r));
    for r in source {
        let options = detour::closures(r);
        for &i in &r.hops()[..5] {
            let via = usize::from(i);
            let count = options[via];
            writeln!(out, "C {} {} {}", address(r), i, count)?;
            let puzzle = Seal::new(r, via);
            assert_eq!(puzzle.is_some(), count > 0);
            if let Some(letter) = puzzle {
                traverse(&mut out, Route::default(), letter)?;
            }
        }
    }
    out.flush()
}
