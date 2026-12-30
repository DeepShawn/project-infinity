//! Emit chosen physical return points for an independent light-cone check.
//! This uses the same ephemeris as the observation deck and does not read
//! a stored solution. The last block uses straight-line analytic receivers.
use inf_core::V3;
use inf_game::parallax::{NIGHTS, VISITS, library::Shelf, roll::Card};
use inf_universe::repeater::Repeater;
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for (site, v) in VISITS.into_iter().enumerate() {
        let (x, h, p) = v.reconstruct().unwrap();
        let system = x.here.system.as_ref().unwrap();
        let body = x.here.path.body.unwrap();
        let dir = h.places[v.city].dir;
        let receiver = |t| {
            system.place(body, t, &x.here.rules)
                + system.turn(body, t, &x.here.rules).rot(dir).norm() * system.radius(body)
        };
        writeln!(
            out,
            "S {site} {} {} {} {} {} {}",
            p.city, p.interval[0], p.interval[1], p.target.x, p.target.y, p.target.z
        )?;
        for a in 0..NIGHTS {
            for b in 0..NIGHTS {
                let Some(pair) = p.pair(a, b) else { continue };
                let card = Card {
                    site,
                    record: Some([a as u8, b as u8, (pair.range * 10.).round() as u8]),
                };
                let r = card.replay(&p).unwrap();
                let s = Shelf::focus(site, &x, &h, &p, r).unwrap();
                let d = s.reflector;
                writeln!(
                    out,
                    "P {a} {b} {} {} {} {} {}",
                    s.light.len(),
                    p.nights[0][a].years,
                    d.x,
                    d.y,
                    d.z
                )?;
                for leg in &s.light {
                    assert_eq!(receiver(leg.departure), leg.start);
                    assert_eq!(receiver(leg.arrival), leg.finish);
                    write!(
                        out,
                        "L {} {} {}",
                        leg.departure, leg.reflection, leg.arrival
                    )?;
                    // Check the sign of the residual 1/10 second on each side
                    // of the event, using actual positions from the orbit.
                    let dt = 0.1 / 31557600.;
                    for r in [
                        leg.start,
                        leg.finish,
                        receiver(leg.arrival - dt),
                        receiver(leg.arrival + dt),
                    ] {
                        write!(out, " {} {} {}", r.x, r.y, r.z)?;
                    }
                    writeln!(out)?;
                }
            }
        }
    }
    for k in -49..=49 {
        let t = f64::from(k) / 50.;
        let speed = V3 {
            x: t * 0.8,
            y: t * 0.6,
            z: 0.,
        };
        let target = V3 {
            x: 4.,
            y: -2.,
            z: 5.,
        };
        let relay = Repeater {
            at: target,
            speed: 1.,
        };
        let trip = relay.send(0., 2000., |time| speed * time).unwrap();
        writeln!(out, "R {k} {} {}", trip.reflection, trip.arrival)?;
    }
    out.flush()
}
