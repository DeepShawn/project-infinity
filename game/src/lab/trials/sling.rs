use super::{Notes, Report};
use crate::sling::{Aim, Book, Histories, ROOMS};
use inf_physics::sling::{EDGE, End, LAUNCH};

fn measure(n: &mut Notes) -> Option<()> {
    let stars = Histories::build()?;
    let mut book = Book::default();
    for (i, [x, y]) in [[29, 20], [14, 20], [21, 35]].into_iter().enumerate() {
        let pair = stars.pair(i)?;
        let aim = Aim::new(x, y)?;
        let launch = pair.fire(aim);
        n.must(launch.solved && launch.mask == 3 && book.mark(pair, aim));
        n.h.u64(aim.index() as u64);
        let [a, b] = launch.lines;
        for (j, arc) in [&a, &b].into_iter().enumerate() {
            let hit = arc.impact;
            n.must(hit.end == End::Gate(pair.goals[j]));
            n.must(arc.trail.first() == Some(&LAUNCH) && arc.trail.last() == Some(&hit.at));
            n.must(hit.tick > 0. && hit.tick <= crate::sling::TICKS as f64);
            let [xx, zz] = hit.at;
            n.must((xx * xx + zz * zz - EDGE * EDGE).abs() < 1e-8);
            n.h.u64(u64::from(pair.goals[j]))
                .u64((hit.tick * 1000.).round() as u64);
        }
        n.fact(
            ["同门", "迟发", "容差"][i],
            format!(
                "甲 {} 门 · 乙 {} 门，飞行 {:.2}、{:.2} 步",
                pair.goals[0], pair.goals[1], a.impact.tick, b.impact.tick
            ),
        );
        if i + 1 == ROOMS {
            let edge = pair.fire(aim.offset(0, -1)?);
            n.must(edge.mask == 3 && !edge.solved && !book.mark(pair, edge.aim));
            n.h.bytes(&edge.neighbours.map(u8::from));
            n.fact("偏一格", "正中与四邻都命中。旁边另一个白点未通过偏差检查。");
            n.plot(
                "横向 AU",
                "纵向 AU",
                false,
                vec![("甲", a.trail, false), ("乙", b.trail, false)],
            );
        }
    }
    let saved = book.write();
    n.must(Book::read(&saved, &stars)? == book);
    n.h.bytes(&saved);
    Some(())
}

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let result = measure(&mut n);
    n.must(result.is_some());
    n.done()
}
#[test]
fn a_nearby_double_hit_is_not_a_proof_of_tolerance() {
    let report = trial();
    eprintln!("sling {:016x} {:?}", report.hash, report.facts);
    assert!(report.ok);
}
