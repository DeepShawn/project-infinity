//! Draws one of the scales of the universe to a PNG: `worlds out.png w h view [seed]`.
use inf_core::{Quat, V3, m, v3};
use inf_renderer::{Frame, Gpu, Layer, Look, Quality, Renderer, deep::*, land::LandView, micro::*, space::*};
use inf_universe::{atom::Orbital, galaxy::Galaxy, planet::{Climate, TileId}, rules::Rules, system::System, web};

fn camera(eye: V3, at: V3, up: V3, tan: [f64; 2]) -> Camera { let b = (eye - at).norm(); let r = up.cross(b).norm(); Camera { eye, axes: [r, b.cross(r), b], tan, time: 40.0 } }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = &a[1];
    let (w, h): (u32, u32) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let view = a[4].as_str();
    let sd: u64 = a.get(5).map_or(7, |v| v.parse().unwrap());
    let g = pollster::block_on(Gpu::headless(w, h)).unwrap();
    let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/infinity.otf")).unwrap();
    let mut r = Renderer::new(g, &font, Quality { msaa: false, ..Quality::ULTRA }).unwrap();
    let ty = if h > w { 0.62 } else { 0.5 };
    let tan = [ty * w as f64 / h as f64, ty];
    let tex = r.gpu.canvas();
    let v = tex.create_view(&Default::default());
    let rules = Rules::home();
    let mut look = Look { tan: tan.map(|v| v as f32), ..Look::default() };
    let tone = Tone { x: [0.95, 0.88, 0.76], y: [1.0, 0.55, 0.2], light: v3(0.5, 0.8, 0.35) };
    r.ui.begin(w as f32, h as f32, 1.0);
    let t0 = std::time::Instant::now();
    let shoot = |r: &mut Renderer, l: &[Layer], look: Look| { r.ui.begin(w as f32, h as f32, 1.0); r.render_to(&Frame { layers: l, look, mirror: false }, &v) };
    let gal = Galaxy::new(sd, &rules);
    if view != "web" { r.deep.add_galaxy(&r.gpu, 1, &gal, 60_000) }
    let sys = (sd..).map(|s| System::new(s, &rules)).find(|s| !matches!(view, "planet" | "ground" | "orbit") || s.garden().is_some()).unwrap();
    match view {
        "web" => { let wb = web::grow(sd, 64, 90_000); r.deep.add_web(&r.gpu, 1, &wb); let cam = camera(v3(0.6, 0.7, 3.4), V3::ZERO, V3::Y, tan); shoot(&mut r, &[Layer::Web(WebView { key: 1, cam, fade: 1.0, growth: 1.0, hue: 0.0, bright: 1.0, dial: false, glass: true })], look) }
        "galaxy" => { let cam = camera(gal.tilt * 1.6 + gal.tilt.any_perp() * 2.0, V3::ZERO, gal.tilt, tan); shoot(&mut r, &[Layer::Galaxy(GalaxyView { key: 1, cam, fade: 1.0, time: 3.0, bright: 1.0, key_light: false, stars: 1.0 })], look) }
        "system" | "planet" | "hole" | "star" | "ground" | "orbit" => {
            let star = in_disc(&gal, gal.place(&gal.system(3).0, 3.0));
            while !r.space.paint_sky(&r.gpu, &mut r.shared, &mut r.deep, 1, 1, star, 3.0, 0.3, 512, 16) {}
            let i = sys.garden().unwrap_or(0);
            let p = &sys.planets[i];
            let mut land = p.land.clone();
            let _ = &mut land;
            let chart = land.chart(CHART);
            r.space.add_chart(&r.gpu, &mut r.shared, 0, &chart);
            let c = sys.cosmos(&rules);
            let bodies: Vec<&_> = c.bodies.iter().collect();
            let mut balls = vec![];
            let mut hole = None;
            let mut lines = vec![];
            let garden = bodies.iter().position(|b| b.look == p.seed as u32).unwrap();
            for (k, b) in bodies.iter().enumerate() {
                use inf_physics::cosmos::BodyKind::*;
                let pl = sys.planets.iter().find(|q| q.seed as u32 == b.look);
                let kind = match b.kind { Star | Neutron => Kind::Star, Gas => Kind::Gas, _ if k == garden => Kind::Ground, _ => Kind::Bare };
                let l = pl.map(|q| &q.land);
                let f = |c: [f64; 3]| c.map(|v| v as f32);
                balls.push(Ball { kind, pos: b.pos.xyz(), radius: b.radius, spin: pl.map_or(Quat::ID, |q| Quat::between(V3::Y, q.axis())), chart: 0, seed: (b.look % 997) as f32 / 997.0, tint: l.map_or([0.5; 3], |l| f(l.soil)), temp: b.temp as f32, power: 1.4, air: l.map_or([0.0; 3], |l| if b.kind == Gas { f(l.stone) } else { l.air.blue.map(|v| v * l.air.dense as f32) }), scale: l.map_or(0.0, |l| (l.air.scale / l.radius) as f32), cloud: l.map_or(0.0, |l| l.air.cloud), cloud_tint: [0.93, 0.95, 1.0], ring: pl.and_then(|q| q.ring).map_or([0.0; 4], |g| [(g.inner / b.radius) as f32, (g.outer / b.radius) as f32, g.hue, g.dense]) });
                if let Some(o) = pl { let n = 160; for s in 0..n { let q = |k: i32| inf_physics::orbit::state(o.a, o.e, o.inc, o.node, o.arg, m::TAU * k as f64 / n as f64, 1.0).0; lines.push(Line { a: q(s), b: q(s + 1), width: 0.8, fade: 1.0, color: [0.8, 0.7, 0.5, 0.35] }) } }
            }
            let sun = Sun { pos: bodies[0].pos.xyz(), color: [1.0, 0.94, 0.86], bright: 1.0 };
            let me = balls[garden];
            let cam = match view {
                "system" => camera(v3(0.3, 1.2, 1.6) * (p.a * 2.2), V3::ZERO, V3::Y, tan),
                "star" => camera(v3(0.0, 0.2, 1.0) * (balls[0].radius * 5.0), V3::ZERO, V3::Y, tan),
                "hole" => { let hz = 0.02; hole = Some(Hole { pos: V3::ZERO, horizon: hz, axis: v3(0.1, 1.0, 0.15).norm(), glow: 1.0 }); balls.remove(0); lines.clear(); camera(v3(0.3, 0.13, 1.0) * (hz * 26.0), V3::ZERO, V3::Y, tan) }
                _ => { let s = (sun.pos - me.pos).norm(); let d = (s + s.cross(V3::Y).norm() * 1.1 + V3::Y * 0.3).norm(); camera(me.pos + d * (me.radius * 4.2), me.pos, V3::Y, tan) }
            };
            if view == "planet" || view == "ground" || view == "orbit" { lines.clear() }
            let sv = SpaceView { cam, fade: 1.0, near: 1e-6, far: 100.0, balls: &balls, suns: [Some(sun), None], hole, lines: &lines, specks: &[], speck_size: 1.0, sky: 1.0, sky_turn: Quat::ID, living: None, realm: 0.0, stars: None };
            if view == "ground" || view == "orbit" {
                let spot = land.spot(3);
                let alt = if view == "orbit" { 9.0e5 } else { 60.0 };
                let east = V3::Y.cross(spot).norm();
                let north = spot.cross(east);
                let gh = land.height(spot, 5.0).max(0.0);
                let eye = spot * (land.radius + gh + alt);
                let f = (north * 0.9 + east * 0.35 - spot * if view == "orbit" { 0.55 } else { 0.08 }).norm();
                let cam = camera(eye, eye + f, spot, tan);
                // Split tiles until they look small enough.
                let mut todo: Vec<TileId> = (0..6).map(TileId::root).collect();
                let mut tiles = vec![];
                while let Some(t) = todo.pop() {
                    let c = t.dir(0.5, 0.5) * land.radius;
                    let size = t.span() * land.radius;
                    let d = ((c - eye).len() - size * 0.75).max(alt * 0.7);
                    if size / d > 0.42 && t.level < 19 { todo.extend(t.kids()) } else if c.norm().dot(spot) > land.radius / (land.radius + alt + 9000.0) - size / land.radius { tiles.push(t) }
                }
                println!("tiles {}", tiles.len());
                let done: Vec<_> = std::thread::scope(|s| { let hs: Vec<_> = tiles.chunks(tiles.len() / 4 + 1).map(|c| { let l = &land; s.spawn(move || c.iter().map(|t| l.tile(*t)).collect::<Vec<_>>()) }).collect(); hs.into_iter().flat_map(|h| h.join().unwrap()).collect() });
                for t in &done { r.land.add(&r.gpu, 1, t) }
                let sun = (spot * 0.45 + east * 0.5 + north * 0.8).norm();
                look.exposure = 1.0;
                let blue = land.air.blue.map(|v| v * land.air.dense as f32);
                println!("{:?} {:?}", land.climate, land.air);
                let lv = LandView { tide: Default::default(), solar: None, filtered: false, planet: 1, cam, radius: land.radius, tiles: &tiles, fade: 1.0, sun, sun_color: [1.0, 0.95, 0.88], bright: 1.0, air: blue, scale: land.air.scale, cloud: land.air.cloud, cloud_tint: [0.95, 0.96, 1.0], cloud_height: 4200.0, seed: me.seed, sea: land.has_sea() as u8 + (land.climate == Climate::Lava) as u8, plant: land.plant.map(|v| v as f32), living: false, realm: 0.0, sky: 1.0, sky_turn: Quat::ID, wild: None };
                shoot(&mut r, &[Layer::Land(lv)], look);
            } else { shoot(&mut r, &[Layer::Space(sv)], look) }
        }
        "crystal" => { let cam = camera(v3(0.9, 0.7, 1.3), v3(-0.35, -0.35, -0.35), V3::Y, tan); shoot(&mut r, &[Layer::Crystal(CrystalView { cam, fade: 1.0, turn: 0.35, glow: 1.0, tone, solid: 1.0 })], look) }
        "orbital" => { let o = Orbital::new(4, 2, 1); let cam = camera(v3(0.5, 0.35, 1.0) * (o.extent(1.0) * 2.4), V3::ZERO, V3::Y, tan); shoot(&mut r, &[Layer::Cloud(CloudView { cam, fade: 1.0, a: o, b: Some(Orbital::new(3, 1, 0)), mix: 0.3, phase: 1.0, charge: 1.0, tone: Tone { x: [0.35, 0.55, 1.0], y: [1.0, 0.62, 0.28], light: V3::Y }, back: true })], look) }
        "atoms" => { let mut beads = vec![]; for x in -5..6 { for y in -5..6 { for z in -5..6 { let odd = (x + y + z) & 1 == 0; beads.push(Bead { pos: v3(x as f64, y as f64, z as f64), radius: if odd { 0.42 } else { 0.28 }, color: if odd { [0.85, 0.75, 0.6, 0.05] } else { [0.95, 0.45, 0.15, 0.4] } }) } } } let cam = camera(v3(3.2, 6.4, 9.0), V3::ZERO, V3::Y, tan); shoot(&mut r, &[Layer::Beads(BeadView { cam, fade: 1.0, beads: &beads, fog: 0.06, back: true, tone, near: 0.01 })], look) }
        _ => panic!("web galaxy system star planet orbit ground hole crystal orbital atoms"),
    }
    let px = r.gpu.read(&tex);
    println!("{view} {:?}", t0.elapsed());
    let f = std::fs::File::create(out).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&px).unwrap();
}
