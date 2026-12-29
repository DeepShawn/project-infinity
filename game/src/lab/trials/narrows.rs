//! Changing a heading by one notch can swap the absorbing surface
//! while the Jacobi level (and every forbidden region) stays fixed.
use super::{Notes, Report};
use crate::narrows::{Desk, Ledger, Mission};
use inf_physics::jacobi::{Burn, End, Flight, necks};

fn measure(n: &mut Notes) -> Option<()> {
    let gates = necks();
    for (gate, name) in gates.iter().zip(["L1", "L2", "L3"]) {
        n.h.f64(gate.level);
        n.fact(
            name,
            format!("临界初速 {:.5}  ·  C {:.5}", gate.speed(), gate.level),
        );
    }
    let mut desk = Desk::open(Ledger::default());
    let mut graph = vec![];
    let mut drift = 0.0_f64;
    for (a, name, hit) in [(1, "差一格 · 5°", End::Sun), (2, "差一格 · 10°", End::Moon)] {
        let f = Flight::trace(Burn::new(86, a)?);
        n.must(f.end == hit);
        n.must(f.level < gates[1].level && f.level > gates[2].level);
        n.must((f.log.back > 0.) == (a == 1));
        n.h.u64(f.end as u64);
        let mut path = vec![];
        for i in 0..=180 {
            let t = f.duration * i as f64 / 180.;
            let p = f.at(t);
            drift = drift.max((p.jacobi() - f.level).abs());
            n.h.f64(p.x);
            path.push([t, p.x]);
        }
        graph.push((name, path, false));
    }
    n.must(drift < 1e-8);
    n.fact("守恒", format!("362 个采样点，C 最大偏差 {drift:.2e}"));
    for (i, (s, a)) in [(70, 4), (88, 2), (86, 1), (118, 18), (120, 19)]
        .into_iter()
        .enumerate()
    {
        let m = Mission::ALL[i];
        desk.select(m);
        desk.set(Burn::new(s, a)?);
        let t = m.delivery(desk.arc())?;
        n.must(desk.seek(t));
        let p = desk.arc().at(t).inertial(t);
        n.h.f64(t);
        n.h.f64(p.v);
        n.must(desk.is_delivered());
    }
    let copy = Ledger::read(&desk.page().write())?;
    n.must(copy.count() == 5);
    n.fact("调回", format!("五封送达记录，{} 字节", copy.write().len()));
    n.plot("双星转角 / rad", "共转系 x", false, graph);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = measure(&mut n).is_some();
    n.must(ok);
    n.done()
}
#[test]
fn a_notch_changes_the_outcome_at_fixed_energy() {
    let report = trial();
    println!("narrows {:016x} {:?}", report.hash, report.facts);
    assert!(report.ok);
}
