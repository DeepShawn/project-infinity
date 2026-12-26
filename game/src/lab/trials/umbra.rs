//! Count visible instruments and actual solutions, then check the stellar
//! discs by independently integrating ray coverage along thin strips.
use super::{Notes, Report};
use crate::{
    app::work::{self, Done},
    umbra::{LAST, Network, Plate, history},
};
use inf_core::m;

fn sample(n: &mut Notes) -> Option<()> {
    let Done::Folk(a, _) = work::run(&history(false)) else {
        return None;
    };
    let mut network = Network::new(&a)?;
    drop(a);
    let Done::Folk(b, _) = work::run(&history(true)) else {
        return None;
    };
    network.revise(&b)?;
    drop(b);
    let access = network
        .sites
        .each_ref()
        .map(|p| p.original.works() as u8 + 2 * p.revised.is_some_and(|c| c.works()) as u8);
    n.h.bytes(&access);
    n.must(access == [1, 3, 2])
        .fact("广场星仪", "科贡斯只剩甲史，苏玛只剩乙史。娜玛港两史都在。");
    let mut answers = vec![];
    for second in 0..=LAST {
        for mask in 0..8 {
            let p = Plate { second, mask };
            if network.expose(p).matches() {
                answers.push(p);
            }
        }
    }
    let first = *answers.first()?;
    let replay = Plate::read(&first.pack())?;
    let shot = network.expose(replay);
    n.must(
        answers.len() == 2
            && answers[1].second == first.second
            && answers[1].mask ^ first.mask == 2
            && shot.matches(),
    );
    n.fact(
        "逐秒重放",
        format!(
            "{} 次组合，{} 次可合拍，同在第 {} 秒",
            (LAST + 1) * 8,
            answers.len(),
            first.second
        ),
    );
    let mut error = 0.0_f64;
    for view in shot.eyes {
        let v = view?;
        n.h.f64s(&[v.radius, v.covered, v.altitude]);
        let d = m::sqrt(v.centre[0] * v.centre[0] + v.centre[1] * v.centre[1]);
        let mut integral = 0.;
        let pieces = 8192;
        for j in 0..pieces {
            let x = (2 * j + 1) as f64 / pieces as f64 - 1.;
            let h = (1. - x * x).min(v.radius * v.radius - (x - d) * (x - d));
            integral += m::sqrt(h.max(0.));
        }
        error = error.max((integral * 4. / (m::PI * pieces as f64) - v.covered).abs());
    }
    n.below("独立积分误差", error, 1e-5);
    n.fact(
        "两侧日面",
        format!("遮光率差 {:.3} 个百分点", 100. * shot.delta?.abs()),
    );
    let mut curves: [Vec<[f64; 2]>; 3] = Default::default();
    for second in first.second.saturating_sub(60)..=first.second + 60 {
        let exp = network.expose(Plate { second, ..first });
        for (line, eye) in curves.iter_mut().zip(exp.eyes) {
            line.push([second as f64 - first.second as f64, eye?.covered * 100.]);
        }
    }
    let [left, mid, right] = curves;
    n.plot(
        "距合拍（秒）",
        "遮光率（%）",
        false,
        vec![
            ("入影", left, false),
            ("全食", mid, false),
            ("复明", right, false),
        ],
    );
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    if sample(&mut n).is_none() {
        n.must(false).fact("观测中断", "未能复算三座城镇和星历");
    }
    n.done()
}

#[test]
fn eclipse_contacts_agree_on_both_clocks() {
    let out = trial();
    eprintln!("umbra {:016x} {:?}", out.hash, out.facts);
    assert!(out.ok);
    let p = out.plot.unwrap();
    assert_eq!(p.lines.len(), 3);
    let left = &p.lines[0].1;
    let right = &p.lines[2].1;
    assert!(left[59][1] < right[59][1] && left[61][1] > right[61][1]);
}
