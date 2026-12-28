use super::*;

#[test]
fn all_subsets_are_checked_against_the_actual_messages() {
    for (i, turn, size, full, best, wins) in [
        (0, false, 25, 25, 25, 4),
        (1, false, 81, 81, 81, 16),
        (2, false, 81, 54, 53, 0),
        (2, true, 81, 81, 81, 1),
    ] {
        let field = Field::new(i, turn).unwrap();
        assert_eq!(field.traces.len(), size);
        let mut ok = vec![];
        let mut top = 0;
        let max = ((1_u16 << field.ports()) - 1) as u8;
        assert_eq!(field.classify(max).groups, full);
        for selected in 0..=max {
            let a = Array { selected, turn };
            if !field.fits(a) {
                assert!(!field.solved(a));
                continue;
            }
            let r = field.classify(selected);
            top = top.max(r.groups);
            // Pairwise independent comparison without sorting or masking.
            let equal = |l: usize, k: usize| {
                (0..field.ports())
                    .all(|j| !a.has(j) || field.traces[l].time[j] == field.traces[k].time[j])
            };
            let mut groups = 0;
            for l in 0..size {
                if !(0..l).any(|k| equal(l, k)) {
                    groups += 1
                }
                let single = !(0..size).any(|k| k != l && equal(l, k));
                assert_eq!(r.clear[l], single)
            }
            for &[l, k] in &r.twins {
                assert!(l != k && equal(l, k))
            }
            assert_eq!(groups, r.groups);
            assert_eq!(r.twins.len() + groups, size);
            if r.unique() {
                assert_eq!(a.size(), field.budget());
                ok.push(selected)
            }
        }
        println!("stage {i} turn {turn} max {top} wins {ok:?}");
        assert_eq!((top, ok.len()), (best, wins));
        if i == 2 && turn {
            assert_eq!(ok, [192])
        }
    }
}

#[test]
fn no_planar_microphone_can_tell_opposite_w_apart() {
    for (i, mask) in [(1, 63), (2, 255)] {
        let f = Field::new(i, false).unwrap();
        let r = f.classify(mask);
        assert_eq!((r.groups, r.twins.len()), (54, 27));
        for [a, b] in r.twins {
            let [x, y, z, w] = f.traces[a].site;
            assert_ne!(w, 0);
            assert_eq!(f.traces[b].site, [x, y, z, -w])
        }
    }
}

#[test]
fn sampling_stays_away_from_rounding_ties_and_measures_local_metres() {
    let mut nearest = 1_f64;
    for (i, turn) in [(0, false), (1, false), (2, false), (2, true)] {
        let (ar, ears) = rig(i, turn);
        let field = Field::new(i, turn).unwrap();
        let mut hops = [0; 5];
        let mut uneven = 0;
        for t in &field.traces {
            for (j, &e) in ears.iter().enumerate().take(field.ports()) {
                let ear = Point { space: 0, pos: e };
                let source = Point {
                    space: u16::from(i == 2),
                    pos: xyz(t.site),
                };
                let paths = listen(&ar, ear, source);
                let first = paths.arrivals()[0];
                let t0 = first.seconds() * TICKS;
                nearest = nearest.min((t0.fract() - 0.5).abs());
                assert_eq!(t.time[j], t0.round() as u16);
                hops[first.hops as usize] += 1;
                if i != 2 {
                    let distance = (source.pos - e).len();
                    assert!((first.length - distance).abs() < 1e-9)
                } else {
                    if (first.length - first.apparent).abs() > 1e-6 {
                        uneven += 1
                    }
                    let reverse = listen(&ar, source, ear);
                    assert!((first.length - reverse.arrivals()[0].length).abs() < 1e-6);
                }
            }
        }
        println!(
            "stage {i} turn {turn} hops {hops:?} different from image {uneven}, min margin {nearest:.8} ticks"
        );
        if i == 2 {
            assert!(uneven > 100)
        }
    }
    assert!(nearest > 1e-6)
}

#[test]
fn bounds_rotation_and_saved_proofs() {
    assert!(Field::new(3, false).is_none());
    assert!(Field::new(0, true).is_none());
    let mut book = Book::default();
    for (stage, selected) in [5, 85, 192].into_iter().enumerate() {
        let turn = stage == 2;
        let f = Field::new(stage, turn).unwrap();
        let mut a = Array { selected: 0, turn };
        assert_eq!(book.next(), stage);
        assert!(!f.toggle(&mut a, f.ports()));
        for j in 0..8 {
            if selected & (1 << j) != 0 {
                assert!(f.toggle(&mut a, j))
            }
        }
        assert!(!f.toggle(&mut a, if stage == 2 { 0 } else { 1 }));
        assert_eq!(a, Array { selected, turn });
        assert!(book.mark(&f, a));
        assert_eq!(book.record(stage), Some(a));
        assert_eq!(Book::read(&book.write()).as_ref(), Some(&book));
    }
    assert_eq!(book.count(), 3);
    assert_eq!(book.write(), [1, 5, 85, 192, 4]);
    for bad in [
        [2, 5, 85, 192, 4],
        [1, 5, 85, 192, 0],
        [1, 5, 85, 0, 4],
        [1, 3, 85, 192, 4],
        [1, 5, 85, 192, 6],
        [1, 5, 255, 192, 4],
        [1, 133, 0, 0, 0],
        [1, 0, 0, 193, 4],
    ] {
        assert!(Book::read(&bad).is_none(), "{bad:?}")
    }
    assert!(Book::read(&[1, 0, 0, 0]).is_none());
    assert!(Book::read(&[1, 0, 0, 0, 0, 0]).is_none());
}

#[test]
fn first_returns_agree_with_intersections_on_two_flat_windows() {
    // Independent of the route finder and the ray cast. Interpolate between
    // the two points in the frame of the receiving mouth. Reject misses.
    for turn in [false, true] {
        let (ar, ears) = rig(2, turn);
        let field = Field::new(2, turn).unwrap();
        let mut peak = 0_f64;
        let mut outside = 0;
        for trace in &field.traces {
            for ear in ears {
                let source = xyz(trace.site);
                let mut earliest = f64::INFINITY;
                for pair in ar.net.gates.chunks_exact(2) {
                    let (a, b) = (pair[0], pair[1]);
                    let sa = b.half.x / a.half.x;
                    let start = a.rot.tmul_v(ear - a.pos);
                    let end = b.rot.tmul_v(source - b.pos);
                    let virtual_source = v4(-end.x, end.y, -end.z, end.w) / sa;
                    let ratio = start.z / (start.z - virtual_source.z);
                    let p = start * (1. - ratio) + virtual_source * ratio;
                    if p.x.abs() > a.half.x + 1e-8
                        || p.y.abs() > a.half.y + 1e-8
                        || p.w.abs() > a.half.z + 1e-8
                    {
                        outside += 1;
                        continue;
                    }
                    let second = v4(-p.x, p.y, 0., p.w) * sa;
                    let d = (start - p).len() + (second - end).len();
                    earliest = earliest.min(d);
                }
                let paths = listen(
                    &ar,
                    Point { space: 0, pos: ear },
                    Point {
                        space: 1,
                        pos: source,
                    },
                );
                let found = paths.arrivals().first().unwrap().length;
                assert!(earliest.is_finite());
                peak = peak.max((found - earliest).abs());
            }
        }
        println!("analytic windows turn {turn} misses {outside} max difference {peak:e}");
        assert!(outside > 0);
        assert!(peak < 2e-7);
    }
}

#[test]
fn blind_trials_recover_every_source_from_the_enabled_timestamps_alone() {
    use super::hunt::Hunt;
    let mut total = 0;
    for (stage, turn) in [(0, false), (1, false), (2, false), (2, true)] {
        let mut field = Field::new(stage, turn).unwrap();
        for selected in 0..=255 {
            let a = Array { selected, turn };
            let Some(mut game) = Hunt::start(&field, a, 71) else {
                assert!(!field.solved(a));
                continue;
            };
            let mut replay = Hunt::start(&field, a, 71).unwrap();
            // Alter every unconnected input. Neither classification nor
            // guessing can depend on it. Restore the samples for the next rig.
            let raw = field.traces.clone();
            for t in &mut field.traces {
                for (j, s) in t.time.iter_mut().enumerate() {
                    if !a.has(j) {
                        *s = u16::MAX
                    }
                }
            }
            let mut seen = std::collections::BTreeSet::new();
            for round in 0..field.traces.len() {
                let signal = game.signal();
                assert_eq!(signal, replay.signal());
                assert_eq!(game.number(), round + 1);
                assert_eq!(game.verdict(), None);
                assert_eq!(game.filter(), None);
                assert_eq!(game.attempts(), 0);
                assert!(!game.advance());
                let equal: Vec<_> = field
                    .traces
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| (0..SOCKETS).all(|i| !a.has(i) || t.time[i] == signal[i]))
                    .collect();
                assert_eq!(equal.len(), 1);
                let (i, t) = equal[0];
                assert!(seen.insert(t.site));
                if round > 0 {
                    assert_ne!(game.cursor(), i)
                }
                for j in 0..SOCKETS {
                    game.focus(j);
                    if a.has(j) {
                        assert_eq!(game.filter(), Some(j));
                        assert!(game.lit(t));
                        for p in &field.traces {
                            assert_eq!(game.lit(p), p.time[j] == signal[j])
                        }
                        game.focus(j);
                    } else {
                        assert_eq!(signal[j], 0);
                    }
                    assert_eq!(game.filter(), None);
                }
                assert!(!game.choose(field.traces.len()));
                let wrong = (i + 1) % field.traces.len();
                game.choose(wrong);
                assert!(!game.check(&field));
                assert!(!game.check(&field));
                assert_eq!(game.attempts(), 1);
                assert!(!game.advance());
                assert!(game.choose(i));
                assert_eq!(game.verdict(), None);
                assert!(game.check(&field));
                assert_eq!(game.attempts(), 2);
                assert!(!game.choose(wrong));
                replay.choose(i);
                assert!(replay.check(&field));
                assert_eq!(game.advance(), round + 1 < field.traces.len());
                replay.advance();
                total += 1;
            }
            assert_eq!(seen.len(), raw.len());
            field.traces = raw;
        }
    }
    assert_eq!(total, 1477);
}

#[test]
fn four_coordinate_controls_are_reversible_and_reach_every_lattice_site() {
    use super::hunt::Hunt;
    for stage in 0..COUNT {
        let turn = stage == 2;
        let field = Field::new(stage, turn).unwrap();
        let mut h = (0..=255)
            .find_map(|selected| Hunt::start(&field, Array { selected, turn }, 0))
            .unwrap();
        let center = h.cursor();
        assert_eq!(field.traces[center].site, [0; 4]);
        assert!(!h.step(&field, 4, 1));
        assert!(!h.step(&field, 0, 0));
        assert!(!h.step(&field, 0, 2));
        assert_eq!(h.step(&field, 2, 1), stage != 0);
        h.step(&field, 2, -1);
        for (i, t) in field.traces.iter().enumerate() {
            for (axis, offset) in t.site.into_iter().enumerate() {
                for _ in 0..offset.abs() {
                    assert!(h.step(&field, axis, offset.signum()));
                }
            }
            assert_eq!(h.cursor(), i);
            for axis in 0..if stage == 0 { 2 } else { 4 } {
                assert!(h.step(&field, axis, 1));
                assert!(h.step(&field, axis, -1));
                assert_eq!(h.cursor(), i);
            }
            h.choose(center);
        }
    }
}
