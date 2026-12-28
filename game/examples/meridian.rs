//! Replay the optical camera's actual quantisation and stacking.
//! Pipe the stream to benchmarks/dither.py. No true star indices in it.
use inf_game::meridian::{
    dither::{TAKE, combine},
    sky::{EYES, LAST, Sky},
};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let centre = Sky::build(7).expose(0);
    let mut plans = Vec::new();
    for mask in 0..=u16::MAX {
        if mask.count_ones() == TAKE {
            let image = combine(&centre, mask).unwrap();
            if image.error < 0.18 {
                plans.push(mask);
                write!(out, "{mask:x} ")?;
            }
        }
    }
    writeln!(out)?;
    for seed in 0..156 {
        let sky = Sky::build(seed);
        for eye in 0..EYES {
            let plate = sky.expose(eye);
            let exact = plate.mask();
            write!(out, "{seed} {eye} {exact:x}")?;
            for k in [0x0001, 0x0021, 0x0421, 0x8421] {
                let stack = combine(&plate, k).unwrap();
                write!(out, " {:x}", stack.plate.mask())?;
            }
            for q in [1., 2., 4.] {
                let mut snapped = plate.clone();
                for p in &mut snapped.dots {
                    for u in p {
                        *u = (*u * q).round() / q;
                    }
                }
                write!(out, " {:x}", snapped.mask())?;
            }
            let mut common = None;
            for &mask in &plans {
                let image = combine(&plate, mask).unwrap();
                let result = image.plate.mask();
                assert_eq!(result, exact, "seed {seed}, eye {eye}, offsets {mask:x}");
                assert!(result >> (LAST + 1) == 0 && image.error < 0.18);
                let mut dots = image.plate.dots.map(|p| {
                    p.map(|v| {
                        let code = (v * 8.) as i16;
                        assert_eq!(f64::from(code), v * 8.);
                        code
                    })
                });
                dots.sort_unstable();
                if let Some(first) = common {
                    assert_eq!(dots, first);
                } else {
                    common = Some(dots);
                }
            }
            for [x, y] in common.unwrap() {
                write!(out, " {x} {y}")?;
            }
            writeln!(out)?;
        }
    }
    out.flush()
}
