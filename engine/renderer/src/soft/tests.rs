use super::*;
use crate::{
    Display, Frame, Layer, Look,
    chamber::{BoxItem, Eye, GateItem, Mood, Room, mat},
    deep::Camera,
    space::{Hole, SpaceView},
};
use inf_core::{M4, Quat, V4, v3, v4};
use inf_spacetime::Gate;

#[test]
fn measure_actual_solar_silhouettes() {
    let mut display = screen();
    crate::land::suncheck::compare(display.extent(), |frame| {
        assert!(display.render(frame));
        display.pixels().unwrap().to_vec()
    });
}

fn screen() -> Display {
    let mut r = Display::paper(
        121,
        121,
        include_bytes!("../../../../assets/fonts/opening.otf"),
        Quality::LOW,
    )
    .unwrap();
    r.ui().begin(121., 121., 1.);
    assert!(r.hardware().is_none());
    r
}
fn rgb(r: &Display, x: usize, y: usize) -> [u8; 3] {
    let (w, _) = r.extent();
    let i = 4 * (y * w as usize + x);
    r.pixels().unwrap()[i..i + 3].try_into().unwrap()
}
fn slab(space: u16, pos: V4, tint: [f32; 4]) -> BoxItem {
    BoxItem {
        space,
        center: pos,
        half: v4(0.66, 0.54, 0.2, 0.25),
        rot: M4::ID,
        mat: mat::LIGHT,
        seed: 0,
        tint,
    }
}
fn chamber(r: &mut Display, boxes: &[BoxItem], gates: &[GateItem], eye: V4, rev: u64) {
    let room = Room {
        moods: &[
            Mood {
                fog: 0.,
                ..Mood::night()
            },
            Mood {
                fog: 0.,
                ..Mood::night()
            },
            Mood {
                fog: 0.,
                ..Mood::night()
            },
        ],
        up: &[V4::Y; 3],
        fixed: boxes,
        moving: &[],
        cells: &[],
        gates,
        lamps: &[],
        beams: &[],
        motes: &[],
        figures: &[],
        rev,
        eye: Eye {
            pos: eye,
            axes: M4::ID,
            space: 0,
            tan: [1.; 2],
            near: 0.01,
        },
        time: 0.,
        hint: 0.,
    };
    let layers = [Layer::Room(room, false)];
    assert!(r.render(&Frame {
        layers: &layers,
        look: Look {
            vignette: 0.,
            ..Look::default()
        },
        mirror: false
    }));
}

#[test]
fn screen_inside_a_screen_is_the_previous_live_image() {
    let mut d = screen();
    let red = slab(0, -V4::Z * 2., [1., 0., 0., 1.]);
    let tv = BoxItem {
        mat: mat::SCREEN,
        ..red
    };
    let room = Room {
        moods: &[Mood {
            fog: 0.,
            ..Mood::night()
        }],
        up: &[V4::Y],
        fixed: &[red],
        moving: &[],
        cells: &[],
        gates: &[],
        lamps: &[],
        beams: &[],
        motes: &[],
        figures: &[],
        rev: 0,
        eye: Eye {
            space: 0,
            pos: V4::ZERO,
            axes: M4::ID,
            tan: [1.; 2],
            near: 0.01,
        },
        time: 0.,
        hint: 0.,
    };
    d.render(&Frame {
        layers: &[Layer::Room(room, false)],
        look: Look {
            vignette: 0.,
            ..Look::default()
        },
        mirror: true,
    });
    assert_eq!(rgb(&d, 60, 60), [255, 0, 0]);
    chamber(&mut d, &[tv], &[], V4::ZERO, 1);
    assert_eq!(rgb(&d, 60, 60), [255, 0, 0]);
    chamber(&mut d, &[tv], &[], V4::ZERO, 1);
    assert_eq!(rgb(&d, 60, 60), [0; 3]);
}
#[test]
fn two_real_gate_transforms_depth_and_fourth_coordinate() {
    let mut a = Gate::upright(0, -V4::Z * 2., V4::Z, v3(1., 1., 2.));
    let mut b = Gate::upright(1, V4::X * 12., -V4::Z, v3(2., 2., 4.));
    let mut c = Gate::upright(1, V4::X * 12. - V4::Z * 2., V4::Z, v3(1.5, 1.5, 4.));
    let mut d = Gate::upright(2, -V4::X * 8., -V4::Z, v3(0.75, 0.75, 2.));
    a.link = Some(1);
    b.link = Some(0);
    c.link = Some(3);
    d.link = Some(2);
    let gates = [(a, b), (b, a), (c, d), (d, c)].map(|(g, h)| GateItem {
        gate: g,
        map: Some((g.map_to(&h), h.space)),
        tint: [0.1, 0.7, 1., 1.],
    });
    let mut r = screen();
    let red = slab(2, -V4::X * 8. - V4::Z * 2., [1., 0., 0., 1.]);
    let blue = slab(0, -V4::Z * 1., [0., 0., 1., 1.]);
    let green = slab(2, red.center + V4::W, [0., 1., 0., 1.]);
    let clipped = slab(2, -V4::X * 8. + V4::Z * 0.6, [1., 1., 1., 1.]);
    let boxes = [red, green, clipped, blue];
    chamber(&mut r, &boxes[..3], &gates, V4::ZERO, 1);
    assert_eq!(r.room_stats().0, 3);
    assert_eq!(rgb(&r, 60, 60), [255, 0, 0]);
    assert_ne!(rgb(&r, 35, 60), [255, 0, 0]);
    chamber(&mut r, &boxes[..3], &gates, V4::X * 0.77, 1);
    assert_ne!(rgb(&r, 60, 60), [255, 0, 0]);
    assert_eq!(rgb(&r, 51, 60), [255, 0, 0]);
    chamber(&mut r, &boxes[..3], &gates, V4::W, 1);
    assert_eq!(rgb(&r, 60, 60), [0, 255, 0]);
    chamber(&mut r, &boxes, &gates, V4::ZERO, 2);
    assert_eq!(rgb(&r, 60, 60), [0, 0, 255]);
    r.set_quality(Quality {
        depth: 1,
        ..Quality::LOW
    });
    chamber(&mut r, &boxes[..3], &gates, V4::ZERO, 3);
    assert_eq!(r.room_stats().0, 2);
    assert_ne!(rgb(&r, 60, 60), [255, 0, 0])
}

#[test]
fn triangles_survive_the_near_plane_and_share_depth_with_lines() {
    use raster::Projection;
    let mut b = Buffer::default();
    b.size(80, 80);
    let cam = Camera {
        axes: [V3::X, V3::Y, V3::Z],
        eye: v3(2e12, 0., 0.),
        tan: [1.; 2],
        time: 0.,
    };
    let p = Projection::new(&b, cam, 0.1);
    let near = [v3(-0.6, -0.5, 1.), v3(0.6, -0.5, 1.), v3(0., 0.6, -0.5)];
    b.fill(p, near, [255., 0., 0., 1.]);
    b.line(p, [v3(-2., 0., 2.), v3(2., 0., 2.)], 3., [0., 255., 0., 1.]);
    assert_eq!(b.ink[40 * 80 + 40], [255, 0, 0, 255]);
    b.line(
        p,
        [v3(-2., 0., 0.12), v3(2., 0., 0.12)],
        3.,
        [0., 255., 0., 1.],
    );
    assert_eq!(b.ink[40 * 80 + 40], [0, 255, 0, 255]);
    assert_eq!(p.view(cam.eye + V3::X), V3::X);
    assert!(
        b.depth
            .iter()
            .all(|&v| v.is_finite() && (0.0..=10.001).contains(&v))
    );
}

#[test]
fn chart_and_lens_resources_follow_the_active_scene() {
    let mut r = screen();
    let data = vec![[20, 90, 70, 255]; CHART * CHART / 2];
    r.add_chart(0, &data);
    r.add_chart(CHARTS, &data);
    r.add_chart(2, &data[1..]);
    assert_eq!(r.atlas_size(), (0, 1));
    let mut v = SpaceView {
        cam: Camera {
            axes: [V3::X, V3::Y, V3::Z],
            eye: V3::ZERO,
            tan: [1.; 2],
            time: 0.,
        },
        fade: 1.,
        near: 1e-4,
        far: 100.,
        balls: &[],
        suns: [None; 2],
        hole: Some(Hole {
            pos: -V3::Z * 3.,
            axis: V3::Y,
            horizon: 0.095,
            glow: 1.,
        }),
        lines: &[],
        specks: &[],
        speck_size: 1.,
        sky: 0.,
        sky_turn: Quat::ID,
        stars: None,
        living: None,
        realm: 0.,
    };
    let show = |r: &mut Display, v| {
        r.render(&Frame {
            layers: &[Layer::Space(v)],
            look: Look {
                vignette: 0.,
                ..Look::default()
            },
            mirror: false,
        })
    };
    show(&mut r, v);
    assert_eq!(r.lens_size(), (121, 121));
    assert_eq!(r.lens_copy(), (121 * 121 * 4, 0));
    assert!(rgb(&r, 60, 60)[0] < 4);
    assert!(rgb(&r, 66, 60)[0] > 50);
    v.hole = None;
    for _ in 0..13 {
        show(&mut r, v);
    }
    assert_eq!(r.lens_copy(), (0, 0));
    r.trim();
    assert_eq!(r.atlas_size(), (0, 0));
    assert_eq!(r.atlas_epoch(), 1);
    r.resize(2049, 1);
    assert_eq!(r.extent(), (2048, 1));
    assert_eq!(r.pixels().unwrap().len(), 2048 * 4)
}
