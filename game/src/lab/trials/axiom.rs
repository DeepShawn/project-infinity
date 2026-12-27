//! Seven velocities × seven gravitational constants. The sending and
//! receiving universes do not share a world, a clock, or an interpreter.
use super::{Notes, Report};
use crate::axiom::{
    Point, TICKS, WORLDS,
    board::{Board, Inquiry, LESSONS, Mode},
    rule::{Measure, Note},
};
use inf_core::save::Save;

fn measure(n: &mut Notes) -> Option<()> {
    let mut b = Board::new(Mode::Author, LESSONS[0].claim)?;
    b.toggle_survey();
    for _ in 0..WORLDS {
        b.step(TICKS)
    }
    n.must(!b.surveying() && b.tested() == WORLDS);
    for (lesson, want) in LESSONS.iter().zip([10, 2, 1]) {
        n.must(b.edit(lesson.claim));
        n.must(b.rejected() == want);
        n.h.u64(b.rejected() as u64);
        n.fact(
            lesson.title,
            format!("{} · {} 格反例", lesson.story, b.rejected()),
        );
    }
    let mut live = vec![];
    let mut merged = vec![];
    let mut reply = vec![];
    for i in 0..WORLDS {
        let p = Point::new(i)?;
        let f = b.facts(p)?;
        for m in Measure::ALL {
            n.h.u64(m.read(f).into());
        }
        let ok = b.verdict(p)?;
        let mark = [f.peak as f64 / 1000., f.outer as f64 / 1000.];
        n.must(ok == (f.peak <= 1550 || f.outer >= 1300));
        if !ok {
            reply.push(mark)
        } else if f.stars == 3 {
            live.push(mark)
        } else {
            merged.push(mark)
        }
    }
    let Inquiry::Counterexample(p) = b.inquiry() else {
        return None;
    };
    b.select(p);
    b.step(TICKS);
    let raw = b.response()?.save().encode();
    let note = Note::read(&Save::bounded(&raw, &[], 64).ok()?)?;
    let mut r = Board::new(Mode::Guest(note), LESSONS[0].claim)?;
    n.must(r.tested() == 0 && r.response().is_none());
    for _ in 0..20 {
        r.step(12)
    }
    n.must(
        r.response() == Some(note)
            && r.flight.facts() == b.flight.facts()
            && r.live() == Some(false),
    );
    let f = r.flight.facts()?;
    n.fact(
        "独立复算",
        format!(
            "{} 字节 · 引力 {}% · 初速 {}% · 最远 {} AU · 年末 {} AU",
            raw.len(),
            p.gravity(),
            p.speed(),
            Measure::Peak.show(f.peak),
            Measure::Outer.show(f.outer)
        ),
    );
    n.must(
        p.index() == 43
            && f.peak == 1573
            && f.outer == 1261
            && merged.len() == 2
            && reply.len() == 1,
    );
    n.plot(
        "最远距离 · AU",
        "年末外沿 · AU",
        false,
        vec![
            ("三颗", live, true),
            ("合并", merged, true),
            ("回头客", reply, true),
        ],
    );
    Some(())
}

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let done = measure(&mut n);
    n.must(done.is_some());
    n.done()
}

#[test]
fn a_single_returning_star_system_defeats_the_third_claim() {
    let r = trial();
    eprintln!("axiom {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    assert_eq!(
        r.plot
            .unwrap()
            .lines
            .iter()
            .map(|p| p.1.len())
            .sum::<usize>(),
        WORLDS
    );
}
