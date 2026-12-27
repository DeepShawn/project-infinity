//! Recreate a ray on the title sky, enter its actual destination and
//! plot the length scale as the observer crosses each local frame.
use super::{Notes, Report};
use crate::{
    app::work::{self, Done, Task},
    explore::{Explorer, Stage, Steer},
    prism::{self, Aim},
};
use inf_core::{Codec, V3};
use inf_universe::web;

fn sample(n: &mut Notes) -> Option<()> {
    let seed = 7;
    let sky = web::grow(seed, 32, 24_000);
    let eye = Aim {
        eye: V3::Z * 3.,
        axes: [V3::X, V3::Y, V3::Z],
        tan: [0.4, 0.8],
        size: [360., 720.],
    };
    let all = eye.marks(&sky.knots);
    let bright = prism::jewels(&all, 116., 600., 360., 1.);
    let tap = bright.first()?.at;
    let k = prism::hit(&all, &bright, tap, 1.)?.id;
    let ray = (V3::X * ((tap[0] as f64 / 180. - 1.) * eye.tan[0])
        + V3::Y * ((1. - tap[1] as f64 / 360.) * eye.tan[1])
        - V3::Z)
        .norm();
    let error = ray.cross((sky.knots[k as usize] - eye.eye).norm()).len();
    n.must(error < 1e-6);
    let bytes = work::run_bytes(&Task::Landfall { seed, knot: k }.to_bytes());
    let Done::Landfall(route) = Done::from_bytes(&bytes).ok()? else {
        return None;
    };
    n.must(route.matches(seed, k));
    let mut ship = route.depart(&sky.knots, &eye)?;
    let start = ship.lg;
    let mut chart = Vec::new();
    let mut stages = Vec::new();
    let mut answers = Vec::new();
    for tick in 0..2400 {
        let current = ship.stage();
        if stages.last().copied() != Some(current) {
            stages.push(current);
            answers.push([tick as f64 / 60., ship.lg]);
            n.h.u64(tick).u64(current as u64);
        }
        if tick % 4 == 0 {
            chart.push([tick as f64 / 60., ship.lg]);
        }
        if ship.feet.is_some() && ship.goal.is_none() && ship.route.is_empty() && !ship.landing {
            n.h.u64(tick).u64(route.surface);
            let addr = ship.address();
            let ground = ship.here.land.as_ref()?;
            let recovered = Explorer::at(&addr);
            let replay = recovered.here.land?;
            n.must(stages == Stage::ALL[..6] && start - ship.lg > 24. && addr.sane())
                .must(
                    replay.seed == route.surface
                        && ground.seed == replay.seed
                        && ground.name == route.name,
                )
                .fact(
                    "星系团",
                    format!("第 {} 团 · {} 个亮点", k + 1, bright.len()),
                )
                .fact("射线", format!("方向偏差约 {:.3} 微弧度", error * 1e6))
                .fact(
                    "航程",
                    format!("{tick} 步 · 从 10^{start:.2} 米到 10^{:.2} 米", ship.lg),
                )
                .fact(
                    "进入",
                    stages
                        .iter()
                        .map(|s| s.name())
                        .collect::<Vec<_>>()
                        .join(" → "),
                )
                .fact(
                    "重开地址后",
                    format!(
                        "{} ／ {} · 半径 {:.0} km",
                        route.galaxy,
                        replay.name,
                        replay.radius / 1000.
                    ),
                );
            n.plot(
                "航行秒数",
                "观察尺度（十进对数，米）",
                false,
                vec![("镜头", chart, false), ("尺度切换", answers, true)],
            );
            return Some(());
        }
        ship.step(1. / 60., &Steer::default())
    }
    None
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    if sample(&mut n).is_none() {
        n.must(false).fact("未完成", "航线未能落地");
    }
    n.done()
}
#[test]
fn landing_returns_to_the_mapped_surface() {
    let r = trial();
    eprintln!("prism {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let chart = r.plot.unwrap();
    assert_eq!(chart.lines[1].1.len(), 6);
    assert!(chart.lines[0].1.len() > 120);
}
