//! All allowed histories of the delayed, one-way gate. Compare to
//! benchmarks/returning.py, which works in the half-angle variable.
use inf_physics::returning::Setting;

fn main() {
    println!("level,ticks,rank,kind,s,exit,impact,entry,stop,angle,x,z,vx,vz,rim_x,rim_z");
    for level in -42..=42 {
        for ticks in 32..=80 {
            let setting = Setting::new(level, ticks).unwrap();
            for (rank, h) in setting.histories().into_iter().enumerate() {
                let [exit, impact, entry, stop] = h.times();
                let s = h.event.map_or(0., |v| v.normal.z);
                let kind = if h.trip.is_none() {
                    "M"
                } else if h.event.is_none() {
                    "D"
                } else if s > 0. {
                    "+"
                } else {
                    "-"
                };
                let r = h.final_run;
                let q = r.last();
                println!(
                    "{level},{ticks},{rank},{kind},{s},{exit},{impact},{entry},{stop},{},{},{},{},{},{},{}",
                    h.angle(),
                    r.from.x,
                    r.from.z,
                    r.velocity.x,
                    r.velocity.z,
                    q.x,
                    q.z
                );
            }
        }
    }
}
