//! Record what the actual switches emitted in the tower. Rewind to
//! before the first signal and let the previous life do all the playing.
use super::{Bot, Notes, Report, build, stage};
use crate::{
    chamber::{Cmd, Input},
    chime::REST,
    session::Session,
};
use inf_spacetime::World;

fn read(b: &Bot) -> (u64, u64, bool) {
    let sheet = &b.s.now().sheets[0];
    (sheet.signals & 15, sheet.pressed, sheet.doors[0] > 0.)
}

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let mut b = Bot::new(build(stage("tower").expect("tower")));
    let keys = [0, REST, 1, REST, 2];
    let mut alone = Vec::new();
    let mut tones = Vec::new();
    let mut first = Vec::new();
    // The first life stays perfectly still, including through the meeting.
    for beat in 1..=23 {
        if let Some(&k) = keys.get(beat - 1) {
            b.go(Input {
                cmds: vec![Cmd::Strike(k)],
                ..Input::default()
            });
            b.wait(17);
        } else {
            b.wait(18)
        }
        let (signal, pads, open) = read(&b);
        n.h.u64(signal).u64(pads).u64(open as u64);
        n.must(pads == 1 && !open && (signal == 15) == (beat == 20));
        first.push(signal);
        tones.push([beat as f64, (signal & 7).count_ones() as f64]);
        alone.push([beat as f64, pads.count_ones() as f64]);
    }
    let len = b.s.now().tick;
    if b.back(len, false).is_err() || b.walk(2.72, 3.2).is_err() {
        n.must(false).fact("回声", "无法在过去抵达右侧踏板");
        return n.done();
    }
    let arrived = b.s.now().tick;
    let mut together = Vec::new();
    let mut opened = None;
    let mut copies = 0;
    let mut end_hash = 0;
    let mut checkpoint = None;
    // The second life sends movement alone. Read the board again at
    // the same absolute ticks. Check every tick against a reloaded copy.
    while b.s.now().tick < len {
        b.wait(1);
        let t = b.s.now().tick;
        let (signal, pads, open) = read(&b);
        if open && opened.is_none() {
            opened = Some(t);
        }
        if t == 13 * 18 {
            checkpoint = Session::restore(&b.s.store()).ok();
            n.must(checkpoint.is_some());
        } else if let Some(s) = checkpoint.as_mut() {
            s.step(Input::default());
            n.must(s.now().hash() == b.s.now().hash());
        }
        if t.is_multiple_of(18) {
            let beat = t / 18;
            n.must(first[beat as usize - 1] == signal && pads == 3);
            copies += 1;
            together.push([beat as f64, pads.count_ones() as f64]);
            n.h.u64(t).u64(signal).u64(pads).u64(open as u64);
        }
        end_hash = b.s.now().hash();
    }
    n.h.u64(arrived)
        .u64(opened.unwrap_or_default())
        .u64(end_hash);
    n.must(
        copies >= 16
            && b.s.now().lives.len() == 2
            && opened.is_some_and(|t| (360..378).contains(&t))
            && b.s.tl.verify(),
    );
    n.fact("独自合奏", "第 20 拍三路重合，只有一块踏板受力")
        .fact("交接", format!("倒回 {len} 步 · 行至右侧用 {arrived} 步"))
        .fact(
            "双人合奏",
            format!(
                "{copies} 拍信号逐项相同 · 第 {} 步门开始移动",
                opened.unwrap_or_default()
            ),
        )
        .fact("存档", "第 13 拍重新读档，与原时间线逐步核对到第 23 拍")
        .plot(
            "拍号",
            "响起的钟数或受力踏板数",
            false,
            vec![
                ("回声", tones, false),
                ("独自", alone, false),
                ("交接后", together, false),
            ],
        );
    n.done()
}

#[test]
fn an_old_performance_can_share_a_door_with_a_new_path() {
    let r = trial();
    eprintln!("chime {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    assert_eq!(r.plot.unwrap().lines.len(), 3);
}
