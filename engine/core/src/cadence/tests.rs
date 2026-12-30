use super::*;
const A: Sample = Sample {
    scene: 1,
    backend: 1,
    quality: 2,
    pressure: 0,
    width: 744,
    height: 1334,
};
const B: Sample = Sample {
    scene: 2,
    backend: 2,
    quality: 1,
    pressure: 1,
    width: 520,
    height: 920,
};

#[test]
fn a_clock_starts_on_a_real_picture_and_excludes_background() {
    let mut log = Log::default();
    log.submit(123_456, A);
    log.submit(523_456, A);
    log.cut();
    log.submit(40_123_456, A);
    log.submit(40_723_455, B);
    assert_eq!(log.elapsed_us(), 999_999);
    assert_eq!(log.reading(), None);
    log.submit(40_723_456, B);
    let r = log.reading().unwrap();
    assert_eq!(
        (r.seconds, r.pictures, r.median, r.fifth, r.changes),
        (1, 3, 3, 3, 1)
    );
    assert_eq!(r.peak_gap_us, 599_999);
    assert_eq!(r.slow, 2);
}

#[test]
fn emitted_pictures_are_not_inferred_from_a_timestep() {
    let mut log = Log::default();
    for i in 0..=1800 * 60 {
        log.submit((i * SECOND + 30) / 60, A);
    }
    assert_eq!(log.elapsed_us(), 1_800 * SECOND);
    let r = log.reading().unwrap();
    assert_eq!(
        (r.seconds, r.pictures, r.median, r.fifth, r.peak_gap_us),
        (1800, 108000, 60, 60, 16667)
    );
    log.submit(1_801 * SECOND, B);
    let r = log.reading().unwrap();
    assert_eq!(
        (r.seconds, r.pictures, r.median, r.fifth, r.changes),
        (1800, 107941, 60, 60, 1)
    );
    assert_eq!(log.seconds().back().unwrap().last, B);
}

#[test]
fn a_foreground_stall_produces_empty_seconds_and_one_large_interval() {
    let mut log = Log::default();
    log.submit(1, A);
    log.submit(100_001, A);
    log.warning();
    log.submit(3_200_001, B);
    log.submit(4_000_001, B);
    let s = log.seconds();
    assert_eq!(s.iter().map(|v| v.frames).collect::<Vec<_>>(), [1, 0, 0, 2]);
    assert_eq!((s[1].last, s[2].last, s[3].last), (A, A, B));
    let r = log.reading().unwrap();
    assert_eq!(
        (r.median, r.fifth, r.peak_gap_us, r.slow, r.alerts),
        (0, 0, 3_100_000, 2, 1)
    );
}

#[test]
fn repeated_and_backwards_clock_values_never_become_negative_intervals() {
    let mut log = Log::default();
    log.submit(10_000_000, A);
    log.submit(11_000_000, A);
    log.submit(11_000_000, B);
    log.submit(11_000_000, B);
    assert_eq!(
        (log.seconds()[0].frames, log.seconds()[0].same_clock),
        (3, 2)
    );
    log.submit(3, B);
    log.submit(SECOND + 3, B);
    assert_eq!(log.elapsed_us(), 2 * SECOND);
    assert_eq!(log.reading().unwrap().pictures, 4);
}

#[test]
fn long_sessions_have_a_fixed_memory_bound() {
    let mut log = Log::default();
    log.submit(0, A);
    log.submit(1, A);
    log.submit(u64::MAX - SECOND, B);
    assert_eq!(log.seconds().len(), HORIZON);
    assert!(log.seconds().iter().all(|s| s.frames == 0));
    assert!(log.completed.capacity() <= 4096);
    log.submit(u64::MAX, B);
    assert_eq!(log.seconds().back().unwrap().frames, 1);
    assert!(log.reading().unwrap().peak_gap_us > u64::MAX / 2);
}

#[test]
fn rolling_meter_matches_direct_endpoint_counting() {
    let mut log = Log::default();
    let mut endpoints = Vec::new();
    let mut seed = 17u64;
    let mut t = 0;
    let mut wall = 0;
    log.submit(wall, A);
    for i in 1..=130_000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        if i % 317 == 0 {
            log.cut();
            wall += 17_617_856;
            log.submit(wall, B);
        }
        let d = if i % 1103 == 0 {
            2_037_070
        } else if i % 131 == 0 {
            0
        } else {
            (seed >> 32) % 40_000 + 1
        };
        t += d;
        wall += d;
        endpoints.push((t, d));
        log.submit(wall, if i % 23 == 0 { A } else { B });
    }
    let n = t / SECOND;
    let mut frames = vec![0; n as usize];
    let mut peak = vec![0; n as usize];
    for (t, d) in endpoints.into_iter().filter(|(t, _)| *t <= n * SECOND) {
        let k = (t.saturating_sub(1) / SECOND) as usize;
        frames[k] += 1;
        peak[k] = peak[k].max(d);
    }
    let start = frames.len() - HORIZON;
    for (i, s) in log.seconds().iter().enumerate() {
        assert_eq!((s.frames, s.worst_us), (frames[start + i], peak[start + i]));
    }
    let mut sorted = frames[start..].to_vec();
    sorted.sort_unstable();
    let r = log.reading().unwrap();
    assert_eq!((r.fifth, r.median), (sorted[89], sorted[899]));
}

#[test]
fn restored_bins_have_no_time_origin_or_invented_tail() {
    let mut a = Log::default();
    for t in [0, 200_000, 1_200_000, 1_400_000, 3_600_000] {
        a.submit(t, A);
    }
    let mut b = Log::from_completed(3, a.seconds().clone()).unwrap();
    assert_eq!(b.elapsed_us(), 3_000_000);
    assert_eq!(b.reading(), a.reading());
    b.submit(1_000_000_000, B);
    b.submit(1_001_000_000, B);
    assert_eq!(b.seconds().back().unwrap().frames, 1);
    assert_eq!(b.seconds().back().unwrap().tier_changes, 0);
    assert_eq!(b.seconds().back().unwrap().worst_us, 1_000_000);
    assert!(Log::from_completed(5, a.seconds().clone()).is_none());
    assert!(Log::from_completed(u64::MAX, a.seconds().clone()).is_none());
    for invalid in [
        Second {
            frames: 1,
            same_clock: 2,
            ..Default::default()
        },
        Second {
            frames: 1,
            worst_us: 100_001,
            ..Default::default()
        },
        Second {
            frames: 1,
            worst_us: 1_000_001,
            slow: 1,
            ..Default::default()
        },
        Second {
            frames: 1,
            worst_us: 1,
            tier_changes: 2,
            ..Default::default()
        },
        Second {
            frames: 1,
            worst_us: 0,
            ..Default::default()
        },
        Second {
            frames: 1,
            worst_us: 0,
            alerts: 1,
            ..Default::default()
        },
    ] {
        assert!(Log::from_completed(1, VecDeque::from([invalid])).is_none())
    }
}

#[test]
fn eviction_preserves_the_absolute_second_across_restarts() {
    let mut a = Log::default();
    for t in 0..=2000 {
        a.submit(t * SECOND, A)
    }
    let b = Log::from_completed(2000, a.seconds().clone()).unwrap();
    assert_eq!(b.elapsed_us(), 2_000_000_000);
    assert_eq!(b.reading(), a.reading());
}
