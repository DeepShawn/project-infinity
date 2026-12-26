//! Measure a single impact across all filter positions. Within an energy
//! band the civilization model receives the same input, so calculate it once.
use super::{Bot, Codec, Notes, Report, V4, brief};
use crate::{
    courier::{self, Letter, Receipt, survey},
    draft::CELL,
};

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    if measure(&mut n).is_none() {
        n.must(false).fact("未能测量", "碰撞、城史或城印的条件不成立");
    }
    n.done()
}

fn measure(n: &mut Notes) -> Option<()> {
    let (tick, spark) = survey::collision()?;
    n.h.u64(tick).f64(spark.joules).bytes(&spark.bodies.to_bytes());
    n.fact("行星相撞", format!("第 {tick} 拍 · {} 焦耳", brief(spark.joules)));
    let (x, _) = courier::square();
    let before = survey::history(&x, vec![])?;
    let mut doses: [Option<Receipt>; 3] = [None, None, None];
    let mut keep = vec![];
    let mut lost = vec![];
    let mut mail = Letter::collect(spark);
    for layers in 0..=spark.filters() {
        let sign = spark.sign(layers);
        let band = doses.get_mut(usize::from(sign.kind.checked_sub(5)?))?;
        if band.is_none() {
            let changed = survey::history(&x, vec![sign])?;
            mail.adjust(layers);
            n.must(mail.observe(&before, &changed));
            *band = mail.result.take();
        }
        let r = band.as_ref()?;
        n.h.u64(layers.into()).u64(r.after.into()).u64(r.ruins.into());
        keep.push([layers.into(), r.after.into()]);
        lost.push([layers.into(), r.ruins.into()]);
    }
    for (dose, label, ok) in [(&doses[2], "强冲击", false), (&doses[1], "星雨", true), (&doses[0], "微尘", false)] {
        let r = dose.as_ref()?;
        n.must(r.accepted() == ok);
        n.fact(label, format!("住屋 {} → {} · 旧址 {} → {}", r.before, r.after, r.old, r.ruins));
    }
    n.plot("滤膜层数", "栋", false, vec![("住屋", keep, false), ("旧址", lost, false)]);
    let board = &doses.iter().flatten().find(|r| r.accepted())?.board;
    n.h.bytes(&board.to_bytes());
    let mut b = Bot::new(board.level().ok()?);
    b.limit = 280;
    let blocked = b.finish().is_err() && !b.s.now().done && b.me().feet.z > 0.0 && b.me().feet.w.abs() < 1e-6;
    n.must(blocked).fact("沿主街直走", if blocked { "在 W₀ 受阻" } else { "没有遇到街垒" });
    b.walk(0., CELL).ok()?;
    b.turn(V4::X).ok()?;
    b.walk4(0., CELL, CELL).ok()?;
    b.walk4(0., -CELL, CELL).ok()?;
    b.turn(V4::W).ok()?;
    b.finish().ok()?;
    n.h.u64(b.log.len() as u64).f64s(&b.me().feet.arr());
    n.must(b.s.now().done).fact("换一页历史", format!("W+ 送达 · 共 {} 拍", b.log.len()));
    Some(())
}
