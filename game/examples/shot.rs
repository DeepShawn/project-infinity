//! Draws a chamber to a PNG: `shot out.png w h stage [ticks yaw pitch x z]`.
use inf_game::{chamber::Input, levels, session::Session, view};
use inf_renderer::{Frame, Gpu, Layer, Look, Quality, Renderer};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize, d: f64| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (w, h) = (num(2, 390.0) as u32, num(3, 700.0) as u32);
    let g = pollster::block_on(Gpu::headless(w, h)).unwrap();
    let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/fonts/infinity.otf")).unwrap();
    let mut r = Renderer::new(g, &font, Quality::ULTRA).unwrap();
    let id = a[4].as_str();
    let level = match id.strip_prefix("maze") { Some(n) => levels::maze_level(n.parse().unwrap_or(1), [4, 4, 3]).0, None => levels::build(levels::stage(id).expect("no such stage")) };
    let mut s = Session::new(level);
    for _ in 0..num(5, 30.0) as u32 { s.step(Input::default()) }
    // Look around by hand.
    let (yaw, pitch) = (num(6, 0.0), num(7, 0.0));
    s.step(Input { look: [(yaw * 4096.0) as i16, (pitch * 4096.0) as i16], ..Default::default() });
    s.before = None;
    if let Some(m) = s.tl.now.actors.first_mut() { if a.len() > 8 { m.feet.x = num(8, 0.0); m.feet.z = num(9, 0.0) } }
    let mut sc = view::Scene::default();
    sc.update(&s, 1.0, 3.0);
    let ty = if h > w { 0.95 } else { 0.62 };
    let tan = [ty * w as f64 / h as f64, ty];
    let tex = r.gpu.canvas();
    let v = tex.create_view(&Default::default());
    let t = std::time::Instant::now();
    for _ in 0..2 {
        let look = Look { ao: 0.9, tan: tan.map(|v| v as f32), ..Look::default() };
        r.ui.begin(w as f32, h as f32, 1.0);
        r.render_to(&Frame { layers: &[Layer::Room(sc.room(s.now(), view::eye(&s, 1.0), tan, 3.0), false)], look, mirror: sc.mirror }, &v);
    }
    let px = r.gpu.read(&tex);
    println!("{id}: {:?} {:?}", t.elapsed(), r.room_stats());
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&a[1]).unwrap()), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&px).unwrap();
}
