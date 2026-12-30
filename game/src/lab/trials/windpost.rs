//! Verify reversal by making a round trip with the wrong shift first.
//! Only two equality checks use saved arrays. They never drive a transition.
use super::{Notes, Report};
use crate::{
    fix::Pair,
    foldway::Crossings,
    parallax::VISITS,
    windpost::{Phase, Street, TURN, Wind},
};
use inf_physics::ink::{MARKS, PAGE};

fn run(n: &mut Notes) -> Option<()> {
    let (x, h, _) = VISITS[0].reconstruct()?;
    let land = x.here.land.as_ref()?;
    let pair = Pair::find(0, land.seed, land.radius, &h)?;
    let towns = Crossings::at(&pair, &h)?;
    let mut w = Wind::new(Street::pair(&pair, &towns));
    if !w.send() {
        return None;
    }
    let size = w.mass();
    let start = w.slots().to_vec();
    let mut middle = Vec::new();
    let mut curves = [vec![[0., size as f64]], vec![[0., 0.]]];
    for (i, leg) in [Phase::Outward, Phase::Return, Phase::Retry, Phase::Return]
        .into_iter()
        .enumerate()
    {
        let ok = match i {
            0 => true,
            1 => w.invert(),
            2 => w.retry(),
            _ => {
                n.must(w.slots() == middle);
                let gate = (0..MARKS).find(|&k| w.set(k) && w.read().paper == w.aligned())?;
                n.fact("左移", format!("{gate} 格"));
                w.invert()
            }
        };
        if !ok || w.phase() != leg {
            return None;
        }
        for k in 1..=TURN {
            if !w.tick() {
                return None;
            }
            let at = f64::from(i as u32 * TURN + k);
            let flight = w.slots()[PAGE..]
                .iter()
                .map(|v| v.count_ones())
                .sum::<u32>();
            let count = w.recovered();
            n.h.u64(count as u64);
            n.h.u64(flight as u64);
            n.must(count + flight <= size);
            curves[0].push([at, count as f64]);
            curves[1].push([at, flight as f64]);
        }
        if i == 0 {
            middle = w.slots().to_vec();
            n.fact("入城次数", w.read().street.iter().sum::<u32>().to_string());
        }
        if i == 1 {
            n.must(!w.solved());
            n.fact("回错门", format!("{} / {size} 颗", w.recovered()));
        }
    }
    n.must(w.solved() && w.slots() == start);
    n.fact("原路回信", format!("{} / {size} 颗", w.recovered()));
    let [a, b] = curves;
    n.plot(
        "拍",
        "墨点数",
        false,
        vec![("同向归位", a, false), ("在城中", b, false)],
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
fn reassembling_the_six_directions_of_the_signature() {
    let r = trial();
    println!("windpost {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let p = r.plot.unwrap();
    assert_eq!(p.lines.len(), 2);
    assert!(p.lines.iter().all(|(_, q, _)| q.len() == 481));
    let h = &p.lines[0].1;
    assert_eq!(h[120], [120., h[360][1]]);
    assert_eq!(h[240], [240., 75.]);
    assert_eq!(h[480], [480., 1026.]);
}
