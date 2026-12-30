//! Look between the detents. An exact arc meets a four-ball while
//! the same bead has ample clearance in both adjacent orientations.
use super::{Notes, Report};
use crate::seal::{BEADS, Desk, RADIUS, Seal, turn};
use inf_core::V4;
use inf_dimension::chiral::Frame;

fn volume([a, b, c]: [V4; 3]) -> f64 {
    a.x * (b.y * c.z - b.z * c.y) - a.y * (b.x * c.z - b.z * c.x) + a.z * (b.x * c.y - b.y * c.x)
}
fn run(n: &mut Notes) -> Option<()> {
    let step = turn(4)?;
    let f = Frame::ID.turn(step);
    let mirror = f.turn(step);
    let v = [Frame::ID, f, mirror].map(|t| volume(BEADS.map(|p| t.apply(p))));
    n.must(v == [76., 0., -76.]);
    n.fact(
        "投影有向体积",
        v.map(|x| (x as i64).to_string()).join(" → "),
    );
    let s = Seal::story(1)?;
    let hit = s.obstructed(Frame::ID, step)?;
    let p = BEADS[hit.bead];
    let q = s.stops()[hit.obstacle];
    let gap = |t| (step.at(t).apply(p) - q).len();
    let touch = 2. * RADIUS;
    let (a, b) = (hit.arc.first * 90., hit.arc.closest * 90.);
    n.must(
        gap(0.) > touch
            && gap(1.) > touch
            && (gap(hit.arc.first) - touch).abs() < 1e-9
            && gap(hit.arc.closest) < 1e-9
            && a < b,
    );
    n.fact(
        "金珠遇楔",
        format!("在 {a:.2}° 接触，若不停会在 {b:.2}° 重合"),
    );
    n.h.u64((a * 1e6).round() as u64);
    n.h.u64((b * 1e6).round() as u64);
    let mut route = [0; 3];
    for (i, steps) in route.iter_mut().enumerate() {
        let puzzle = Seal::story(i)?;
        let mut d = Desk::start(puzzle);
        let spatial = puzzle.distances(false);
        let reachable = puzzle.distances(true);
        n.must(spatial[Frame::ID.index()] == u8::MAX && !reachable.contains(&u8::MAX));
        let expected = d.rest() as usize;
        while !d.solved() && d.steps() < Frame::COUNT {
            let action = d.hint()?;
            if !d.try_turn(action, false) {
                return None;
            }
            n.h.u64(d.frame().index() as u64);
        }
        *steps = d.steps();
        n.must(d.solved() && d.matched() == 3 && expected == *steps);
    }
    n.must(route == [2, 4, 9]);
    n.fact(
        "最少步数",
        format!("空台 {}，双楔 {}，高塔 {}", route[0], route[1], route[2]),
    );
    let mut angles: Vec<f64> = (0..=90).map(f64::from).collect();
    angles.extend([a, b]);
    angles.sort_by(f64::total_cmp);
    let data = angles.into_iter().map(|x| [x, gap(x / 90.)]).collect();
    n.plot(
        "转角（度）",
        "四维距离",
        false,
        vec![
            ("若继续转动", data, false),
            ("两球半径之和", vec![[0., touch], [90., touch]], false),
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
fn between_two_safe_orientations() {
    let r = trial();
    println!("seal {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let data = &r.plot.as_ref().unwrap().lines[0].1;
    assert_eq!(data.len(), 93);
    assert!(data.iter().any(|p| p[1] < 1e-9));
    assert!(data.first().unwrap()[1] > 1.5 && data.last().unwrap()[1] > 1.5);
}
