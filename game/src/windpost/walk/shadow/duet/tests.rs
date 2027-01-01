use super::*;
use crate::windpost::walk::tests::sample;

fn chase(map: &Map, bounces: usize) -> Chase {
    let path = &map.weave.maze.path;
    let mut trail = Trail::default();
    for _ in 0..bounces {
        assert!(trail.land(path[1]) && trail.land(path[0]));
    }
    for &cell in &path[1..] {
        assert!(trail.land(cell));
    }
    Chase::new(map, &trail).unwrap()
}

fn solve(game: &mut Chase) {
    while let Some(hint) = game.hint() {
        assert!(game.step(hint));
    }
    assert_eq!(game.caught(), 2);
}

#[test]
fn old_and_new_steps_are_independently_portable() {
    for i in 0..28 {
        let map = sample(i);
        for bounces in [0, 1, 5, 40] {
            let mut game = chase(&map, bounces);
            let puzzle = Duet::post(&map.picture, &game, false).unwrap();
            assert!(Duet::post(&map.picture, &game, true).is_none());
            let incoming = Duet::read(&Save::from_code(&puzzle.to_code(), &[]).unwrap()).unwrap();
            assert_eq!(incoming.map.picture, map.picture);
            assert_eq!(incoming.game.echo().feet(), game.echo().feet());
            assert_eq!(incoming.game.stars(), game.stars());
            assert!(!incoming.answered);
            assert_eq!(incoming.game.live(), &[0]);
            assert_eq!(incoming.game.echo().omitted(), 0);
            solve(&mut game);
            let reply = Duet::post(&map.picture, &game, true).unwrap();
            assert_eq!(
                Duet::post(&map.picture, &game, false).unwrap().encode(),
                puzzle.encode()
            );
            let data = reply.encode();
            let mut back = Duet::read(&Save::decode(&data, &[]).unwrap()).unwrap();
            assert!(back.answered);
            assert_eq!(back.game.echo().feet(), game.echo().feet());
            assert_eq!(back.game.live(), game.live());
            assert_eq!(back.game.beat(), 0);
            assert_eq!(back.game.caught(), 0);
            assert!(back.game.seek(game.beat()));
            assert_eq!(back.game.caught(), 2);
            assert_eq!(
                Duet::post(&back.map.picture, &back.game, true)
                    .unwrap()
                    .encode(),
                data
            );
            assert!(back.game.seek(1));
            assert!(Duet::post(&back.map.picture, &back.game, true).is_none());
            back.game.take_over();
            assert_eq!(back.game.live(), &game.live()[..2]);
            assert!(back.game.step(back.game.here()));
            assert!(back.game.live().len() < game.live().len());
            assert!(!back.game.read_answer(&[0, 0, 0]));
            assert_eq!(back.game.live(), &[0]);
            assert!(back.game.read_answer(&game.live()[1..]));
            assert_eq!(back.game.live(), game.live());
            assert!(back.game.seek(game.beat()));
            back.game.take_over();
            assert_eq!(back.game.live(), &[0]);
        }
    }
}

#[test]
fn trust_neither_the_ink_nor_the_two_walks() {
    let map = sample(1);
    let mut game = chase(&map, 1);
    solve(&mut game);
    assert!(Duet::post(&[3], &game, false).is_none());
    assert!(Duet::post(&[4; PAGE], &game, false).is_none());
    let good = Duet::post(&map.picture, &game, true).unwrap();
    let v = good.raw(KEY).unwrap();
    let reject = |data: &[u8]| {
        let mut save = Save::new(Kind::World);
        save.chunks.push((tag(KEY), data.to_vec()));
        assert!(Duet::read(&Save::decode(&save.encode(), &[]).unwrap()).is_none());
    };
    for n in 0..v.len() {
        reject(&v[..n]);
    }
    for i in 0..3 {
        for j in [0, 33, 255] {
            let mut bad = v.to_vec();
            bad[i] = j;
            reject(&bad);
        }
    }
    for i in START..v.len() {
        for tile in [32, 255] {
            let mut bad = v.to_vec();
            bad[i] = tile;
            reject(&bad);
        }
    }
    let mutate = |f: fn(&mut Vec<u8>)| {
        let mut bad = v.to_vec();
        f(&mut bad);
        reject(&bad);
    };
    mutate(|v| v[3..START].fill(0));
    mutate(|v| v[3..START].fill(0x55));
    mutate(|v| v[START] = 0);
    mutate(|v| v[START] = 15);
    mutate(|v| v[START] = 31);
    mutate(|v| {
        let last = START + v[1] as usize - 1;
        v[last] = 0;
    });
    mutate(|v| {
        v.pop();
        v[2] -= 1;
    });
    mutate(|v| {
        v.push(0);
        v[2] += 1;
    });
    mutate(|v| {
        let at = START + v[1] as usize;
        v[at..].fill(0);
    });
    let mut extra = good.clone();
    extra.chunks.push((tag(b"JUNK"), vec![]));
    assert!(Duet::read(&extra).is_none());
    let mut future = good.clone();
    future.version += 1;
    assert!(Duet::read(&future).is_none());
}
