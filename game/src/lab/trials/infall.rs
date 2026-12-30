//! The same seed supplies both possible outcomes; count geometric
//! membership independently at all one thousand and one positions.
use super::{Notes, Report};
use inf_universe::web::{
    grow,
    infall::{Infall, LAST, Proof, sample},
};

fn run(n: &mut Notes) -> Option<()> {
    let w = grow(7, 32, 24_000);
    let cloud = sample(&w.parcels);
    let mut lines = Vec::new();
    for (i, label, incoming, outgoing, expected) in [
        (0, "第 1 星系团", "一 · 入", "一 · 出", Proof::Apart),
        (2, "第 3 星系团", "三 · 入", "三 · 出", Proof::Together),
    ] {
        let f = Infall::find(&cloud, *w.knots.get(i)?)?;
        let mut first = LAST;
        let mut last = 0;
        let mut curves = [Vec::new(), Vec::new()];
        let mut prev = [0; 2];
        for k in 0..=LAST {
            let counts = f.counts(k);
            for j in 0..2 {
                n.must(prev[j] <= counts[j]);
                n.must(f.currents[j].events.iter().filter(|&&x| x <= k).count() == counts[j]);
                n.h.u64(counts[j] as u64);
                curves[j].push([f64::from(k), counts[j] as f64]);
            }
            prev = counts;
            if let Some(proof) = f.evidence(k) {
                n.must(proof == expected);
                first = first.min(k);
                last = k;
            }
        }
        n.must(last >= first + 7 && prev == [12, 12]);
        let conclusion = if expected == Proof::Together {
            "同刻"
        } else {
            "错开"
        };
        n.fact(
            label,
            format!("{conclusion}，可在第 {first} 至 {last} 拍取证"),
        );
        n.h.u64(first as u64);
        n.h.u64(last as u64);
        let [a, b] = curves;
        lines.push((incoming, a, false));
        lines.push((outgoing, b, false));
    }
    n.fact("观察", "数值到 6 时看另一股星流。两条线在 6 同时停留过吗？");
    n.plot("生长进度", "穿过的束数", false, lines);
    Some(())
}

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = run(&mut n).is_some();
    n.must(ok);
    n.done()
}

#[test]
fn each_knot_has_one_consistent_reading() {
    let r = trial();
    println!("infall {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let p = r.plot.unwrap();
    assert_eq!(p.lines.len(), 4);
    assert!(p.lines.iter().all(|(_, q, _)| q.len() == 1001));
}
