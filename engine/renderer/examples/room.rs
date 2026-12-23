//! Draws a test room to a PNG: `cargo run -p inf-renderer --example room -- out.png [w h] [view]`.
use inf_core::{Biv4, M4, Rot4, Sim4, V4, v3, v4};
use inf_dimension::polytope::Kind;
use inf_renderer::{Align, Frame, Gpu, Look, Quality, Renderer, Layer, chamber::*};
use inf_spacetime::{Gate, GateNet};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = a.get(1).cloned().unwrap_or("room.png".into());
    let (w, h) = (a.get(2).map_or(780, |v| v.parse().unwrap()), a.get(3).map_or(1688, |v| v.parse().unwrap()));
    let view: u32 = a.get(4).map_or(0, |v| v.parse().unwrap());
    let g = pollster::block_on(Gpu::headless(w, h)).unwrap();
    println!("{:?}", g.caps);
    let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/infinity.otf")).unwrap();
    let mut r = Renderer::new(g, &font, Quality::ULTRA).unwrap();
    let mut fixed = vec![];
    let mut put = |space, c: (f64, f64, f64), hf: (f64, f64, f64), mat| fixed.push(BoxItem { space, center: v4(c.0, c.1, c.2, 0.0), half: v4(hf.0, hf.1, hf.2, 50.0), rot: M4::ID, mat, seed: 0, tint: [1.0; 4] });
    // Space 0: a court with columns, a door-gate in the back wall.
    put(0, (0.0, -0.5, 0.0), (10.0, 0.5, 14.0), mat::IVORY);
    put(0, (0.0, 0.02, 0.0), (2.0, 0.02, 12.0), mat::INK);
    for s in [-1.0, 1.0] { for k in 0..5 { put(0, (s * 5.0, 3.0, -9.0 + 4.5 * k as f64), (0.45, 3.0, 0.45), mat::IVORY); put(0, (s * 5.0, 0.15, -9.0 + 4.5 * k as f64), (0.65, 0.15, 0.65), mat::BRASS) } put(0, (s * 5.0, 6.4, 0.0), (0.6, 0.4, 13.0), mat::IVORY); put(0, (s * 9.0, 3.5, 0.0), (0.5, 3.5, 14.0), mat::IVORY) }
    // Back wall with a hole.
    put(0, (-5.0, 3.5, -12.5), (3.8, 3.5, 0.5), mat::IVORY);
    put(0, (5.0, 3.5, -12.5), (3.8, 3.5, 0.5), mat::IVORY);
    put(0, (0.0, 5.3, -12.5), (1.2, 1.7, 0.5), mat::IVORY);
    // Space 1: night, a long hall much bigger than the wall is thick.
    put(1, (0.0, -0.5, -20.0), (6.0, 0.5, 26.0), mat::INK);
    for s in [-1.0, 1.0] { for k in 0..9 { put(1, (s * 4.0, 4.0, 2.0 - 5.0 * k as f64), (0.3, 4.0, 0.3), mat::IVORY) } }
    put(1, (0.0, 1.0, -41.0), (1.0, 1.0, 1.0), mat::LIGHT);
    // Space 0 again: two facing gates make an endless corridor.
    put(0, (-6.6, 1.3, 4.0), (0.12, 1.3, 1.15), mat::BRASS);
    let mut net = GateNet { gates: vec![
        Gate::upright(0, v4(0.0, 1.8, -12.0, 0.0), V4::Z, v3(1.2, 1.8, 60.0)),
        Gate::upright(1, v4(0.0, 1.8, 5.0, 0.0), V4::Z * -1.0, v3(1.2, 1.8, 60.0)),
        Gate::upright(0, v4(4.4, 1.6, 2.2, 0.0), V4::X * -1.0, v3(1.0, 1.6, 60.0)),
        Gate::upright(0, v4(-4.4, 1.6, 2.2, 0.0), V4::X, v3(1.0, 1.6, 60.0)),
        Gate::upright(0, v4(-6.45, 1.35, 4.0, 0.0), V4::X, v3(1.0, 1.2, 60.0)),
    ] };
    net.connect(0, 1);
    net.connect(2, 3);
    let gates: Vec<GateItem> = net.gates.iter().enumerate().map(|(i, g)| GateItem { gate: *g, map: net.map(i as u16), tint: if i < 2 { [0.55, 0.75, 1.0, 1.0] } else { [1.0, 0.72, 0.35, 1.0] } }).collect();
    let moving = [
        BoxItem { space: 0, center: v4(1.0, 0.45, -4.0, 0.0), half: V4::splat(0.45), rot: Rot4::plane(0, 2, 0.4).mat(), mat: mat::CARGO, seed: 1, tint: [1.0, 0.6, 0.2, 0.6] },
        BoxItem { space: 0, center: v4(-1.7, 0.49, -6.0, 0.0), half: V4::splat(0.45), rot: Rot4::plane(0, 2, 1.0).mat(), mat: mat::CARGO, seed: 2, tint: [0.3, 0.7, 1.0, 0.6] },
        BoxItem { space: 0, center: v4(0.0, 0.5, -11.9, 0.0), half: V4::splat(0.45), rot: Rot4::plane(0, 2, 0.3).mat(), mat: mat::CARGO, seed: 2, tint: [0.3, 0.7, 1.0, 0.9] },
        BoxItem { space: 0, center: v4(-2.6, 0.06, -3.0, 0.0), half: v4(0.7, 0.06, 0.7, 50.0), rot: M4::ID, mat: mat::PLATE, seed: 0, tint: [1.0, 0.7, 0.3, 0.8] },
    ];
    let cells = [CellItem { space: 0, kind: Kind::Cell24, sim: Sim4 { s: 0.6, r: Rot4::exp(Biv4 { xw: 0.5, yz: 0.4, xy: 0.3, ..Biv4::ZERO }).mat(), t: v4(0.0, 1.7, -8.0, 0.12) }, tint: [1.0, 0.75, 0.4, 0.5] }];
    let figures = [Figure { space: 0, feet: v4(2.4, 0.0, -7.0, 0.0), up: V4::Y, facing: V4::Z, size: 1.0, echo: 0.0, color: [1.0, 0.8, 0.5, 0.2], me: false }, Figure { space: 0, feet: v4(-3.3, 0.0, -7.5, 0.0), up: V4::Y, facing: V4::Z, size: 1.0, echo: 1.0, color: [0.4, 0.75, 1.0, 1.0], me: false }];
    let mut moods = [Mood::day(), Mood::night()];
    moods[1].painted = 0.0;
    let up = [V4::Y, V4::Y];
    let (pos, yaw, pitch, tilt) = match view { 0 => (v4(0.0, 1.65, 8.0, 0.0), 0.0, -0.02, 0.0), 1 => (v4(0.2, 1.65, 2.2, 0.0), 1.45, 0.0, 0.0), 2 => (v4(0.3, 1.65, -9.5, 0.0), 0.05, 0.0, 0.0), _ => (v4(0.0, 1.65, 6.0, 0.0), 0.0, -0.05, 0.6) };
    let q = Rot4::plane(2, 0, yaw).mat().mul_m(&Rot4::plane(1, 2, pitch).mat());
    let axes = Rot4::plane(2, 3, tilt).mat().mul_m(&q);
    let ty = if h > w { 0.95 } else { 0.62 };
    let eye = Eye { space: 0, pos, axes, tan: [ty * w as f64 / h as f64, ty], near: 0.02 };
    let tex = r.gpu.canvas();
    let v = tex.create_view(&Default::default());
    let t0 = std::time::Instant::now();
    for i in 0..3 {
        let dpr = w.min(h) as f32 / 390.0;
        r.ui.begin(w as f32 / dpr, h as f32 / dpr, dpr);
        let (uw, uh) = (r.ui.w, r.ui.h);
        let Renderer { ui, text, gpu, .. } = &mut r;
        ui.arc_tilt(uw * 0.5, uh - 90.0, 46.0, 1.5, 0.3, 5.4, 0.4, 0.5, [0.95, 0.80, 0.55, 0.9]);
        ui.ring(uw * 0.5, uh - 90.0, 34.0, 1.0, [1.0, 1.0, 1.0, 0.5]);
        ui.spaced(gpu, text, uw * 0.5, 60.0, 17.0, 0.3, "掌中无限", Align::Center, [1.0, 0.97, 0.9, 0.95]);
        ui.para(gpu, text, uw * 0.5, 84.0, uw - 60.0, 13.0, 1.7, "门的另一边比墙更厚。你可以走进去，也可以把它折起来。", Align::Center, [1.0, 1.0, 1.0, 0.7]);
        let room = Room { moods: &moods, up: &up, fixed: &fixed, rev: 1, moving: &moving, cells: &cells, gates: &gates, lamps: &[], beams: &[Beam { space: 0, a: v4(-4.0, 1.2, -9.0, 0.0), b: v4(4.0, 1.2, -9.0, 0.0), width: 0.02, color: [1.0, 0.25, 0.12, 1.0] }], motes: &[], figures: &figures, eye, time: 1.0 + i as f32, hint: if tilt > 0.0 { 1.0 } else { 0.0 } };
        let look = Look { ao: 0.9, tan: eye.tan.map(|v| v as f32), ..Look::default() };
        r.render_to(&Frame { layers: &[Layer::Room(room, false)], look, mirror: false }, &v);
    }
    let px = r.gpu.read(&tex);
    println!("three frames {:?}, spaces {:?}", t0.elapsed(), r.room_stats());
    let f = std::fs::File::create(&out).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&px).unwrap();
}
