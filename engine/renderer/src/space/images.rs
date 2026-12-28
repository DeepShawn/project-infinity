//! GPU comparison with the old painter's loop on the same device. The
//! two planet groups either side of the copy are deliberately compatible.
mod cache;

use super::*;
use crate::{Frame, Layer, Look, Renderer};
use inf_core::v3;
use std::sync::atomic::Ordering;

pub(super) fn body(i: usize, all_stars: bool) -> Ball {
    // The wide bodies overlap. Alternate their tint and tilt three rings
    // so an incorrect instance base or ordering changes actual pixels.
    let d = 18. - i as f64 * 0.45;
    let x = ((i * 5 % 6) as f64 - 2.5) * 0.135;
    let y = ((i / 6) as f64 - 1.5) * 0.14;
    let star = all_stars || !(4..19).contains(&i);
    Ball {
        pos: v3(x, y, -1.).norm() * d,
        radius: d * if star { 0.044 } else { 0.077 },
        kind: if star {
            Kind::Star
        } else if i.is_multiple_of(3) {
            Kind::Gas
        } else {
            Kind::Bare
        },
        spin: Quat::axis_angle(V3::X, 0.4 + (i % 5) as f64 * 0.19),
        ring: if !star && matches!(i, 5 | 13 | 17) {
            [1.16, 2.06, 0.62, 0.78]
        } else {
            [0.; 4]
        },
        temp: 3400. + i as f32 * 280.,
        tint: if i.is_multiple_of(2) {
            [0.39, 0.6, 0.88]
        } else {
            [0.98, 0.56, 0.18]
        },
        chart: 0,
        seed: i as f32 * 1.17,
        power: if star { 0.86 } else { 0. },
        air: [0.24, 0.38, 0.42],
        scale: 0.026,
        cloud: 0.,
        cloud_tint: [1.; 3],
    }
}

pub(crate) fn compare_batches(r: &mut Renderer) {
    let canvas = r.gpu.canvas();
    let out = canvas.create_view(&Default::default());
    let tan = [0.56, 0.42];
    let camera = Camera {
        eye: V3::ZERO,
        axes: [V3::X, V3::Y, V3::Z],
        tan,
        time: 2.,
    };
    let mut plain = None;
    let hole = Hole {
        pos: v3(0., 0., -12.8),
        horizon: 0.18,
        axis: v3(0.4, 0.8, 0.2).norm(),
        glow: 0.58,
    };
    for (case, old, new) in [("stars", 24, 1), ("rings", 27, 9), ("lens", 27, 10)] {
        // Give the renderer a nontrivial input order in all three cases.
        let balls: Vec<_> = (0..24)
            .map(|i| body((i * 7) % 24, case == "stars"))
            .collect();
        let view = SpaceView {
            cam: camera,
            near: 0.01,
            far: 60.,
            fade: 1.,
            balls: &balls,
            suns: [
                Some(Sun {
                    pos: v3(4., 9., 7.),
                    color: [1., 0.87, 0.64],
                    bright: 1.,
                }),
                None,
            ],
            hole: (case == "lens").then_some(hole),
            lines: &[],
            specks: &[],
            speck_size: 1.,
            sky: 0.,
            sky_turn: Quat::ID,
            stars: None,
            living: None,
            realm: 0.,
        };
        let frame = Frame {
            layers: &[Layer::Space(view)],
            mirror: false,
            look: Look {
                grain: 0.,
                tan: tan.map(|v| v as f32),
                ..Default::default()
            },
        };
        r.space.reference = true;
        r.space.draws.store(0, Ordering::Relaxed);
        r.render_to(&frame, &out);
        let reference = r.gpu.read(&canvas);
        let before = r.space.draws.swap(0, Ordering::Relaxed);
        assert_eq!(before, old);
        r.space.reference = false;
        r.render_to(&frame, &out);
        let actual = r.gpu.read(&canvas);
        let after = r.space.draws.swap(0, Ordering::Relaxed);
        assert_eq!(after, new);
        assert_eq!(reference.len(), actual.len());
        let colors = reference
            .chunks_exact(4)
            .collect::<std::collections::HashSet<_>>()
            .len();
        let mismatches = reference
            .chunks_exact(4)
            .zip(actual.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        println!(
            "space {case} draws {before} -> {after}, colors {colors}, mismatches {mismatches}"
        );
        assert!(colors > 80);
        assert_eq!(mismatches, 0);
        if case == "lens" {
            cache::compare(r, &frame, &canvas, &out, &actual);
        }
        match case {
            "rings" => plain = Some(reference),
            "lens" => assert!(
                plain.as_ref().unwrap().as_slice() != reference.as_slice(),
                "no lens"
            ),
            _ => {}
        }
    }
}

/// A grain centered behind the hole is not pasted into the shadow.
/// Moving the same grain between the eye and the hole must reveal it.
pub(crate) fn compare_grains(r: &mut Renderer) {
    let canvas = r.gpu.canvas();
    let out = canvas.create_view(&Default::default());
    let tan = [0.56, 0.42];
    let hole = Hole {
        pos: v3(0., 0., -10.),
        horizon: 0.58,
        axis: V3::Y,
        glow: 0.,
    };
    let mut shot = |specks: &[Speck], lens: bool| {
        let v = SpaceView {
            cam: Camera {
                eye: V3::ZERO,
                axes: [V3::X, V3::Y, V3::Z],
                tan,
                time: 0.,
            },
            near: 0.01,
            far: 1000.,
            fade: 1.,
            balls: &[],
            suns: [None, None],
            hole: lens.then_some(hole),
            lines: &[],
            specks,
            speck_size: 9.,
            sky: 0.,
            sky_turn: Quat::ID,
            stars: None,
            living: None,
            realm: 0.,
        };
        r.render_to(
            &Frame {
                layers: &[Layer::Space(v)],
                mirror: false,
                look: Look {
                    grain: 0.,
                    tan: tan.map(|v| v as f32),
                    ..Default::default()
                },
            },
            &out,
        );
        r.gpu.read(&canvas)
    };
    let point = |d: f32| Speck {
        pos: [0., 0., -d],
        tint: [254, 220, 126, 255],
    };
    let back = [point(18.)];
    let front = [point(5.)];
    let both = [point(5.), point(18.)];
    let empty = shot(&[], true);
    let peak = |pixels: &[u8]| {
        let w = canvas.width() as usize;
        let h = canvas.height() as usize;
        let mut high = 0;
        for y in h / 2 - 2..h / 2 + 2 {
            for x in w / 2 - 2..w / 2 + 2 {
                let i = (y * w + x) * 4;
                high = high.max(pixels[i..i + 3].iter().map(|v| *v as u32).sum::<u32>());
            }
        }
        high
    };
    let readings = [
        peak(&empty),
        peak(&shot(&back, false)),
        peak(&shot(&back, true)),
        peak(&shot(&front, true)),
        peak(&shot(&both, true)),
        peak(&shot(&[point(10.)], true)),
    ];
    println!("dust center, empty/unlensed/back/front/both/inside {readings:?}");
    let [dark, clear, b, f, together, inside] = readings;
    assert!(clear > dark + 150 && f > dark + 150 && together > dark + 150);
    assert!(b + 150 < clear && inside <= dark + 4);
}
