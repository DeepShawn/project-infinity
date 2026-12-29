//! The polar limit, orbital parallax and the sharpest accessible pair.
use super::{Notes, Report};
use crate::parallax::{
    NIGHTS, SOUTH, VISITS,
    roll::{Card, Phase},
};
use inf_core::m;
use inf_universe::system::AU;

fn run(n: &mut Notes) -> Option<()> {
    use crate::explore::path::LY;
    let (x, h, p) = VISITS[2].reconstruct()?;
    let planet = x.here.planet()?;
    let decl = m::asin(planet.axis().dot(p.target.norm())).to_degrees();
    let high =
        |site: usize| Some(90. - (decl - m::asin(h.places.get(site)?.dir.y).to_degrees()).abs());
    let south = high(SOUTH.city)?;
    let north = high(VISITS[2].city)?;
    n.must(SOUTH.interval(&h).is_some() && south < 0. && north > 0.);
    n.fact(
        "南城与北城",
        format!(
            "{}最高 {south:.2}°，{}最高 {north:.2}°",
            h.city(SOUTH.city),
            p.city
        ),
    );
    n.h.u64(p.id.seed(x.here.galaxy.as_ref()?));
    n.h.u64((decl * 1000.).round() as u64);
    let mut count = 0u64;
    let mut peak = (0, 0, 0.);
    let truth = p.target.len() * AU / LY;
    let mut error = 0.0_f64;
    for a in 0..NIGHTS {
        for b in 0..NIGHTS {
            let Some(pair) = p.pair(a, b) else { continue };
            error = error.max((pair.range - truth).abs());
            let dial = (pair.range * 10.).round() as u8;
            let record = |d| Card {
                site: 2,
                record: Some([a as u8, b as u8, d]),
            };
            let card = record(dial);
            n.must(
                Card::read(&card.save()?)?.replay(&p)?.phase == Phase::Fixed
                    && record(dial - 1).replay(&p).is_none()
                    && record(dial + 1).replay(&p).is_none(),
            );
            n.h.u64((a * NIGHTS + b) as u64);
            n.h.u64((pair.angle * 1e6).round() as u64);
            count += 1;
            if pair.angle > peak.2 {
                peak = (a, b, pair.angle);
            }
        }
    }
    n.must(count > 0 && error < 1e-7);
    n.fact(
        "可配对的底片",
        format!("{count} 对，测距最大误差 {} 光年", super::brief(error)),
    );
    let (a, b, peak) = peak;
    let pair = p.pair(a, b)?;
    n.fact(
        "张角最大",
        format!("第 {} 夜与第 {} 夜，{peak:.4} 角秒", a + 1, b + 1),
    );
    n.fact("交点", format!("{}，距系统中心 {truth:.4} 光年", p.name));
    let curve = (5..=120)
        .map(|d| {
            let position = f64::from(d) / 10.;
            Some([position, pair.shift(position)?])
        })
        .collect::<Option<Vec<_>>>()?;
    n.plot(
        "测距盘（光年）",
        "位移（角秒）",
        false,
        vec![
            ("预测", curve, false),
            ("实测", vec![[0.5, peak], [12., peak]], false),
            ("交点", vec![[truth, peak]], true),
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
fn a_star_found_by_both_generations() {
    let r = trial();
    println!("parallax {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let p = r.plot.unwrap();
    assert_eq!(p.lines[0].1.len(), 116);
    assert!(p.lines[0].1.windows(2).all(|ab| ab[0][1] > ab[1][1]));
}
