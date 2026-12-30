//! A matched pair of futures for the same untreated star.
use super::{Notes, Report};
use crate::sandbox::{
    Eye, World,
    flutter::{Forecast, STEPS, Stop, Trio},
    scenes::{Recipe, find},
};
use inf_spacetime::World as _;

fn run(n: &mut Notes) -> Option<()> {
    let mut w = World::new(Recipe::new(find("eight")?, 1, 0), 0);
    let original = w.now().hash();
    let triple = Trio::new(&w, None).ok()?;
    let mut curves = Vec::new();
    for (power, label) in [(263, "向外 2.63%"), (264, "向外 2.64%")] {
        let mut f = Forecast::start(&w, triple, power).ok()?;
        while f.stop.is_none() {
            f.run(11);
        }
        n.must(f.samples.len() == STEPS + 1 && f.stop == Some(Stop::Horizon));
        let peak = f.samples.iter().map(|s| s.apart).fold(0., f64::max);
        n.h.u64((peak * 1e6).round() as u64);
        let trace = f
            .samples
            .iter()
            .enumerate()
            .map(|(i, s)| [i as f64, s.apart])
            .collect();
        curves.push((label, trace, false));
        if power == 263 {
            n.must(f.first.is_none() && peak < 1.);
            n.fact(label, format!("最远相隔 {peak:.6} 个直径"));
        } else {
            let at = f.first?;
            n.must(f.samples[..at].iter().all(|q| q.apart < 1.) && f.samples[at].apart >= 1.);
            n.h.u64(at as u64);
            n.fact(label, format!("第 {at} 拍首次错开，最远 {peak:.6} 个直径"));
            f.commit(&mut w, at).ok()?;
            let bytes = w.save(&Eye::new(&w.recipe, w.now()));
            let (after, _) = World::load(&bytes, 0).ok()?;
            n.must(
                after.many.lines.len() == 3
                    && after.many.lines[0].time.now.hash() == original
                    && after.now().hash() == w.now().hash()
                    && after.ghost()?.hash() == w.ghost()?.hash()
                    && after.ghost()?.hash() != after.now().hash(),
            );
            n.fact(
                "重开文件",
                format!("保留 {} 条时间线，旁观星没有受推", after.many.lines.len()),
            );
        }
    }
    curves.push(("一个直径", vec![[0., 1.], [STEPS as f64, 1.]], false));
    n.plot("拍", "相隔几个直径", false, curves);
    Some(())
}

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = run(&mut n).is_some();
    n.must(ok);
    n.done()
}

#[test]
fn one_notch_changes_the_answer() {
    let r = trial();
    println!("flutter {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let graph = r.plot.unwrap();
    assert_eq!(graph.lines[0].1.len(), 361);
    assert!(graph.lines[0].1.iter().all(|p| p[1] < 1.));
    assert!(graph.lines[1].1.iter().any(|p| p[1] > 1.));
}
