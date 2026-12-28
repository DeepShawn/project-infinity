use super::{Notes, Report};
use crate::bezel::{Course, Dials, SYNC, tick_seconds};
use inf_core::m;
use inf_physics::cosmos::Laws;

fn arrivals(n: &mut Notes) -> Option<()> {
    let mut c = Course::new(2, Dials::new([292, 35, 116])?)?;
    let r = c.reading;
    n.must(r.solved && r.hit == [true; 2] && r.delta.abs() <= SYNC);
    let mut graph = vec![];
    for (i, name) in ["顺时针", "逆时针"].into_iter().enumerate() {
        let beam = &c.beams[i];
        let angle = beam.flight.arrival.phi;
        let turns = angle / m::TAU;
        n.fact(
            name,
            format!(
                "{turns:.5} 圈 · 第 {:.5} 刻到达 · 误差 {:+.3}°",
                r.times[i],
                r.errors[i].to_degrees()
            ),
        );
        n.h.u64((angle * 1e6).round() as u64)
            .u64((r.times[i] * 1e6).round() as u64);
        let path = beam
            .path
            .iter()
            .map(|p| p.xy(if i == 0 { 1. } else { -1. }))
            .collect();
        graph.push((name, path, false));
    }
    n.plot("横向 · 视界半径", "纵向 · 视界半径", true, graph);
    let mut law = Laws::default();
    let unit = |law: &Laws| tick_seconds(law.schwarzschild(400.), law.light(), 1.);
    let ordinary = unit(&law);
    law.c *= 2.;
    let fast = unit(&law);
    n.must((ordinary / fast - 8.).abs() < 1e-10);
    n.h.u64((ordinary * 1e4).round() as u64)
        .u64((fast * 1e4).round() as u64);
    n.fact(
        "一刻",
        format!("{ordinary:.2} 秒 · 光速翻倍后 {fast:.2} 秒"),
    );
    let ring = c.ring(3.)?;
    let rate = ring.rate?;
    let blue = ring.crossings[0]?;
    let amber = ring.crossings[1]?;
    n.must((rate - m::sqrt(5. / 6.)).abs() < 1e-12);
    n.must(blue[0].t < amber[0].t && amber[1].t < blue[1].t);
    n.fact(
        "悬钟",
        format!(
            "半径 3 · 蓝光 {:.4} 至 {:.4} 刻 · 橙光 {:.4} 至 {:.4} 刻",
            blue[0].t, blue[1].t, amber[0].t, amber[1].t
        ),
    );
    n.must(c.change(2, 117));
    let miss = c.reading;
    n.must(!miss.solved && miss.hit == [true; 2] && miss.delta.abs() > SYNC);
    n.fact(
        "同刻",
        format!(
            "相差 {:.5} 刻 · 橙光再迟一格，两束光仍命中，相差 {:.5} 刻",
            r.delta.abs(),
            miss.delta.abs()
        ),
    );
    n.h.u64((miss.delta.abs() * 1e6).round() as u64);
    for event in blue.into_iter().chain(amber) {
        n.h.u64((event.t * 1e5).round() as u64);
    }
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = arrivals(&mut n).is_some();
    n.must(ok);
    n.done()
}
#[test]
fn delay_makes_a_hit_miss_the_clock() {
    let report = trial();
    println!("bezel {:016x} {:?}", report.hash, report.facts);
    assert!(report.ok);
}
