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
