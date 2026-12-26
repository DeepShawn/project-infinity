use super::*;
use crate::deep::Camera;
use inf_core::Rng;
use inf_universe::planet::{Air, Climate, Land, TileId, Vert};

fn cam(axes: [V3; 3], tan: [f64; 2]) -> Cam {
    Camera {
        eye: V3::ZERO,
        axes,
        tan,
        time: 0.,
    }
    .gpu((360, 720), 1., 0.05, 1e9)
}

fn offset(v: V3) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, 1.]
}

fn patch(points: &[[f32; 3]]) -> Bounds {
    Bounds::new(&Tile {
        id: TileId::root(4),
        center: V3::Z * 6.4e6,
        verts: points
            .iter()
            .map(|&pos| Vert {
                pos,
                ..Vert::default()
            })
            .collect(),
        reach: 0.,
        span: (0., 0.),
    })
}

// Independent brute force oracle. Use the exact f32 operations in
// land.wgsl:vs and common.wgsl:project. A bit marks an outside plane.
fn outside(v: &Vert, c: &Cam, o: [f32; 4]) -> u8 {
    let [x, y, z] = v.pos;
    let q = [x + o[0], y + o[1], z + o[2]];
    let dot = |p: [f32; 4]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let (x, y, w) = (
        dot(c.right) / c.right[3],
        dot(c.top) / c.top[3],
        -dot(c.back),
    );
    u8::from(x > w)
        | (u8::from(x < -w) << 1)
        | (u8::from(y > w) << 2)
        | (u8::from(y < -w) << 3)
        | (u8::from(w < 0.) << 4)
}

#[test]
fn borders_and_the_plane_through_the_eye_are_inclusive() {
    let f = Frustum::new(&cam([V3::X, V3::Y, V3::Z], [0.5, 1.]));
    let b = patch(&[[-1., -1., -1.], [1., 1., 1.]]);
    for sign in [-1., 1.] {
        let point = |x, y, z| f.misses(&b, offset(v3(sign * x, sign * y, z)));
        assert!(!point(2., 0., -1.));
        assert!(!point(0., 3., -1.));
        assert!(point(2.01, 0., -1.));
        assert!(point(0., 3.01, -1.));
    }
    assert!(!f.misses(&b, offset(V3::ZERO)));
    assert!(!f.misses(&b, offset(V3::Z)));
    assert!(f.misses(&b, offset(V3::Z * 1.01)));
    assert!(!f.misses(&b, offset(-V3::Z * 1e12)));
}

#[test]
fn spanning_triangle_and_edge_skirt_survive() {
    let c = cam([V3::X, V3::Y, V3::Z], [0.25, 1.]);
    let f = Frustum::new(&c);
    let o = offset(-V3::Z);
    let tri = [[-3., -3., 0.], [3., -3., 0.], [0., 3., 0.]];
    assert!(tri.iter().all(|&pos| outside(
        &Vert {
            pos,
            ..Vert::default()
        },
        &c,
        o
    ) != 0));
    assert!(!f.misses(&patch(&tri), o));
    let edge = [[0.5, -0.1, 0.], [0.5, 0.1, 0.], [0.5, -0.1, -2.]];
    assert!(f.misses(&patch(&edge[..2]), o));
    assert!(!f.misses(&patch(&edge), o));
}

#[test]
fn all_rejections_have_a_separating_plane_in_float32() {
    let mut rng = Rng::new(307);
    let climate = Climate::Garden;
    let world = Land::new(
        101,
        "谷".into(),
        climate,
        6.4e6,
        288.,
        0.56,
        Air::new(climate, 1., 288., &mut rng),
    );
    let (mut removed, mut passed) = (0, 0);
    for face in 0..6 {
        for level in [0, 7, 15, 22] {
            let n = 1 << level;
            let id = TileId {
                face,
                level,
                x: n / 4,
                y: n - 1,
            };
            let t = world.tile(id);
            let b = Bounds::new(&t);
            for j in 0..64 {
                let z = rng.unit3();
                let x = z.any_perp();
                let c = cam(
                    [x, z.cross(x), z],
                    [rng.range(0.04, 2.), rng.range(0.04, 2.)],
                );
                let eye = match j % 4 {
                    0 => t.center + z * t.reach,
                    1 => t.center + rng.unit3() * world.radius,
                    2 => t.center + rng.unit3() * t.reach * rng.range(0.1, 6.),
                    _ => {
                        let v = t.verts[j].pos;
                        t.center + v3(v[0] as f64, v[1] as f64, v[2] as f64) + rng.unit3() * 0.001
                    }
                };
                let o = offset(t.center - eye);
                if Frustum::new(&c).misses(&b, o) {
                    removed += 1;
                    let common = t
                        .verts
                        .iter()
                        .fold(31u8, |bits, v| bits & outside(v, &c, o));
                    assert_ne!(
                        common, 0,
                        "removed a potentially visible tile {id:?}, view {j}"
                    );
                } else {
                    passed += 1;
                }
            }
        }
    }
    assert!(
        removed > 280 && passed > 600,
        "removed {removed}, passed {passed}"
    );
}

#[test]
fn water_behind_the_edge_can_rise_into_view() {
    let camera = cam([V3::X, V3::Y, V3::Z], [0.5, 0.5]);
    let b = patch(&[[-1., -1., -1.], [1., 1., 1.]]);
    let offset = offset(v3(0., -20., -20.));
    assert!(Frustum::new(&camera).misses(&b, offset));
    assert!(Frustum::new(&camera).displaced(3.).misses(&b, offset));
    assert!(!Frustum::new(&camera).displaced(12.).misses(&b, offset));
}
