use super::*;

fn map(link: bool) -> Shore {
    let (w, h) = (13, 9);
    let wet: Vec<_> = (0..w * h).map(|i| i % w != 6).collect();
    let edges = if link {
        vec![(31, 98), (96, 33)]
    } else {
        vec![]
    };
    Shore::new(w, h, &wet, &edges).unwrap()
}

// A scalar source applied to one cell. Accumulate paired edge fluxes once,
// unlike the vector stencil in the solver.
fn direct(s: &Shore, at: usize, ears: [usize; 2]) -> [[f64; 2]; SAMPLES] {
    let n = s.edges.len();
    let mut u = vec![0.; n];
    let mut old = u.clone();
    std::array::from_fn(|t| {
        let mut next: Vec<_> = u
            .iter()
            .zip(&old)
            .map(|(&x, &y)| 1.995 * x - 0.995 * y)
            .collect();
        for (i, row) in s.edges.iter().enumerate() {
            for &j in row {
                let j = j as usize;
                if i < j {
                    let jump = 0.36 * (u[i] - u[j]);
                    next[i] -= jump;
                    next[j] += jump;
                }
            }
        }
        next[at] += match t {
            0 => 1.,
            1 => -1.,
            _ => 0.,
        };
        old = std::mem::replace(&mut u, next);
        ears.map(|i| u[i])
    })
}

#[test]
fn reversal_matches_a_forward_experiment_at_every_wet_cell() {
    let s = map(true);
    let ears = [40, 54];
    let target = 75;
    let mut max = 0_f64;
    for late in [-8, 0, 5, 8] {
        let tape = Sounding::record(&s, target, ears, late).unwrap();
        assert_eq!(Sounding::read(&tape.bytes()).unwrap(), tape);
        for (stereo, correction) in [(false, 0), (true, late), (true, -2)] {
            let mut test = Mirror::new(s.clone(), ears, &tape, stereo, correction).unwrap();
            assert!(test.frame(0).is_none() && test.frame(1).is_none());
            test.advance(1);
            test.advance(SAMPLES - 2);
            assert!(test.similarity(target).is_none() && test.frame(SAMPLES).is_none());
            test.advance(usize::MAX);
            assert_eq!(test.tick(), SAMPLES);
            assert!(test.frame(SAMPLES + 1).is_none());
            let clip = tape.window(correction).unwrap();
            for k in 0..s.edges.len() {
                if !s.water(k) {
                    assert_eq!(test.similarity(k), None);
                    assert_eq!(test.frame(SAMPLES).unwrap()[k], 0.);
                    continue;
                }
                let mut xy = 0.;
                let mut xx = 0.;
                let mut yy = 0.;
                for (record, would) in clip.iter().zip(direct(&s, k, ears)) {
                    for j in 0..if stereo { 2 } else { 1 } {
                        xy += record[j] * would[j];
                        xx += record[j] * record[j];
                        yy += would[j] * would[j];
                    }
                }
                let expected = xy / (xx * yy).sqrt();
                max = max.max((expected - test.similarity(k).unwrap()).abs());
                assert!((xy - test.frame(SAMPLES).unwrap()[k] as f64).abs() < 2e-6);
            }
            if stereo && correction == late {
                assert!(test.similarity(target).unwrap() > 0.9999999)
            }
        }
    }
    println!("1296 comparisons, max correlation error {max:e}");
    assert!(max < 1e-11);
}

#[test]
fn an_isolated_cavity_cannot_answer() {
    let ears = [40, 54];
    let s = map(false);
    assert!(Sounding::record(&s, 75, ears, 0).is_none());
    let sound = Sounding::record(&s, 42, ears, 0).unwrap();
    let mut mirror = Mirror::new(s, ears, &sound, true, 0).unwrap();
    mirror.advance(SAMPLES);
    assert_eq!(mirror.similarity(75), None);
    assert!(mirror.similarity(42).unwrap() > 0.9999999);
    assert_eq!(mirror.similarity(usize::MAX), None);
}

#[test]
fn guard_bands_and_bounds_are_checked() {
    let s = map(true);
    let ears = [40, 54];
    for bad in [[2, 2], [6, 2], [usize::MAX, 2]] {
        assert!(Sounding::record(&s, 75, bad, 0).is_none());
    }
    for t in [i8::MIN, -9, 9, i8::MAX] {
        assert!(Sounding::record(&s, 75, ears, t).is_none());
    }
    let sound = Sounding::record(&s, 75, ears, 0).unwrap();
    assert!(Mirror::new(s.clone(), ears, &sound, true, 9).is_none());
    assert!(Mirror::new(s, ears, &sound, false, 1).is_none());
    assert!(Sounding::read(&[0; BYTES]).is_none());
    let mut bytes = sound.bytes();
    assert!(Sounding::read(&bytes[..BYTES - 1]).is_none());
    bytes[0] = 1;
    assert!(Sounding::read(&bytes).is_none());
    bytes[0] = 0;
    bytes[2..4].copy_from_slice(&i16::MIN.to_le_bytes());
    assert!(Sounding::read(&bytes).is_none());
}
