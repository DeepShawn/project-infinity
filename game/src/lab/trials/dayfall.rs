//! At the three starting points, compare a ray from the observer's eye
//! to one from the centre of the same world, throughout the eclipse.
use super::{Notes, Report};
use crate::{
    app::work::{self, Done},
    explore::Explorer,
    tide::{BODY, MOON, SYSTEM},
    umbra::{
        LAST, Network, Plate,
        dayfall::{self, Album, Shot},
        history, years,
    },
};
use inf_core::m;
use inf_universe::{
    eclipse::{Sunlight, overlap},
    rules::Rules,
    system::{System, Where},
};

fn run(n: &mut Notes) -> Option<()> {
    let Done::Folk(h, _) = work::run(&history(false)) else {
        return None;
    };
    let net = Network::new(&h)?;
    drop(h);
    let rules = Rules::home();
    let system = System::new(SYSTEM, &rules);
    let star = Where::Star(system.sun() as u8);
    let mut album = Album::default();
    let mut traces = Vec::new();
    let mut difference = 0.0f64;
    let mut baseline = Vec::new();
    for second in 0..=LAST {
        let y = years(second);
        let from = system.place(BODY, y, &rules);
        let a = system.place(star, y, &rules) - from;
        let b = system.place(MOON, y, &rules) - from;
        let ray = m::asin(system.radius(star) / a.len());
        let m = m::asin(system.radius(MOON) / b.len());
        let offset = m::atan2(a.cross(b).len(), a.dot(b));
        baseline.push([second as f64, 100. * overlap(offset / ray, m / ray)]);
    }
    for (i, label) in ["科贡斯", "娜玛港", "苏玛"].into_iter().enumerate() {
        let eye = Explorer::at(&net.street(Plate::default(), i)?.0).land_eye();
        let mut points = Vec::new();
        let mut half = vec![];
        let mut total = 0;
        let mut best = (2., 0);
        for second in 0..=LAST {
            let light = Sunlight::at(&system, &rules, BODY, years(second), eye)?;
            let (who, d) = light.shade?;
            let v = net.ground_view(Shot { eye, second })?;
            n.must(
                who == MOON
                    && (1. - light.remaining() - v.covered).abs() < 1e-12
                    && (d.sun.len() - 1.).abs() < 1e-12,
            );
            let k = v.covered;
            if dayfall::enough(v) {
                half.push(second);
                if (k - 0.5).abs() < best.0 {
                    best = ((k - 0.5).abs(), second);
                }
            }
            if k == 1. {
                total += 1
            }
            let pct = 100. * k;
            difference = difference.max((pct - baseline[second as usize][1]).abs());
            points.push([second as f64, pct]);
        }
        n.must(half.as_slice() == [&[408, 409, 410, 585, 586][..], &[605], &[445]][i]);
        n.must(total == [0, 594, 431][i]);
        n.h.u64(best.1 as u64);
        n.h.u64(total);
        n.h.u64(half.len() as u64);
        n.fact(
            label,
            format!(
                "全食 {total} 个采样，半食 {} 个，最近在 +{} 秒",
                half.len(),
                best.1
            ),
        );
        n.must(album.keep(
            &net,
            i,
            Shot {
                second: best.1,
                eye,
            },
        ));
        traces.push((label, points, false));
    }
    n.must(difference > 80. && album.count() == 3 && Album::read(&album.write()) == Some(album));
    n.fact(
        "忽略站位",
        format!("从星球中心计算，最多相差 {difference:.2} 个百分点"),
    );
    traces.push(("星球中心", baseline, false));
    n.plot("秒", "遮光率 %", false, traces);
    Some(())
}

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = run(&mut n).is_some();
    n.must(ok);
    n.done()
}

#[test]
fn three_eyes_on_one_planet() {
    let r = trial();
    println!("dayfall {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let p = r.plot.unwrap();
    assert_eq!(p.lines.len(), 4);
    assert!(p.lines.iter().all(|(_, q, _)| q.len() == 721));
}
