//! Emit every legal course for comparison with the independent inertial solver.
use inf_physics::jacobi::{Burn, Flight};
fn main() {
    println!("speed,angle,end,time,gate,fly,exit,left,back,visit,x,y,u,v,drift");
    for speed in (60..=124).step_by(2) {
        for h in 0..72 {
            let f = Flight::trace(Burn::new(speed, h).unwrap());
            let p = f.at(f.duration);
            print!(
                "{speed},{},{},{:.15}",
                h as usize * 5,
                f.end as u8,
                f.duration
            );
            for t in f.log.times() {
                print!(",{t:.15}");
            }
            println!(
                ",{:.15},{:.15},{:.15},{:.15},{:.15}",
                p.x, p.y, p.u, p.v, f.drift
            );
        }
    }
}
