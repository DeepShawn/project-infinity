//! Views of the game in which the lab measures how fast pictures come: the same ones on every
//! device, reached in the way in which players reach what they were sent.

use crate::{app::explore, levels::{build, stage}, sandbox::{Eye, World, scenes::{Recipe, find}}};
use inf_core::save::{Kind, Save};

/// Name, the screen that opens, and what to put behind `#w=`.
pub fn views() -> [(&'static str, &'static str, String); 6] {
    let mut room = Save::new(Kind::Chamber);
    room.put(b"LEVL", &build(stage("fold").expect("a stage")));
    let clash = Recipe::new(find("clash").expect("a scene"), 1, 300);
    let w = World::new(clash, 1);
    let eye = Eye::new(&clash, w.now());
    let feast = Recipe::new(find("feast").expect("a scene"), 5, 600);
    let hole = World::new(feast, 1);
    let from = Eye::new(&feast, hole.now());
    [("宇宙网", "home", String::new()), ("折叠的房间", "chamber", room.to_code()), ("星系相撞", "sandbox", w.code(&eye, 100_000).0), ("行星的地面", "explore", explore::code(&meadow(3).address(), None)), ("两生街", "explore", square()), ("黑洞之宴", "sandbox", hole.code(&from, 100_000).0)]
}

/// A measured view has to be recognisable on screen. A planet is not a
/// substitute for the street that has not yet arrived from a worker.
pub fn ready(name: &str) -> Option<&'static str> {
    match name { "两生街" => Some("city-record"), "黑洞之宴" => Some("photon-clock"), _ => None }
}

pub use crate::courier::meadow;
pub fn square() -> String {
    let (x, era) = crate::courier::square();
    explore::code(&x.address(),Some(&era))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::explore::Explorer;
    #[test] fn the_views_can_be_opened() {
        let v = views();
        let s = |i: usize| Save::from_code(&v[i].2, &[]).unwrap();
        assert!(s(1).get::<crate::level::Level>(b"LEVL").unwrap().unwrap().fault().is_none());
        assert!(World::from_save(&s(2), 1).is_some());
        let a = s(3).get::<crate::explore::path::Address>(b"ADDR").unwrap().unwrap();
        assert!(a.sane() && Explorer::at(&a).feet.is_some());
        let a = s(4).get::<crate::explore::path::Address>(b"ADDR").unwrap().unwrap();
        let e = s(4).get::<crate::explore::folk::Era>(b"FOLK").unwrap().unwrap();
        let (hole, eye) = World::from_save(&s(5),1).unwrap();
        assert!(crate::sandbox::view::lens(hole.now(), eye.eye(hole.now())).is_some());
        assert_eq!(ready(v[5].0),Some("photon-clock"));
        assert!(a.sane() && e.sane());
        assert_eq!(e.world, Explorer::at(&a).here.land.unwrap().seed);
    }
}
