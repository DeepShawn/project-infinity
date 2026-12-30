//! A device check, separate from headless arithmetic tests. Render a real
//! seeded plateau twice with the exact same uniforms and vertex buffers.
use super::*;
use crate::{Frame, Gpu, Layer, Look, Quality, Renderer, deep::Camera, land::LandView};
use inf_core::{Quat, Rng};
use inf_universe::planet::{Air, Climate, Land, TileId};
use wgpu::{Backends, Instance, InstanceDescriptor};

const FONT: &[u8] = include_bytes!("../../../../../assets/fonts/infinity.otf");
const SIZE: (u32, u32) = (256, 192);
const SEED: u64 = 390518;

#[test]
#[ignore = "Needs a local graphics adapter. Run explicitly on the Linux graphics runner."]
fn terrain_matches_all_draws() {
    let mut d = InstanceDescriptor::new_without_display_handle();
    d.backends = match std::env::var("INFINITY_TERRAIN_GPU").as_deref() {
        Ok("gl") => Backends::GL,
        Ok("vulkan") => Backends::VULKAN,
        Ok("metal") => Backends::METAL,
        Ok("dx12") => Backends::DX12,
        Err(_) => Backends::all(),
        _ => panic!("unknown device backend"),
    };
    let gpu = pollster::block_on(Gpu::new(&Instance::new(d), None, SIZE.0, SIZE.1)).unwrap();
    println!("{} / {}", gpu.caps.backend, gpu.caps.name);
    let mut r = Renderer::new(gpu, FONT, Quality::LOW).unwrap();
    let canvas = r.gpu.canvas();
    let out = canvas.create_view(&Default::default());
    let climate = Climate::Desert;
    let air = Air::new(climate, 1., 284., &mut Rng::new(SEED));
    let world = Land::new(SEED, "高原".into(), climate, 6.4e6, 284., 0., air);
    let mut ids = vec![];
    for y in 509..516 {
        for x in 509..516 {
            let id = TileId {
                face: 4,
                level: 10,
                x,
                y,
            };
            let t = world.tile(id);
            ids.push(id);
            r.land.add(&r.gpu, SEED, &t);
        }
    }
    let north = V3::Z;
    let origin = north * (world.radius + world.shape(north, 8.).0);
    for (height, back, slope) in [
        (13_000., V3::Z, [0.65, 0.46]),
        (720., v3(0.06, -1., 0.14).norm(), [0.52, 0.93]),
        (2_300., v3(1., 1., 0.24).norm(), [1.25, 0.6]),
    ] {
        let right = back.any_perp();
        let axes = [right, back.cross(right), back];
        let cam = Camera {
            eye: origin + north * height,
            axes,
            tan: slope,
            time: 100.,
        };
        let f = Frustum::new(&cam.gpu(SIZE, 1., 1., world.radius * 4.));
        let skipped = r
            .land
            .tiles
            .values()
            .filter(|m| {
                let o = (m.center - cam.eye).f32();
                f.misses(&m.bounds, [o[0], o[1], o[2], 1.])
            })
            .count();
        assert!(skipped > 0 && skipped < ids.len());
        let view = LandView {
            cam,
            planet: SEED,
            tide: Default::default(),
            radius: world.radius,
            tiles: &ids,
            fade: 1.,
            sun: v3(0.7, 0.2, 0.35).norm(),
            sun_color: [1.0, 0.9, 0.8],
            bright: 1.,
            solar: None,
            filtered: false,
            air: world.air.blue,
            scale: world.air.scale,
            cloud: 0.,
            cloud_tint: world.air.cloud_tint,
            cloud_height: 4200.,
            seed: 0.437,
            sea: 0,
            plant: [0.27, 0.45, 0.15],
            living: false,
            realm: 0.,
            sky: 1.,
            sky_turn: Quat::ID,
            wild: None,
        };
        let frame = Frame {
            layers: &[Layer::Land(view)],
            mirror: false,
            look: Look {
                grain: 0.,
                tan: slope.map(|v| v as f32),
                ..Default::default()
            },
        };
        // An infinite projection margin disables only this rejection test.
        // It is injected here in the test binary, never in a shipping frame.
        let original: Vec<_> = ids
            .iter()
            .map(|&id| {
                let b = &mut r.land.tiles.get_mut(&(SEED, id)).unwrap().bounds;
                std::mem::replace(&mut b.magnitude, f64::INFINITY)
            })
            .collect();
        r.render_to(&frame, &out);
        let reference = r.gpu.read(&canvas);
        assert_eq!(r.land.terrain_counts(), (ids.len(), ids.len()));
        for (&id, value) in ids.iter().zip(original) {
            r.land.tiles.get_mut(&(SEED, id)).unwrap().bounds.magnitude = value;
        }
        r.render_to(&frame, &out);
        let actual = r.gpu.read(&canvas);
        assert_eq!(r.land.terrain_counts(), (ids.len(), ids.len() - skipped));
        assert_eq!(actual.len(), (SIZE.0 * SIZE.1 * 4) as usize);
        assert_eq!(reference.len(), actual.len());
        let colors: std::collections::HashSet<_> = reference.chunks_exact(4).collect();
        assert!(colors.len() > 80, "reference image is nearly blank");
        let changed = reference
            .chunks_exact(4)
            .zip(actual.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        println!(
            "height {height}, omitted {skipped}/{}, colors {}, changed pixels {changed}",
            ids.len(),
            colors.len()
        );
        assert_eq!(changed, 0);
    }
    check_tidal_coast(&mut r);
    crate::land::suncheck::compare(SIZE, |frame| {
        r.render_to(frame, &out);
        r.gpu.read(&canvas)
    });
    crate::spectrum::compare(&mut r);
    crate::space::images::compare_batches(&mut r);
    crate::space::images::compare_grains(&mut r);
    crate::space::corona::compare(&mut r);
    crate::space::atlas::compare(&mut r);
    crate::space::optics::compare(&r.gpu);
    crate::space::optics::silhouette(&mut r);
    for dpr in [1., 1.5, 2., 3.] {
        check_wave_surface(&mut r, dpr, false);
        check_wave_surface(&mut r, dpr, true);
    }
}

/// At the same real coast, compare GPU flooding with a second copy where
/// the CPU raises each wet vertex from the sum of individual tidal sources.
/// Keep lighting and the camera fixed to isolate the effect of the water.
fn check_tidal_coast(r: &mut Renderer) {
    use inf_core::m;
    use inf_universe::{
        rules::Rules,
        system::{System, Where},
        tide::{Field, Tide},
    };
    let rules = Rules::home();
    let sys = System::new(860016082737780607, &rules);
    let body = Where::Planet(2);
    let land = &sys.planet(body).unwrap().land;
    let centre = v3(-0.1767472562316, 0.4791127340911, 0.8597740374345).norm();
    assert_eq!(land.climate, Climate::Garden);
    assert!(land.height(centre, 1.).abs() < 0.01);
    let east = V3::Y.cross(centre).norm();
    let level = 15;
    let cell = |a: f64| {
        ((m::atan2(a, centre.z) * 2. / m::PI + 0.5) * (1u32 << level) as f64).floor() as u32
    };
    let (x, y) = (cell(centre.x), cell(centre.y));
    let mut ids = vec![];
    for i in x - 1..=x + 1 {
        for j in y - 1..=y + 1 {
            let id = TileId {
                face: 4,
                level,
                x: i,
                y: j,
            };
            let t = land.tile(id);
            r.land.add(&r.gpu, land.seed, &t);
            ids.push(id);
        }
    }
    let canvas = r.gpu.canvas();
    let out = canvas.create_view(&Default::default());
    let slope = [0.70, 0.525];
    let draw = |r: &mut Renderer, key, tide| {
        let cam = Camera {
            eye: centre * (land.radius + 235.),
            axes: [east, centre.cross(east), centre],
            tan: slope,
            time: 100.,
        };
        let view = LandView {
            planet: key,
            cam,
            radius: land.radius,
            tiles: &ids,
            fade: 1.,
            sun: (centre + east).norm(),
            sun_color: [1.0, 0.9, 0.8],
            bright: 1.,
            solar: None,
            filtered: false,
            air: land.air.blue,
            scale: land.air.scale,
            cloud: 0.,
            cloud_tint: land.air.cloud_tint,
            cloud_height: 4200.,
            seed: 0.437,
            sea: 1,
            plant: land.plant.map(|v| v as f32),
            living: false,
            realm: 0.,
            sky: 1.,
            sky_turn: Quat::ID,
            wild: None,
            tide,
        };
        let frame = Frame {
            layers: &[Layer::Land(view)],
            mirror: false,
            look: Look {
                grain: 0.,
                tan: slope.map(|v| v as f32),
                ..Default::default()
            },
        };
        r.render_to(&frame, &out);
        r.gpu.read(&canvas)
    };
    let mut pair = vec![];
    for hours in [7., 22.] {
        let tide = Tide::at(&sys, body, hours / 8766., &rules).unwrap();
        let mut crossed = 0;
        for &id in &ids {
            let mut t = land.tile(id);
            for v in &mut t.verts {
                if v.nrm[3] != 127 {
                    continue;
                }
                let [x, y, z] = v.pos.map(f64::from);
                let q = v3(x, y, z);
                let n = (q + t.center).norm();
                let sea: f64 = tide.sources.iter().map(|s| s.height(n)).sum();
                let before = f64::from(v.deep);
                let after = before + sea;
                if (before > 0.) != (after > 0.) {
                    crossed += 1;
                }
                v.pos = (q + n * (after.max(0.) - before.max(0.))).f32();
                v.deep = after as f32;
            }
            r.land.add(&r.gpu, land.seed + 1, &t);
        }
        let real = draw(r, land.seed, tide.field);
        let check = draw(r, land.seed + 1, Field::default());
        assert_eq!(real.len(), (SIZE.0 * SIZE.1 * 4) as usize);
        assert_eq!(real.len(), check.len());
        let difference = real
            .iter()
            .zip(check)
            .map(|(a, b)| f64::from(a.abs_diff(b)))
            .sum::<f64>()
            / (real.len() as f64);
        println!(
            "tide {hours} h: {:.5} m, {crossed} wet/dry reversals, mean absolute byte error {difference:.6}",
            tide.field.height(centre)
        );
        assert!(crossed > 300 && difference < 0.5);
        pair.push(real);
    }
    let changed = pair[0]
        .chunks_exact(4)
        .zip(pair[1].chunks_exact(4))
        .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 5))
        .count();
    println!("tide high vs low: {changed} changed pixels");
    assert!(changed > (SIZE.0 * SIZE.1 / 10) as usize);
}

/// Verify both positive and negative samples against a CPU interpolation.
/// A fourth, quiet cell catches geometry leaks at the two shared edges.
fn check_wave_surface(r: &mut Renderer, dpr: f32, reverse: bool) {
    let canvas = r.gpu.canvas();
    let out = canvas.create_view(&Default::default());
    let (w, h) = (SIZE.0 as usize / 2, SIZE.1 as usize / 2);
    let heights = [
        [0.14, -0.17, -0.25, 0.08],
        [-0.17, -0.22, 0.08, 0.23],
        [-0.25, 0.08, 0.27, -0.12],
        [0.; 4],
    ];
    r.ui.begin(SIZE.0 as f32 / dpr, SIZE.1 as f32 / dpr, dpr);
    for (i, &corners) in heights.iter().enumerate() {
        let cell = if reverse {
            crate::Ui::sounding
        } else {
            crate::Ui::ripple
        };
        cell(
            &mut r.ui,
            (i % 2 * w) as f32 / dpr,
            (i / 2 * h) as f32 / dpr,
            w as f32 / dpr,
            h as f32 / dpr,
            corners,
        );
    }
    r.render_to(
        &Frame {
            layers: &[],
            look: Look::default(),
            mirror: false,
        },
        &out,
    );
    let bytes = r.gpu.read(&canvas);
    let mut signs = [0; 3];
    let mut wrong = 0;
    for (i, pixel) in bytes.chunks_exact(4).enumerate() {
        let x = i % (2 * w);
        let y = i / (2 * w);
        let cell = x / w + 2 * (y / h);
        let [a, b, c, d] = heights[cell];
        let s = ((x % w) as f32 + 0.5) / w as f32;
        let t = ((y % h) as f32 + 0.5) / h as f32;
        let z = (a * (1. - s) + b * s) * (1. - t) + (c * (1. - s) + d * s) * t;
        let (red, blue) = (i32::from(pixel[0]), i32::from(pixel[2]));
        if z > 0.04 {
            signs[0] += 1;
            wrong += usize::from(red - blue < 14);
        } else if z < -0.04 {
            signs[1] += 1;
            wrong += usize::from(blue - red < 14);
        } else if cell == 3 {
            signs[2] += 1;
            wrong += usize::from(blue <= red || blue > 30);
        }
    }
    let map = if reverse { "return" } else { "wave" };
    println!("{map} surface {signs:?} dpr {dpr} wrong signs {wrong}");
    assert!(signs[0] > 5000 && signs[1] > 5000 && signs[2] == w * h);
    assert_eq!(wrong, 0);
}
