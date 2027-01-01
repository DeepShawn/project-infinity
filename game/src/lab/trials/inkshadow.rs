//! Deliberately miss a meeting, fork the new trail and compare the two
//! paper coordinates with the fourth coordinate's difference at each beat.
use super::{Notes, Report, inkwalk};
use crate::windpost::walk::shadow::{Chase, Trail};

fn run(n: &mut Notes) -> Option<()> {
    let map = inkwalk::sample()?;
    let walk = &map.weave.maze.path;
    let mut trail = Trail::default();
    for &c in walk[1..2].iter().chain(walk) {
        trail.land(c).then_some(())?;
    }
    let mut session = Chase::new(&map, &trail)?;
    while session.can_step() {
        session.step(0).then_some(())?;
    }
    let missed = session.beat();
    n.must(!session.possible() && session.caught() == 0);
    session.rescue();
    let branch = session.beat();
    n.must(branch < missed && session.possible());
    while let Some(k) = session.hint() {
        session.step(k).then_some(())?;
    }
    n.must(session.caught() == 2 && session.echo().feet() == trail.feet());
    let mut horizontal = vec![];
    let mut height = vec![];
    let mut matches = 0;
    for (t, (&a, &b)) in session.live().iter().zip(trail.feet()).enumerate() {
        let delta = (a % 4).abs_diff(b % 4) + (a / 4 % 4).abs_diff(b / 4 % 4);
        let apart = (a / 16).abs_diff(b / 16);
        horizontal.push([t as f64, delta as f64]);
        height.push([t as f64, apart as f64]);
        if session.stars().iter().any(|m| m.beat == t) {
            n.must(delta == 0 && apart == 1);
            matches += 1;
        }
        n.h.u64(u64::from(a) * 32 + u64::from(b));
    }
    let [first, last] = session.stars();
    n.h.u64(branch as u64);
    n.h.u64(first.beat as u64);
    n.h.u64(last.beat as u64);
    n.must(matches == 2)
        .fact("旧路", format!("{} 步", trail.feet().len() - 1))
        .fact("错过", format!("第 {missed} 拍"))
        .fact("回退至", format!("第 {branch} 拍"))
        .fact("隔纸相逢", format!("第 {}、{} 拍", first.beat, last.beat))
        .plot(
            "拍",
            "相隔",
            false,
            vec![
                ("横纵格数之和", horizontal, false),
                ("纸层数", height, false),
            ],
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
fn rejoin_the_old_trail_after_rewinding() {
    let r = trial();
    println!("inkshadow {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let v = &r.plot.unwrap().lines;
    assert_eq!(v[0].1.len(), 13);
    for t in [6, 12] {
        assert_eq!(v[0].1[t][1], 0.);
        assert_eq!(v[1].1[t][1], 1.)
    }
}
