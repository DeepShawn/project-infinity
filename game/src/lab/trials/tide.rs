//! Compare the chart to a separate calculation in the inertial frame.
//! Include a full voyage and recover its independent arrival record.
use super::{Notes, Report};
use crate::tide::{
    BODY, Coast, FIRST, LAST, LENS, MOON, STEPS, SYSTEM,
    voyage::{Crossing, Leg, Log},
    years,
};
use inf_universe::{
    rules::Rules,
    system::{AU, System, Where},
};

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    if run(&mut n).is_none() {
        n.must(false).fact("中断", "无法重建潮位或航程");
    }
    n.done()
}

fn run(n: &mut Notes) -> Option<()> {
    let c = Coast::new()?;
    let rules = Rules::home();
    let system = System::new(SYSTEM, &rules);
    let body = system.planet(BODY)?;
    let shore = c.normals[LENS];
    let mut total = vec![];
    let mut lunar = vec![];
    let mut other = vec![];
    let mut error = 0_f64;
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for minute in (FIRST..=LAST).step_by(6) {
        let tick = minute * STEPS;
        let when = years(tick);
        let x = system.place(BODY, when, &rules);
        let point = system.turn(BODY, when, &rules).rot(shore);
        let mut independent = 0.;
        let mut moon = 0.;
        // Scalar Newtonian quadrupole, using the body's rotated
        // surface normal. No tensor, shared power law or rotated source.
        for target in system.all() {
            if target == BODY {
                continue;
            }
            let mass = match target {
                Where::Star(i) => system.stars[usize::from(i)].mass,
                _ => system.planet(target)?.mass,
            };
            let delta = system.place(target, when, &rules) - x;
            let cos2 = point.dot(delta).powi(2) / delta.len2();
            let d = delta.len() * AU;
            let r = body.radius();
            let h = 0.5 * (3. * cos2 - 1.) * r * (mass / body.mass) * (r / d).powi(3);
            independent += h;
            if target == MOON {
                moon = h;
            }
        }
        let sky = c.at(tick);
        let tide = sky.tide.height(shore);
        let first = sky.moon_height(shore);
        error = error
            .max((tide - independent).abs())
            .max((first - moon).abs());
        lo = lo.min(tide);
        hi = hi.max(tide);
        n.h.f64s(&[tide, first, sky.sun.dot(shore)]);
        let t = f64::from(minute) / 60.;
        total.push([t, tide]);
        lunar.push([t, first]);
        other.push([t, tide - first]);
    }
    n.must(error < 1e-9 && lo < -12. && hi > 8.)
        .fact(
            "逐个天体复算",
            format!("{} 个时刻，最大差 {:.2e} 米", total.len(), error),
        )
        .fact("镜滩潮位", format!("{lo:+.2} 至 {hi:+.2} 米"));
    n.plot(
        "星历时（小时）",
        "米",
        false,
        vec![
            ("合潮", total, false),
            ("第一颗卫星", lunar, false),
            ("其余天体", other, false),
        ],
    );
    let mut log = Log::default();
    let mut windows = [0; 3];
    for (i, leg) in Leg::ALL.into_iter().enumerate() {
        let mut clear = Vec::new();
        for t in log.earliest()..=LAST - leg.minutes() {
            let mut motion = Crossing::launch(log, t)?;
            let mut copy = log;
            let actual = motion.advance(&c, &mut copy, u16::MAX)?;
            let forecast = motion.trip().forecast(&c);
            n.must(actual == forecast);
            if actual.obstacle.is_none() {
                clear.push(t)
            } else {
                n.must(copy == log);
            }
        }
        windows[i] = clear.len();
        n.must(clear.len() == [421, 36, 14][i]);
        n.h.f64(clear.len() as f64);
        let mut motion = Crossing::launch(log, [420, 687, 746][i])?;
        let result = motion.advance(&c, &mut log, 128)?;
        n.must(result.obstacle.is_none() && result.step == leg.steps() && log.count() == i + 1);
        n.h.f64s(&[result.point.water, result.point.light, result.point.bed]);
    }
    let trip = log.pack();
    n.h.bytes(&trip);
    let [walk, slip, back] = windows;
    let ok = Log::unpack(&c, &trip) == Some(log) && log.next().is_none();
    n.must(ok)
        .fact(
            "按分钟试航",
            format!("徒步 {walk} 个时刻可行，穿桥 {slip} 个，返航 {back} 个"),
        )
        .fact(
            "点亮信标",
            if ok {
                "三段都已走完，重读记录并复验经过的水位"
            } else {
                "未能复验航程"
            },
        );
    Some(())
}

#[cfg(test)]
#[test]
fn chart_matches_inertial_ephemeris_and_a_complete_crossing() {
    let result = trial();
    println!("tide {} {:016x} {:?}", result.ok, result.hash, result.facts);
    assert!(result.ok);
    assert_eq!(result.plot.unwrap().lines[0].1.len(), 101)
}
