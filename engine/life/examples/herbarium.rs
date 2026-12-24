//! Prints what evolves where. `cargo run --release -p inf-life --example herbarium`
use inf_core::Rng;
use inf_life::flora::*;
fn main() {
    let base = Habitat { g: 1.0, light: 1.0, wet: 0.9, wind: 1.0, snow: 0.0, sun: 1.0, crowd: 1.0, shade: 0.0, years: 80.0, span: (0.6, 90.0) };
    let homes = [
        ("wood", base), ("light", Habitat { g: 0.35, wind: 0.5, ..base }), ("heavy", Habitat { g: 2.5, wind: 1.5, ..base }), ("dry", Habitat { wet: 0.25, crowd: 0.35, ..base }), ("cold", Habitat { snow: 1.0, sun: 0.42, wet: 0.7, crowd: 0.8, ..base }),
        ("shrub", Habitat { shade: 1.0, crowd: 0.4, years: 12.0, span: (0.2, 4.0), ..base }), ("herb", Habitat { crowd: 0.35, years: 1.0, span: (0.06, 0.9), ..base }),
    ];
    for (name, h) in homes {
        for s in 0..5u64 {
            let t = std::time::Instant::now();
            let k = Species::new(s, h, &Genome::random(&mut Rng::new(s ^ 77)), 40, [0.25, 0.42, 0.12], [0.4, 0.3, 0.2], None);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let f = k.form();
            println!("{name:6} {s} {:8} {:5.1}×{:4.1} m leaf {:7.1} m² wood {:6.3} m³ fit {:5.2} | nodes {:.0} fork {} angle {:.1} ratio {:.2} shape {:.2} bare {:.2} bend {:+.2} depth {} leaf {:.2} many {:.0} round {:.2} fat {:.2} | {ms:.0} ms", k.title(), k.high, k.wide, k.leaf, k.wood, k.line.fit.last().unwrap(), f.nodes, f.fork, f.angle, f.ratio, f.shape, f.bare, f.bend, f.depth, f.leaf, f.many, f.round, f.fat);
        }
    }
}
