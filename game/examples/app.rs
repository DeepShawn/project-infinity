//! Plays the whole game without a window: `app w h [size] 'wait 3' 'tap 100 200' 'shot out.png' …`
use inf_game::{app::{App, Caps, Event, Key, Profile, Quiet}, levels::STAGES};
use inf_renderer::Gpu;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (w, h): (f32, f32) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let dpr: f32 = std::env::var("DPR").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let (width, height) = ((w * dpr) as u32, (h * dpr) as u32);
    let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/fonts/infinity.otf")).unwrap();
    let mut host = Quiet { caps: Caps { mouse: false, phone: true, motion: true, threads: 0, memory: 6.0, platform: "test".into(), ..Default::default() }, ..Default::default() };
    if let Ok(p) = std::env::var("PROFILE") { host.kept.insert("profile".into(), std::fs::read(p).unwrap()); }
    // A player who has already learnt every law.
    if std::env::var("ALL").is_ok() { let mut p = Profile::default(); for s in STAGES { p.solve(s.id, 600, 1); } p.told = !0; host.kept.insert("profile".into(), p.store()); }
    let mut app = if std::env::var_os("PAPER").is_some() {
        App::paper(width, height, &font, Box::new(host))
    } else {
        let g = pollster::block_on(Gpu::headless(width, height)).unwrap();
        App::new(g, &font, Box::new(host))
    }.unwrap();
    if let Some(q) = std::env::var("TIER").ok().and_then(|v| v.parse::<u8>().ok()) { app.gov.choose(q); let q = app.gov.quality(); app.r.set_quality(q) }
    app.resize(w, h, dpr, [0.0; 4]);
    let tex = app.r.hardware().map(|r| r.gpu.canvas());
    app.out = tex.as_ref().map(|t| t.create_view(&Default::default()));
    let step = 1.0 / 30.0;
    for c in &a[3..] {
        let v: Vec<&str> = c.split_whitespace().collect();
        let f = |i: usize| v.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
        let run = |app: &mut App, s: f32| { for _ in 0..(s / step).ceil() as u32 { app.gov.reset(); app.frame(step) } };
        match v[0] {
            "wait" => run(&mut app, f(1)),
            // The same without drawing, which is much faster.
            "pass" => for _ in 0..(f(1) / step).ceil() as u32 { app.live(step) },
            // A control by its name.
            "touch" => { app.live(0.0); let q = app.spot(v[1]).unwrap_or_else(|| panic!("no {}", v[1])); let (x, y) = (q[0] + 0.5 * q[2], q[1] + 0.5 * q[3]); app.event(Event::Down { id: 1, x, y, mouse: false, button: 0 }); app.live(step); app.event(Event::Up { id: 1, x, y }); app.live(step) }
            "type" => { for c in c[5..].chars() { app.event(Event::Char(c)); app.live(0.0) } }
            "say" => { app.event(Event::Text(Some(c[4..].replace("\\n", "\n")))); app.live(0.0) }
            "peek" => println!("{}", app.peek()),
            // Stands on the first living world of a universe: seed, height as a power of ten, yaw, pitch.
            "land" => {
                use inf_game::explore::{self, path::*};
                let seed = f(1) as u64;
                let (s, r) = universe(seed, 0, None);
                let home = explore::cradle(s, &r);
                let mut x = explore::Explorer::at(&Address { seed, rules: None, path: home.clone(), outer: vec![], lg: f(2) as f64, rot: inf_core::Quat::ID, years: 0.0, age: 0.0, fwd: home.spot.unwrap().any_perp(), pitch: f(4) as f64 });
                x.years = x.morning(home.spot.unwrap());
                if let Some(t) = &mut x.feet { t.turn(f(3) as f64) }
                let a = x.address();
                println!("{}", inf_game::app::explore::code(&a, None));
                assert!(app.link(&inf_game::app::explore::code(&a, None)));
            }
            "probe" => println!("{} {}", v[1], app.probe(v[1])),
            // Touches the largest animal in the picture.
            "meet" => { app.live(0.0); let q = app.peek(); let i = q.find("\"beast\":[").expect("nobody here") + 9; let p: Vec<f32> = q[i..i + q[i..].find(']').unwrap()].split(',').map(|v| v.parse().unwrap()).collect(); let (x, y) = (p[0] * w, p[1] * h); println!("touch {x:.0} {y:.0}"); app.event(Event::Down { id: 1, x, y, mouse: false, button: 0 }); app.live(step); app.event(Event::Up { id: 1, x, y }); app.live(step) }
            "tap" => { app.event(Event::Down { id: 1, x: f(1), y: f(2), mouse: false, button: 0 }); app.frame(step); app.event(Event::Up { id: 1, x: f(1), y: f(2) }); app.react(); app.frame(step) }
            "hold" => { app.event(Event::Down { id: 1, x: f(1), y: f(2), mouse: false, button: 0 }); run(&mut app, f(3)); app.event(Event::Up { id: 1, x: f(1), y: f(2) }); app.react() }
            "drag" => {
                let n = (f(5) / step).ceil().max(1.0) as u32;
                let id = if v.len() > 6 { f(6) as i64 } else { 2 };
                app.event(Event::Down { id, x: f(1), y: f(2), mouse: false, button: 0 });
                for i in 1..=n { let k = i as f32 / n as f32; app.event(Event::Move { id, x: f(1) + (f(3) - f(1)) * k, y: f(2) + (f(4) - f(2)) * k }); app.frame(step) }
                if v.len() <= 7 { app.event(Event::Up { id, x: f(3), y: f(4) }) }
            }
            "spread" => { for id in [3, 4] { let s = if id == 3 { -1.0 } else { 1.0 }; app.event(Event::Down { id, x: f(1) + s * f(3), y: f(2), mouse: false, button: 0 }) } let n = (f(5) / step).ceil() as u32; for i in 1..=n { let r = f(3) + (f(4) - f(3)) * i as f32 / n as f32; for id in [3, 4] { let s = if id == 3 { -1.0 } else { 1.0 }; app.event(Event::Move { id, x: f(1) + s * r, y: f(2) }) } app.frame(step) } for id in [3, 4] { app.event(Event::Up { id, x: 0.0, y: 0.0 }) } }
            "key" => { let k = Key::named(v[1]).expect("key"); app.event(Event::Key { key: k, down: true }); run(&mut app, f(2).max(step)); app.event(Event::Key { key: k, down: false }) }
            "shot" => {
                let px = match &tex {
                    Some(t) => app.r.hardware().unwrap().gpu.read(t),
                    None => app.r.pixels().unwrap().to_vec(),
                };
                let (width, height) = app.r.extent();
                let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(v[1]).unwrap()), width, height);
                e.set_color(png::ColorType::Rgba);
                e.set_depth(png::BitDepth::Eight);
                e.write_header().unwrap().write_image_data(&px).unwrap();
                println!("{} on {}", v[1], app.screen());
            }
            x => panic!("unknown command {x}"),
        }
    }
}
