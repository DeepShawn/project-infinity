//! Exercise the exact fragment code, including cases inside the photon sphere.
//! The CPU trajectory never uses the pixels or the GPU integration budget.
use crate::gpu::{Gpu, pass, vertex};
use inf_core::m;
use inf_physics::photon::{self, End};
use wgpu::*;

const WIDTH: u32 = 256;
const HEIGHT: u32 = 24;
const ATTRIBUTES: [VertexAttribute; 2] = vertex_attr_array![0 => Float32x4, 1 => Float32];

fn run(g: &Gpu, samples: &[[f32; 5]]) -> Vec<u8> {
    let module = g.modules(
        "photon probe",
        &[
            include_str!("../../../../shaders/photon.wgsl"),
            include_str!("optics.wgsl"),
        ],
    );
    let output = g.texture(
        "arcs",
        (WIDTH, HEIGHT, 1),
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
    );
    let view = output.create_view(&Default::default());
    let v = g.buffer(
        "launch angles",
        bytemuck::cast_slice(samples),
        BufferUsages::VERTEX,
    );
    let pipeline = g.device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("probe the photon sphere"),
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("launch"),
            compilation_options: Default::default(),
            buffers: &[vertex(&ATTRIBUTES, 20, true)],
        },
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("solve"),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState {
                format: TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
        }),
        primitive: PrimitiveState {
            topology: PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let mut encoder = g.device.create_command_encoder(&Default::default());
    {
        let mut p = pass(
            &mut encoder,
            "measure",
            &view,
            LoadOp::Clear(Color::TRANSPARENT),
        );
        p.set_pipeline(&pipeline);
        p.set_vertex_buffer(0, v.slice(..));
        p.draw(0..4, 0..samples.len() as u32);
    }
    g.queue.submit([encoder.finish()]);
    g.read(&output)
}

fn reference(radius: f64, angle: f64, mut plane: f64) -> [f64; 4] {
    let mut result = [-1., 0., 0., 0.];
    let mut last = None::<photon::Sample>;
    let f = photon::trace(radius, angle, |s| {
        if let Some(p) = last
            && s.phi >= plane
        {
            let t = (plane - p.phi) / (s.phi - p.phi);
            let r = 1. / (p.inverse + t * (s.inverse - p.inverse));
            if (2.7..13.).contains(&r) {
                if result[1] == 0. {
                    result[1] = r;
                    result[3] = p.inward + t * (s.inward - p.inward);
                } else {
                    assert_eq!(result[2], 0.);
                    result[2] = r;
                }
            }
            plane += m::PI;
        }
        last = Some(s);
    })
    .unwrap();
    assert_ne!(f.end, End::Unresolved);
    if f.end == End::Infinity {
        result[0] = f.last.phi;
    }
    result
}

pub(crate) fn compare(g: &Gpu) {
    let mut launches = Vec::new();
    let mut expected = Vec::new();
    for steps in [56., 150., 220.] {
        for r in [1.25, 1.5, 2., 3., 5., 20., 75., 800.] {
            let cut = photon::shadow(r).unwrap();
            for j in 0..64 {
                let alpha = if j < 32 {
                    cut + (j as f64 - 15.5) * cut.min(m::PI - cut) / 1400.
                } else {
                    (j as f64 - 31.5) * m::PI / 32.
                };
                let (s, c) = m::sincos(alpha);
                let plane = (((j * 149) % 251) as f64 + 0.5) * m::PI / 251.;
                launches.push([r as f32, s as f32, c as f32, plane as f32, steps]);
                expected.push(reference(r, alpha, plane));
            }
        }
    }
    let pixels = run(g, &launches);
    assert_eq!(pixels.len(), 16 * launches.len());
    let mut worst = [[0.0_f64; 4]; 3];
    let mut mismatches = 0;
    let (mut captured, mut first, mut second) = (0, 0, 0);
    for (i, bytes) in pixels.chunks_exact(16).enumerate() {
        let actual: [f64; 4] = std::array::from_fn(|j| {
            f32::from_le_bytes(bytes[j * 4..j * 4 + 4].try_into().unwrap()) as f64
        });
        let want = expected[i];
        captured += usize::from(want[0] < 0.);
        first += usize::from(want[1] > 0.);
        second += usize::from(want[2] > 0.);
        if !actual.into_iter().all(f64::is_finite)
            || (actual[0] < 0.) != (want[0] < 0.)
            || (actual[1] > 0.) != (want[1] > 0.)
            || (actual[2] > 0.) != (want[2] > 0.)
        {
            if mismatches < 5 {
                println!("ray {i} {:?}: {actual:?} vs {want:?}", launches[i]);
            }
            mismatches += 1;
            continue;
        }
        for j in 0..4 {
            worst[i / 512][j] = worst[i / 512][j].max((want[j] - actual[j]).abs());
        }
    }
    println!(
        "photon: {} launches, {captured} captured, {first} primary, {second} secondary, errors {worst:?}",
        launches.len()
    );
    assert_eq!(mismatches, 0);
    assert!(captured > 300 && first > 150 && second > 5);
    for error in worst {
        assert!(error[0] < 0.005 && error[1] < 0.08 && error[2] < 0.08 && error[3] < 0.002);
    }
}

/// The same vertex and fragment entries as the game. A uniformly bright
/// screen and sky make the capture cone measurable without relying on
/// galaxy colours. Compare against the analytic local shadow, including
/// off-axis centres where perspective interpolation used to move the rim.
pub(crate) fn silhouette(r: &mut crate::Renderer) {
    use super::{Camera, Hole, SpaceView};
    use crate::gpu::Pipe;
    use inf_core::{Quat, V3, v3};
    let g = &r.gpu;
    let size = (g.config.width, g.config.height);
    let white = |n, dim| {
        let img = g.texture_as(
            "white sky",
            (1, 1, n),
            TextureDimension::D2,
            TextureFormat::Rgba8Unorm,
            TextureUsages::COPY_DST,
            Some(dim),
        );
        g.upload(&img, (0, 0, 0), (1, 1, n), 4, &vec![255; n as usize * 4]);
        img.create_view(&TextureViewDescriptor {
            dimension: Some(dim),
            ..Default::default()
        })
    };
    let s = &mut r.shared;
    let prev_sky = std::mem::replace(&mut s.views.sky, white(6, TextureViewDimension::Cube));
    let prev_screen = std::mem::replace(&mut s.views.screen, white(1, TextureViewDimension::D2));
    s.rebind(g);
    let image = g.canvas();
    let out = image.create_view(&Default::default());
    let module = g.modules(
        "dark disk",
        &[
            include_str!("../../../../shaders/air.wgsl"),
            include_str!("../../../../shaders/photon.wgsl"),
            include_str!("../../../../shaders/space.wgsl"),
        ],
    );
    let mut desc = Pipe::new("capture", &module, "vs_lens", "fs_lens");
    desc.strip = true;
    desc.format = Some(g.config.format);
    let pipeline = desc.build(g, s);
    let tan = [0.72, 0.54];
    for (radius, dx, dy) in [
        (5., 0.05, -0.13),
        (75., 0.59, 0.34),
        (90., -0.44, 0.28),
        (145., 0.36, -0.21),
    ] {
        let toward = v3(dx, dy, -1.).norm();
        let hole = Hole {
            pos: toward * radius,
            horizon: 1.,
            axis: V3::Y,
            glow: 0.,
        };
        let scene = SpaceView {
            cam: Camera {
                eye: V3::ZERO,
                axes: [V3::X, V3::Y, V3::Z],
                tan,
                time: 1.,
            },
            near: 0.01,
            far: 1000.,
            fade: 1.,
            balls: &[],
            suns: [None, None],
            hole: Some(hole),
            lines: &[],
            specks: &[],
            speck_size: 1.,
            sky: 1.,
            sky_turn: Quat::ID,
            stars: None,
            living: None,
            realm: 0.,
        };
        let frame = r.space.prepare(g, s, &scene, size, [1., 1.], 1, 150);
        s.flush(g);
        let mut e = g.device.create_command_encoder(&Default::default());
        {
            let mut pass = pass(
                &mut e,
                "measure silhouette",
                &out,
                LoadOp::Clear(Color::WHITE),
            );
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &s.main, &[frame.off]);
            pass.draw(0..4, 0..1);
        }
        g.queue.submit([e.finish()]);
        let dots = g.read(&image);
        let cosine = m::cos(photon::shadow(radius).unwrap());
        let mut dark = 0;
        let mut bad = 0;
        for (i, p) in dots.chunks_exact(4).enumerate() {
            let x = (i as u32 % size.0) as f64 + 0.5;
            let y = (i as u32 / size.0) as f64 + 0.5;
            let d = v3(
                (2. * x / size.0 as f64 - 1.) * tan[0],
                (1. - 2. * y / size.1 as f64) * tan[1],
                -1.,
            )
            .norm();
            let gap = d.dot(toward) - cosine;
            let black = p[0] < 128;
            if black {
                dark += 1
            }
            if gap.abs() > 1e-6 && (gap > 0.) != black {
                bad += 1
            }
        }
        println!(
            "shadow {radius} R, {dark} dark pixels, {bad} mismatches outside the round-off band"
        );
        assert!(dark > 10 && dark < dots.len() / 4);
        assert_eq!(bad, 0);
    }
    s.views.sky = prev_sky;
    s.views.screen = prev_screen;
    s.rebind(g);
}
