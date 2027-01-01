//! Feed the independent verifier the two original nib masks, the meetings
//! and the result of asking for one hint per turn. No graph or distances.
use inf_game::windpost::walk::{
    Map,
    shadow::{Chase, Trail},
};

pub(super) fn report(map: &Map, prefix: &str) {
    let path = &map.weave.maze.path;
    for bounces in [0, 1, 4, 41] {
        let mut trail = Trail::default();
        for _ in 0..bounces {
            assert!(trail.land(path[1]) && trail.land(path[0]));
        }
        for &c in &path[1..] {
            assert!(trail.land(c));
        }
        let mut c = Chase::new(map, &trail).unwrap();
        while c.can_step() {
            assert!(c.step(c.here()))
        }
        assert!(!c.possible());
        c.rescue();
        let limit = c.beat();
        c.reset();
        while let Some(tile) = c.hint() {
            assert!(c.step(tile))
        }
        assert_eq!(c.caught(), 2);
        let stars = c.stars().map(|m| [m.beat, m.tile as usize]);
        println!(
            "{prefix} {bounces} [{},{limit},{:?},{stars:?},{:?}]",
            trail.omitted(),
            trail.feet(),
            c.live()
        );
    }
}
