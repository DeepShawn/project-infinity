//! The control explicitly asks for the home galaxy in the same renderer.
//! Compare actual output bytes, camera inputs, time and the moving universe.
//! Neither the exposure nor the number of simulated particles is a budget knob.
use super::*;
use inf_renderer::{
    Frame, Gpu, Quality,
    wgpu::{Backends, Instance, InstanceDescriptor},
};
use inf_spacetime::World as _;
use std::{collections::HashSet, time::Instant};

const FONT: &[u8] = include_bytes!("../../../../assets/fonts/infinity.otf");
const TAN: [f64; 2] = [0.31, 0.62];

#[test]
#[ignore = "Requires a graphics adapter. Read back the star discs with and without the invisible sky."]
fn invisible_sky_matches_forced_draws() {
    let mut desc = InstanceDescriptor::new_without_display_handle();
    desc.backends = match std::env::var("INFINITY_TERRAIN_GPU").as_deref() {
        Ok("gl") => Backends::GL,
        Ok("vulkan") => Backends::VULKAN,
        Ok("metal") => Backends::METAL,
        Ok("dx12") => Backends::DX12,
        Err(_) => Backends::all(),
        _ => panic!("unknown device backend"),
    };
    let gpu = pollster::block_on(Gpu::new(&Instance::new(desc), None, 180, 360)).unwrap();
    println!("Clash {} {}", gpu.caps.backend, gpu.caps.name);
    let mut r = Display::new(gpu, FONT, Quality::NORMAL).unwrap();
    let canvas = r.hardware().unwrap().gpu.canvas();
    let out = canvas.create_view(&Default::default());
    let spec = Recipe::new(scenes::find("clash").unwrap(), 1, 300);
    let (mut current, mut reference) = (Painter::new(), Painter::new());
    let mut observed = Vec::new();
    let mut warm = [0., 0.];
    // Run both orders on request. A warm cubemap must also remain invisible.
    let force_first = match std::env::var("INFINITY_CLASH_FIRST").as_deref() {
        Ok("force") => true,
        Err(_) | Ok("skip") => false,
        _ => panic!("expected skip or force"),
    };
    println!("Clash forced first {force_first}");
    for (round, pass) in if force_first { [1, 0] } else { [0, 1] }
        .into_iter()
        .enumerate()
    {
        r.forget_galaxies();
        let p = if pass == 0 {
            &mut current
        } else {
            &mut reference
        };
        let mut world = World::new(spec, 1);
        let eye = Eye::new(&spec, world.now());
        for frame in 0..10 {
            let start = Instant::now();
            if frame > 0 {
                world.live(1. / 30.);
            }
            p.watch(&world, 1. / 30.);
            if pass == 1 {
                p.tend_sky(&world, &mut r, 7);
            }
            p.tend(&world, &eye, &mut r, TAN, 7, &mut |_| {
                panic!("unexpected surface")
            });
            let (layers, look) = p.layers(
                &world,
                &eye,
                &r,
                TAN,
                17.8 + frame as f64 / 30.,
                None,
                &Plan::default(),
            );
            let Layer::Space(view) = &layers[0] else {
                panic!("expected space")
            };
            assert_eq!(view.sky, 0.);
            assert!(view.stars.is_none() && view.balls.is_empty());
            let stars = view.specks.len();
            assert_eq!(world.now().bodies.len(), 2);
            assert_eq!(world.now().dust.len(), 300);
            assert_eq!(stars, 602);
            let hash = world.now().hash();
            r.hardware_mut().unwrap().render_to(
                &Frame {
                    layers: &layers,
                    look,
                    mirror: false,
                },
                &out,
            );
            let pixels = r.hardware().unwrap().gpu.read(&canvas);
            if frame > 0 {
                warm[pass] += start.elapsed().as_secs_f64() * 1000.;
            }
            assert_eq!(pixels.len(), 180 * 360 * 4);
            assert_eq!(r.cached().1, pass);
            assert_eq!(world.tick(), frame as u64);
            if round == 0 {
                observed.push((pixels, stars, hash));
                continue;
            }
            let (expected, number, digest) = &observed[frame];
            assert_eq!((stars, hash), (*number, *digest));
            let changed = pixels
                .chunks_exact(4)
                .zip(expected.chunks_exact(4))
                .filter(|(a, b)| a != b)
                .count();
            let colors = pixels.chunks_exact(4).collect::<HashSet<_>>().len();
            assert!(colors > 30);
            println!(
                "Clash frame {frame} hash {hash:016x} specks {stars} colors {colors} changed {changed}"
            );
            assert_eq!(changed, 0);
        }
    }
    assert!(observed.windows(2).all(|p| p[0].2 != p[1].2));
    assert!(observed.windows(2).any(|p| p[0].0 != p[1].0));
    assert!(current.galaxy.is_none() && current.sky.is_none());
    assert!(reference.galaxy.is_some() && reference.sky.is_some());
    println!("Clash elapsed ms, nine warm frames [skip, force] {warm:.2?}");

    // Do not permanently disable the ordinary sky, even after a cache trim.
    r.forget_galaxies();
    current.lost();
    visit_new_planet(&mut r, spec);
    for (id, count) in [("clash", 0), ("eight", 1)] {
        let recipe = Recipe::new(scenes::find(id).unwrap(), 1, 300);
        let w = World::new(recipe, 1);
        current.clear();
        current.tend(&w, &Eye::new(&recipe, w.now()), &mut r, TAN, 7, &mut |_| {
            panic!("unexpected surface")
        });
        assert_eq!(r.cached().1, count);
    }
}

/// A wide universe may still have nearby worlds added by hand. Exercise
/// the actual command, worker and atlas upload, including recovery after invalidating cached maps.
fn visit_new_planet(r: &mut Display, recipe: Recipe) {
    let mut w = World::new(recipe, 1);
    let mut eye = Eye::new(&recipe, w.now());
    let ocean = Tool::Make(BodyKind::Ocean);
    let mass = ocean.range(eye.d(), &w.unit).1;
    let put = make(&w, &eye, ocean, mass, V3::ZERO, V3::ZERO, 13).unwrap();
    assert_eq!(w.act(put), Acted::Done);
    let body = w.now().bodies.last().unwrap();
    assert_eq!(body.kind, BodyKind::Ocean);
    eye.lg = m::log10(body.radius * 5.0);
    let mut painter = Painter::new();
    let canvas = r.hardware().unwrap().gpu.canvas();
    let out = canvas.create_view(&Default::default());
    let snapshot = |p: &mut Painter, r: &mut Display, textured: bool| {
        let (layers, look) = p.layers(&w, &eye, r, TAN, 1., None, &Plan::default());
        let Layer::Space(view) = &layers[0] else {
            panic!("expected space")
        };
        assert_eq!(view.sky, 0.);
        assert!(view.stars.is_none());
        assert_eq!(view.balls.len(), 1);
        if textured {
            assert!(matches!(view.balls[0].kind, space::Kind::Ground));
        } else {
            assert!(matches!(view.balls[0].kind, space::Kind::Bare));
        }
        r.hardware_mut().unwrap().render_to(
            &Frame {
                layers: &layers,
                look,
                mirror: false,
            },
            &out,
        );
        r.hardware().unwrap().gpu.read(&canvas)
    };
    let mut last = None;
    let initial = (w.tick(), w.now().hash());
    let epoch = r.atlas_epoch();
    for id in 1..=4 {
        let mut request = None;
        painter.tend(&w, &eye, r, TAN, 7, &mut |task| {
            assert!(request.replace(task).is_none());
            id
        });
        let task = request.expect("expected the ocean chart");
        assert!(matches!(task, Task::Globe { look:13, kind, .. } if kind == BodyKind::Ocean as u8));
        let before = snapshot(&mut painter, r, false);
        let mut chart = crate::app::work::run(&task);
        // Simulate a worker completing after the old atlas was evicted.
        // No intermediate call to tend() or layers() is permitted here.
        if id == 2 {
            r.trim();
            r.trim();
            assert_eq!(r.atlas_size(), (0, 0));
            assert_ne!(painter.atlas_epoch, r.atlas_epoch());
            assert_eq!(painter.jobs.len(), 1);
        }
        assert!(painter.done(r, id, &mut chart));
        assert_eq!(painter.atlas_epoch, r.atlas_epoch());
        assert!(painter.jobs.is_empty());
        assert_eq!(painter.slots.len(), 1);
        painter.tend(&w, &eye, r, TAN, 7, &mut |_| panic!("duplicate map"));
        assert_eq!(r.cached().1, 0);
        let after = snapshot(&mut painter, r, true);
        let changed = before
            .chunks_exact(4)
            .zip(after.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!((w.tick(), w.now().hash()), initial);
        if id < 3 {
            println!("Clash ocean chart {id} different pixels {changed}");
        } else {
            println!("Clash pressure chart {id} different pixels {changed}");
        }
        assert!(changed > 1000);
        if let Some(previous) = last.replace(after) {
            assert!(last.as_ref() == Some(&previous), "recovered chart changed");
        }
        match id {
            1 => painter.lost(), // switching scenes invalidates every index
            2 | 3 => {
                r.trim();
                assert_eq!(r.atlas_size(), (0, 0));
                assert_eq!(r.atlas_epoch(), epoch.wrapping_add(id));
                // Layers can be requested before the next tend(). Both
                // entry points must invalidate the dead layer number.
                if id == 2 {
                    assert!(snapshot(&mut painter, r, false) == before);
                    assert!(painter.slots.is_empty());
                }
            }
            _ => {}
        }
    }
    assert_eq!(r.atlas_size(), (0, space::CHARTS));
    println!("Clash atlas restored 3 times without advancing the clock");
}
