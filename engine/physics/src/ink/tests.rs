use super::*;

fn tally(q: &[u8]) -> u32 {
    q.iter().map(|v| v.count_ones()).sum()
}

#[test]
fn collisions_are_invertible_and_conserve_both_momentum_components() {
    fn moment(b: u8) -> (u32, i32, i32) {
        let v = [(2, 0), (1, 1), (-1, 1), (-2, 0), (-1, -1), (1, -1)];
        let mut a = (b.count_ones(), 0, 0);
        for (i, (x, y)) in v.into_iter().enumerate() {
            if b >> i & 1 == 1 {
                a.1 += x;
                a.2 += y
            }
        }
        a
    }
    for b in 0..=BITS {
        for right in [false, true] {
            let out = collision(b, right);
            assert_eq!(collision(out, !right), b);
            assert_eq!(moment(out), moment(b));
            assert!(out <= BITS);
        }
    }
    assert_eq!(collision(9, true), 18);
    assert_eq!(collision(54, true), 45);
    assert_eq!(collision(42, false), 21);
}

#[test]
fn every_link_including_both_diagonals_has_exactly_one_return_path() {
    let mut totals = [0; MARKS];
    for n in 0..MARKS {
        let shift = n * STEP;
        for i in 0..SIZE {
            for d in 0..6 {
                let (j, _) = edge(i, d, shift);
                if j == SIZE {
                    assert!(!(WIDTH..SIZE - WIDTH).contains(&i));
                    continue;
                }
                assert_eq!(edge(j, (d + 3) % 6, shift).0, i);
                if i < PAGE && j >= PAGE {
                    totals[n] += 1
                }
            }
        }
    }
    assert_eq!(totals, [WIDTH * 2; MARKS]);
}
#[test]
fn return_in_another_universe_cannot_create_or_destroy_ink() {
    let stroke: Vec<_> = (0..PAGE)
        .map(|i| {
            if i % 7 < 2 {
                ((i * 37 + 13) & 63) as u8
            } else {
                0
            }
        })
        .collect();
    let walls: Vec<_> = (0..PAGE)
        .map(|i| i % 11 == 7 || ((i + 1) % 47 == 0))
        .collect();
    let mass = tally(&stroke);
    for n in 0..MARKS {
        let mut g = Gas::new(&stroke, &walls).unwrap();
        let mut total = 0;
        for _ in 0..91 {
            let p = g.advance(n).unwrap();
            for k in 0..MARKS {
                assert_eq!(p.paper[k], p.street[(k + n) % MARKS]);
                total += p.paper[k];
            }
            assert_eq!(tally(g.cells()), mass);
            assert!(
                walls
                    .iter()
                    .enumerate()
                    .all(|(i, &w)| !w || g.cells()[PAGE + i] == 0)
            );
        }
        assert!(total > 100);
        let mut wrong = g.clone();
        for t in (0..91).rev() {
            assert!(g.back(n));
            assert!(wrong.back((n + 1) % MARKS));
            assert_eq!(g.time(), t);
            assert_eq!(tally(wrong.cells()), mass);
        }
        assert_eq!(g.cells()[..PAGE], stroke);
        assert_eq!(g.overlap(&stroke), Some(mass));
        assert!(wrong.overlap(&stroke).unwrap() < mass / 2);
        assert_eq!(tally(&g.cells()[PAGE..]), 0);
        assert!(!g.back(n));
    }
}
#[test]
fn full_and_empty_pages_survive_a_solid_city() {
    for q in [0, 63] {
        let screen = vec![true; PAGE];
        let start = vec![q; PAGE];
        let mut g = Gas::new(&start, &screen).unwrap();
        assert!(g.advance(MARKS).is_none());
        assert_eq!(g.time(), 0);
        assert!(!g.back(MARKS));
        assert_eq!(g.advance(4), Some(Passing::default()));
        assert_eq!(g.cells()[..PAGE], start);
        assert!(g.back(4));
        assert_eq!(g.cells()[..PAGE], start);
        assert!(Gas::new(&[64; PAGE], &screen).is_none());
        assert!(Gas::new(&start, &[]).is_none());
        assert!(Gas::new(&start[1..], &screen).is_none());
        assert_eq!(g.overlap(&[64; PAGE]), None);
    }
}
#[test]
fn no_per_tick_storage_and_serialised_gas_can_retrace_a_changing_seam() {
    let mut stroke = [0; PAGE];
    stroke[PAGE - 1] = 63;
    stroke[0] = 17;
    stroke[PAGE - 7] = 41;
    let mut gas = Gas::new(&stroke, &[false; PAGE]).unwrap();
    let before = gas.cells().as_ptr();
    for i in 0..128 {
        gas.advance(i % 8).unwrap();
    }
    assert_eq!(before, gas.cells().as_ptr());
    // Clone only current cell words and clock, discard all scratch contents.
    let mut other = Gas::new(&[0; PAGE], &[false; PAGE]).unwrap();
    other.lattice.copy_from_slice(gas.cells());
    other.tick = gas.time();
    drop(gas);
    for i in (0..128).rev() {
        assert!(other.back(i % 8))
    }
    assert_eq!(other.cells()[..PAGE], stroke);
    assert_eq!(tally(&other.cells()[PAGE..]), 0);
}

#[test]
fn all_729_mixtures_keep_their_colour_in_both_senses() {
    for handed in [true, false] {
        let mut count = 0;
        for b in 0..=BITS {
            for dye in 0..=BITS {
                if dye & !b != 0 {
                    continue;
                }
                count += 1;
                let after = collision(b, handed);
                let stain = carry(b, dye, handed);
                assert_eq!(stain & !after, 0);
                assert_eq!(stain.count_ones(), dye.count_ones());
                assert_eq!(carry(after, stain, !handed), dye);
            }
        }
        assert_eq!(count, 729);
    }
    assert_eq!(carry(21, 1, true), 2);
    assert_eq!(carry(21, 1, false), 32);
    assert_eq!(carry(63, 1, true), 1);
    assert_eq!(carry(9, 1, true), 2);
}

#[test]
fn colour_is_passive_and_follows_the_particles_through_all_the_doors() {
    let ink: Vec<_> = (0..PAGE).map(|k| ((k * 13 + k / 7) % 64) as u8).collect();
    let dye: Vec<_> = ink
        .iter()
        .enumerate()
        .map(|(i, &b)| b & ((i * 7 + i / 5 + 1) % 64) as u8)
        .collect();
    let walls: Vec<_> = (0..PAGE).map(|k| k % 17 == 3 || k % 31 == 30).collect();
    for gate in 0..MARKS {
        let mut plain = Gas::new(&ink, &walls).unwrap();
        let mut g = Gas::tinted(&ink, &dye, &walls).unwrap();
        let original = g.clone();
        for _ in 0..37 {
            assert_eq!(g.advance(gate), plain.advance(gate));
            assert_eq!(g.cells(), plain.cells());
            let label = g.labels().unwrap();
            assert_eq!(tally(label), tally(&dye));
            assert!(label.iter().zip(g.cells()).all(|(&v, &b)| v & !b == 0));
        }
        let midpoint = g.clone();
        for _ in 0..37 {
            assert!(g.back((gate + 1) % MARKS));
        }
        assert_ne!(g.labels(), original.labels());
        assert_eq!(tally(g.labels().unwrap()), tally(&dye));
        for _ in 0..37 {
            g.advance((gate + 1) % MARKS).unwrap();
        }
        assert_eq!(g.cells(), midpoint.cells());
        assert_eq!(g.labels(), midpoint.labels());
        for _ in 0..37 {
            assert!(g.back(gate));
        }
        assert_eq!(g.cells(), original.cells());
        assert_eq!(g.labels(), original.labels());
        assert_eq!(g.returned(&ink, &dye), Some(tally(&ink)));
    }
}

#[test]
fn a_correct_count_on_a_miscoloured_page_cannot_win() {
    let empty = vec![0; PAGE];
    let walls = vec![false; PAGE];
    let ink = vec![3; PAGE];
    let first = vec![1; PAGE];
    let second = vec![2; PAGE];
    assert!(Gas::tinted(&empty, &first, &walls).is_none());
    assert!(Gas::tinted(&ink, &second[1..], &walls).is_none());
    let g = Gas::tinted(&ink, &first, &walls).unwrap();
    assert_eq!(g.overlap(&ink), Some(2 * PAGE as u32));
    assert_eq!(g.returned(&ink, &second), Some(0));
    assert_eq!(g.returned(&empty, &first), None);
    assert_eq!(g.returned(&ink, &second[1..]), None);
}
