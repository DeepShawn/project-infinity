//! The difference between "who walked through" and "what crossed" is
//! visible in the room. Read both at every physics tick and plot them.
use super::{Notes, Report};
use crate::{
    fix::Pair,
    foldway::{Crossings, LETTER, measure},
    parallax::VISITS,
};

fn run(n: &mut Notes) -> Option<()> {
    let (x, _) = VISITS[2].square()?;
    let h = crate::courier::survey::history(&x, vec![])?;
    let land = x.here.land.as_ref()?;
    let p = Pair::find(2, land.seed, land.radius, &h)?;
    let (l, r) = Crossings::at(&p, &h)?.bridge(&p, 1)?;
    let data = measure(l, &r)?;
    let mut first = 0;
    let mut last = 0;
    let mut crossings = 0;
    let mut samples = Vec::new();
    let mut hands = Vec::new();
    let mut kg = Vec::new();
    let mut mass = LETTER;
    let mut max_err = 0.0_f64;
    for (i, s) in data.iter().enumerate() {
        let changed = i > 0
            && (data[i - 1].seal != s.seal
                || data[i - 1].person != s.person
                || data[i - 1].latched != s.latched);
        if changed {
            n.h.u64(s.tick);
            n.h.u64((s.mass * 1e6).round() as u64);
            if data[i - 1].seal != s.seal {
                first = s.tick;
                if s.seal == 1 {
                    mass *= 125. / 64.;
                    kg.push(s.mass);
                }
                n.must(s.held && s.person != s.seal);
            }
            if data[i - 1].person != s.person {
                last = s.tick;
                crossings += 1;
                n.must(last > first && s.held && s.person == s.seal);
                if crossings == 1 {
                    n.fact("第一次过门", format!("印比人早到 {} 拍", last - first));
                }
            }
            if s.latched {
                n.must(!s.held && s.mass >= f64::from(r.limit) && s.seal == 1);
                n.fact("秤锁", format!("第 {} 拍 · 需要 {} 千克", s.tick, r.limit));
            }
        }
        if i % 8 == 0 || changed || s.done {
            if changed && i > 0 && (i - 1) % 8 != 0 {
                let b = data[i - 1];
                samples.push([(i - 1) as f64, b.mass]);
                hands.push([(i - 1) as f64, LETTER * b.scale * b.scale * b.scale]);
            }
            samples.push([i as f64, s.mass]);
            hands.push([i as f64, LETTER * s.scale * s.scale * s.scale]);
        }
        max_err = max_err.max((s.mass - mass).abs());
    }
    let end = data.last()?;
    n.must(
        crossings == 5
            && last > first
            && end.done
            && end.latched
            && kg.len() == 3
            && max_err < 1e-8,
    );
    if let [a, b, c] = kg[..] {
        n.fact("三次到达", format!("{a:.2}、{b:.2}、{c:.2} 千克"));
    }
    n.fact("签收", format!("{} · 第 {} 拍", r.names[1], end.tick));
    n.plot(
        "模拟拍",
        "千克",
        false,
        vec![
            ("实际方印", samples, false),
            ("若与人同时过门", hands, false),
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
fn actual_mass_changes_before_the_carrier_crosses() {
    let r = trial();
    println!("foldway {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let p = r.plot.unwrap();
    assert_eq!(p.lines.len(), 2);
    assert!(
        p.lines[0]
            .1
            .iter()
            .zip(&p.lines[1].1)
            .any(|(a, b)| a[0] == b[0] && a[1] - b[1] > 40.)
    );
}
