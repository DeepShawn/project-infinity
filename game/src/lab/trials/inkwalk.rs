//! Build the standard twice-signed postcard. Measure the synchronised
//! walk on the actual physics timeline, once forward and once in replay.
use super::{Notes, Report};
use crate::{
    fix::Pair,
    foldway::Crossings,
    levels::CELL,
    parallax::VISITS,
    session::Session,
    windpost::{
        Street, TURN, Wind,
        walk::{Map, Walker},
    },
};
use inf_physics::ink::MARKS;

pub(super) fn sample() -> Option<Map> {
    let (world, history, _) = VISITS[0].reconstruct()?;
    let p = world.here.land.as_ref()?;
    let pair = Pair::find(0, p.seed, p.radius, &history)?;
    let streets = Street::pair(&pair, &Crossings::at(&pair, &history)?);
    let mut w = Wind::new(streets);
    w.send().then_some(())?;
    for _ in 0..TURN {
        w.tick().then_some(())?;
    }
    (0..MARKS).find(|&k| w.set(k) && w.aligned() == w.read().paper)?;
    w.invert().then_some(())?;
    for _ in 0..TURN {
        w.tick().then_some(())?;
    }
    w.reply().then_some(())?;
    w.signature();
    Map::from_letter(&w.postcard()?)
}

fn run(n: &mut Notes) -> Option<()> {
    let map = sample()?;
    let m = &map.weave.maze;
    n.must(m.solve(m.start, m.goal, true).is_none());
    for [x, z, w] in &m.open {
        n.h.u64(u64::from(*x) + u64::from(*z) * 2 + u64::from(*w) * 4);
    }
    let mut s = Session::new(map.level());
    let mut player = Walker::default();
    let mut layer = vec![[0., 0.]];
    let mut turn = vec![[0., 0.]];
    let mut longest = 0.0_f64;
    for &c in &m.path[1..] {
        player.start(&map, map.hint(player.at())?).then_some(())?;
        for _ in 0..240 {
            let was = s.me()?.feet;
            let input = player.drive(&map, s.me()?);
            s.step(input);
            let now = s.me()?;
            longest = longest.max((now.feet - was).len());
            let t = s.now().tick;
            let arrived = player.measure(&map, now, s.now().done);
            if t % 5 == 0 || arrived {
                layer.push([t as f64 / 60., now.feet.w / CELL]);
                turn.push([t as f64 / 60., 1. - now.frame.c[3].w.abs()]);
            }
            if arrived {
                break;
            }
        }
        if player.at() != c {
            return None;
        }
        n.h.u64((c[0] + c[1] * 4 + c[2] * 16) as u64);
    }
    let replay = s.tl.verify();
    n.must(s.now().done && player.crossed() == 2 && longest < 0.1 && replay);
    n.fact("通路", format!("{} 步", player.moves()))
        .fact("换层", format!("{} 次", player.crossed()))
        .fact("物理步", s.now().tick.to_string())
        .fact("最远一步", format!("{:.2} 厘米", longest * 100.))
        .fact("操作回放", if replay { "一致" } else { "不同" });
    n.plot(
        "秒",
        "所在层与转角",
        false,
        vec![("青笔层", layer, false), ("切面转动", turn, false)],
    );
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let valid = run(&mut n).is_some();
    n.must(valid);
    n.done()
}

#[test]
fn two_pens_create_a_corridor_across_w() {
    let r = trial();
    println!("inkwalk {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let m = sample().unwrap();
    assert_eq!(m.weave.shafts, [9, 7]);
    assert_eq!(m.weave.maze.path.len(), 11);
}
