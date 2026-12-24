use inf_life::fauna::*;
use inf_universe::{rules::Rules, system::System};
fn main() {
    let rules = Rules::home();
    let mut n = 0;
    for s in 1.. {
        let sys = System::new(s, &rules);
        let Some(i) = sys.garden() else { continue };
        let p = &sys.planets[i];
        let r = p.land.radius / 6.371e6;
        let g = p.mass / inf_universe::system::EARTH / (r * r);
        let t = std::time::Instant::now();
        let f = Fauna::of(&p.land, g, &[]);
        println!("— {} g {:.2} {:.0} K air {:.2} wet {:.2} trees {:.0} m, {:?}", p.land.name, g, f.world.temp, f.world.air, f.world.wet, f.world.crown.1, t.elapsed());
        for (i, k) in f.kinds.iter().enumerate() { let a = f.back(i, 0.0).0; println!("  {}{} {:.2} kg (was {:.2}) {:.0} Hz tube {:.0} Hz | {}", if k.lives() { ' ' } else { '×' }, k.title(), k.form.mass, a.mass, k.song(&f.world).pitch, k.song(&f.world).tube, f.reasons(i).iter().take(2).map(|r| format!("{} [{:.2}]", r.tell(), r.worth)).collect::<Vec<_>>().join(" ")) }
        n += 1; if n > 7 { break }
    }
}
