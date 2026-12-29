//! Measure both clocks along a real solution, then withhold the fork
//! at the same cut. The two histories must disagree on the room count.
use super::{Notes, Report};
use crate::{
    bot::record_lesson,
    levels::STAGES,
    session::reel::{Move, Reel},
};
use inf_spacetime::World;

fn run(n: &mut Notes) -> Option<()> {
    let i = STAGES.iter().position(|s| s.id == "lines")?;
    let bytes = record_lesson(i)?;
    let reel = Reel::read(&bytes)?;
    let cues = reel.cues();
    let mut line = vec![];
    let mut events = vec![];
    let mut seen = 0;
    let mut dropped = 0;
    let mut f = reel.clone().start()?;
    let mut independent = reel.clone().start()?;
    let mut first = 0;
    let mut previous = None;
    while !f.verified() {
        let p = f.elapsed();
        let c = f.session().now();
        let t = c.tick;
        let point = [p as f64, t as f64];
        if p.is_multiple_of(24) || p == reel.ticks() || previous == Some(p) {
            line.push(point);
        }
        if let Some(cue) = cues.get(seen).filter(|cue| cue.at == p) {
            while independent.elapsed() < p {
                let take = (p - independent.elapsed()).min(8) as usize;
                if independent.advance(take).ok()? {
                    return None;
                }
            }
            n.must(!c.done && independent.session().now().hash() == c.hash());
            n.h.u64(c.hash());
            n.h.u64(p);
            n.h.u64(t);
            events.push(point);
            seen += 1;
            if let Move::Reverse { to, fork } = cue.kind {
                line.push(point);
                let mut other = reel.clone().start()?;
                if other.advance(p as usize).ok()? {
                    return None;
                }
                let mut live = other.take();
                n.must(fork && t > to && live.now().hash() == c.hash() && c.sheets.len() == 1);
                if !live.leave(false) {
                    return None;
                }
                live.watch(to);
                if !live.arrive() {
                    return None;
                }
                f.advance(1).ok()?;
                let mut restored = f.session().now().clone();
                n.must(restored.tick == to && f.elapsed() == p && live.now().tick == to);
                // Arrival schedules a life. The room grafts the parallel
                // sheet at the next physics tick, not at the seek boundary.
                n.must(restored.sheets.len() == 1 && live.now().sheets.len() == 1);
                n.must(
                    restored.lives.last()?.branch.is_some()
                        && live.now().lives.last()?.branch.is_none(),
                );
                let input = crate::chamber::Input::default();
                restored.tick(&input);
                live.step(input);
                let count = live.now().sheets.len();
                n.must(restored.tick == to + 1 && live.now().tick == to + 1);
                n.must(
                    count == 1
                        && restored.sheets.len() == 2
                        && restored.hash() != live.now().hash(),
                );
                n.h.u64(live.now().hash());
                n.h.u64(restored.hash());
                dropped = t - to;
                first = p;
                previous = Some(p);
                n.fact("倒流", format!("第 {p} 拍，房间从 {t} 回到 {to}"));
                n.fact(
                    "接手一拍后",
                    format!("不留分支 {count} 层，留下分支 {} 层", restored.sheets.len()),
                );
                continue;
            }
        }
        previous = Some(p);
        f.advance(1).ok()?;
    }
    let end = f.session().now();
    n.must(first > 0 && dropped > 0 && seen == cues.len() && reel.turns() == 1 && end.done);
    n.must(end.tick + dropped == f.elapsed() && f.elapsed() == reel.ticks());
    n.h.u64(end.hash());
    n.fact("停点", format!("{seen} 次逐拍与分段重演吻合"));
    n.fact(
        "终点",
        format!("练习 {} 拍，房间 {} 拍", f.elapsed(), end.tick),
    );
    n.plot(
        "练习进度（拍）",
        "房间时刻（拍）",
        true,
        vec![("房间时刻", line, false), ("接手点", events, true)],
    );
    Some(())
}

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let good = run(&mut n).is_some();
    n.must(good);
    n.done()
}

#[test]
fn the_same_gesture_can_leave_a_branch_or_an_echo() {
    let r = trial();
    println!("lesson {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let p = r.plot.unwrap();
    let curve = &p.lines[0].1;
    let jumps = curve
        .windows(2)
        .filter(|w| w[0][1] > w[1][1])
        .collect::<Vec<_>>();
    assert_eq!(jumps.len(), 1);
    assert_eq!(jumps[0][0][0], jumps[0][1][0]);
    assert!(p.lines[1].1.contains(&jumps[0][0]));
}
