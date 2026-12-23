//! Tells what happens in the scenes of the sandbox: `story <scene> <seconds> [seed] [grains]`.
use inf_game::sandbox::scenes::*;
use inf_physics::cosmos::*;
use inf_spacetime::World;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let q = Recipe::new(find(&a[1]).expect("scene"), a.get(3).map_or(5, |s| s.parse().unwrap()), a.get(4).map_or(3000, |s| s.parse().unwrap()));
    let mut c = q.build();
    let secs: u32 = a[2].parse().unwrap();
    let t = std::time::Instant::now();
    let mut n = [0usize; 7];
    let mut worst = 0.0f64;
    for k in 0..=secs * 60 {
        if k % (secs * 60 / 8).max(1) == 0 {
            let big: Vec<String> = { let mut v: Vec<&Body> = c.bodies.iter().collect(); v.sort_by(|a, b| b.mass.total_cmp(&a.mass)); v.iter().take(5).map(|b| format!("{:?} {:.2e} r{:.1e} |{:.3e}|", b.kind, b.mass, b.radius, (b.pos - v[0].pos).len())).collect() };
            println!("{:5.1}s {:9.3e} yr bodies {:3} dust {:5} sub {:2} imp {} bnc {} abs {} tide {}  {}", k as f64 / 60.0, c.years, c.bodies.len(), c.dust.len(), c.substeps, n[0], n[1], n[2], n[3], big.join("  "));
        }
        let s = std::time::Instant::now();
        c.tick(&Input { dt: q.scene().rate / 60.0, cmds: vec![] });
        worst = worst.max(s.elapsed().as_secs_f64());
        for e in &c.events { n[match e { Event::Impact { .. } => 0, Event::Bounce { .. } => 1, Event::Absorb { .. } | Event::HolesMerge { .. } => 2, Event::TidalBreak { .. } => 3, Event::Ignite { .. } => 4, Event::Collapse { .. } => 5 }] += 1 }
    }
    println!("{} ms per tick, worst {:.1}", t.elapsed().as_secs_f64() * 1000.0 / (secs * 60) as f64, worst * 1000.0);
}
