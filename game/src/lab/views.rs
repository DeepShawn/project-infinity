//! Views of the game in which the lab measures how fast pictures come: the same ones on every
//! device, reached in the way in which players reach what they were sent.

use crate::{app::explore, explore::{Explorer, Place, cradle, ground::Feet}, levels::{build, stage}, sandbox::{Eye, World, scenes::{Recipe, find}}};
use inf_core::save::{Kind, Save};

/// Name, the screen that opens, and what to put behind `#w=`.
pub fn views() -> [(&'static str, &'static str, String); 4] {
    let mut room = Save::new(Kind::Chamber);
    room.put(b"LEVL", &build(stage("fold").expect("a stage")));
    let clash = Recipe::new(find("clash").expect("a scene"), 1, 300);
    let w = World::new(clash, 1);
    let eye = Eye::new(&clash, w.now());
    [("宇宙网", "home", String::new()), ("折叠的房间", "chamber", room.to_code()), ("星系相撞", "sandbox", w.code(&eye, 100_000).0), ("行星的地面", "explore", explore::code(&meadow(3).address(), None))]
}
/// Someone who stands in the morning on the ground of a living world.
pub fn meadow(seed: u64) -> Explorer {
    let mut x = Explorer::new(seed, None);
    let home = cradle(x.here.seed, &x.here.rules);
    let dir = home.spot.expect("a place to stand");
    x.here = Place::new(seed, None, home);
    x.lg = 0.3;
    let mut f = Feet { dir, fwd: dir.any_perp(), pitch: 0.05, ground: 0.0 };
    f.turn(0.6);
    x.feet = Some(f);
    x.years = x.morning(dir);
    x
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_views_can_be_opened() {
        let v = views();
        let s = |i: usize| Save::from_code(&v[i].2, &[]).unwrap();
        assert!(s(1).get::<crate::level::Level>(b"LEVL").unwrap().unwrap().fault().is_none());
        assert!(World::from_save(&s(2), 1).is_some());
        let a = s(3).get::<crate::explore::path::Address>(b"ADDR").unwrap().unwrap();
        assert!(a.sane() && Explorer::at(&a).feet.is_some());
    }
}
