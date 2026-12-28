//! Classify spots on the four-dimensional lattice. Test the same two
//! receivers twice, first with a flat exit, then with a turn into W.
use super::{Notes, Report};
use crate::sonar::{Array, Book, Field, hunt::Hunt};
fn run(n: &mut Notes) -> Option<()> {
    let mut found = 0;
    let mut graph = Vec::new();
    let mut stamps = Book::default();
    for (stage, turn, label, wanted, best) in [
        (0, false, "平面", 4, 25),
        (1, false, "四轴", 16, 81),
        (2, false, "双门", 0, 53),
        (2, true, "转入 W", 1, 81),
    ] {
        let field = Field::new(stage, turn)?;
        let mut count = 0;
        let mut top = 0;
        for selected in 0..=u8::MAX {
            let array = Array { selected, turn };
            if !field.fits(array) {
                continue;
            }
            let q = field.classify(selected);
            top = top.max(q.groups);
            n.h.u64(selected as u64).u64(q.groups as u64);
            if q.unique() {
                if count == 0 {
                    n.must(stamps.mark(&field, array));
                }
                count += 1;
                // Do not compare an index obtained from the director. Search
                // only the enabled times. Every trial must identify one site,
                // the deck must contain them all and the deal must replay.
                let mut play = Hunt::start(&field, array, 0x5151)?;
                let mut seen = vec![false; field.traces.len()];
                for round in 0..seen.len() {
                    let record = play.signal();
                    let mut hits = field.traces.iter().enumerate().filter(|(_, t)| {
                        t.time.iter().enumerate().all(|(i, &v)| {
                            if array.has(i) {
                                record[i] == v
                            } else {
                                record[i] == 0
                            }
                        })
                    });
                    let (i, _) = hits.next()?;
                    n.must(hits.next().is_none() && !seen[i]);
                    seen[i] = true;
                    play.choose(i);
                    n.must(play.check(&field));
                    n.h.u64(i as u64);
                    n.must(play.advance() == (round + 1 < seen.len()));
                    found += 1;
                }
            }
        }
        n.must(count == wanted && top == best);
        if stage == 2 {
            let ranks = field
                .traces
                .iter()
                .map(|row| {
                    n.h.u64(row.time[6] as u64).u64(row.time[7] as u64);
                    [row.time[6] as f64 * 0.25, row.time[7] as f64 * 0.25]
                })
                .collect::<Vec<_>>();
            let flat = field.classify(255);
            n.must(if turn {
                flat.unique()
            } else {
                flat.groups == 54
            });
            let selected = field.classify(192);
            n.fact(
                label,
                format!(
                    "斜置两耳时识别 {} 组，穷举全部两耳布置有 {count} 组解",
                    selected.groups
                ),
            );
            graph.push((label, ranks, true));
        } else {
            n.fact(
                label,
                format!(
                    "{} 个位置，最多 {} 只听筒，有 {count} 种解",
                    field.traces.len(),
                    field.budget()
                ),
            );
        }
    }
    n.must(found == 1477);
    n.fact("盲听寻址", format!("用所有可解布阵，辨认 {found} 封来信"));
    n.must(stamps.write() == [1, 5, 85, 192, 4]);
    n.must(Book::read(&stamps.write()).as_ref() == Some(&stamps));
    n.plot("斜下 · 毫秒", "斜上 · 毫秒", false, graph);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let complete = run(&mut n).is_some();
    n.must(complete);
    n.done()
}

#[test]
fn two_oblique_ears_identify_every_site() {
    let r = trial();
    println!("sonar {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
}
