//! Solve, fly, exchange two triangles and reverse a loop on S³.
use super::{Notes, Report};
use crate::armillary::{Log, PORTS, Route, Test, chart, ports, solutions};

fn experiment(n: &mut Notes) -> Option<()> {
    let s = chart();
    let mut edges = 0;
    for a in 0..PORTS {
        let p = s.point(a)?;
        let mask = s.neighbours(a);
        n.h.u64(mask.into());
        n.must(mask.count_ones() == 8);
        for b in ports(mask) {
            n.must(s.linked(b, a) && (p.dot(s.point(b)?) - 0.5).abs() < 1e-12);
            if a < b {
                edges += 1
            }
        }
    }
    n.must(edges == 96);
    n.fact("星图", format!("{PORTS} 颗星，{edges} 条大圆弧，每条 60°"));
    let mut delta = 0_f64;
    let mut count = [0; 4];
    let mut histories = vec![];
    for (i, t) in Test::ALL.into_iter().take(4).enumerate() {
        count[i] = solutions(t).len();
        for path in solutions(t) {
            let mut r = Route::default();
            let mut curve = vec![[0., 0.]];
            n.h.bytes(path.hops());
            for &next in path.hops() {
                let b = usize::from(next);
                n.must(r.guidance(t).next & (1 << b) != 0);
                let (p, u) = r.here().transit(b, 1.)?;
                r = r.follow(t, b)?;
                delta = delta
                    .max((u - r.here().vector()).len())
                    .max((p - s.point(b)?).len());
                for v in r.here().raw() {
                    n.h.u64(v as u64);
                }
                curve.push([r.count() as f64, r.angle()]);
            }
            n.must(r.meets(t) && r.error(t)? < 1e-9);
            if histories.len() == i {
                histories.push((["三角", "转向", "换序", "南极"][i], curve, false));
            }
        }
    }
    n.must(count == [2, 2, 4, 32]);
    n.fact(
        "完整解数",
        format!(
            "三角 {}，转向 {}，换序 {}，南极 {}",
            count[0], count[1], count[2], count[3]
        ),
    );
    n.below("沿弧转动与整数组合之差", delta, 1e-11);
    let mut log = Log::default();
    log.select(Test::Order);
    for i in [1, 2, 0, 12, 14, 0] {
        n.must(log.sail(i));
    }
    let a = log.route();
    n.must(a.meets(Test::Order) && log.exchange());
    let b = log.route();
    let separation = b.error(Test::Order)?;
    n.must(!b.meets(Test::Order) && (a.angle() - b.angle()).abs() < 1e-10);
    n.must((separation - 15.768725691).abs() < 1e-8);
    n.fact(
        "换序",
        format!("两次离北都是 {:.3}°，针尖相隔 {separation:.3}°", a.angle()),
    );
    n.must(Log::read(&log.write())?.kept(Test::Order) == Some(a));
    n.h.bytes(&log.write());
    let mut r = Route::default();
    let path = solutions(Test::South).first()?.hops();
    for &i in path.iter().chain(path.iter().rev().skip(1)).chain([&0]) {
        r = r.follow(Test::Free, usize::from(i))?;
        if r.count() == 6 {
            n.must((r.angle() - 180.).abs() < 1e-8);
        }
    }
    n.must(r.count() == 12 && r.here().port() == 0 && r.angle() < 1e-9);
    n.fact("原路返回", format!("十二步后离北 {:.3}°", r.angle()));
    n.plot("步数", "偏离北方 / 度", false, histories);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let success = experiment(&mut n).is_some();
    n.must(success);
    n.done()
}
#[test]
fn the_lab_measures_both_orders() {
    let r = trial();
    println!("armillary {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
}
