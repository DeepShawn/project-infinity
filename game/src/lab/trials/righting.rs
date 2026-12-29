//! Recover angular momentum by differentiating the visible weights.
//! Plot the independent, opposite contributions during one square.
use super::{Notes, Report};
use crate::righting::{Dock, Flight, LEVELS};
use inf_physics::righting::{Hull, POINTS, Shape};

fn run(n: &mut Notes) -> Option<()> {
    let mut count = 0;
    let mut worst = 0_f64;
    for at in 0..POINTS {
        let mut h = Hull::default();
        let first = Shape::at(at)?;
        for i in 1..=first.x() {
            h = h.move_to(Shape::at(i)?)?;
        }
        for j in 1..=first.y() {
            h = h.move_to(Shape::at(first.x() + 5 * j)?)?;
        }
        for next in first.neighbours() {
            let end = h.move_to(next)?;
            n.h.u64(end.ticks() as u64);
            n.must(end.move_to(first)? == h);
            let e = 0.00001;
            for i in 1..32 {
                let t = f64::from(i) / 32.;
                let left = h.sample(next, t - e)?;
                let right = h.sample(next, t + e)?;
                let v = h.sample(next, t)?;
                let [x, y] = v.weight();
                let [x1, y1] = left.weight();
                let [x2, y2] = right.weight();
                let spin = (right.hull - left.hull) / (2. * e);
                let orbital = (x * (y2 - y1) - y * (x2 - x1)) / (2. * e);
                worst = worst.max((orbital + spin).abs());
                n.h.f64(v.radius);
                n.h.f64(v.hull);
                n.h.f64(v.arm);
                n.must(v.kinetic() > 0.);
                count += 1;
            }
        }
    }
    n.must(count == 2480 && worst < 1e-8);
    n.fact("反算总角动量", format!("{count} 次，最大残差 {worst:.2e}"));
    for i in 0..LEVELS {
        let dock = Dock::level(i)?;
        let mut f = Flight::new(dock);
        n.must(f.remaining()? == dock.limit());
        for _ in 0..dock.limit() {
            let step = f.suggestion()?;
            if !f.step(step) {
                return None;
            }
            n.h.u64(u64::from(step.id()));
        }
        let track = f.track();
        n.must(f.solved() && track.closed());
        if i == 0 {
            n.must(track.hull().degrees() == 4.5);
            n.fact(
                "沿方格走一圈",
                format!("配重归位，船头转了 {:.1}°", track.hull().degrees()),
            );
            let mut hull = vec![];
            let mut arms = vec![];
            for it in 0..=128 {
                let t = f64::from(it) / 32.;
                let [a, b] = track.sample(t)?.angular_momentum();
                hull.push([t, a]);
                arms.push([t, b]);
            }
            n.plot(
                "动作进度（步）",
                "角动量",
                false,
                vec![("船身", hull, true), ("配重", arms, true)],
            );
        }
    }
    n.fact("五个目标", "均按最少步数完成");
    Some(())
}

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let good = run(&mut n).is_some();
    n.must(good);
    n.done()
}
#[test]
fn positions_balance_inside_each_stroke() {
    let r = trial();
    println!("righting {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
}
