//! Writes down the history of some worlds: `annals [first seed] [how many] [events]`.
use inf_life::{folk::{AGES, Gifts, History, KNOWN, Kind, STEP, STEPS, places}};
use inf_universe::{planet::{Air, Climate, Land}};
use std::time::Instant;
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).filter_map(|v| v.parse().ok()).collect();
    let (from, many, told) = (a.first().copied().unwrap_or(1), a.get(1).copied().unwrap_or(8), a.get(2).copied().unwrap_or(0) as usize);
    println!("seed places  ms   first: 农耕  文字  铁器  印刷  蒸汽    电  计算机 飞天 宇宙机 | nations largest | most people | fate");
    for s in from..from + many {
        let mut r = inf_core::Rng::new(s);
        let l = Land::new(s * 7919, format!("世界{s}"), Climate::Garden, r.range(4.6e6, 7.6e6), r.range(284.0, 294.0), r.range(0.45, 0.72), Air::new(Climate::Garden, 1.0, 288.0, &mut r));
        let t = Instant::now();
        let home = inf_life::grove::meadow(&l, l.spot(3));
        let p = places(&l, Some(home));
        let n = p.len();
        let t1 = t.elapsed();
        let g = Gifts { herds: r.range(0.0, 1.0), danger: r.range(0.0, 1.0), moons: r.below(3) as u8, escape: r.range(8.0, 15.0), air: r.range(0.5, 1.6) };
        let h = History::of(&l, p, &g, &[]);
        let t2 = t.elapsed();
        let when = |c: usize| h.first[c].map_or("   -".into(), |f| format!("{:5}", f.0 as f64 * STEP));
        let most = h.all.iter().cloned().fold(0.0f32, f32::max);
        let at = h.first[23].map_or(STEPS - 1, |f| f.0 as usize) as f64 * STEP;
        let mut size = std::collections::HashMap::new();
        for i in 0..n { let r = h.ruler(i, at); if r != 0 { *size.entry(r).or_insert(0) += 1 } }
        println!("{s:4} {n:5} {:4.0}+{:<4.0} {} {} {} {} {} {} {} {} {} | {:4} {:3} at last {:3}/{:3} | {:8.1} 万 | {:?}  now {} last {:.0}", t1.as_secs_f64() * 1e3, (t2 - t1).as_secs_f64() * 1e3, when(0), when(3), when(7), when(14), when(18), when(19), when(24), when(25), when(26), h.nations.len() - 1, h.nations.iter().map(|v| v.most).max().unwrap_or(0), size.values().max().unwrap_or(&0), size.len(), most / 10.0, h.fate, AGES[h.era((STEPS - 1) as f64 * STEP)], h.all[STEPS - 1] / 10.0);
        for e in h.events.iter().filter(|e| e.kind == Kind::Fire) { let t = e.step as usize; let low = h.all[t..(t + 60).min(STEPS)].iter().cloned().fold(f32::MAX, f32::min); if told > 0 { println!("     fire in {}: {:.0} -> {:.0} -> {:.0}", t * 10, h.all[t - 1] / 10.0, low / 10.0, h.all[(t + 100).min(STEPS - 1)] / 10.0) } }
        { let t = Instant::now(); let a = inf_life::folk::Atlas::of(&l, &h.places, 1024); let t1 = t.elapsed(); let mut o = vec![]; a.paint(&h, 9000.0, &mut o); if s == from { println!("     atlas {:.0} ms, paint {:.1} ms, {} KB on the wire", t1.as_secs_f64() * 1e3, (t.elapsed() - t1).as_secs_f64() * 1e3, inf_core::Codec::to_bytes(&h).len() / 1024) } }
        if let Some(every) = h.events.len().checked_div(told) {
            let line: String = (0..60).map(|i| { let v = h.all[i * STEPS / 60]; ['　', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][((v.max(0.1) / 0.1).ln() / (most / 0.1).ln() * 8.0).clamp(0.0, 8.0) as usize] }).collect();
            println!("     {line}");
            let every = every.max(1);
            for (i, e) in h.events.iter().enumerate() { if every == 1 || i % every == 0 || matches!(e.kind, Kind::Fire | Kind::Leave | Kind::End | Kind::Seen | Kind::Voice) || e.kind == Kind::Invent && KNOWN[e.a as usize].name != "制陶" { println!("     {:6.0} 年  {}", e.step as f64 * STEP, h.tell(e)) } }
            println!("     {} events", h.events.len());
        }
    }
}
