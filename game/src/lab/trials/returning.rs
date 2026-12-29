use super::{Notes, Report};
use crate::returning::{Desk, Ledger, Mark, Task, interval};
use inf_physics::returning::{BALL, Setting};

fn measure(n: &mut Notes) -> Option<()> {
    let mut d = Desk::open(Ledger::default());
    d.select(Task::Miss);
    d.shift(Setting::new(27, 70)?);
    n.must(d.all().len() == 3);
    let mut lines = vec![];
    for (i, title) in ["直行", "自碰甲", "自碰乙"].into_iter().enumerate() {
        d.choose(i);
        let h = d.selected();
        n.fact(
            title,
            format!("{:+.3}° · 第 {:.3} 秒抵达", h.angle(), h.final_run.stop),
        );
        n.h.f64(h.angle());
        let mut path = vec![];
        for r in h.segments().into_iter().flatten() {
            n.h.f64(r.start);
            n.h.f64(r.stop);
            for q in [r.from, r.last()] {
                n.h.f64(q.x);
                n.h.f64(q.z);
            }
        }
        // True separation while both ages are present. No line joins
        // the end of one history to the beginning of the next.
        if let Some(g) = h.trip {
            let stop = g.entry.min(h.final_run.stop);
            let hit = h.event?;
            for j in 0..=128 {
                let q = f64::from(j) / 64.;
                let t = if j <= 64 {
                    g.exit + (hit.impact - g.exit) * q
                } else {
                    hit.impact + (stop - hit.impact) * (q - 1.)
                };
                let [a, b] = h.at(t.clamp(g.exit, stop));
                let gap = (a? - b?).len();
                n.must(gap + 1e-9 >= 2. * BALL);
                if j == 64 {
                    n.must((gap - 2. * BALL).abs() < 1e-10);
                }
                path.push([t, gap])
            }
            lines.push((title, path, false));
            if i == 1 {
                n.must(h.final_run.stop < g.entry);
                n.fact(
                    "先果",
                    format!("比入门早 {:.3} 秒", g.entry - h.final_run.stop),
                );
            }
        }
        d.seek(h.duration());
        n.must(d.record() == if i == 2 { Mark::Seal } else { Mark::Hit });
    }
    let pair = Setting::new(19, 48)?.histories();
    let dt = interval(&pair)?;
    n.h.f64(dt);
    n.fact("同刻", format!("相差 {:.4} 秒", dt));
    n.must(dt < 0.1 && Ledger::read(&d.page().write())? == *d.page());
    n.plot("台时 / 秒", "两球心距离", false, lines);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = measure(&mut n).is_some();
    n.must(ok);
    n.done()
}
#[test]
fn one_launch_three_rim_readings() {
    let r = trial();
    println!("returning {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
}
