//! Exchange the same ink twice. A second reader takes over at the first
//! contact and deliberately delays the move across W. Only the answer changes.
use super::{Notes, Report, inkwalk};
use crate::windpost::walk::shadow::{Chase, Trail, duet::Duet};
use inf_core::save::Save;

fn run(n: &mut Notes) -> Option<()> {
    let map = inkwalk::sample()?;
    let mut trail = Trail::default();
    for &c in &map.weave.maze.path[1..] {
        trail.land(c).then_some(())?;
    }
    let mut sender = Chase::new(&map, &trail)?;
    sender.step(0).then_some(())?;
    let challenge = Duet::post(&map.picture, &sender, false)?.encode();
    let ask = Duet::read(&Save::decode(&challenge, &[]).ok()?)?;
    let mut reply = ask.game;
    n.must(!ask.answered && reply.live() == [0]);
    while let Some(step) = reply.hint() {
        reply.step(step).then_some(())?;
    }
    let code = Duet::post(&ask.map.picture, &reply, true)?.to_code();
    let received = Duet::read(&Save::from_code(&code, &[]).ok()?)?;
    let mut fork = received.game;
    n.must(received.answered && fork.beat() == 0 && fork.live() == reply.live());
    let [gold, blue] = fork.stars();
    fork.seek(gold.beat).then_some(())?;
    fork.take_over();
    for _ in 0..2 {
        (fork.step(fork.here()) && fork.possible()).then_some(())?;
    }
    while let Some(step) = fork.hint() {
        fork.step(step).then_some(())?;
    }
    let changed = Duet::post(&received.map.picture, &fork, true)?.encode();
    let answer = Duet::read(&Save::decode(&changed, &[]).ok()?)?;
    let puzzle = Duet::post(&received.map.picture, &fork, false)?.encode();
    n.must(
        puzzle == challenge
            && fork.live() == answer.game.live()
            && reply.caught() == 2
            && fork.caught() == 2,
    );
    n.must(fork.echo().feet() == reply.echo().feet() && fork.live().len() == reply.live().len());
    let mut steps = 0;
    let mut apart = Vec::new();
    let mut over = Vec::new();
    for (t, (&a, &b)) in reply.live().iter().zip(answer.game.live()).enumerate() {
        if a != b {
            steps += 1;
        }
        if t <= gold.beat || t == blue.beat {
            n.must(a == b);
        }
        let plane = (a % 4).abs_diff(b % 4) + (a / 4 % 4).abs_diff(b / 4 % 4);
        let w = (a / 16).abs_diff(b / 16);
        apart.push([t as f64, plane as f64]);
        over.push([t as f64, w as f64]);
        n.h.u64(u64::from(fork.echo().feet()[t]) * 1024 + u64::from(a) * 32 + u64::from(b));
    }
    n.must(steps > 0)
        .fact("接手", format!("第 {} 拍", gold.beat))
        .fact("多等", "2 拍")
        .fact("两条路不同", format!("{steps} 拍"))
        .fact("一起接到青光", format!("第 {} 拍", blue.beat))
        .plot(
            "拍",
            "两条走法相隔",
            false,
            vec![("横纵格数之和", apart, false), ("纸层数", over, false)],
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
fn take_the_opposite_side_of_the_seam() {
    let r = trial();
    println!("duet {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let v = &r.plot.unwrap().lines;
    let row = |i: usize| v[i].1.iter().map(|p| p[1] as u8).collect::<Vec<_>>();
    assert_eq!(row(0), [0, 0, 0, 0, 0, 0, 1, 2, 2, 1, 0]);
    assert_eq!(row(1), [0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0]);
}
