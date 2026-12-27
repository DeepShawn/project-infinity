//! Queue dependency depth, not frame time. This uses the very same
//! chooser as the renderer. No mesh or picture is synthesized here.
use super::{Air, Climate, Land, Notes, Report, Rng, TileId, v3};
use crate::explore::ground::{IN_FLIGHT, frame, plan};
use std::collections::HashSet;

struct Pass {
    ready: usize,
    cache: HashSet<TileId>,
    draw: Vec<TileId>,
    levels: Vec<[f64; 2]>,
}

fn descent(n: &mut Notes, world: &Land, ahead: bool) -> Option<Pass> {
    let dir = v3(-0.41, 0.83, 0.421).norm();
    let eye = dir * (world.radius + 765. + 1.75);
    let look = frame(dir)[2];
    let mut cache = HashSet::new();
    let mut ready = None;
    let mut levels = Vec::new();
    for cycle in 0..160 {
        let has = |t| cache.contains(&t);
        let c = plan(world, eye, 765., look, 0.85, &has, ahead);
        if ahead {
            let old = plan(world, eye, 765., look, 0.85, &has, false);
            n.must(c.solid() == old.solid() && c.draw == old.draw);
        }
        if c.solid() && ready.is_none() {
            ready = Some(cycle);
        }
        let finest = c
            .draw
            .iter()
            .map(|t| t.level as usize + 1)
            .max()
            .unwrap_or(0);
        n.h.u64(finest as u64).u64(c.draw.len() as u64);
        levels.push([cycle as f64, finest as f64]);
        if c.want.is_empty() {
            return Some(Pass {
                ready: ready?,
                cache,
                draw: c.draw,
                levels,
            });
        }
        for (_, t) in c.want.into_iter().take(IN_FLIGHT) {
            if !cache.insert(t) {
                return None;
            }
        }
    }
    None
}

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let world = Land::new(
        3,
        "试".into(),
        Climate::Rock,
        5e6,
        250.,
        0.2,
        Air::new(Climate::Rock, 0., 250., &mut Rng::new(3)),
    );
    let [Some(a), Some(b)] = [false, true].map(|ahead| descent(&mut n, &world, ahead)) else {
        n.must(false).fact("未收敛", "存在重复请求或队列没有排空");
        return n.done();
    };
    n.h.u64(a.ready as u64)
        .u64(b.ready as u64)
        .u64(a.cache.len() as u64);
    n.must(
        a.cache == b.cache
            && a.draw == b.draw
            && b.ready < a.ready
            && b.levels.len() <= a.levels.len(),
    )
    .fact(
        "视点",
        "半径 5000 公里的岩石世界 · 海拔 765 米 · 离地 1.75 米",
    )
    .fact(
        "地表接管",
        format!("逐层 {} 轮 · 提前排队 {} 轮", a.ready, b.ready),
    )
    .fact(
        "排空队列",
        format!(
            "{} 轮与 {} 轮 · 每轮至多 {} 块",
            a.levels.len() - 1,
            b.levels.len() - 1,
            IN_FLIGHT
        ),
    )
    .fact(
        "最终覆盖",
        format!("请求 {} 块 · 选中 {} 块", b.cache.len(), b.draw.len()),
    )
    .fact(
        "读图",
        "每一轮能填满空出的请求位。此处计算的是依赖深度，设备上的一轮可能跨过多帧。",
    )
    .plot(
        "请求轮次",
        "已显示的最深层（无地形为 0）",
        false,
        vec![("逐层", a.levels, false), ("提前排队", b.levels, false)],
    );
    n.done()
}

#[test]
fn landing_requires_less_wait_with_the_same_budget() {
    let r = trial();
    eprintln!("horizon {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    assert_eq!(r.plot.unwrap().lines.len(), 2);
}
