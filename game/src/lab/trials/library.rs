//! Receive two archived drawings at the same city, two ways.
use super::{Notes, Report};
use crate::courier::survey::history;
use crate::parallax::{
    VISITS,
    dispatch::Dispatch,
    library::{Reading, Shelf, year},
    roll::Card,
};
use inf_life::folk::History;

fn run(n: &mut Notes) -> Option<()> {
    let v = VISITS[2];
    let (x, h, p) = v.reconstruct()?;
    let plates = Card {
        site: 2,
        record: Some([1, 11, 24]),
    };
    let shelf = Shelf::focus(2, &x, &h, &p, plates.replay(&p)?)?;
    n.must(shelf.goal.count_ones() == 7 && shelf.span() == 12 && shelf.light.len() == 24);
    let base = shelf.detect(&h);
    let mut curves = Vec::new();
    let mut series = |n: &mut Notes, label, mask: u32| {
        let samples = (0..shelf.span())
            .map(|i| [year(i + shelf.first), f64::from(mask >> i & 1)])
            .collect();
        curves.push((label, samples, false));
        n.h.u64(u64::from(mask));
    };
    series(n, "原史", base);
    for (title, turns) in [("早寄", [7, 12]), ("晚寄", [7, 15])] {
        let parcel = Dispatch { plates, turns }.save()?;
        let sent = Dispatch::read(&parcel)?;
        let signs = shelf.signals(sent.turns)?;
        let branch = history(&x, signs.clone())?;
        let r = shelf.receive(&branch, turns)?;
        let start = History::step(signs[0].year);
        n.must(r.readings == [Reading::Kept, Reading::Kept] && r.won == (turns[1] == 15));
        n.must((0..start).all(|k| {
            branch.know(v.city, year(k)) == h.know(v.city, year(k))
                && branch.folk(v.city, year(k)) == h.folk(v.city, year(k))
        }));
        series(n, title, r.mask);
        n.fact(
            title,
            format!(
                "第 {} 圈，{:.2} 年。保留 {} / 7 处",
                turns[1],
                signs[1].year,
                (r.mask & shelf.goal).count_ones()
            ),
        );
    }
    for trip in &shelf.light {
        n.h.u64((trip.arrival * 1e6).round() as u64);
    }
    n.fact("断代", format!("{} 在 11390 年再次失传", p.city));
    n.plot("广场年代", "星仪在场", false, curves);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = run(&mut n).is_some();
    n.must(ok);
    n.done()
}

#[test]
fn delivering_twice_is_not_enough_to_ensure_retention() {
    let r = trial();
    println!("library {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let curves = r.plot.unwrap().lines;
    assert_eq!(curves.len(), 3);
    assert_eq!(curves[1].1[6], [11390., 0.]);
    assert_eq!(curves[2].1[6], [11390., 0.]);
    assert_eq!(curves[1].1[7], [11400., 0.]);
    assert_eq!(curves[2].1[7], [11400., 1.]);
}
