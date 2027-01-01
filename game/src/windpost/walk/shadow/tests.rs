use super::super::tests::sample;
use super::*;

fn record(map: &Map, bounces: usize) -> Trail {
    let path = &map.weave.maze.path;
    let mut t = Trail::default();
    for _ in 0..bounces {
        assert!(t.land(path[1]) && t.land(path[0]));
    }
    for &c in &path[1..] {
        assert!(t.land(c))
    }
    assert_eq!(
        t.feet().len() + t.omitted() as usize,
        path.len() + 2 * bounces
    );
    assert!(t.feet().len() <= LIMIT + 1);
    t
}

fn check_finish(c: &mut Chase) {
    let mut changes = 0;
    while let Some(next) = c.next() {
        assert!(c.can_step() && c.possible());
        let step = c.hint().unwrap();
        changes += u8::from(step / 16 != c.here() / 16);
        assert!(c.step(step));
        if c.beat() == next.beat {
            assert_eq!(c.here(), next.tile);
            assert_eq!(c.shadow() ^ c.here(), 16);
        }
    }
    assert!(changes >= 1);
    assert_eq!(c.caught(), 2);
    assert_eq!(c.beat(), c.stars()[1].beat);
    assert!(c.possible() && !c.can_step() && c.hint().is_none());
    assert!(!c.step(c.here()));
}

#[test]
fn both_contacts_survive_wandering_and_very_long_trails() {
    for n in 0..100 {
        let map = sample(n);
        for bounces in [0, 1, 8, 57, 320] {
            let t = record(&map, bounces);
            let mut game = Chase::new(&map, &t).unwrap();
            let [a, b] = game.stars();
            assert!(a.tile < 16 && a.tile % 4 < 2 && b.tile >= 16 && b.tile % 4 >= 2);
            assert!(a.beat >= 2 && b.beat >= a.beat + 3);
            assert!(game.echo().feet() == t.feet());
            assert_eq!(game.beat(), 0);
            check_finish(&mut game);
            for i in 0..32 {
                for j in 0..32 {
                    let map_path = map
                        .weave
                        .maze
                        .solve(tile_cell(i), tile_cell(j), false)
                        .unwrap();
                    assert_eq!(game.streets.distance[i][j] as usize, map_path.len() - 1);
                }
            }
        }
    }
}

#[test]
fn undo_preserves_the_old_future_until_the_player_branches() {
    let map = sample(8);
    let mut game = Chase::new(&map, &record(&map, 2)).unwrap();
    let old = game.echo().feet().to_vec();
    let stars = game.stars();
    check_finish(&mut game);
    let solved = game.live().to_vec();
    assert!(game.seek(stars[0].beat));
    assert_eq!(game.caught(), 1);
    assert!(game.seek(0));
    assert_eq!(game.caught(), 0);
    assert!(!game.seek(usize::MAX));
    assert!(!game.step(255));
    assert!(!game.step(16));
    assert_eq!(game.live(), solved);
    assert!(game.step(solved[1]));
    assert_eq!(game.live(), solved);
    assert!(game.seek(0) && game.step(0));
    assert_eq!(game.live(), [0, 0]);
    assert!(!game.seek(2));
    while game.can_step() {
        assert!(game.step(0))
    }
    assert!(!game.possible() && game.hint().is_none());
    assert!(game.beat() == stars[0].beat && game.caught() == 0);
    game.rescue();
    assert!(game.possible() && game.beat() < stars[0].beat);
    let recovered = game.beat();
    assert!(game.seek(recovered + 1) && !game.possible());
    game.rescue();
    check_finish(&mut game);
    assert_eq!(game.echo().feet(), old);
    assert_eq!(game.stars(), stars);
    game.reset();
    assert_eq!(game.live(), [0]);
    assert!(!game.seek(1));
    check_finish(&mut game);
}

#[test]
fn meeting_does_not_trigger_early_or_on_the_same_sheet() {
    let map = sample(1);
    let mut game = Chase::new(&map, &record(&map, 1)).unwrap();
    while game.here() != game.stars()[0].tile {
        assert!(game.step(game.hint().unwrap()));
        assert_eq!(game.caught(), 0);
    }
    assert!(game.beat() < game.stars()[0].beat);
    game.reset();
    while game.can_step() {
        assert!(game.step(game.echo().feet()[game.beat() + 1]));
        assert_eq!(game.shadow(), game.here());
        assert_eq!(game.caught(), 0);
    }
    assert!(!game.possible());
}

#[test]
fn bad_paths_do_not_arm_a_puzzle() {
    let map = sample(2);
    let mut t = Trail::default();
    for cell in [[-1, 0, 0], [0, 4, 0], [0, 0, 2]] {
        assert!(!t.land(cell))
    }
    assert_eq!(t.feet(), [0]);
    assert!(Chase::new(&map, &t).is_none());
    let good = record(&map, 0);
    for bad in [
        vec![],
        vec![0, 15],
        vec![0, 1, 0, 0, 15],
        vec![0, 32, 15],
        vec![0, 255, 15],
        vec![0; 65],
    ] {
        t.feet = bad;
        assert!(Chase::new(&map, &t).is_none())
    }
    for i in 0..good.feet.len() {
        t = good.clone();
        t.feet[i] = if i > 0 { t.feet[i - 1] } else { t.feet[1] };
        assert!(Chase::new(&map, &t).is_none())
    }
    let mut back = good.clone();
    back.feet
        .extend(good.feet[good.feet.len() - 2..].iter().copied());
    assert!(Chase::new(&map, &back).is_none());
}
