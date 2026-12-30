//! Play the first distress call and compare origins without reading the recipe.
use super::{Notes, Report};
use crate::{
    fix::{Call, Dial, Outcome, Pair, SPAN, TAPS},
    parallax::VISITS,
};

fn run(n: &mut Notes) -> Option<()> {
    let (x, _) = VISITS[0].square()?;
    let h = crate::courier::survey::history(&x, vec![])?;
    let land = x.here.land.as_ref()?;
    let pair = Pair::find(0, land.seed, land.radius, &h)?;
    let c = Call::story(0)?;
    let wave = pair.record(Call::read(&c.save()?)?)?;
    let other = pair.record(Call {
        from: 1 - c.from,
        ..c
    })?;
    let mut dial = Dial::new(wave);
    let mut max = 0_f64;
    for (i, event) in wave.roots.iter().enumerate() {
        let ms = event.time * wave.ms;
        n.must((event.at - pair.directions[i]).len() < 1e-8);
        max = max.max(wave.worst(event.time));
        n.fact(
            ["早发", "晚发"][i],
            format!("{}，{ms:.3} 毫秒", pair.names[i]),
        );
        n.h.u64((ms * 1e6).round() as u64);
        dial.tune(event.time);
        n.must(dial.mark() == [Outcome::Noted(0), Outcome::Both][i]);
    }
    for (a, b) in wave.four.iter().zip(other.four) {
        max = max.max((a.time - b.time).abs() * wave.ms);
        n.h.u64((a.time * wave.ms * 1e6).round() as u64);
    }
    n.must(max < 1e-8 && dial.pick(1) == Outcome::Ambiguous);
    for i in 0..TAPS {
        let a = wave.mask(i);
        let b = other.mask(i);
        n.must(if i == 2 {
            a == 3 && b == 3
        } else {
            a == 2 && b == 1
        });
        n.h.u64(a as u64 | (u64::from(b) << 8));
    }
    dial.select(0);
    n.must(dial.pick(0) == Outcome::Miss && dial.pick(1) == Outcome::Found(1));
    for (i, name) in [(2, "听站三"), (0, "听站一")] {
        let [a, b] = wave.predictions(i)?.map(|q| q as f64 / 10.);
        let t = wave.posts[i].tick;
        n.h.u64(t as u64);
        n.fact(
            name,
            format!("预报 {a:.1} 和 {b:.1}，实录 {:.1} 毫秒", t as f64 / 10.),
        );
    }
    let mut times: Vec<f64> = (0..=120).map(|i| i as f64 * SPAN / 120.).collect();
    times.extend(wave.roots.map(|r| r.time));
    times.sort_by(f64::total_cmp);
    n.plot(
        "试选发射时刻 · 毫秒",
        "预报减实录 · 毫秒",
        false,
        ["一号钟", "二号钟", "三号钟", "四号钟"]
            .iter()
            .enumerate()
            .map(|(i, &name)| {
                (
                    name,
                    times
                        .iter()
                        .map(|&t| [t * wave.ms, wave.offsets(t)[i]])
                        .collect(),
                    false,
                )
            })
            .collect(),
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
fn both_zeros_are_visible_in_each_plot() {
    let report = trial();
    println!("fix {:016x} {:?}", report.hash, report.facts);
    assert!(report.ok);
    let lines = report.plot.unwrap().lines;
    assert_eq!(lines.len(), 4);
    for (_, points, _) in lines {
        assert_eq!(points.len(), 123);
        assert_eq!(points.iter().filter(|p| p[1].abs() < 1e-8).count(), 2);
    }
}
