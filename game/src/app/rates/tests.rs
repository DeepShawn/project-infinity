use super::*;
use crate::app::Quiet;
use inf_core::cadence::HORIZON;
const X: Sample = Sample {
    scene: 2,
    backend: 1,
    quality: 2,
    pressure: 1,
    width: 912,
    height: 566,
};

#[test]
fn starts_with_consent_and_never_resumes_on_its_own() {
    let mut q = Quiet::default();
    q.write_disk("profile", Some(b"KEEP"));
    let mut a = Diary::default();
    assert!(!a.active());
    a.open(&q);
    a.toggle(&mut q);
    a.record(1., X);
    a.record(1.1, X);
    a.warning();
    a.record(1.25, X);
    a.suspend(&mut q);
    assert!(q.read_disk(KEY).is_none());
    a.record(405., X);
    a.record(405.75, Sample { quality: 0, ..X });
    a.record(405.9, X);
    a.suspend(&mut q);
    let mut b = Diary::default();
    b.open(&q);
    assert!(!b.active());
    assert_eq!(b.log.reading(), a.log.reading());
    assert_eq!(b.log.elapsed_us(), 1_000_000);
    let s = b.log.reading().unwrap();
    assert_eq!(
        (s.pictures, s.peak_gap_us, s.slow, s.alerts, s.changes),
        (3, 750000, 2, 1, 1)
    );
    b.toggle(&mut q);
    b.record(0., X);
    b.record(1., X);
    b.toggle(&mut q);
    assert_eq!(b.log.reading().unwrap().seconds, 2);
    b.clear(&mut q);
    assert!(!b.active() && b.log.reading().is_none() && q.read_disk(KEY).is_none());
    assert_eq!(q.read_disk("profile").unwrap(), b"KEEP")
}
#[test]
fn file_has_bounds_schema_and_crc_and_keeps_a_bad_record_for_review() {
    use inf_core::save::{Kind, Save};
    let mut a = Log::default();
    a.submit(0, X);
    a.submit(1_000_000, X);
    let data = storage::pack(&a);
    for i in 0..data.len() {
        assert!(storage::unpack(&data[..i]).is_none())
    }
    let mut invalid = data.clone();
    *invalid.last_mut().unwrap() ^= 0x80;
    assert!(storage::unpack(&invalid).is_none());
    let mut q = Quiet::default();
    q.write_disk(KEY, Some(&invalid));
    let mut d = Diary::default();
    d.open(&q);
    d.toggle(&mut q);
    d.suspend(&mut q);
    assert!(d.unreadable && !d.active());
    assert_eq!(q.read_disk(KEY), Some(invalid));
    let s = Save::decode(&data, &[]).unwrap();
    for (i, v) in [
        (0, 9),
        (1, 2),
        (2, 0),
        (3, 254),
        (4, 255),
        (5, 4),
        (6, 4),
        (7, 0),
    ] {
        let mut f = s.clone();
        f.chunks[0].1[i] = v;
        assert!(storage::unpack(&f.encode()).is_none(), "{i} {v}");
    }
    let mut f = s.clone();
    f.chunks[0].1.push(0);
    assert!(storage::unpack(&f.encode()).is_none());
    let mut f = s.clone();
    f.kind = Kind::World;
    assert!(storage::unpack(&f.encode()).is_none());
    f = s.clone();
    f.chunks.push(s.chunks[0].clone());
    assert!(storage::unpack(&f.encode()).is_none());
    assert!(storage::unpack(&vec![0; 131_073]).is_none())
}
#[test]
fn every_second_including_empty_ones_is_in_the_csv() {
    let mut log = Log::default();
    log.submit(0, X);
    log.submit(1_123_000, X);
    log.submit(2_000_000, X);
    log.submit(2_000_000, X);
    let e = storage::csv(&log);
    assert_eq!(e.lines().count(), 3);
    assert!(e.ends_with("1,0,0,0,0,0,0,sandbox,Gl,ultra,economise,912,566\r\n2,3,1123000,2,1,0,0,sandbox,Gl,ultra,economise,912,566\r\n"));
    assert_eq!(backend("Adapter-123 PERSONAL"), 0);
    assert_eq!(backend("BrowserWebGpu"), 5);
    assert_eq!(scene("user text"), 0);
    assert!(
        storage::SCENES
            .iter()
            .all(|v| v.0.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'))
    )
}
#[test]
fn chart_bands_preserve_extrema_and_alerts_after_half_an_hour() {
    let mut log = Log::default();
    log.submit(0, X);
    for k in 0..=HORIZON as u64 {
        if k == 137 {
            log.warning()
        }
        let n = if k == 181 { 120 } else { 60 };
        if k == 245 {
            continue;
        }
        for i in 1..=n {
            log.submit(k * 1_000_000 + i * 1_000_000 / n, X)
        }
    }
    let buf = storage::pack(&log);
    assert!(buf.len() < 131072);
    let replay = storage::unpack(&buf).unwrap();
    let mut bins = replay.seconds().clone();
    let bins = bins.make_contiguous();
    assert_eq!(bins.len(), HORIZON);
    for cols in 1..=410 {
        let mut low = u32::MAX;
        let mut high = 0;
        let mut alerts = 0;
        let mut warnings = 0;
        for k in 0..cols {
            let (lo, hi, slow, event) = chart::range(bins, k, cols);
            high = high.max(hi);
            low = low.min(lo);
            alerts += usize::from(event);
            warnings += usize::from(slow)
        }
        assert_eq!((low, high, alerts, warnings), (0, 120, 1, 1))
    }
    assert!(
        storage::csv(&replay)
            .lines()
            .nth(1)
            .unwrap()
            .starts_with("2,60,")
    );
    assert_eq!(log.reading(), replay.reading());
    assert_eq!(log.seconds(), replay.seconds())
}
#[test]
fn clocks_and_drawing_space_are_independent_of_simulation() {
    let mut d = Diary::default();
    for t in [1., 1.1, f64::NAN, 15., 15.2, -7., 42., 42.7] {
        d.record(t, X)
    }
    assert_eq!(d.log.elapsed_us(), 1_000_000);
    for (w, h, safe) in [
        (844., 390., [44., 0., 44., 21.]),
        (280., 450., [0., 42., 0., 26.]),
        (360., 312., [12., 5., 6., 0.]),
        (430., 932., [0., 54., 0., 34.]),
        (920., 1080., [0.; 4]),
    ] {
        for unit in [0.8, 1., 1.5, 2.] {
            let a = chart::Layout::measure(w, h, safe, unit);
            assert!(
                a.l >= safe[0]
                    && a.t + 0.001 >= safe[1]
                    && a.l + a.w <= w - safe[2] + 0.001
                    && a.end() <= h - safe[3] + 0.001
            );
            assert!(a.base - a.top >= 75. * a.u);
            assert!(a.w >= 319. * a.u);
        }
    }
}
