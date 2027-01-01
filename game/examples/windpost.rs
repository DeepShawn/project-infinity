//! Replay the same drawn signature against six historical city rasters.
//! Export complete direction masks so an independent link-based solver
//! can check every transition, including an intentionally wrong return.
use inf_core::save::Save;
use inf_game::{
    fix::Pair,
    foldway::Crossings,
    parallax::VISITS,
    windpost::{Phase, Street, TURN, Wind, airmail::Postcard},
};
use inf_physics::ink::{MARKS, PAGE, WIDTH};
use std::io::{self, Write};

fn step(w: &mut impl Write, f: &Wind) -> io::Result<()> {
    write!(w, "T {} {} {} ", f.time(), f.recovered(), f.mass())?;
    let mut row = [0; 2 * PAGE];
    for (b, v) in row.iter_mut().zip(f.slots()) {
        *b = b'!' + v;
    }
    w.write_all(&row)?;
    if f.blue() > 0 {
        w.write_all(b" ")?;
        for (b, v) in row.iter_mut().zip(f.dye().unwrap()) {
            *b = b'!' + v;
        }
        w.write_all(&row)?;
    }
    writeln!(w)
}

fn exchange(mut f: Wind, pair: impl Fn() -> [Street; 2]) -> (Wind, String) {
    // The first artist traces the signature. Only the received code is
    // allowed to enter the second copy of the postcard.
    let code = f.postcard().unwrap().save().to_code();
    f = Postcard::read(&Save::from_code(&code, &[]).unwrap())
        .unwrap()
        .unfold(pair())
        .unwrap();
    for _ in 0..TURN {
        assert!(f.tick());
    }
    assert!((0..MARKS).any(|n| f.set(n) && f.aligned() == f.read().paper));
    assert!(f.invert());
    for _ in 0..TURN {
        assert!(f.tick());
    }
    assert!(f.reply());
    assert!(f.stroke([10, 9], [36, 35]) && f.stroke([36, 9], [10, 35]));
    let code = f.postcard().unwrap().save().to_code();
    let card = Postcard::read(&Save::from_code(&code, &[]).unwrap()).unwrap();
    (card.unfold(pair()).unwrap(), code)
}

fn main() -> io::Result<()> {
    let reply = std::env::args().nth(1).as_deref() == Some("--reply");
    let mut out = io::BufWriter::new(io::stdout().lock());
    for (site, v) in VISITS.into_iter().enumerate() {
        let (x, h, _) = v.reconstruct().unwrap();
        let land = x.here.land.as_ref().unwrap();
        let p = Pair::find(site, land.seed, land.radius, &h).unwrap();
        let towns = Crossings::at(&p, &h).unwrap();
        for a in 0..2 {
            let mut f = Wind::new(Street::pair(&p, &towns));
            if a == usize::from(!reply) {
                assert!(f.other())
            }
            let mut message = String::new();
            if reply {
                (f, message) = exchange(f, || Street::pair(&p, &towns));
            }
            assert_eq!(f.side(), a);
            let town = &towns.cities[a];
            let street = f.street();
            writeln!(
                out,
                "C {site} {a} {} {} {} {} {} {WIDTH} {TURN}",
                street.name,
                street.year,
                street.homes,
                town.seed,
                town.plots.len()
            )?;
            for q in &town.plots {
                let d = q.bounds();
                let u = q.turn.rot(inf_core::V3::X);
                let v = q.turn.rot(inf_core::V3::Z);
                writeln!(
                    out,
                    "B {:.17e} {:.17e} {:.17e} {:.17e} {:.17e} {:.17e} {:.17e} {:.17e}",
                    q.at.x, q.at.z, u.x, u.z, v.x, v.z, d.x, d.z
                )?;
            }
            write!(out, "M ")?;
            for &b in &street.solid {
                write!(out, "{}", u8::from(b))?;
            }
            writeln!(out)?;
            if reply {
                writeln!(out, "P {message}")?;
            } else {
                assert!(f.send());
            }
            step(&mut out, &f)?;
            for stage in [Phase::Outward, Phase::Return, Phase::Retry, Phase::Return] {
                match stage {
                    Phase::Outward => (),
                    Phase::Retry => assert!(f.retry()),
                    _ => {
                        if f.trials() > 0 {
                            let k = (0..MARKS)
                                .find(|&n| f.set(n) && f.aligned() == f.read().paper)
                                .unwrap();
                            assert!(f.set(k));
                        }
                        assert!(f.invert());
                    }
                }
                writeln!(out, "A {stage:?} {}", f.gate())?;
                for _ in 0..TURN {
                    assert!(f.tick());
                    step(&mut out, &f)?;
                }
                let c = f.read();
                write!(out, "F")?;
                for x in c.paper.into_iter().chain(c.street) {
                    write!(out, " {x}")?
                }
                writeln!(out)?;
            }
            assert!(f.solved());
        }
    }
    Ok(())
}
