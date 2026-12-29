//! Compare a full and a double turn, then recombine two *nontrivial*
//! paths with identical frames and opposite spin. The graph samples
//! the actual phase shifter for a full revolution.
use super::{Notes, Report};
use crate::armillary::{
    Route,
    spin::{Spin, Task, answers, exits},
};
use inf_core::{m, v3};

fn experiment(n: &mut Notes) -> Option<()> {
    let mut gap = 0.0_f64;
    let mut counts = [0; 4];
    for (tag, count) in counts.iter_mut().enumerate() {
        let t = Task::ALL[tag];
        let set = answers(t);
        *count = set.len();
        for &r in set {
            let mut prefix = Route::default();
            for &i in r.hops() {
                let to = usize::from(i);
                let endpoint = Spin::transit(prefix, to, 1.)?;
                prefix = t.step(prefix, to)?;
                gap = gap.max(1. - Spin::lift(prefix).rotor().dot(endpoint));
            }
            let lift = Spin::lift(r);
            let q = lift.rotor();
            n.must(t.solved(prefix));
            for c in lift.raw() {
                n.h.u64(c as u64);
            }
            let [x, y, z] = r.here().bearing();
            gap = gap.max((q.rot(v3(1., 0., 0.)) - v3(x, y, z)).len());
        }
    }
    n.must(counts == [8, 16, 6, 48]);
    n.fact(
        "可行航线",
        format!(
            "熄灯 {}，半明 {}，双生 {}，两圈 {}",
            counts[0], counts[1], counts[2], counts[3]
        ),
    );
    n.below("弧线、罗盘与旋量最大误差", gap, 1e-11);
    let once = *answers(Task::Eclipse).first()?;
    let twice = *answers(Task::Double).first()?;
    n.must(once.angle().abs() < 1e-8 && twice.angle().abs() < 1e-8);
    let home = Spin::START.rotor();
    let [dark, blue] = exits(home, Spin::lift(once).rotor(), 0.);
    let [bright, _] = exits(home, Spin::lift(twice).rotor(), 0.);
    n.must(dark == 0. && blue == 1. && bright == 1.);
    n.fact(
        "回到原点",
        format!(
            "一圈金灯 {:.0}%，两圈金灯 {:.0}%",
            100. * dark,
            100. * bright
        ),
    );

    let t = Task::Twin;
    let r = t.guide_arm();
    let s = *answers(t).first()?;
    let a = Spin::lift(r);
    let b = Spin::lift(s);
    n.must(r.here() == s.here() && a.raw() == b.raw().map(|v| -v));
    n.fact(
        "双生",
        format!(
            "两针离北均为 {:.3}°，旋量内积 {:.3}",
            s.angle(),
            a.rotor().dot(b.rotor())
        ),
    );
    let mut lines = Vec::new();
    let mut residual = 0.0_f64;
    for (name, first, second) in [
        ("同路", a, a),
        ("双生", a, b),
        (
            "半明",
            Spin::START,
            Spin::lift(*answers(Task::Half).first()?),
        ),
    ] {
        let mut trace = Vec::new();
        for step in 0..=72 {
            let deg = f64::from(step) * 5.;
            let [x, y] = exits(first.rotor(), second.rotor(), deg * m::PI / 180.);
            n.must(x >= 0. && y >= 0.);
            if first == Spin::START {
                n.must(x == 0.5);
            }
            residual = residual.max((1. - x - y).abs());
            n.h.f64(x);
            trace.push([deg, 100. * x]);
        }
        lines.push((name, trace, false));
    }
    n.below("两灯总光强偏差", residual, 1e-12);
    n.plot("附加相位 / 度", "金灯 / %", false, lines);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = experiment(&mut n).is_some();
    n.must(ok);
    n.done()
}
#[test]
fn two_turns_return_both_frame_and_sign() {
    let r = trial();
    println!("spin {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
}
