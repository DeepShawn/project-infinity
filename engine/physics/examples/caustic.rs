//! Export numbers for an independent reduction of the binary lens.
//! cargo run --locked -p inf-physics --example caustic
use inf_physics::caustic::{SPACING, Source, X_MAX, Y_MAX};
use std::io::{self, BufWriter, Write};
fn main() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    writeln!(out, "span,x,y,order,u,v,gain,delay")?;
    for span in 0..SPACING.len() as u8 {
        for x in -X_MAX..=X_MAX {
            for y in -Y_MAX..=Y_MAX {
                let s = Source::new(span, x, y).unwrap();
                let map = s.expose().unwrap();
                for (i, p) in map.images().iter().enumerate() {
                    writeln!(
                        out,
                        "{span},{x},{y},{i},{:.17},{:.17},{:.17},{:.17}",
                        p.point[0], p.point[1], p.gain, p.delay
                    )?;
                }
            }
        }
    }
    out.flush()
}
