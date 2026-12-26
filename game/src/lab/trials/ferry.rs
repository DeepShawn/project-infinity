//! In the departure plane, the two flights are indistinguishable.
//! A measurement on the fourth axis can tell them apart.
use super::{Notes, Report, World, brief};
use crate::harbor::{Card, Flight, LENGTH, MISSIONS, State};
use inf_core::save::Save;

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    if run(&mut n).is_none() {
        n.must(false).fact("中断", "冰星未能完成穿越");
    }
    n.done()
}

fn run(n: &mut Notes) -> Option<()> {
    let mut f = MISSIONS[2].flight()?;
    let gate = f.dial.gate();
    let mass = |f: &Flight| {
        f.world
            .many
            .lines
            .iter()
            .map(|q| q.time.now.cosmos.total_mass())
            .sum::<f64>()
    };
    let initial = mass(&f);
    let mut dial = f.dial;
    dial.turn = -dial.turn;
    let g = Flight::new(f.sky, dial)?.complete()?;
    while !f.advance(7)? {}
    let end = f.goal()?;
    let s = end.card.store();
    let copy = Card::read(&Save::from_code(&s.to_code(), &[]).ok()?)?.objective()?;
    let pos = g.last().state.pos;
    let there = f.last().state.pos;
    let gap = (pos.xyz() - there.xyz()).len();
    let w = (pos.w - there.w).abs();
    let diff = (end.target.vel.w - g.last().state.vel.w).abs();
    let e = g.result(copy)?;
    n.must(end.digest == copy.digest && copy.needs_w() && f.result(copy)?.arrived())
        .must(
            gap < 1e-12 && (pos.w + there.w).abs() < 1e-12 && w > 0.01 && diff > 1. && !e.arrived(),
        )
        .fact("三维间距", format!("{} AU", brief(gap)))
        .fact(
            "第四轴",
            format!("相距 {} AU · 速度差 {} AU/年", brief(w), brief(diff)),
        )
        .fact(
            "复算",
            format!(
                "航图 {} 字节 · 镜像航路偏差为容限的 {} 倍",
                s.encode().len(),
                brief(e.ratio)
            ),
        );
    let mut state = [0; 3];
    for (i, time) in [gate - 1, gate, LENGTH].into_iter().enumerate() {
        f.seek(time);
        n.must((mass(&f) - initial).abs() < 1e-12)
            .must((f.sample().line == 1) == (time >= gate))
            .must(f.world.now().years == f.world.ghost()?.years)
            .must(f.sample().state == State::read(&f.world)?);
        state[i] = f.digest();
        n.h.u64(state[i]).u64(f.world.ghost()?.hash());
    }
    n.must(state[0] != state[1] && state[2] == end.digest)
        .fact("换线", format!("第 {gate} 拍 · 两个宇宙的总质量守恒"));
    n.h.u64(g.digest()).f64(w).f64(diff);
    let curve = |r: &Flight| {
        r.route
            .iter()
            .map(|a| [a.state.pos.x, a.state.pos.w])
            .collect()
    };
    n.plot(
        "X / AU",
        "W / AU",
        true,
        vec![
            ("正向", curve(&f), false),
            ("反向", curve(&g), false),
            (
                "穿越点",
                vec![[f.route[gate as usize].state.pos.x, 0.]],
                true,
            ),
        ],
    );
    Some(())
}

#[cfg(test)]
#[test]
fn mirror_experiment() {
    let r = trial();
    println!("ferry {} {:016x} {:?}", r.ok, r.hash, r.facts);
    assert!(r.ok);
}
