//! A room has two clocks: the order of inputs and the moment in the room.
use super::{Notes, Report, World, brief};
use crate::{
    chamber::{Act, Input},
    levels::STAGES,
    session::{
        Session,
        reel::{Reel, Source},
    },
};

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    if run(&mut n).is_none() {
        n.must(false).fact("中断", "无法重建房间或接手");
    }
    n.done()
}

fn run(n: &mut Notes) -> Option<()> {
    let src = Source::stage(STAGES.iter().position(|s| s.id == "lines")?, None)?;
    let mut s = Session::new(src.level()?);
    for _ in 0..70 {
        s.step(Input::default());
    }
    s.leave(true).then_some(())?;
    s.watch(45);
    s.arrive().then_some(())?;
    s.step(Input {
        act: Act::Hop,
        ..Default::default()
    });
    n.must(s.me()?.space == 1);
    for _ in 0..40 {
        s.step(Input::default());
    }
    s.leave(false).then_some(())?;
    s.watch(9);
    s.arrive().then_some(())?;
    for _ in 0..100 {
        s.step(Input {
            walk: [72, 0],
            ..Default::default()
        });
    }
    let bytes = Reel::capture(&s, src.clone())?.encode()?;
    let r = Reel::read(&bytes)?;
    let mut p = r.start()?;
    let mut elapsed = vec![];
    let mut clock = vec![];
    loop {
        elapsed.push([p.elapsed() as f64, p.elapsed() as f64]);
        clock.push([p.elapsed() as f64, p.session().tl.tick as f64]);
        if p.advance(1).ok()? {
            break;
        }
    }
    n.must(p.session().now().hash() == s.now().hash())
        .must(
            p.verified()
                && p.elapsed() == 211
                && s.tl.tick == 109
                && p.session().now().lives.len() == 3,
        )
        .fact(
            "重演",
            format!("{} 字节 · {} 拍操作", bytes.len(), p.elapsed()),
        )
        .fact(
            "回到过去",
            format!("{} 次 · 房间第 {} 拍", p.reel().turns(), s.tl.tick),
        );
    n.plot(
        "操作顺序",
        "拍",
        false,
        vec![("累计操作", elapsed, false), ("房间时刻", clock, false)],
    );
    let mut q = Reel::read(&bytes)?.start()?;
    // The two jumps take one replay operation each without consuming inputs.
    q.advance(153).ok()?;
    let mut next = q.take();
    let time = next.tl.tick;
    n.must(time == 49);
    for _ in 0..60 {
        next.step(Input {
            walk: [-72, 0],
            ..Default::default()
        });
    }
    let distance = (next.me()?.feet - s.me()?.feet).len();
    n.must(next.tl.tick == s.tl.tick && next.now().hash() != s.now().hash() && distance > 1.)
        .fact(
            "改写",
            format!("第 {time} 拍接手 · 终点相距 {} 米", brief(distance)),
        );
    let bytes2 = Reel::capture(&next, src)?.encode()?;
    let mut second = Reel::read(&bytes2)?.start()?;
    while !second.advance(31).ok()? {}
    n.must(second.session().now().hash() == next.now().hash())
        .fact("复核", "两次接力分别核对终点与时刻");
    n.h.u64(s.now().hash())
        .u64(next.now().hash())
        .f64(distance)
        .u64(p.elapsed())
        .u64(time);
    Some(())
}
