use super::*;
use crate::{chamber::Input, session::Session};
use inf_core::Codec;
pub(super) fn sample(k: usize) -> Map {
    let mut picture = vec![0u8; PAGE];
    match k {
        0 => picture.fill(3),
        1 => picture[0] = 3,
        2 => {
            picture[WIDTH - 1] = 1;
            picture[PAGE - WIDTH] = 2;
        }
        _ => {
            for (i, t) in picture.iter_mut().enumerate() {
                let x = i % WIDTH;
                let y = i / WIDTH;
                *t = u8::from((x + k * y) % 11 < 3) | (u8::from((k * x + 3 * y) % 17 < 4) << 1)
            }
        }
    }
    Map::new(picture.into_boxed_slice()).unwrap()
}
#[test]
fn words_and_boundaries_match_the_two_strokes() {
    assert!(Map::new(vec![0; PAGE - 1].into_boxed_slice()).is_none());
    for ink in [1, 2, 4, 255] {
        assert!(Map::new(vec![ink; PAGE].into_boxed_slice()).is_none());
    }
    let full = sample(0);
    assert_eq!(
        full.tiles[0],
        Tile {
            pigment: [132; 2],
            overlap: 132,
            right: [11; 2],
            down: [12; 2]
        }
    );
    assert_eq!(
        full.tiles[15],
        Tile {
            pigment: [132; 2],
            overlap: 132,
            right: [0; 2],
            down: [0; 2]
        }
    );
    let single = sample(1);
    assert_eq!(single.tiles[12].overlap, 1);
    assert!(single.next([0, 0, 2], Move::Across).is_none());
    assert!(single.hint([4, 0, 0]).is_none());
}
fn walk(map: &Map, w: &mut Walker, s: &mut Session, d: Move) {
    let start = w.at();
    let goal = map.next(start, d).unwrap();
    assert!(w.start(map, d));
    for _ in 0..240 {
        assert!(!w.start(map, d));
        let prev = s.me().unwrap().feet;
        let input = w.drive(map, s.me().unwrap());
        s.step(input);
        let a = s.me().unwrap();
        assert!((a.feet - prev).len() < 0.1);
        if w.measure(map, a, s.now().done) {
            assert_eq!(w.at(), goal);
            return;
        }
        assert_eq!(w.at(), start);
    }
    panic!(
        "lost {start:?} -> {goal:?} at {:?} velocity {:?} hidden {:?}",
        s.me().unwrap().feet,
        s.me().unwrap().vel,
        s.me().unwrap().frame.c[3]
    );
}
#[test]
fn two_turns_and_the_whole_joystick_trace_survive_replay() {
    let mut maximum = 0;
    for n in 0..12 {
        let m = sample(n);
        let l = m.level();
        assert_eq!(l.fault(), None);
        assert_eq!(Ok(&l), Level::from_bytes(&l.to_bytes()).as_ref());
        let mut w = Walker::default();
        let mut s = Session::new(l);
        let path = &m.weave.maze.path;
        assert!(!w.start(&m, Move::Across));
        for c in path.iter().skip(1) {
            let d = m.hint(w.at()).unwrap();
            walk(&m, &mut w, &mut s, d);
            assert_eq!(w.at(), *c);
        }
        assert_eq!(w.moves() as usize + 1, path.len());
        assert_eq!(w.crossed(), 2);
        assert!(s.now().done && !w.moving());
        assert!(s.tl.verify());
        maximum = maximum.max(s.now().tick);
    }
    println!("12 drawings, at most {maximum} physical frames");
}
#[test]
fn walking_back_from_a_shaft_or_a_dead_end_is_a_physical_move() {
    let m = sample(3);
    let mut s = Session::new(m.level());
    let mut w = Walker::default();
    let path = m.weave.maze.path.clone();
    for edge in path.windows(2) {
        let action = m.hint(w.at()).unwrap();
        walk(&m, &mut w, &mut s, action);
        if s.now().done {
            break;
        }
        for _ in 0..30 {
            s.step(Input {
                look: [417, 86],
                ..Input::default()
            });
        }
        let back = Move::ALL
            .into_iter()
            .find(|&d| m.next(w.at(), d) == Some(edge[0]))
            .unwrap();
        walk(&m, &mut w, &mut s, back);
        walk(&m, &mut w, &mut s, action);
        assert_eq!(w.at(), edge[1]);
    }
    assert!(w.crossed() >= 6);
    assert!(s.now().done);
}
#[test]
fn the_first_idle_frame_after_restart_is_already_on_the_brass_plate() {
    let map = sample(3);
    let mut s = Session::new(map.level());
    let start = s.me().unwrap().feet;
    // The browser can observe either side of the first tick on restart.
    // A distance check alone cannot detect a change of sign at zero.
    assert_eq!(start.z.to_bits(), 0.0_f64.to_bits());
    for tick in 1..=120 {
        s.step(Input::default());
        let a = s.me().unwrap();
        assert_eq!(a.feet.z.to_bits(), start.z.to_bits(), "idle Z at tick {tick}");
        assert!(
            a.ground && (a.feet - start).len() < 1e-12,
            "tick {tick}: {start:?} → {:?}",
            a.feet
        );
    }
    assert!(s.tl.verify());
}

#[test]
fn no_stride_can_announce_arrival_on_time_alone() {
    let m = sample(0);
    let mut w = Walker::default();
    let c = w.at();
    let d = m.hint(c).unwrap();
    let s = Session::new(m.level());
    assert!(w.start(&m, d));
    for _ in 0..242 {
        let _ = w.drive(&m, s.me().unwrap());
        assert!(!w.measure(&m, s.me().unwrap(), false));
    }
    assert_eq!(w.at(), c);
    assert!(w.blocked() && !w.moving());
}

/// Probe each face twice in the interior and once on the perimeter. Do
/// not consult Walker or the passage table when choosing the controls.
/// A "closed" command button alone cannot make this test pass.
#[test]
fn all_192_directed_faces_agree_with_body_collision() {
    use inf_dimension::maze::weave::tile_cell;
    let map = sample(7);
    let mut level = map.level();
    // Prevent the goal sensor from freezing motion during these probes.
    level.goal.pos = v4(0., 7., 0., 0.);
    let mut counts = [0usize; 3];
    for k in 0..TILES * 2 {
        let c = tile_cell(k);
        let start = map.centre(c);
        level.start.pos = start;
        for (axis, v) in [V4::X, -V4::Z, V4::W].into_iter().enumerate() {
            for dir in [-1, 1] {
                let mut s = Session::new(level.clone());
                if axis == 2 {
                    for _ in 0..20 {
                        s.step(Input {
                            turn: 322,
                            ..Input::default()
                        });
                    }
                    for _ in 0..3 {
                        s.step(Input::default());
                    }
                    assert!(s.me().unwrap().frame.c[0].w > 0.9999);
                }
                let mut cmd = Input::default();
                cmd.walk[usize::from(axis == 1)] = dir as i8 * 127;
                let mut peak = 0f64;
                for _ in 0..46 {
                    s.step(cmd.clone());
                    peak = peak.max((s.me().unwrap().feet - start).dot(v) * dir as f64);
                }
                let open = map.weave.maze.passage(c, axis, dir);
                counts[axis] += usize::from(open);
                // Even a solid wall admits almost a metre of travel.
                assert!(
                    if open {
                        peak > 2.1
                    } else {
                        (0.5..1.0).contains(&peak)
                    },
                    "face {c:?} axis {axis} direction {dir} open={open} body={peak}"
                );
            }
        }
    }
    assert_eq!(counts[0] + counts[1], 58);
    assert_eq!(counts[2], 4);
}
