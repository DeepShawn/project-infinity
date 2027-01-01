//! Every sample is from a parcel opened on the receiving side.
//! Count a direction as restored only when its owner is also correct.
use super::{Notes, Report};
use crate::{
    fix::Pair,
    foldway::Crossings,
    parallax::VISITS,
    windpost::{Street, TURN, Wind, airmail::Postcard},
};
use inf_core::save::Save;
use inf_physics::ink::{MARKS, PAGE};

fn reverse(w: &mut Wind) -> Option<()> {
    (0..MARKS).find(|&k| w.set(k) && w.read().paper == w.aligned())?;
    w.invert().then_some(())
}

fn run(n: &mut Notes) -> Option<()> {
    let (x, h, _) = VISITS[0].reconstruct()?;
    let land = x.here.land.as_ref()?;
    let pair = Pair::find(0, land.seed, land.radius, &h)?;
    let towns = Crossings::at(&pair, &h)?;
    let streets = || Street::pair(&pair, &towns);
    let send = |w: &Wind| -> Option<Wind> {
        let code = w.postcard()?.save().to_code();
        Postcard::read(&Save::from_code(&code, &[]).ok()?)?.unfold(streets())
    };
    let mut original = send(&Wind::new(streets()))?;
    for _ in 0..TURN {
        original.tick().then_some(())?;
    }
    reverse(&mut original)?;
    for _ in 0..TURN {
        original.tick().then_some(())?;
    }
    original.reply().then_some(())?;
    original.stroke([10, 9], [36, 35]).then_some(())?;
    original.stroke([36, 9], [10, 35]).then_some(())?;
    let mut w = send(&original)?;
    let drawing = original.slots();
    let second = original.dye()?;
    let size = w.mass();
    let ink = w.blue();
    n.must(ink > 0 && ink < size && w.side() == 1 && w.street().name == original.street().name);
    n.fact("金笔", format!("{} 颗", size - ink))
        .fact("青笔", format!("{ink} 颗"));
    let mut gold = Vec::new();
    let mut blue = Vec::new();
    let mut peak = 0;
    for t in 0..=2 * TURN {
        if t == TURN + 1 {
            reverse(&mut w)?;
        }
        if t > 0 {
            w.tick().then_some(())?;
        }
        let dye = w.dye()?;
        let cells = w.slots();
        let (mut a, mut b, mut mixed) = (0, 0, 0u32);
        for (j, (&word, &label)) in cells.iter().zip(dye).enumerate() {
            if label & !word != 0 {
                return None;
            }
            mixed += u32::from(label != 0 && label != word);
            if j < PAGE {
                a += (word & !label & drawing[j] & !second[j]).count_ones();
                b += (label & second[j]).count_ones();
            }
        }
        n.must(a + b == w.recovered() && a <= size - ink && b <= ink);
        peak = peak.max(mixed);
        for m in [a, b, mixed] {
            n.h.u64(m as u64);
        }
        gold.push([t as f64, a as f64]);
        blue.push([t as f64, b as f64]);
    }
    n.must(w.solved() && w.postcard() == original.postcard() && peak > 0);
    n.fact("同格最多", format!("{peak} 格"));
    n.fact("各归其主", format!("{} / {size} 颗", w.recovered()));
    n.plot(
        "拍",
        "同色同向归位",
        false,
        vec![("金笔", gold, false), ("青笔", blue, false)],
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
fn the_two_inks_trace_symmetric_paths() {
    let r = trial();
    println!("airmail {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let p = r.plot.unwrap();
    assert_eq!(p.lines.len(), 2);
    for (_, q, _) in p.lines {
        assert_eq!(q.len(), 2 * TURN as usize + 1);
        assert!(q.iter().zip(q.iter().rev()).all(|(l, r)| l[1] == r[1]));
        assert!(q[0][1] > q[TURN as usize][1]);
    }
}
