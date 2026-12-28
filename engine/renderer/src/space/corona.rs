//! A/B readback of the production star shader and the unconditional
//! equations. Change only that pipeline, retaining the same uniforms,
//! blend order, post-processing, format and adapter in both passes.
use super::images::body;
use super::*;
use crate::{Frame, Layer, Look, Renderer};
use inf_core::v3;
use std::time::Instant;
fn cluster(mode: usize, tan: [f64; 2], height: f64) -> Vec<Ball> {
    let mut result = vec![];
    let n = [300, 72, 4, 20][mode];
    for i in 0..n {
        let mut b = body(i % 24, true);
        let x = ((i * 91 % 311) as f64 / 155. - 1.) * tan[0];
        let y = ((i * 73 % 307) as f64 / 153. - 1.) * tan[1];
        let d = 30. - i as f64 * 0.01;
        let factor = if mode == 0 { 0.76 } else { 1.06 };
        let (x, y) = if mode == 2 {
            (
                if i == 0 { 0. } else { x * 0.72 },
                if i == 0 { 0. } else { y * 0.72 },
            )
        } else {
            (x * factor, y * factor)
        };
        b.pos = v3(x, y, -1.).norm() * d;
        let size = match mode {
            0 => 0.36 + (i * 29 % 113) as f64 * 0.006,
            1 => 1.15 + (i * 13 % 47) as f64 * 0.151,
            2 => [57., 12., 8., 9.][i],
            3 => [
                0.35, 0.5, 0.89, 0.9, 0.95, 1.11111, 1.12, 1.99999, 2., 2.000001, 4., 12., 13.,
                14., 16., 24., 30., 38., 50., 51.,
            ][i % 20],
            _ => unreachable!(),
        };
        b.radius = size * d * 2. * tan[1] / height;
        b.temp = 1100. + ((i * 1021 + 7709) % 28000) as f32;
        b.seed = (i % 67) as f32 / 67.;
        b.power = if mode == 3 { (i % 9) as f32 / 5. } else { 1.4 };
        result.push(b);
    }
    result
}

pub(crate) fn compare(r: &mut Renderer) {
    let (width, height) = r.scene_size();
    let tan = [0.42 * width as f64 / height as f64, 0.42];
    let canvas = r.gpu.canvas();
    let out = canvas.create_view(&Default::default());
    let reference = r.gpu.modules(
        "unconditional corona",
        &[
            include_str!("../../../../shaders/air.wgsl"),
            include_str!("../../../../shaders/photon.wgsl"),
            include_str!("../../../../shaders/space.wgsl"),
            include_str!("corona.wgsl"),
        ],
    );
    let mut baseline = Pipe {
        buffers: &[vertex(&BALL, batch::STRIDE as usize, true)],
        format: Some(r.gpu.caps.hdr),
        samples: 1,
        blend: Blend::Over,
        depth: Some((false, CompareFunction::LessEqual)),
        strip: true,
        ..Pipe::new("unconditional", &reference, "vs_reference", "fs_reference")
    }
    .build(&r.gpu, &r.shared);
    let count = std::env::var("INFINITY_CORONA_TIMING")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0)
        .min(50);
    for (mode, name) in ["distant", "middle", "close", "edges"]
        .into_iter()
        .enumerate()
    {
        let camera = Camera {
            eye: V3::ZERO,
            axes: [V3::X, V3::Y, V3::Z],
            tan,
            time: 17.8,
        };
        let balls = cluster(mode, tan, height as f64);
        let view = SpaceView {
            cam: camera,
            near: 0.01,
            far: 80.,
            fade: 1.,
            balls: &balls,
            suns: [None, None],
            hole: None,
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
        let mut timings = [Vec::new(), Vec::new()];
        for pass in 0..=count {
            let mut pixels = [Vec::new(), Vec::new()];
            for index in if pass.is_multiple_of(2) { [0, 1] } else { [1, 0] } {
                if index == 1 {
                    let pipes = r.space.pipes.as_mut().unwrap();
                    assert_eq!(pipes.samples, 1);
                    std::mem::swap(&mut pipes.star, &mut baseline);
                }
                let start = Instant::now();
                r.render_to(&frame, &out);
                pixels[index] = r.gpu.read(&canvas);
                if pass > 0 {
                    timings[index].push(start.elapsed().as_secs_f64() * 1e3)
                }
                if index == 1 {
                    std::mem::swap(&mut r.space.pipes.as_mut().unwrap().star, &mut baseline);
                }
            }
            let [actual, old] = pixels;
            assert_eq!(actual.len(), old.len());
            let different = old
                .chunks_exact(4)
                .zip(actual.chunks_exact(4))
                .filter(|(a, b)| a != b)
                .count();
            if pass == 0 {
                let colors = old
                    .chunks_exact(4)
                    .collect::<std::collections::HashSet<_>>()
                    .len();
                assert!(colors > 100);
                println!("corona {name} colors {colors} different pixels {different}");
            }
            assert_eq!(different, 0, "{name}, pass {pass}");
        }
        if count > 0 {
            println!("readback {name} [current, reference] ms {timings:.3?}");
        }
    }
}
