use super::{Notes, Report};
use crate::caustic::{Desk, Ledger, Task};
use inf_physics::caustic::Source;

fn run(n: &mut Notes) -> Option<()> {
    let mut bright = Vec::new();
    let mut dark = Vec::new();
    let mut five = 0;
    let mut residual = 0_f64;
    // Move the emitter across a caustic. Track both parities, including
    // the weak images near the poles of the deflection.
    for j in -24..=24 {
        let s = Source::new(1, 5, j)?;
        let sky = s.expose()?;
        let (mut plus, mut minus) = (0., 0.);
        for v in sky.images() {
            let back = s.trace(v.point)?;
            for (p, q) in back.into_iter().zip(s.point()) {
                residual = residual.max((p - q).abs());
            }
            if v.gain > 0. {
                plus += v.gain
            } else {
                minus -= v.gain
            }
            n.h.f64s(&v.point).f64(v.gain).f64(v.delay);
        }
        if sky.images().len() == 5 {
            n.must((plus - minus - 1.).abs() < 1e-10);
            five += 1;
        }
        bright.push([s.point()[1], plus]);
        dark.push([s.point()[1], minus]);
    }
    n.fact("穿越焦散", format!("49 站中 {five} 站成五像"));
    n.must(five > 1 && five < 49);
    n.below("反投影误差", residual, 1e-10);
    n.plot(
        "纵向位置",
        "总放大率",
        false,
        vec![("正像", bright, false), ("反像", dark, false)],
    );
    let mut d = Desk::open(Ledger::default());
    for task in Task::ALL[..5].iter().copied() {
        d.select(task);
        n.must(d.plate().solution(task).is_none());
        d.shift(task.example()?);
        let t = d.plate().solution(task)?;
        d.seek(t);
        n.must(d.record());
        n.h.f64(t);
    }
    let p = d.plate();
    let pulses = p.signal.pulses();
    n.must(pulses.len() == 3 && p.echoes().len() == 15);
    let hits = p.closed(d.task(), d.time());
    let mut paths = Vec::new();
    for (i, s) in pulses.iter().enumerate() {
        let e = hits.iter().find(|e| e.pulse == i)?;
        n.must(!paths.contains(&e.path));
        paths.push(e.path);
        n.fact(
            s.name(),
            format!(
                "{:.4} 秒发出，沿第 {} 路于 {:.4} 秒抵达",
                s.time,
                e.path + 1,
                e.arrival
            ),
        );
        n.h.f64(s.time).f64(e.arrival);
    }
    let gap = hits.last()?.arrival - hits.first()?.arrival;
    n.must(gap <= 0.12 && gap > 0.);
    n.fact(
        "同船",
        format!("三次发光，窗内 {} 束，相隔 {:.4} 秒", hits.len(), gap),
    );
    let b = d.page().write();
    let restored = Desk::open(Ledger::read(&b)?);
    n.must(restored.time() == d.time() && restored.ready() && restored.page().count() == 5);
    n.fact("相册", format!("{} 字节，重新求解五次曝光", b.len()));
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = run(&mut n).is_some();
    n.must(ok);
    n.done()
}
#[test]
fn the_curve_and_every_shutter_come_from_one_source() {
    let r = trial();
    println!("caustic {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
}
