//! Drop both the GPU resources and the references retained by bind
//! groups. Then regenerate the same planet from a cold cache.
use super::*;
use crate::{Frame, Layer, Look, Renderer};
use inf_core::v3;
use inf_universe::{galaxy::Galaxy, rules::Rules};

fn allocated(g: &Gpu) -> Option<[u64; 3]> {
    g.device.poll(PollType::wait_indefinitely()).unwrap();
    g.device.generate_allocator_report().map(|report| {
        ["sky", "sky depth", "charts"].map(|name| {
            report
                .allocations
                .iter()
                .filter(|a| a.name == name)
                .map(|a| a.size)
                .sum()
        })
    })
}

pub(crate) fn compare(r: &mut Renderer) {
    let galaxy = Galaxy::new(1237, &Rules::home());
    let stars = |r: &mut Renderer| {
        r.deep.add_galaxy(&r.gpu, galaxy.seed, &galaxy, 512);
    };
    let paint = |r: &mut Renderer, size| {
        r.space.paint_sky(
            &r.gpu,
            &mut r.shared,
            &mut r.deep,
            71,
            galaxy.seed,
            v3(0.74, 0.02, 0.3),
            0.,
            1.,
            size,
            1,
        )
    };
    let chart = |r: &mut Renderer| {
        let map: Vec<_> = (0..CHART * CHART / 2)
            .map(|i| [64 + (i % 192) as u8, 96 + (i / CHART % 140) as u8, 200, 244])
            .collect();
        r.space.add_chart(&r.gpu, &mut r.shared, 1, &map);
    };
    let epoch = r.space.atlas_epoch();
    // A low-memory notification halfway through one face of the cube.
    stars(r);
    chart(r);
    assert!(!paint(r, 256));
    assert_eq!(r.space.atlas_size(), (256, CHARTS));
    let before = allocated(&r.gpu);
    if let Some(counts) = before {
        assert!(counts.iter().all(|bytes| *bytes > 0));
    }
    r.trim();
    assert_eq!(r.space.atlas_size(), (0, 0));
    let after = allocated(&r.gpu);
    assert_eq!(before.is_some(), after.is_some());
    if let Some(a) = after {
        assert_eq!(a, [0; 3]);
    }
    r.trim();
    assert_eq!(r.space.atlas_epoch(), epoch.wrapping_add(1));
    let restore = |r: &mut Renderer| {
        stars(r);
        chart(r);
        for i in 0..6 {
            assert_eq!(paint(r, 32), i == 5);
        }
    };
    let canvas = r.gpu.canvas();
    let out = canvas.create_view(&Default::default());
    let mut ball = super::images::body(3, false);
    ball.kind = Kind::Ground;
    ball.pos = v3(0., 0., -5.);
    ball.radius = 1.15;
    ball.chart = 1;
    ball.power = 0.;
    ball.air = [0.; 3];
    let tan = [0.56, 0.42];
    let view = SpaceView {
        cam: Camera {
            eye: V3::ZERO,
            axes: [V3::X, V3::Y, V3::Z],
            tan,
            time: 1.,
        },
        near: 0.01,
        far: 80.,
        fade: 1.,
        balls: &[ball],
        suns: [
            Some(Sun {
                pos: v3(2., 3., 4.),
                color: [1., 0.9, 0.8],
                bright: 1.,
            }),
            None,
        ],
        hole: None,
        lines: &[],
        specks: &[],
        speck_size: 1.,
        sky: 1.,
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
    let capture = |r: &mut Renderer| {
        r.render_to(&frame, &out);
        r.gpu.read(&canvas)
    };
    restore(r);
    let reference = capture(r);
    r.trim();
    assert_eq!(r.space.atlas_size(), (0, 0));
    let blank = capture(r);
    let changed = reference
        .chunks_exact(4)
        .zip(blank.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count();
    assert!(changed > 5000);
    restore(r);
    let restored = capture(r);
    assert_eq!(r.space.atlas_size(), (32, CHARTS));
    assert_eq!(r.space.atlas_epoch(), epoch.wrapping_add(2));
    assert_eq!(reference.len(), restored.len());
    let n = reference
        .chunks_exact(4)
        .zip(restored.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count();
    println!("atlas {before:?} -> {after:?}, absent {changed}, regenerated differences {n}");
    assert_eq!(n, 0);
    r.trim();
}
