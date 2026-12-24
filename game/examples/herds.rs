//! How long animals take: a second of their lives, and the bending of all their bones for one picture.
use inf_core::V3;
use inf_game::explore::cradle;
use inf_life::{body::{Frame, Pose}, fauna::Fauna, herd::{Herd, Posts, Scene}};
use inf_universe::rules::Rules;
use std::time::Instant;
fn main() {
    println!("seed  evolution   animals   one step    all bones");
    for seed in 1..=6u64 {
        let p = cradle(seed, &Rules::home());
        let x = inf_game::explore::Explorer::at(&inf_game::explore::path::Address { seed, rules: None, path: p.clone(), outer: vec![], lg: 0.25, rot: inf_core::Quat::ID, years: 0.0, age: 0.0, fwd: V3::X, pitch: 0.0 });
        let l = x.here.land.as_ref().unwrap();
        let t = Instant::now();
        let f = Fauna::of(l, 1.0, &[6.0, 2.0, 0.5, 0.3]);
        let born = t.elapsed();
        let mut h = Herd::new(l, &f, p.spot.unwrap());
        let posts = Posts::default();
        let s = Scene { land: l, fauna: &f, posts: &posts, sun: 0.6, guest: None };
        for _ in 0..40 { h.tend(&s, p.spot.unwrap(), p.spot.unwrap().any_perp()) }
        for _ in 0..40 { h.step(&s, 0.05) }
        let t = Instant::now();
        for _ in 0..200 { h.step(&s, 0.05) }
        let step = t.elapsed() / 200;
        let frames: Vec<Frame> = f.kinds.iter().map(|k| k.frame()).collect();
        let mut out = Pose::default();
        let t = Instant::now();
        for _ in 0..20 { out.clear(); for b in &h.beasts { frames[b.kind as usize].pose(&h.act(b), 1.0, &mut out) } }
        println!("{seed:4}  {:7.1} ms  {:7}  {:7.3} ms  {:7.3} ms", born.as_secs_f64() * 1e3, h.beasts.len(), step.as_secs_f64() * 1e3, t.elapsed().as_secs_f64() * 1e3 / 20.0);
    }
}
