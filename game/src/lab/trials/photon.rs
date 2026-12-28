use super::{Notes, Report};
use inf_core::m;
use inf_physics::photon::{self, End};

fn circle(radius: f64) -> Vec<[f64; 2]> {
    (0..=128)
        .map(|k| {
            let (s, c) = m::sincos(k as f64 * m::TAU / 128.);
            [radius * c, radius * s]
        })
        .collect()
}
fn trial_pair(n: &mut Notes) -> Option<()> {
    // Absolute and relative launches differ when rounding the cone
    // costs a significant fraction of the gap. Independent 65-digit
    // reference values come from benchmarks/penumbra.py.
    let near = 1.000_001;
    let direction = 3.138_994_578_352_827_2;
    let gap = direction - 3.138_994_578_352_824_6;
    let direct = photon::trace(near, direction, |_| {})?;
    let relative = photon::trace_offset(near, gap, |_| {})?;
    n.must(direct.end == End::Infinity && relative.end == End::Infinity);
    n.must((direct.last.phi - 29.104_058_358_791_02).abs() < 1e-7);
    n.must((relative.last.phi - 29.030_166_706_572_92).abs() < 1e-7);
    n.fact(
        "极近视界",
        format!(
            "距中心 {near} 倍视界半径，记录绝对方向与微小偏角，绕转相差 {:.6}°",
            (direct.last.phi - relative.last.phi).to_degrees()
        ),
    );

    let r = 5.;
    let rim = photon::shadow(r)?;
    let span = 5e-7;
    n.fact(
        "相机",
        format!("距中心 {r} 倍视界半径，阴影角半径 {:.6}°", rim.to_degrees()),
    );
    n.fact(
        "相隔",
        format!("{:.7}° · 同一观测点", (2.0_f64 * span).to_degrees()),
    );
    let mut graph = vec![];
    for (title, offset, end) in [("内侧", -span, End::Horizon), ("外侧", span, End::Infinity)] {
        let angle = rim + offset;
        let mut points = vec![];
        let mut residual = 0.0_f64;
        let mut visits = 0usize;
        let b = r * m::sin(angle) / m::sqrt(1. - 1. / r);
        let track = photon::trace(r, angle, |v| {
            let w = b * v.inverse;
            let norm = v.inward * v.inward + w * w * (1. - v.inverse);
            residual = residual.max((norm - 1.).abs());
            if visits.is_multiple_of(4) && v.inverse >= 1. / 5.5 {
                let (s, c) = m::sincos(v.phi);
                points.push([c / v.inverse, s / v.inverse]);
            }
            visits += 1;
        })?;
        let arc = track.last.phi;
        n.must(track.end == end && residual < 1e-8 && points.len() > 20);
        n.must(match end {
            End::Horizon => track.last.inverse == 1.,
            End::Infinity => track.last.inverse == 0. && arc > 2. * m::TAU,
            End::Unresolved => false,
        });
        n.h.u64((b * 1e9).round() as u64)
            .u64((arc * 1e6).round() as u64)
            .u64(u64::from(track.end == End::Horizon));
        let outcome = if end == End::Infinity {
            "逃逸"
        } else {
            "落入"
        };
        n.fact(
            title,
            format!(
                "{:.7}° · {:.4} 圈 · {outcome}",
                angle.to_degrees(),
                arc / m::TAU
            ),
        );
        graph.push((title, points, false));
    }
    for (name, radius) in [("视界", 1.), ("光子球", 1.5)] {
        graph.push((name, circle(radius), false));
    }
    n.plot("横向 · 视界半径", "纵向 · 视界半径", true, graph);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = trial_pair(&mut n).is_some();
    n.must(ok);
    n.done()
}
#[test]
fn two_fates_on_the_same_rim() {
    let report = trial();
    println!("photon {:016x} {:?}", report.hash, report.facts);
    assert!(report.ok);
}
