//! Renders the icons of the game with the game: `icon out_dir`.
use inf_core::{V3, v3};
use inf_game::app::work::{Done, Task, run};
use inf_renderer::{Frame, Gpu, Layer, Look, Quality, Renderer, deep::{Camera, WebView}};

fn main() {
    let dir = std::env::args().nth(1).expect("output directory");
    let n = 1024u32;
    let g = pollster::block_on(Gpu::headless(n, n)).unwrap();
    let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/fonts/infinity.otf")).unwrap();
    let mut r = Renderer::new(g, &font, Quality::EXTREME).unwrap();
    let Done::Web(w) = run(&Task::Web { seed: 7, grid: 64, count: 200_000 }) else { panic!() };
    r.deep.add_web(&r.gpu, 1, &w);
    let canvas = r.gpu.canvas();
    let view = canvas.create_view(&Default::default());
    for (name, far, glass) in [("full", 3.12, true), ("mask", 4.0, true), ("layer", 5.4, true)] {
        let tan = [0.36, 0.36];
        let back = v3(0.45, 0.32, 0.86).norm();
        let right = V3::Y.cross(back).norm();
        let cam = Camera { eye: back * far, axes: [right, back.cross(right), back], tan, time: 3.0 };
        r.ui.begin(n as f32, n as f32, 1.0);
        let look = Look { tan: tan.map(|v| v as f32), vignette: 0.0, grain: 0.0, bloom: 0.10, exposure: 1.35, ..Look::default() };
        for _ in 0..2 { r.render_to(&Frame { layers: &[Layer::Web(WebView { key: 1, cam, fade: 1.0, growth: 1.0, hue: 0.0, bright: 1.15, dial: false, glass })], look, mirror: false }, &view); }
        let px = r.gpu.read(&canvas);
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(format!("{dir}/{name}.png")).unwrap()), n, n);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&px).unwrap();
    }
}
