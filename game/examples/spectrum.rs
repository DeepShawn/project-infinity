//! Native diagnostic. Sample the very same three histories and all three
//! compute resolutions, and compare the actual texture to f64 launches.
//! Run with a compute-capable backend, including software Vulkan in CI.
use inf_game::{
    axiom::DT,
    sling::{Aim, Histories, LAST, ROOMS},
};
use inf_physics::sling::{End, shoot};
use inf_renderer::{Frame, Gpu, Look, Quality, Renderer, spectrum::Problem};

/// The first two channels encode direction even for misses. Reconstruct
/// the angle from the f64 terminal position, independently of the shader.
fn light(end: inf_physics::sling::Landing, gate: u8) -> u8 {
    use inf_core::m;
    let End::Gate(n) = end.end else { return 0 };
    if n == gate {
        return 255;
    }
    let [x, z] = end.at;
    let delta = m::atan2(x, z) - m::TAU * f64::from(gate) / 12.;
    let t = ((m::cos(delta) - 0.3) / (m::cos(m::PI / 12.) - 0.3)).clamp(0., 1.);
    (255. * (0.06 + 0.57 * t * t * (3. - 2. * t))).round() as u8
}
fn main() {
    let gpu = pollster::block_on(Gpu::headless(96, 96)).unwrap();
    assert!(
        !gpu.caps.gl && gpu.caps.compute,
        "this diagnostic needs compute"
    );
    let font = include_bytes!("../../assets/fonts/infinity.otf");
    let mut r = Renderer::new(gpu, font, Quality::NORMAL).unwrap();
    let canvas = r.gpu.canvas();
    let view = canvas.create_view(&Default::default());
    let frame = Frame {
        layers: &[],
        look: Look::default(),
        mirror: false,
    };
    let stars = Histories::build().unwrap();
    let low = Aim::new(0, 0).unwrap().velocity();
    let high = Aim::new(LAST, LAST).unwrap().velocity();
    let mut count = 0;
    for (q, size) in [
        (Quality::NORMAL, 81),
        (Quality::ULTRA, 161),
        (Quality::EXTREME, 321),
    ] {
        r.set_quality(q);
        for room in 0..ROOMS {
            let pair = stars.pair(room).unwrap();
            let rows = || Problem {
                skies: pair.sky,
                gm: pair.gm,
                dt: DT,
                gates: pair.goals,
                low,
                high,
            };
            for row in (0..size).step_by(8) {
                assert_eq!(r.velocity_spectrum(rows()), Some((row as u32, size as u32)));
                r.ui.begin(96., 96., 1.);
                r.ui.spectrum(0., 0., 96., 96., 41);
                r.render_to(&frame, &view);
            }
            let bytes = r.read_spectrum().unwrap();
            assert_eq!(bytes.len(), 4 * size * size);
            let mut wrong = [0; 2];
            let mut together = 0;
            let mut light_error = 0usize;
            let pitch = (size - 1) / LAST as usize;
            for (index, pixel) in bytes.chunks_exact(4).enumerate() {
                assert_eq!(pixel[3], 255);
                assert!(
                    pixel[..2]
                        .iter()
                        .all(|&v| v == 0 || (15..=161).contains(&v) || v == 255)
                );
                assert_eq!(pixel[2], if pixel[..2] == [255; 2] { 255 } else { 0 });
                let x = (index % size) as f64 / pitch as f64;
                let y = (index / size) as f64 / pitch as f64;
                let v = [(x - 20.) * 0.55, 1. + 0.425 * y];
                for j in 0..2 {
                    let landing = shoot(pair.sky[j], DT, pair.gm[j], v, |_| {});
                    light_error += usize::from(light(landing, pair.goals[j]).abs_diff(pixel[j]));
                    wrong[j] +=
                        usize::from((landing.end == End::Gate(pair.goals[j])) != (pixel[j] == 255));
                }
                together += usize::from(pixel[2] == 255);
            }
            let probes = size * size * 2;
            println!(
                "spectrum room {room} side {size} probes {probes} both {together} discrepancies {wrong:?} total level error {light_error}"
            );
            assert!(together > 0 && together < size * size);
            // Approximate f32 bands only. A small number of trajectories
            // grazing a safety circle or gate boundary can diverge.
            assert!(wrong.iter().sum::<usize>() * 1000 <= probes);
            assert!(light_error * 4 <= probes);
            count += probes;
        }
    }
    println!("spectrum compared {count} real launches");
}
