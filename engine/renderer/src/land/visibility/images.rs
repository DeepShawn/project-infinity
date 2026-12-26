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
            radius: world.radius,
            tiles: &ids,
            fade: 1.,
            sun: v3(0.7, 0.2, 0.35).norm(),
            sun_color: [1.0, 0.9, 0.8],
            bright: 1.,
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
}
