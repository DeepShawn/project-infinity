//! Independent angular inputs and observed areas for the three fixed streets.
use inf_core::V3;
use inf_game::{
    app::work::{self, Done},
    explore::Explorer,
    tide::{BODY, MOON, SYSTEM},
    umbra::{self, LAST, Network, Plate, years},
};
use inf_universe::{
    eclipse::Sunlight,
    rules::Rules,
    system::{AU, System, Where},
};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let Done::Folk(h, _) = work::run(&umbra::history(false)) else {
        panic!()
    };
    let n = Network::new(&h).unwrap();
    let rules = Rules::home();
    let system = System::new(SYSTEM, &rules);
    let sun = Where::Star(system.sun() as u8);
    let body = system.planet(BODY).unwrap();
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(
        out,
        "S {:.17e} {:.17e} {:.17e}",
        system.radius(sun),
        system.radius(MOON),
        body.radius()
    )?;
    let mut eyes = [V3::ZERO; 3];
    for (i, eye) in eyes.iter_mut().enumerate() {
        let (a, _) = n.street(Plate::default(), i).unwrap();
        let x = Explorer::at(&a);
        *eye = x.land_eye();
        writeln!(
            out,
            "P {i} {} {:.17e} {:.17e} {:.17e}",
            n.sites[i].name, eye.x, eye.y, eye.z
        )?;
    }
    for t in 0..=LAST {
        let time = years(t);
        let frame = system.turn(BODY, time, &rules).conj();
        let centre = system.place(BODY, time, &rules);
        let [a, b] = [sun, MOON].map(|p| frame.rot(system.place(p, time, &rules) - centre));
        writeln!(
            out,
            "T {t} {:.17e} {:.17e} {:.17e} {:.17e} {:.17e} {:.17e}",
            a.x, a.y, a.z, b.x, b.y, b.z
        )?;
        for (i, p) in eyes.iter().enumerate() {
            let light = Sunlight::at(&system, &rules, BODY, time, *p).unwrap();
            let (who, d) = light.shade.unwrap();
            assert_eq!(who, MOON);
            let at = *p * (1. / AU);
            assert!(((a - at).norm() - light.sun).len() < 1e-13);
            let (r, _, m) = light.chords();
            writeln!(
                out,
                "E {i} {:.17e} {:.17e} {:.17e} {:.17e} {:.17e} {:.17e}",
                r, m, d.view.centre[0], d.view.centre[1], d.view.covered, d.view.altitude
            )?;
        }
    }
    Ok(())
}
