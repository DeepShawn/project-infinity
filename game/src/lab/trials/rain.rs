use super::{Notes, Report};
use crate::sling::{Aim, Burst, Histories};

fn measure(n: &mut Notes) -> Option<()> {
    let stars = Histories::build()?;
    for (room, x, y, total, want, win, title) in [
        (2, 25, 17, 81, [45, 45, 9], false, "窄带"),
        (2, 21, 34, 81, [81; 3], false, "半格"),
        (2, 21, 35, 81, [81; 3], true, "整格"),
        (1, 16, 4, 81, [70, 23, 23], true, "滞留"),
        (0, 0, 40, 25, [0; 3], false, "角落"),
    ] {
        let pair = stars.pair(room)?;
        let aim = Aim::new(x, y)?;
        let shot = pair.fire(aim);
        let mut b = Burst::new(pair, aim);
        for _ in 0..9 {
            b.advance(&stars, 9);
        }
        let last = b.duration();
        let [a, c, both] = b.counts(last);
        n.must(b.ready() && b.total() == total && b.counts(0.) == [0; 3]);
        n.must([a, c, both] == want && shot.solved == win);
        let centre = b.drops().iter().find(|d| d.offset == [0; 2])?;
        n.must(centre.mask_at(last) == shot.mask);
        n.h.u64(room as u64)
            .u64(aim.index() as u64)
            .u64(u64::from(shot.solved))
            .u64(total as u64);
        for d in b.drops() {
            // Only the paired gate decisions affect reproducibility.
            // No GPU values, durations or accumulated frame times.
            n.h.u64(u64::from(d.mask_at(last * 0.5)) * 4 + u64::from(d.mask_at(last)));
        }
        let verdict = if win { "可过关" } else { "未达标" };
        n.fact(
            title,
            format!(
                "第 {} 关 ({x}, {y}) · 甲 {a} · 乙 {c} · 双中 {both} / {total} · {verdict}",
                room + 1
            ),
        );
        if (room, x, y) == (2, 25, 17) {
            let curves = ["甲", "乙", "双中"]
                .into_iter()
                .enumerate()
                .map(|(i, label)| {
                    let values = (0..=180)
                        .map(|k| {
                            let tick = k as f64 * last / 180.;
                            [tick, b.counts(tick.min(last))[i] as f64]
                        })
                        .collect();
                    (label, values, false)
                })
                .collect();
            n.plot("窄带飞行步数", "累计抵达", false, curves);
        }
    }
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let recorded = measure(&mut n);
    n.must(recorded.is_some());
    n.done()
}

#[test]
fn fault_does_not_pair_independent_successes() {
    let r = trial();
    eprintln!("rain {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let lines = r.plot.unwrap().lines;
    for ((_, v, _), end) in lines.iter().zip([45., 45., 9.]) {
        assert!(v.windows(2).all(|pair| pair[0][1] <= pair[1][1]));
        assert_eq!(v.first().unwrap()[1], 0.);
        assert_eq!(v.last().unwrap()[1], end);
    }
}
