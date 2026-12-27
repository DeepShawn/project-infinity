//! A cut turned in two ways after the first star is fixed. Explore every
//! integer detent and intersect every line segment, including end contacts.
use super::{Notes, Report};
use crate::{
    axiom::{Point, WORLDS},
    braid::{CAPTURE, MAX, Record, crossings, exposure::Exposure},
};
use inf_core::Codec;

fn measure(n: &mut Notes) -> Option<()> {
    let mut first = vec![];
    let mut second = vec![];
    let mut third = vec![];
    let mut narrowest = usize::MAX;
    let mut largest = 0;
    let mut total = 0;
    for k in 0..WORLDS {
        let Some(r) = Record::make(Point::new(k)?, [2, 0, 0]) else {
            continue;
        };
        total += 1;
        n.must(r.ticks == [108, 90, 162]);
        n.h.u64(k as u64);
        let mut q = Exposure::start(&r);
        for i in 0..3 {
            let mut best = (f64::MAX, 0);
            let mut capture = 0;
            for v in -MAX..=MAX {
                let cut = r.plane(i, v);
                n.must((cut.n.len() - 1.).abs() < 1e-11);
                n.must(r.pulses[..i].iter().all(|p| cut.distance(*p).abs() < 1e-10));
                let distance = r.gap(i, v);
                if distance.abs() <= CAPTURE {
                    capture += 1;
                }
                if distance.abs() < best.0 {
                    best = (distance.abs(), v);
                }
                if k == 45 && v % 3 == 0 {
                    match i {
                        0 => &mut first,
                        1 => &mut second,
                        _ => &mut third,
                    }
                    .push([v as f64, distance])
                }
            }
            narrowest = narrowest.min(capture);
            n.must(capture > 0);
            n.h.u64(capture as u64);
            n.h.u64((best.1 + MAX) as u64);
            q.move_to(best.1);
            n.must(q.pin(&r));
        }
        let state = Exposure::read(&q.to_bytes())?;
        n.must(state == q && state.framed());
        let mut all = [0; 3];
        for (i, count) in all.iter_mut().enumerate() {
            let mut hits = 0;
            let line = &r.stars[i];
            let cut = state.cut(&r);
            crossings(line, cut, |e| {
                let a = e.tick.floor() as usize;
                let b = (a + 1).min(line.len() - 1);
                let v = line[a].lerp(line[b], e.tick - a as f64);
                n.must((v - e.pos).len() < 1e-10 && cut.distance(v).abs() < 1e-10);
                n.h.u64((e.tick * 1000.).round() as u64);
                if e.tick <= r.ticks[i] as f64 && e.until >= r.ticks[i] as f64 {
                    hits += 1;
                }
                *count += 1;
            });
            n.must(hits == 1);
        }
        largest = largest.max(all.iter().sum::<usize>());
        if k == 45 {
            n.must(all == [3, 4, 1]);
        }
    }
    n.must(total == 10 && largest == 8 && narrowest == 5);
    n.fact(
        "跨过圆界",
        format!("{total} 种初值，各有一张能同时切到三束信号的底片"),
    );
    n.fact("第一、二、三束", "在第 108、90、162 步发出");
    n.fact(
        "转动刻度",
        format!("每次可选 361 档，最窄也有 {narrowest} 档可以固定"),
    );
    n.fact(
        "重影",
        format!("同一个截面上最多找到 {largest} 处相交，其中四处属于同一颗星"),
    );
    n.plot(
        "刻度",
        "有符号距离",
        false,
        vec![
            ("平移", first, false),
            ("绕点", second, false),
            ("绕线", third, false),
        ],
    );
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = measure(&mut n);
    n.must(ok.is_some());
    n.done()
}

#[test]
fn a_single_plane_can_hold_eight_moments() {
    let r = trial();
    eprintln!("braid {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    assert!(r.plot.unwrap().lines.iter().all(|t| t.1.len() == 121));
}
