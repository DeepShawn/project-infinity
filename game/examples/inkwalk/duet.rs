//! Export the exact bytes exchanged by the two players. At each takeover
//! try every possible destination, including the unchanged tile and walls.
use inf_core::save::Save;
use inf_game::windpost::walk::{
    Map,
    shadow::{Chase, Trail, duet::Duet},
};

pub(super) fn report(map: &Map, prefix: &str) {
    let path = &map.weave.maze.path;
    for turns in [0, 1, 41] {
        let mut trail = Trail::default();
        for _ in 0..turns {
            assert!(trail.land(path[1]) && trail.land(path[0]));
        }
        for &cell in &path[1..] {
            assert!(trail.land(cell));
        }
        let mut first = Chase::new(map, &trail).unwrap();
        assert!(first.step(0));
        let puzzle = Duet::post(&map.picture, &first, false).unwrap();
        let received = Duet::read(&Save::from_code(&puzzle.to_code(), &[]).unwrap()).unwrap();
        assert!(!received.answered && received.game.live() == [0]);
        let mut answer = received.game;
        while let Some(hint) = answer.hint() {
            assert!(answer.step(hint));
        }
        assert_eq!(
            Duet::post(&received.map.picture, &answer, false)
                .unwrap()
                .encode(),
            puzzle.encode()
        );
        let reply = Duet::post(&received.map.picture, &answer, true).unwrap();
        let read = Duet::read(&Save::decode(&reply.encode(), &[]).unwrap()).unwrap();
        assert!(read.answered && read.game.live() == answer.live());
        let mut fork = read.game;
        let steps = &answer.live()[1..];
        let mut masks = Vec::new();
        for t in 0..steps.len() {
            let (mut legal, mut possible) = (0u32, 0u32);
            for target in 0..32 {
                assert!(fork.read_answer(steps) && fork.seek(t));
                fork.take_over();
                assert_eq!(fork.live(), &answer.live()[..=t]);
                if fork.step(target) {
                    legal |= 1 << target;
                    if fork.possible() {
                        possible |= 1 << target;
                    }
                }
            }
            masks.push([legal, possible]);
        }
        assert!(fork.read_answer(steps) && fork.seek(steps.len()));
        fork.take_over();
        assert_eq!(fork.live(), [0]);
        println!(
            "{prefix} {turns} {} {} {masks:?}",
            puzzle.to_code(),
            reply.to_code()
        );
    }
}
