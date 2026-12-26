//! Use two authored rooms. Recompute finite partial sums without the
//! circuit evaluator, and test the actual latch through a topology edit.
use super::{Notes, Report};
use crate::{
    chamber::{Cmd, Input},
    levels,
    session::Session,
};
use inf_physics::rigid::ruler::{Circuit, End, Extent};
use inf_spacetime::World;

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    if run(&mut n).is_none() {
        n.must(false).fact("中断", "未能复测回廊");
    }
    n.done()
}
fn read(s: &Session, i: usize) -> Option<Circuit> {
    let c = s.now();
    if let End::Loop(q) = c.built.stations.get(i)?.read(c, 0)?.end {
        Some(q)
    } else {
        None
    }
}
fn run(n: &mut Notes) -> Option<()> {
    let a = Session::new(levels::build(levels::stage("horizon")?));
    let (front, back) = (read(&a, 0)?, read(&a, 1)?);
    n.must(front.extent == Extent::Finite(12.) && back.extent == Extent::Infinite)
        .must(front.period == 1 && back.period == 1)
        .fact("相反方向", "向前每圈的距离减半，向后每圈加倍");
    let mut b = Session::new(levels::build(levels::stage("spindle")?));
    let mut apply = |cmd| {
        b.step(Input {
            cmds: vec![cmd],
            ..Input::default()
        })
    };
    apply(Cmd::Survey(0));
    apply(Cmd::Sew(0, 3));
    apply(Cmd::Sew(2, 1));
    let two = read(&b, 0)?;
    n.must(b.now().sheets[0].signals == 0 && two.period == 2 && two.extent == Extent::Finite(16.));
    b.step(Input {
        cmds: vec![Cmd::Survey(0)],
        ..Input::default()
    });
    n.must(b.now().sheets[0].signals == 1)
        .fact("两间房", "首段 4 米，第一圈 7 + 2 米，以后每圈缩成四分之一");
    n.h.u64(b.now().hash());
    let mut single = vec![];
    let mut pair = vec![];
    let mut actual = [4.; 3];
    let mut unit = [1.; 3];
    for i in 0..=30 {
        let distances = [front.after(i)?, back.after(i)?, two.after(i)?];
        for (value, expected) in distances.into_iter().zip(actual) {
            n.must((value - expected).abs() < 1e-10);
            n.h.f64(value);
        }
        single.push([i as f64, distances[0]]);
        pair.push([i as f64, distances[2]]);
        unit[0] *= 2.;
        unit[1] *= 0.5;
        actual[0] += 8. / unit[0];
        actual[1] += 8. / unit[1];
        for length in [14., 8.] {
            unit[2] *= 2.;
            actual[2] += length / unit[2];
        }
    }
    n.fact("交叉验证", "两条收束光路和一条发散光路，各逐段复算三十圈");
    n.plot(
        "完整圈数",
        "起点米",
        false,
        vec![("一间", single, false), ("两间", pair, false)],
    );
    Some(())
}
#[cfg(test)]
#[test]
fn actual_chambers_and_analytical_series() {
    let r = trial();
    println!("ruler {} {:016x} {:?}", r.ok, r.hash, r.facts);
    assert!(r.ok);
}
