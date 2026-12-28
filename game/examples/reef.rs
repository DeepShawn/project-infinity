//! Deterministic distribution of randomly painted shores, including ones
//! where no sufficiently separated pair has a robust, non-zero solution.
use inf_core::save::Save;
use inf_game::reef::{COUNT, Chart, choose, mail::Letter, resolve};
use inf_physics::membrane::END;
use std::time::{Duration, Instant};

fn main() {
    let mut rng = 23u64;
    for density in [0, 10, 20, 35, 50, 80] {
        let mut wins = 0;
        let mut filled = 0;
        let mut field = Duration::ZERO;
        let mut siting = Duration::ZERO;
        let mut codec = Duration::ZERO;
        let mut largest = 0;
        let samples = if density == 0 { 1 } else { 64 };
        for _ in 0..samples {
            let mut chart = Chart::default();
            for j in 0..COUNT {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                chart.set(j, (rng >> 32) % 100 < density);
            }
            filled += chart.count();
            let start = Instant::now();
            let mut sea = chart.sea();
            sea.advance(END);
            field += start.elapsed();
            let start = Instant::now();
            let pair = choose(&sea);
            siting += start.elapsed();
            if let Some(p) = pair {
                assert_eq!(resolve(&sea, p.sites), Some(p));
                assert_ne!(p.phase, 0);
                let letter = Letter {
                    chart,
                    sites: p.sites,
                    reply: None,
                };
                let start = Instant::now();
                let bytes = letter.save().encode();
                let decoded = Letter::read(&Save::bounded(&bytes, &[], 64).unwrap());
                codec += start.elapsed();
                assert_eq!(decoded, Some(letter));
                largest = largest.max(bytes.len());
                wins += 1u32;
            }
        }
        let percent = 100. * f64::from(filled) / (f64::from(samples) * COUNT as f64);
        println!(
            "density {density}%, filled {percent:.2}%, usable {wins}/{samples}, field {:?}, sites {:?}",
            field / samples,
            siting / samples
        );
        if let Some(cost) = codec.checked_div(wins) {
            println!("  card codec {cost:?}, largest {largest} bytes");
        }
    }
}
