//! Only the projected detector coordinates are available to the solver.
use super::{Notes, Report};
use crate::meridian::{
    Reading, Sighting, Survey,
    sky::{LAST, STARS, au},
};

fn experiment(n: &mut Notes) -> Option<()> {
    let mut sky = Survey::new(7);
    let mut chart = vec![];
    for (step, caption, expected) in [(0, "船上", 7), (1, "加上海岸", 2), (2, "再加上听筒", 1)]
    {
        match step {
            1 => sky.add(Reading::read(0, &[1, 12, 255, 255])?),
            2 => sky.add(Reading::read(4, &[1, 5, 0, 0, 0])?),
            _ => {}
        }
        let mask = sky.common();
        n.must(mask.count_ones() == expected);
        n.h.u64(mask as u64);
        n.h.u64((mask >> 64) as u64);
        let mut line = Vec::new();
        let mut depths = Vec::new();
        for k in 0..=LAST {
            let hits = sky.matches(k);
            n.h.u64(hits as u64);
            line.push([f64::from(k), hits as f64]);
            if hits == sky.count() + 1 {
                depths.push(format!("{:.2}", au(k)));
                n.must(sky.sight(k).is_some() == (step == 2));
            } else {
                n.must(sky.sight(k).is_none());
            }
        }
        n.fact(
            caption,
            format!(
                "{} 处可能，距离为 {} 天文单位",
                depths.len(),
                depths.join("、")
            ),
        );
        chart.push((caption, line, true));
    }
    let mut sight = sky.sight(48)?;
    let encoded = sight.write();
    n.must(Sighting::read(&encoded)? == sight);
    n.fact(
        "交会",
        format!(
            "实测 {} 个发光点。两份观测凭据和一次调焦共 {} 字节",
            STARS,
            encoded.len()
        ),
    );
    let camera = sight.camera()?;
    let mut last = 1.;
    for mask in [1, 0x21, 0x421, 0x8421] {
        let scan = camera.stack(mask)?;
        n.must(scan.uncertainty <= last);
        last = scan.uncertainty;
        for width in scan.widest().span() {
            n.h.u64(u64::from(width));
        }
        for bits in scan.masks {
            n.h.u64(bits as u64);
            n.h.u64((bits >> 64) as u64);
        }
    }
    let blurry = camera.stack(15)?;
    n.must(!blurry.ready() && blurry.uncertainty > 0.18);
    let scan = camera.stack(0x8421)?;
    n.must(scan.ready() && scan.widest().span() == [2, 2]);
    let focus = scan.shared().trailing_zeros() as u8;
    n.must(focus == 54);
    n.must(sight.record(crate::meridian::dither::Proof {
        taps: 0x8421,
        focus,
    }));
    n.must(Sighting::read(&sight.write())? == sight);
    n.fact(
        "四次补拍",
        format!(
            "同排与对角线拍摄，误差上限分别为 {:.3} 和 {:.3} 像素。邻星距 {:.2} 天文单位",
            blurry.uncertainty,
            last,
            au(focus)
        ),
    );
    n.plot("视差刻度", "同时命中的镜头数", false, chart);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let ok = experiment(&mut n).is_some();
    n.must(ok);
    n.done()
}
#[test]
fn the_front_lights_can_be_excluded() {
    let r = trial();
    println!("meridian {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
}
