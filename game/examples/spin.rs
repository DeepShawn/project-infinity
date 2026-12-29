//! Emit only numbers and labelled routes. The independent frame
//! calculation in benchmarks/spin.py determines the expected outcomes.
use inf_core::{Quat, m};
use inf_game::armillary::{
    Route,
    spin::{Spin, Task, exits, walks},
};
use std::{
    collections::BTreeMap,
    io::{self, Write},
};

fn address(r: Route) -> u32 {
    r.hops().iter().fold(0, |n, &p| n * 24 + u32::from(p))
}
fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut tours = BTreeMap::new();
    walks(|r| assert!(tours.insert(address(r), r).is_none()));
    let arm = Spin::lift(Task::Twin.guide_arm()).rotor();
    let mut deep = Vec::new();
    for (code, r) in tours {
        let spin = Spin::lift(r);
        let [w, x, y, z] = spin.raw();
        let rotor = spin.rotor();
        let [a, b] = exits(Quat::ID, rotor, 0.);
        let [c, d] = exits(arm, rotor, m::PI / 3.);
        let hits = [Task::Eclipse, Task::Half, Task::Twin].map(|t| u8::from(t.solved(r)));
        if hits[0] != 0 {
            deep.push(r)
        }
        let [h, i, j] = hits;
        writeln!(out, "L {code} {w} {x} {y} {z} {h} {i} {j} {a} {b} {c} {d}")?;
    }
    for &a in &deep {
        for &b in &deep {
            let all = b
                .hops()
                .iter()
                .fold(a, |r, &p| Task::Double.step(r, usize::from(p)).unwrap());
            let [w, x, y, z] = Spin::lift(all).raw();
            writeln!(
                out,
                "D {} {} {w} {x} {y} {z} {}",
                address(a),
                address(b),
                u8::from(Task::Double.solved(all))
            )?;
        }
    }
    Ok(())
}
