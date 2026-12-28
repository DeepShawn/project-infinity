use super::{Notes, Report};
use crate::reef::{Chart, Desk, mail::Letter};
use inf_core::save::Save;
use inf_physics::membrane::PERIOD;
fn measure(n: &mut Notes) -> Option<()> {
    let mut author = Desk::author(Chart::default());
    author.paint(23);
    author.paint(71);
    n.must(author.lift());
    n.must(author.chart().count() == 4);
    n.must(author.sites().is_none());
    for _ in 0..24 {
        author.step()
    }
    let q = author.challenge()?.save();
    let len = q.encode().len();
    let data = Save::from_code(&q.to_code(), &[]).ok()?;
    let note = Letter::read(&data)?;
    n.must(note.reply.is_none() && note.chart == author.chart());
    let [a, b] = note.sites;
    n.must(a == 862 && b == 926);
    n.h.u64(a as u64);
    n.h.u64(b as u64);
    let mut g = note.open()?;
    let mut dark = vec![];
    let mut bright = vec![];
    let mut solutions = vec![];
    for t in 0..PERIOD {
        g.set_phase(t);
        let [p, q] = g.lights();
        let (x, y) = (p?, q?);
        n.h.u64((u64::from(x) << 16) | u64::from(y));
        dark.push([t as f64 * 15., f64::from(x)]);
        bright.push([t as f64 * 15., f64::from(y)]);
        if x <= crate::ripple::DARK && y >= crate::ripple::BRIGHT {
            solutions.push(t);
            n.must(g.answered()?.open()?.received());
        } else {
            n.must(g.answered().is_none());
        }
    }
    n.must(solutions == [15]);
    let mut counterfeit = note;
    counterfeit.reply = Some(14);
    n.must(counterfeit.open().is_none());
    n.fact("题卡", format!("{len} 字节 · 4 格礁石和两座塔，不含相位"));
    n.fact(
        "两座塔",
        format!(
            "暗塔 ({}, {})，明塔 ({}, {})",
            a % 49,
            a / 49,
            b % 49,
            b / 49
        ),
    );
    n.fact(
        "相位",
        format!(
            "24 档中有 {} 组解 · {}°",
            solutions.len(),
            solutions.first()? * 15
        ),
    );
    n.fact("回信", "错误的相位未通过核验");
    n.plot(
        "相位 °",
        "相对强度 %",
        false,
        vec![("暗塔", dark, false), ("明塔", bright, false)],
    );
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let result = measure(&mut n);
    n.must(result.is_some());
    n.done()
}
#[test]
fn map_has_one_answer_and_validates_a_reply() {
    let report = trial();
    eprintln!("reef {:016x} {:?}", report.hash, report.facts);
    assert!(report.ok);
}
