//! Pictures of the ring of scales: `dive OUT w h seed 'lg [yaw pitch [years]]' …`, one PNG each.
//! `lg` is the power of ten of the distance in metres; the place is the cradle of the seed.
//! TOWN=0 lands in the neighbouring square. YEAR selects a decade and NIGHT the far side.
use inf_core::Quat;
use inf_game::{app::work, explore::{self, Explorer, ground::Feet, path::Path, view::Canvas}};
use inf_renderer::{Frame, Gpu, Layer, Quality, Display};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (w, h): (u32, u32) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let seed: u64 = a[4].parse().unwrap();
    let tier: usize = std::env::var("TIER").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let g = pollster::block_on(Gpu::headless(w, h)).unwrap();
    let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/fonts/infinity.otf")).unwrap();
    let mut r = Display::new(g, &font, [Quality::LOW, Quality::NORMAL, Quality::ULTRA, Quality::EXTREME][tier]).unwrap();
    let ty = if h > w { 0.62 } else { 0.42 };
    let tan = [ty * w as f64 / h as f64, ty];
    let tex = r.hardware().unwrap().gpu.canvas();
    let v = tex.create_view(&Default::default());
    let mut c = Canvas::new();
    let ring: u32 = std::env::var("RING").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let (sd, rules) = explore::path::universe(seed, ring, None);
    let mut home = explore::cradle(sd, &rules);
    // Another planet of the same star.
    if let Some(i) = std::env::var("BODY").ok().and_then(|v| v.parse::<u8>().ok()) { home.body = Some(inf_universe::system::Where::Planet(i)); home.spot = None; let p = explore::Place::new(seed, None, Path { ring, ..home.clone() }); if let Some(l) = &p.land { println!("{:?} radius {:.0} temp {:.0}", l.climate, l.radius, l.temp); home.spot = Some(l.spot(1)) } }
    let town = std::env::var("TOWN").ok().and_then(|v| v.parse::<usize>().ok());
    let mut face = None;
    if let Some(i) = town {
        let p = explore::Place::new(seed, None, Path { ring, ..home.clone() });
        let l = p.land.as_ref().unwrap();
        let place = &inf_life::folk::places(l, Some(explore::arrive(l, 3)))[i];
        let frame = inf_life::town::orientation(place.dir, place.seed);
        let back = frame.rot(inf_core::V3::Z);
        let offset: f64 = std::env::var("OFFSET").ok().and_then(|v| v.parse().ok()).unwrap_or(8.5);
        home.spot = Some((place.dir + back * (offset / l.radius)).norm());
        face = Some(back * -1.0);
    }
    println!("{home:?}");
    let mut next = 0;
    for (n, s) in a[5..].iter().enumerate() {
        let f: Vec<f64> = s.split_whitespace().map(|v| v.parse().unwrap()).collect();
        let mut x = Explorer::new(seed, None);
        x.here = explore::Place::new(seed, None, Path { ring, ..home.clone() });
        let lat = f[0] < 9.0;
        let goal = x.frame(&Path { spot: None, body: home.body.filter(|_| f[0] < 9.6), star: home.star.filter(|_| f[0] < 14.5), ..home.clone() }, tan[0].min(tan[1]));
        if let Some(q) = goal.rot { x.rot = q }
        if f[0] < -0.4 { x.rot = explore::facing(explore::diagonal(), inf_core::V3::Y) }
        x.lg = f[0];
        if let Some(y) = f.get(3) { x.years = *y }
        if lat && let (Some(l), Some(dir)) = (&x.here.land, home.spot) && f[0] < (l.radius * 0.8).log10() && f[0] > -1.0 {
            let fwd = face.map_or_else(|| dir.any_perp(), |a| (a - dir * a.dot(dir)).norm());
            let mut t = Feet { dir, fwd, pitch: 0.0, ground: 0.0 };
            t.turn(f.get(1).copied().unwrap_or(0.0));
            t.pitch = f.get(2).copied().unwrap_or(0.0);
            t.ground = explore::level(l, dir, 1.0);
            x.feet = Some(t)
        }
        else { x.rot = Quat::axis_angle(inf_core::V3::Y, f.get(1).copied().unwrap_or(0.0)) * Quat::axis_angle(x.axes()[0], f.get(2).copied().unwrap_or(0.0)) * x.rot }
        // Pitch 9: along the disc of the galaxy, `yaw` away from its centre.
        if f.get(2) == Some(&9.0) && let Some(g) = &x.here.galaxy {
            let to = inf_renderer::deep::in_disc(g, x.here.star(x.age) * -1.0).norm();
            let side = g.tilt.cross(to).norm();
            let (s, c) = f[1].sin_cos();
            x.rot = explore::facing((to * c + side * s) * -1.0, g.tilt);
        }
        if f.get(3).is_none() && let Some(dir) = home.spot { x.years = x.morning(if std::env::var_os("NIGHT").is_some() { dir * -1.0 } else { dir }) }
        let t0 = std::time::Instant::now();
        let mut jobs = std::collections::VecDeque::new();
        // Until everything has arrived that was asked for.
        let mut fetch = |x: &mut Explorer, c: &mut Canvas, r: &mut Display, least: usize| for i in 0..400 {
            x.pace = 0.0;
            let lg = x.lg;
            x.step(1.0 / 30.0, &Default::default());
            x.lg = lg;
            c.tend(x, r, tier, tan, &mut |t| { next += 1; jobs.push_back((next, t)); next });
            if jobs.is_empty() && i > least { break }
            let list: Vec<_> = jobs.drain(..).collect();
            let done: Vec<_> = std::thread::scope(|s| { let hs: Vec<_> = list.iter().map(|(id, t)| s.spawn(move || (*id, work::run(t)))).collect(); hs.into_iter().map(|h| h.join().unwrap()).collect() });
            for (id, mut d) in done { c.done(x, r, id, &mut d); }
        };
        fetch(&mut x, &mut c, &mut r, 95);
        if let Some(y) = std::env::var("YEAR").ok().and_then(|v| v.parse().ok()) {
            c.folk.go(y);
            fetch(&mut x, &mut c, &mut r, 2);
        }
        // Animals have been about for a while.
        let live: f64 = std::env::var("LIVE").ok().and_then(|v| v.parse().ok()).unwrap_or(6.0);
        for _ in 0..(live * 20.0) as usize { c.live(&x, 0.05) }
        if let Some(i) = town {
            fetch(&mut x, &mut c, &mut r, 1);
            if let Some(v) = &c.wild.town {
                let t = &v.plan;
                let era = explore::folk::Era { world: c.folk.world(), year: c.folk.year(), signs: vec![] };
                println!("town {i}, year {:.0}, age {}, pop {:.1}k, {} homes, {} ruins, {} walking, {:?}, first {:?}", era.year, t.age, t.population, t.homes, t.ruins, v.walkers.len(), t.plots.first().map(|p| p.house), t.first);
                println!("address {}", inf_game::app::explore::code(&x.address(), Some(&era)));
            }
        }
        if let (Some(f), Some(h)) = (&c.beasts.fauna, &c.beasts.herd) { for (i, k) in f.kinds.iter().enumerate() { println!("  {} {} {:.2} kg, {} there", if k.lives() { ' ' } else { '×' }, k.title(), k.form.mass, h.beasts.iter().filter(|b| b.kind as usize == i).count()) } }
        // Goes to see one of them: MEET is its way of life, the yaw says from which side.
        if let Some(k) = std::env::var("MEET").ok().and_then(|v| v.parse::<u8>().ok()) && let (Some(h), Some(l), Some(t)) = (&c.beasts.herd, x.here.land.clone(), x.feet) {
            let far = |b: &&inf_life::herd::Beast| (h.place(b.at) - t.dir).len();
            if let Some(b) = h.beasts.iter().filter(|b| b.kind == k).min_by(|a, b| far(a).total_cmp(&far(b))) {
                let q = &h.habits[k as usize].form;
                let d = std::env::var("FAR").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0) * (2.2 * (q.shoulder() + q.neck) + 1.3 * (q.trunk + 0.5 * q.tail) + 0.4) * b.grown;
                let [fw, up, rt] = h.axes(b);
                let (s, co) = f[1].sin_cos();
                let side = fw * co + rt * s;
                let dir = (h.place(b.at) + side * (d / l.radius)).norm();
                let look = side * -1.0;
                let mut n = Feet { dir, fwd: (look - dir * look.dot(dir)).norm(), pitch: 0.0, ground: explore::level(&l, dir, 0.5) };
                let eye = (x.lg.exp2().max(0.0)).max(1.62);
                n.pitch = ((h.floor(b) + b.high + 0.75 * q.shoulder() * b.grown - n.ground - eye) / d).atan() + 0.02;
                println!("  {:?} {:?} up {up:?}", b.mood, h.act(b));
                x.feet = Some(n);
                x.lg = x.lg.min(1.62f64.log10());
                x.seed = None;
                fetch(&mut x, &mut c, &mut r, 20);
                x.seed = None;
            }
        }
        let t1 = std::time::Instant::now();
        let sizes: std::collections::BTreeMap<u8, usize> = c.around().iter().fold(Default::default(), |mut m, t| { *m.entry(t.level).or_default() += 1; m });
        r.ui().begin(w as f32, h as f32, 1.0);
        let (layers, look) = c.layers(&x, &mut r, tier, tan, 40.0);
        let names: Vec<_> = layers.iter().map(|l| match l { Layer::Web(v) => format!("web {:.2}", v.fade), Layer::Galaxy(v) => format!("galaxy {:.2}", v.fade), Layer::Isles(v) => format!("isles {:.2}", v.fade), Layer::Space(v) => format!("space sky {:.2} balls {} lines {} specks {}", v.sky, v.balls.len(), v.lines.len(), v.specks.len()), Layer::Land(v) => format!("land {:.2} tiles {}", v.fade, v.tiles.len()), Layer::Crystal(v) => format!("crystal {:.2}/{:.2}", v.fade, v.solid), Layer::Beads(v) => format!("beads {:.2} n {}", v.fade, v.beads.len()), Layer::Cloud(v) => format!("cloud {:.2}", v.fade), Layer::Room(..) => "room".into() }).collect();
        let list = layers.len();
        let k = std::time::Instant::now();
        r.hardware_mut().unwrap().render_to(&Frame { layers: &layers, look, mirror: false }, &v);
        let px = r.hardware().unwrap().gpu.read(&tex);
        let wild = c.wild.count();
        println!("beasts {:?} sun {:.2}", c.beasts.count(), x.feet.map_or(0.0, |t| explore::beasts::sun_of(&x).dot(t.dir)));
        println!("wild {wild:?}, {} triangles, tile sizes {:?}", r.land().wild.drawn.get(), sizes);
        println!("{n:2} lg {:6.2} {} layers {list} {names:?} tiles {} ready {:?} compose {:?} draw {:?}", x.lg, x.stage().name(), r.land().count(), t1 - t0, k - t1, k.elapsed());
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(format!("{}/{n:02}.png", a[1])).unwrap()), w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&px).unwrap();
    }
}
