//! The eight neighbours form a cube. Outbound: 24 directed edges.
//! Removing both endpoints of a chosen edge leaves 14 directed edges.
use super::{Notes, Report};
use crate::armillary::{ports, twins::Course};

fn run(n: &mut Notes) -> Option<()> {
    let start = Course::new(0)?;
    let mut angles = Vec::new();
    let mut count = 0;
    let mut solved = 0;
    let mut nearest = 180_f64;
    let mut example = None;
    for a in ports(start.choices()) {
        let one = start.step(a)?;
        for b in ports(one.choices()) {
            let first = one.step(b)?.step(0)?;
            let mut good = 0;
            let mut tested = 0;
            for c in ports(first.choices()) {
                let back = first.step(c)?;
                for d in ports(back.choices()) {
                    let both = back.step(d)?.step(0)?;
                    tested += 1;
                    let error = both.route().angle();
                    let mirror = c == start.opposite(b)? && d == start.opposite(a)?;
                    n.must(both.solved() == mirror);
                    n.h.bytes(both.route().hops());
                    for v in both.route().here().raw() {
                        n.h.u64(v as u64);
                    }
                    if a == 1 && b == 11 {
                        angles.push([tested as f64, error]);
                        if both.solved() {
                            example = Some((c, d, tested));
                        }
                    }
                    if both.solved() {
                        good += 1;
                    } else {
                        nearest = nearest.min(error);
                    }
                }
            }
            n.must(good == 1 && tested == 14);
            count += tested;
            solved += good;
        }
    }
    let (c, d, i) = example?;
    n.must(count == 336 && solved == 24 && (8.49..8.50).contains(&nearest));
    n.fact("从 01 出发", format!("{solved} 道题，走完 {count} 条航线"));
    n.fact(
        "去程 02 → 12",
        format!("第 {i} 条回程归零，{:02} → {:02} → 01", c + 1, d + 1),
    );
    n.fact("最近的一次失手", format!("偏离 {nearest:.4}°"));
    n.plot(
        "回程编号",
        "归家偏角（度）",
        false,
        vec![("去程 02 → 12", angles, false)],
    );
    Some(())
}

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = run(&mut n).is_some();
    n.must(ok);
    n.done()
}

#[test]
fn each_first_edge_has_one_matching_partner() {
    let r = trial();
    println!("twins {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
}
