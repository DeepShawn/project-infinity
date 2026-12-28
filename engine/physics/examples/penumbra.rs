//! Emit actual traces for the optional arbitrary-precision radial quadrature.
//! Run with cargo run -p inf-physics --example penumbra --locked
use inf_core::m;
use inf_physics::photon::{End, shadow, trace, trace_offset};

fn main() {
    println!("radius,rim,angle,phi,end,phi_relative");
    for r in [1.000001, 1.01, 1.2, 1.499, 1.5, 1.501, 3., 53., 1e6, 1e12] {
        let a = shadow(r).unwrap();
        for scale in [1e-3, 1e-6, 1e-9, 1e-12] {
            for side in [-1., 1.] {
                let angle = a + side * scale * a.min(m::PI - a);
                let flight = trace(r, angle, |_| {}).unwrap();
                let relative = trace_offset(r, angle - a, |_| {}).unwrap();
                assert_eq!(flight.end, relative.end);
                let end = match flight.end {
                    End::Horizon => "horizon",
                    End::Infinity => "infinity",
                    End::Unresolved => "open",
                };
                println!(
                    "{r:e},{a:e},{angle:e},{:e},{end},{:e}",
                    flight.last.phi, relative.last.phi
                );
            }
        }
    }
}
