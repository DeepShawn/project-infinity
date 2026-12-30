//! Deterministic clock inputs for a boundary experiment, never displayed
//! or imported by the game's recorder. The CSV oracle consumes these events.
use inf_core::cadence::{Log, Sample};

fn main() {
    for case in ["exact", "coarse", "cut", "hitch", "long", "evict", "back"] {
        println!("test {case}");
        let mut log = Log::default();
        let mut t = 200_000_000_000u64;
        for i in 0..match case {
            "long" => 110_101,
            "evict" => 151,
            _ => 2501,
        } {
            if case == "cut" && i % 73 == 9 {
                println!("pause");
                log.cut();
                t += 3_600_000_000;
            }
            if i % 53 == 3 {
                println!("warning");
                log.warning();
            }
            if case == "back" && i % 71 == 31 {
                t -= 20_000;
            } else {
                t += match case {
                    "exact" => [10_000, 100_000, 100_001, 89_999, 700_000][i % 5],
                    "coarse" => [100_000, 0, 0, 0, 0, 0][i % 6],
                    "hitch" if i % 31 == 30 => 3_015_001,
                    "evict" if i == 93 => 7_200_125_000,
                    "evict" => 333_333,
                    _ => 16_486 + (i * 217 % 337) as u64,
                }
            }
            let q = ((i / 109) % 4) as u8;
            println!("at {t} {q}");
            log.submit(
                t,
                Sample {
                    quality: q,
                    ..Sample::default()
                },
            );
        }
        for s in log.seconds() {
            println!(
                "bin {} {} {} {} {} {} {}",
                s.frames,
                s.worst_us,
                s.slow,
                s.same_clock,
                s.tier_changes,
                s.alerts,
                s.last.quality
            );
        }
        let a = log.reading().unwrap();
        println!(
            "report {} {} {} {} {} {} {} {} {}",
            log.elapsed_us(),
            a.seconds,
            a.pictures,
            a.median,
            a.fifth,
            a.peak_gap_us,
            a.slow,
            a.changes,
            a.alerts
        );
        assert!(Log::from_completed(log.elapsed_us() / 1_000_000, log.seconds().clone()).is_some());
    }
}
