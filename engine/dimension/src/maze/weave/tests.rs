use super::*;

fn check(t: &[Tile; TILES]) {
    let w = Weave::new(t);
    let m = &w.maze;
    assert_eq!(w.shafts.map(bank), [0, 1]);
    assert!(distance(w.shafts[0], w.shafts[1]) >= 3);
    assert_eq!(m.w_steps, 2);
    assert!(m.path.len() >= 10);
    assert_eq!(
        m.open.iter().flatten().filter(|v| **v).count(),
        2 * TILES - 1
    );
    assert!(m.solve(m.start, m.goal, true).is_none());
    for i in 0..2 * TILES {
        let c = tile_cell(i);
        let path = m.solve(c, m.goal, false).unwrap();
        let crossings = path
            .windows(2)
            .filter(|pair| pair[0][2] != pair[1][2])
            .count();
        assert_eq!(usize::from(w.crossings_left(c)), crossings);
        assert_eq!(
            w.forward_shaft(c),
            path.get(1).is_some_and(|n| n[2] != c[2])
        );
        assert!(m.solve(m.start, c, false).is_some());
        for axis in 0..3 {
            let mut d = c;
            d[axis] += 1;
            if m.at(c)[axis] {
                assert!(m.passage(c, axis, 1));
                assert!(m.passage(d, axis, -1));
            }
        }
    }
    for i in w.shafts {
        let mut cut = m.clone();
        cut.open[i][2] = false;
        assert!(cut.solve(cut.start, cut.goal, false).is_none());
    }
}
#[test]
fn blank_saturated_and_single_pixel_inks() {
    let max = Tile {
        pigment: [u16::MAX; 2],
        overlap: u16::MAX,
        right: [u16::MAX; 2],
        down: [u16::MAX; 2],
    };
    check(&[max; TILES]);
    check(&[Tile::default(); TILES]);
    for i in 0..TILES {
        for j in 0..TILES {
            let mut t = [Tile::default(); TILES];
            t[i].pigment[0] = 1;
            t[j].pigment[1] = 1;
            t[j].overlap = u16::from(i == j);
            check(&t);
        }
    }
}
#[test]
fn either_author_controls_their_own_corridors() {
    let mut t = [Tile::default(); TILES];
    let a = Weave::new(&t);
    for c in 0..2 {
        let mut count = 0;
        for i in 0..TILES {
            for axis in 0..2 {
                t[i] = Tile::default();
                if axis == 0 {
                    t[i].right[c] = 1;
                } else {
                    t[i].down[c] = 1;
                }
                let b = Weave::new(&t);
                for j in 0..TILES {
                    let k = j + (1 - c) * TILES;
                    assert_eq!(a.maze.open[k], b.maze.open[k]);
                }
                let j = i + c * TILES;
                if a.maze.open[j][axis] != b.maze.open[j][axis] {
                    assert!(b.maze.open[j][axis]);
                    count += 1;
                }
                t[i] = Tile::default();
            }
        }
        assert_eq!(count, [6, 9][c]);
    }
}
#[test]
fn two_clear_intersections_control_the_shafts() {
    let mut count = 0;
    for a in 0..TILES {
        for b in 0..TILES {
            if bank(a) != 0
                || bank(b) != 1
                || distance(a, 0) < 2
                || distance(b, 15) < 2
                || distance(a, b) < 3
            {
                continue;
            }
            let mut t = [Tile::default(); TILES];
            t[a].overlap = 1;
            t[b].overlap = 2;
            assert_eq!(Weave::new(&t).shafts, [a, b]);
            check(&t);
            count += 1;
        }
    }
    assert!(count > 8);
}
