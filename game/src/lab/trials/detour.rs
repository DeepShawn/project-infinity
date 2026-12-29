//! Compare two admissible repairs to a broken circuit. One transports the
//! entire triad correctly and would still extinguish the receiving lamp.
use super::{Notes, Report};
use crate::armillary::{
    Route, Test,
    detour::{Card, Desk, KEY, Seal, advance, moves},
    spin::{Spin, exits},
};
use inf_core::save::Save;

fn experiment(n: &mut Notes) -> Option<()> {
    let source = Route::read(Test::Free, &[1, 3, 4, 16, 21, 0])?;
    let seal = Seal::new(source, 3)?;
    let first = moves(Route::default(), Some(seal), false);
    let guides = moves(Route::default(), Some(seal), true);
    n.must(first.count > guides.count && guides.count == 1 && guides.next == 1 << 21);
    n.fact(
        "星位 04 熄灭",
        format!("能返回 {} 条，能复通信号 {} 条", first.count, guides.count),
    );

    let card = seal.card().save();
    let text = card.to_code();
    let sent = Card::read(&Save::from_code(&text, &[]).ok()?)?;
    n.must(sent == seal.card() && card.raw(KEY)?.len() == 12);
    let mut guest = Desk::open(sent);
    let mut lines = Vec::new();
    let mut signals = Vec::new();
    let ray = Spin::lift(source).rotor();
    for (name, path) in [
        ("反号", [1, 22, 8, 9, 21, 0]),
        ("复通", [21, 9, 8, 22, 1, 0]),
    ] {
        guest.reset();
        let mut r = Route::default();
        let mut points = Vec::new();
        for i in path {
            r = advance(r, i, Some(seal))?;
            n.must(guest.tap(i) && guest.route() == r);
            let choice = moves(r, Some(seal), true);
            n.h.u64(u64::from(choice.next));
            n.h.u64(u64::from(choice.count));
            let [x, y] = exits(ray, Spin::lift(r).rotor(), 0.);
            n.must((x + y - 1.).abs() < 1e-12);
            n.h.f64(x);
            points.push([r.count() as f64, 100. * x]);
        }
        n.must(r.here() == source.here() && guest.solved() == seal.accepts(r));
        let power = points.last()?[1];
        n.fact(name, format!("三针重合，金灯 {power:.0}%"));
        lines.push((name, points, false));
        signals.push(power);
    }
    n.must(signals == [0., 100.]);
    let reply = guest.outgoing()?.save();
    let envelope = reply.encode();
    let recovered = Card::read(&Save::bounded(&envelope, &[], 64).ok()?)?;
    let answer = recovered.reply()?;
    n.must(recovered.puzzle() == seal && seal.accepts(answer) && answer == guest.route());
    n.fact(
        "回信",
        format!(
            "载荷 {} 字节，连同信封 {} 字节",
            reply.raw(KEY)?.len(),
            envelope.len()
        ),
    );
    n.plot("已走步数", "金灯 / %", false, lines);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = experiment(&mut n).is_some();
    n.must(ok);
    n.done()
}
#[test]
fn a_true_repair_survives_both_envelopes() {
    let r = trial();
    println!("detour {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
}
