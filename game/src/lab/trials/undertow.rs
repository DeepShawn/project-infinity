//! The unscaled water surface and a receiver's sensitivity are different
//! measurements. In the last room the tallest wave lands in the wrong sea.
use super::{Notes, Report};
use crate::undertow::{Book, GRID, Receiver, Tuning, message, site};
use inf_physics::membrane::mirror::{SAMPLES, Sounding};

fn run(n: &mut Notes) -> Option<()> {
    let mut graph = vec![];
    let mut book = Book::default();
    for (stage, port, shift, stereo, at, label) in [
        (0, 0, 0, false, 7, "一耳"),
        (0, 0, 0, true, 7, "双耳"),
        (1, 0, 4, true, 23, "对时"),
        (2, 3, -5, true, 11, "海峡"),
    ] {
        let data = message(stage)?.bytes();
        let sound = Sounding::read(&data)?;
        for q in data.chunks_exact(8) {
            n.h.u64(u64::from_le_bytes(q.try_into().ok()?));
        }
        let t = Tuning {
            stereo,
            shift,
            port,
        };
        let mut rig = Receiver::listen(stage, t, &sound)?;
        rig.advance(SAMPLES);
        let raw = rig.sea().frame(SAMPLES)?;
        let high = (0..raw.len()).max_by(|&i, &j| raw[i].total_cmp(&raw[j]))?;
        let mut points = Vec::with_capacity(GRID);
        for i in 0..GRID {
            let score = rig.confidence(i)?;
            n.h.u64(((score + 1.) * 1e6).round() as u64);
            points.push([(i + 1) as f64, score]);
        }
        n.fact(
            label,
            format!(
                "{} 处吻合，{} 号相关系数 {:.7}",
                rig.candidates(),
                at + 1,
                rig.confidence(at)?
            ),
        );
        n.must(rig.candidates() == if stereo { 1 } else { 2 });
        n.must(rig.identified(at) == stereo);
        if stereo {
            n.must(book.mark(stage, t, at));
        }
        if stage == 2 {
            n.must(high != site(at));
            n.fact(
                "原始波峰",
                format!(
                    "最高处在 ({}, {})，定位点在 ({}, {})",
                    high % 49,
                    high / 49,
                    site(at) % 49,
                    site(at) / 49
                ),
            );
        }
        graph.push((label, points, true));
    }
    n.must(book.write() == [1, 8, 8, 12, 24, 54, 12]);
    // Two simultaneous sources, through the crossed straits. The weaker
    // one initially has the lowest correlation of all 35 locations.
    let (tune, _) = book.record(2)?;
    let sea = crate::ripple::shore(2, 3)?;
    let packet =
        Sounding::duet(&sea, [site(30), site(0)], 0.25, crate::undertow::EARS, -5)?.bytes();
    for q in packet.chunks_exact(8) {
        n.h.u64(u64::from_le_bytes(q.try_into().ok()?));
    }
    let mut two = Receiver::listen_both(2, tune, &Sounding::read(&packet)?)?;
    two.advance(SAMPLES);
    let original: Vec<_> = (0..GRID)
        .map(|i| two.confidence(i))
        .collect::<Option<_>>()?;
    let first = (0..GRID).max_by(|&a, &b| original[a].total_cmp(&original[b]))?;
    let last = (0..GRID).min_by(|&a, &b| original[a].total_cmp(&original[b]))?;
    n.must(first == 30 && last == 0 && original[last] < 0. && two.candidates() == 0);
    n.must(two.suppress(first));
    n.must(two.confidence(last).is_none() && !two.sea().ready());
    two.advance(SAMPLES);
    let cut = two.after()?;
    let fit = cut.fit(last)?;
    n.must(two.identified(last) && two.confidence(first).is_none());
    let ratio = fit.second / fit.first;
    n.must((ratio - 0.25).abs() < 0.0001 && cut.remaining() < 0.006);
    for v in [original[last] + 1., cut.remaining(), fit.score, ratio] {
        n.h.u64((v * 1e6).round() as u64);
    }
    n.fact(
        "消去 31 号",
        format!("还剩 {:.3}% 的录音能量", cut.remaining() * 100.),
    )
    .fact(
        "1 号从末位升到首位",
        format!("{:+.5} → {:+.7}", original[last], fit.score),
    )
    .fact("两塔的振幅", format!("1 比 {ratio:.5}"));
    graph.push((
        "双灯",
        original
            .iter()
            .enumerate()
            .map(|(i, &v)| [(i + 1) as f64, v])
            .collect(),
        true,
    ));
    graph.push((
        "消去后",
        (0..GRID)
            .filter_map(|i| two.confidence(i).map(|v| [(i + 1) as f64, v]))
            .collect(),
        false,
    ));
    n.plot("灯塔编号", "相关系数", false, graph);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let complete = run(&mut n).is_some();
    n.must(complete);
    n.done()
}
#[test]
fn a_height_map_alone_would_send_the_rescue_to_the_wrong_place() {
    let r = trial();
    println!("undertow {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
}
