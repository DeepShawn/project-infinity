//! Check ownership against the actual triangle topology, not the order in
//! which we expect quads to have been emitted.
use super::*;
use crate::deep::{Cam, Camera};
use inf_core::{Rng, v3};
use inf_universe::planet::{Air, Climate, Land, TileId};

fn uv(id: u16) -> (usize, usize) {
    let i = usize::from(id);
    match i / N {
        r if r < N => (i % N, r),
        r if r == N => (i % N, 0),
        r if r == N + 1 => (i % N, GRID),
        r if r == N + 2 => (0, i % N),
        r if r == N + 3 => (GRID, i % N),
        _ => panic!("bad vertex {i}"),
    }
}
fn quadrant(tri: &[u16]) -> u8 {
    let pts = tri.iter().copied().map(uv);
    // A skirt on a tile boundary has one coordinate constant at 0 or 32.
    let qx = pts.clone().all(|(x, _)| x >= K);
    let qy = pts.clone().all(|(_, y)| y >= K);
    assert!(pts.clone().all(|(x, _)| if qx { x >= K } else { x <= K }));
    assert!(pts.clone().all(|(_, y)| if qy { y >= K } else { y <= K }));
    (qy as u8) * 2 + qx as u8
}
#[test]
fn stitched_index_ranges_preserve_order_and_winding() {
    let table = indices();
    let all = planet::indices();
    assert_eq!(table.len(), 55_296);
    assert_eq!(range(0), 0..0);
    let mut previous = 0;
    for m in 0..=FULL {
        let r = range(m);
        assert_eq!(r.start, previous);
        assert_eq!(r.start % 2, 0);
        assert_eq!(r.len(), m.count_ones() as usize * 1728);
        previous = r.end;
        let expected = all
            .chunks_exact(3)
            .filter(|t| m & (1 << quadrant(t)) != 0)
            .flatten()
            .copied()
            .collect::<Vec<_>>();
        assert_eq!(&table[r.start as usize..r.end as usize], expected);
    }
    assert_eq!(previous as usize, table.len());
}

fn garden(rng: &mut Rng) -> Land {
    let climate = Climate::Garden;
    Land::new(
        119,
        "角".into(),
        climate,
        6.4e6,
        288.,
        0.57,
        Air::new(climate, 1., 288., rng),
    )
}

fn quarter_vertices() -> [Vec<usize>; 4] {
    let all = planet::indices();
    std::array::from_fn(|j| {
        let mut list = all
            .chunks_exact(3)
            .filter(|t| quadrant(t) as usize == j)
            .flatten()
            .map(|&i| i as usize)
            .collect::<Vec<_>>();
        list.sort_unstable();
        list.dedup();
        assert_eq!(list.len(), (K + 1) * (K + 1) + 2 * (K + 1));
        list
    })
}

fn project(cam: &Cam, p: [f32; 3]) -> [f32; 3] {
    let dot = |v: [f32; 4]| (0..3).map(|k| v[k] * p[k]).sum::<f32>();
    [
        dot(cam.right) / cam.right[3],
        dot(cam.top) / cam.top[3],
        -dot(cam.back),
    ]
}

fn check_rejections(
    tile: &Tile,
    ids: &[Vec<usize>; 4],
    mask: u8,
    cam: &Cam,
    off: [f32; 4],
    delta: [f32; 3],
) {
    let id = tile.id;
    for (j, list) in ids.iter().enumerate() {
        if mask & (1 << j) != 0 {
            continue;
        }
        let mut planes = 31u8;
        for &i in list {
            let p = tile.verts[i].pos;
            // Stress both extremes, including land that tides never move.
            let q = std::array::from_fn(|k| {
                (p[k] + off[k]) + if i % 2 == 0 { delta[k] } else { -delta[k] }
            });
            let [sx, sy, w] = project(cam, q);
            let clip = [sx > w, sx < -w, sy > w, sy < -w, w < 0.];
            for (bit, outside) in clip.into_iter().enumerate() {
                if !outside {
                    planes &= !(1 << bit);
                }
            }
        }
        assert_ne!(planes, 0, "{id:?} {j} mask {mask}");
    }
}

#[test]
fn omitted_quarters_have_a_common_outside_plane() {
    let mut rng = Rng::new(818141);
    let world = garden(&mut rng);
    let mut masks = [0usize; 16];
    let ids = quarter_vertices();
    for face in 0..6 {
        for level in [0, 7, 15, 22] {
            let limit = 1 << level;
            let id = TileId {
                face,
                level,
                x: limit / 2,
                y: limit - 1,
            };
            let tile = world.tile(id);
            let quads = Quarters::new(&tile);
            let full = Bounds::new(&tile);
            for j in 0..128 {
                let z = rng.unit3();
                let x = z.any_perp();
                let axes = [x, z.cross(x), z];
                let tan = [rng.range(0.02, 2.5), rng.range(0.02, 2.5)];
                let eye = match j % 4 {
                    0 => tile.center + z * tile.reach,
                    1 => tile.center + rng.unit3() * world.radius,
                    2 => tile.center + rng.unit3() * tile.reach * rng.range(0.001, 4.),
                    _ => {
                        let [a, b, c] = tile.verts[j].pos.map(f64::from);
                        tile.center + v3(a, b, c) + rng.unit3() * 0.001
                    }
                };
                let (w, h) = if j & 4 == 0 { (360, 720) } else { (1880, 640) };
                let cam = Camera {
                    eye,
                    axes,
                    tan,
                    time: 0.,
                }
                .gpu((w, h), 1., 0.05, 1e9);
                let [x, y, z] = (tile.center - eye).f32();
                let off = [x, y, z, 1.];
                let amplitude = if j % 3 == 0 { rng.range(0., 17.) } else { 0. };
                let f = Frustum::new(&cam).displaced(amplitude);
                let mask = if f.misses(&full, off) {
                    0
                } else {
                    quads.mask(&f, off)
                };
                masks[mask as usize] += 1;
                let delta = (rng.unit3() * amplitude).f32();
                check_rejections(&tile, &ids, mask, &cam, off, delta);
            }
        }
    }
    println!("quarter masks {masks:?}");
    assert_eq!(masks.iter().sum::<usize>(), 3072);
    assert!(masks[0] > 240 && masks[15] > 240 && masks[1..15].iter().sum::<usize>() > 240);
    // The two thin diagonal cases get dedicated views below.
    for (mask, n) in masks.iter().enumerate() {
        assert!(
            matches!(mask, 6 | 9) || *n > 0,
            "missing frustum mask {mask}"
        );
    }
}

/// Real border tiles where only diagonally opposite quarters pass the
/// conservative frustum test. Discovered by varying direction and distance
/// on the top row of a cube face. The frame can still contain terrain.
pub(in crate::land) fn diagonal_cases() -> (Land, [(Tile, Camera, u8); 2]) {
    let world = garden(&mut Rng::new(818141));
    let samples = [
        (0, v3(15., 7., -1.), v3(8., -3., -4.), 0.35, 6),
        (127, v3(-13., 19., -30.), v3(-10., 1., -1.), 1.4, 9),
    ]
    .map(|(x, km, direction, slope, expected)| {
        let tile = world.tile(TileId {
            face: 0,
            level: 7,
            x,
            y: 127,
        });
        let back = direction.norm();
        let right = back.any_perp();
        let cam = Camera {
            eye: tile.center + km * 1000.,
            axes: [right, back.cross(right), back],
            tan: [slope, 0.7],
            time: 0.,
        };
        (tile, cam, expected)
    });
    (world, samples)
}

#[test]
fn diagonal_views_keep_visible_vertices_and_exclude_both_other_quarters() {
    let ids = quarter_vertices();
    let (_, samples) = diagonal_cases();
    for (tile, view, expected) in samples {
        let size = if view.tan[0] < view.tan[1] {
            (360, 720)
        } else {
            (720, 360)
        };
        let cam = view.gpu(size, 1., 0.05, 1e9);
        let [x, y, z] = (tile.center - view.eye).f32();
        let off = [x, y, z, 1.];
        let count = tile.verts[..N * N]
            .iter()
            .filter(|v| {
                let p = std::array::from_fn(|k| v.pos[k] + off[k]);
                let [sx, sy, w] = project(&cam, p);
                sx.abs() < w && sy.abs() < w
            })
            .count();
        assert!(count > 0, "no grid vertex in view");
        let quarters = Quarters::new(&tile);
        let bounds = Bounds::new(&tile);
        for (amplitude, delta) in [(0., [0.; 3]), (17., [12., 0., -12.])] {
            let f = Frustum::new(&cam).displaced(amplitude);
            assert!(!f.misses(&bounds, off));
            let mask = quarters.mask(&f, off);
            assert_eq!(mask, expected);
            check_rejections(&tile, &ids, mask, &cam, off, delta);
        }
        println!("diagonal mask {expected}, grid samples {count}");
    }
}
