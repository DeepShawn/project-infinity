//! Reconstruct the observation by two independent directions of propagation.
//! The curve is sampled from the moving source, the three dots are roots of
//! the past light cone on the actual piecewise-linear history.
use super::{Notes, Report, brief};
use crate::{
    harbor::{Dial, MISSIONS},
    postlight::{Axis, Post, Task},
};
use inf_spacetime::light::{Cone, Direction, Event};

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    if run(&mut n).is_none() {
        n.must(false).fact("中断", "光路或轨迹不能重建");
    }
    n.done()
}
fn run(n: &mut Notes) -> Option<()> {
    let own = (MISSIONS[2].sky, Dial::FIRST);
    let mut first = Post::new(Task::Reverse, own)?;
    n.must(first.lag() > 0. && first.adjust(Axis::Speed, 16));
    first.launch();
    first.advance(first.end);
    n.must(first.solved && first.received == [1, 0] && first.lag() < -10.)
        .fact(
            "逆序",
            format!("晚发 66 拍的乙先到 {} 拍", brief(-first.lag())),
        );
    let mut p = Post::new(Task::Trio, own)?;
    n.must(p.adjust(Axis::Bearing, 32));
    let spread = p.spread();
    n.must(!p.reachable() && spread > 12. && p.adjust(Axis::Fourth, 5));
    n.must(p.reachable() && !p.solved && p.spread() < 1.);
    n.fact(
        "移动接收站",
        format!(
            "沿 W 移 0.5 AU，到达时差由 {} 拍降为 {} 拍",
            brief(spread),
            brief(p.spread())
        ),
    );
    p.launch();
    for _ in 0..1024 {
        if !p.playing {
            break;
        }
        p.advance(0.73);
    }
    n.must(p.solved && p.images.len() == 3 && p.received == [2, 0, 1]);
    let receiver = [Event::new(p.start, p.site), Event::new(p.end, p.site)];
    let mut error = 0_f64;
    let mut ticks = Vec::new();
    let mut visits = Vec::new();
    let mut images = Vec::new();
    for k in 0..p.images.len() {
        p.selected = k;
        let e = p.selected_event()?;
        let t = p.visit()?;
        let point = p.source(e.t)?;
        let travel = (point - p.site).len() / p.dials.speed();
        let pulse = Cone::new(e, p.dials.speed(), Direction::Future)?;
        let hit = pulse.contacts(&receiver)?.first()?.first;
        error = error
            .max((e.t + travel - p.focus).abs())
            .max((hit.t - p.focus).abs());
        n.must(e.t < p.focus && p.flight.sample().line == 1 && (e.x - point).len() < 1e-11);
        n.h.u64(u64::from(t)).u64(p.flight.digest());
        ticks.push(brief(e.t));
        visits.push(t);
        images.push([e.t, p.focus]);
    }
    n.must(visits == [124, 200, 260])
        .fact(
            "同刻三影",
            format!(
                "第 {} 拍观测到第 {} 拍的冰星",
                brief(p.focus),
                ticks.join("、")
            ),
        )
        .must(error < 1e-8)
        .fact(
            "双向复算",
            format!("最大发信与收信闭合误差 {} 拍", brief(error)),
        );
    // State records are already hashed above. Round the observational roots
    // to a nanobeat before comparing across floating-point implementations.
    for t in [first.lag(), p.spread(), p.focus]
        .into_iter()
        .chain(images.iter().map(|v| v[0]))
    {
        n.h.f64((t * 1e9).round());
    }
    let curve = p
        .path
        .iter()
        .zip(&p.curve)
        .map(|(e, t)| [e.t, *t])
        .collect();
    n.plot(
        "发信 / 拍",
        "收信 / 拍",
        false,
        vec![
            ("在途", curve, false),
            (
                "观测时刻",
                vec![[p.start, p.focus], [p.path.last()?.t, p.focus]],
                false,
            ),
            ("三个像", images, true),
        ],
    );
    Some(())
}
#[cfg(test)]
#[test]
fn independent_cones() {
    let r = trial();
    println!("postlight {} {:016x} {:?}", r.ok, r.hash, r.facts);
    assert!(r.ok);
}
