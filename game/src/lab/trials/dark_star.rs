//! Test identifiability on the same sampled integer plates as the player.
//! Include a negative control along Y and a positive control along W.
use super::{Notes, Report};
use crate::dark_star::{Balance, Instrument, Log, Stage, Verdict};

fn experiment(n: &mut Notes) -> Option<()> {
    let mut b = Balance::open(Log::new(0));
    let mut steps = [0; 3];
    let mut curves = vec![];
    for stage in Stage::ALL {
        b.visit(stage);
        let k = stage as usize;
        while b.verdict() == Verdict::Track && steps[k] < 24 {
            let (test, next) = b.hint()?;
            n.must(next < b.miss());
            n.h.u64(b.miss().into()).u64(test as u64);
            if !b.step(test) {
                return None;
            }
            n.must(next == b.miss());
            steps[k] += 1;
        }
        n.must(b.model().passive.energy == 0 && b.miss() == 0);
        if stage != Stage::Plane {
            n.must(b.verdict() == Verdict::Ambiguous);
            n.must(b.try_guess(b.guess().mirror()));
            n.must(b.verdict() == Verdict::Ambiguous);
            n.must(b.try_guess(b.guess().mirror()));
        }
        match stage {
            Stage::Plane => {
                let q = b.guess();
                n.fact(
                    "定位",
                    format!(
                        "试探 {} 步，得到 X = {} 格，Z = {} 格。六张底片的 36 个坐标全都重合",
                        steps[k], q.x, q.z
                    ),
                );
            }
            Stage::Spectrum => {
                n.must(b.expose(Instrument::Spectrograph));
                let d = b.strongest();
                n.must(
                    b.verdict() == Verdict::OtherSide
                        && d.axis == 2
                        && d.seen == 34
                        && d.predicted == -34,
                );
                n.fact(
                    "测深",
                    format!(
                        "两面照片重合，光谱红移却为 {:+} 和 {:+} 格",
                        d.seen, d.predicted
                    ),
                );
                n.h.u64(d.predicted.abs_diff(d.seen).into());
                n.must(b.try_guess(b.guess().mirror()));
            }
            Stage::Fourth => {
                let mut gaps = [0; 3];
                for (i, gap) in gaps.iter_mut().enumerate() {
                    n.must(b.expose(Instrument::PushY(i as u8)));
                    n.must(b.model().separation.energy == 0 && b.verdict() == Verdict::Ambiguous);
                    n.must(b.expose(Instrument::PushW(i as u8)));
                    let mut curve = vec![];
                    for e in 0..6 {
                        let d = b.detail(e)?;
                        let delta = d.predicted.abs_diff(d.mirror);
                        n.h.u64(delta.into());
                        *gap = (*gap).max(delta);
                        curve.push([(e + 1) as f64 * 10., f64::from(delta)]);
                    }
                    n.must(*gap == b.model().separation.pixels);
                    curves.push((["一号星", "二号星", "三号星"][i], curve, false));
                    if i < 2 {
                        n.must(b.verdict() == Verdict::Ambiguous && b.universe(0).is_none());
                    }
                }
                n.must(gaps == [1, 1, 43] && b.verdict() == Verdict::OtherSide);
                n.fact(
                    "第四维",
                    format!(
                        "沿 Y 施力仍相同。沿 W 分别推三颗星，两面最大差值为 {}、{}、{} 像素",
                        gaps[0], gaps[1], gaps[2]
                    ),
                );
                n.must(b.try_guess(b.guess().mirror()));
                let world = b.universe(0)?;
                n.must(world.many.lines.len() == 2 && world.many.lines[1].born == 17);
                n.must(world.many.lines.iter().all(|line| line.time.tick == 61));
                n.fact("分支", "第 16 天末分出两条历史，两边各推演到第 60 天");
            }
        }
        n.must(b.verdict() == Verdict::Resolved);
    }
    n.must(steps == [4, 6, 6]);
    let bytes = b.log().write();
    n.must(Log::read(&bytes)?.count() == 3);
    n.h.bytes(&bytes);
    n.plot("观测日", "镜像最大差值 / 像素", false, curves);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = experiment(&mut n).is_some();
    n.must(ok);
    n.done()
}
#[test]
fn a_perpendicular_push_breaks_the_ambiguity() {
    let r = trial();
    println!("dark-star {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok)
}
