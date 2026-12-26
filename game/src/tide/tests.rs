use super::*;
use voyage::*;

const CLEAR: [u16; 3] = [420, 687, 746];

#[test]
fn the_explorer_can_stand_on_the_measured_coast() {
    let c = Coast::new().expect("site");
    for i in [0, LENS, ARCH, PIER] {
        let tick = 4 * 761;
        let a = c.shore.address(years(tick), i);
        assert!(a.sane());
        let e = crate::explore::Explorer::at(&a);
        assert_eq!(e.here.system.as_ref().unwrap().seed, SYSTEM);
        let surface = &e.here.planet().unwrap().land;
        assert_eq!(surface.seed, c.land.seed);
        let n = e.feet.unwrap().dir;
        assert!((n - c.normals[i]).len() < 1e-11);
        assert!((surface.shape(n, 1.).0 - c.heights[i]).abs() < 1e-6);
        let field = Tide::at(
            e.here.system.as_ref().unwrap(),
            BODY,
            e.years,
            &e.here.rules,
        )
        .unwrap()
        .field;
        assert!((field.height(n) - c.sample(tick, i).water).abs() < 1e-7);
        assert!((e.feet.unwrap().ground - c.sample(tick, i).top()).abs() < 1e-6);
    }
    assert!((c.heights[0] - 6.409).abs() < 0.001);
    assert!(c.heights[LENS].abs() < 0.001);
    assert!((c.heights[PIER] + 0.659).abs() < 0.001);
}

#[test]
fn every_minute_including_failed_departures_replays_the_forecast() {
    let c = Coast::new().expect("site");
    let mut log = Log::default();
    for (leg, (a, b)) in Leg::ALL
        .into_iter()
        .zip([(210, 630), (669, 704), (741, 754)])
    {
        assert_eq!(log.next(), Some(leg));
        assert!(Crossing::launch(log, log.earliest() - 1).is_none());
        assert!(Crossing::launch(log, LAST - leg.minutes() + 1).is_none());
        for t in log.earliest()..=LAST - leg.minutes() {
            let mut cast = Crossing::launch(log, t).unwrap();
            let predicted = cast.trip().forecast(&c);
            assert_eq!(
                predicted.obstacle.is_none(),
                (a..=b).contains(&t),
                "{leg:?} {t}"
            );
            let mut trial = log;
            let mut left = predicted.step;
            while left > 0 {
                let chunk = left.min(7);
                assert_eq!(cast.advance(&c, &mut trial, chunk), None);
                assert_eq!(trial, log);
                left -= chunk;
            }
            assert_eq!(cast.advance(&c, &mut trial, 1), Some(predicted));
            assert_eq!(
                trial.count(),
                log.count() + usize::from(predicted.obstacle.is_none())
            );
            let after = trial;
            assert_eq!(cast.advance(&c, &mut trial, u16::MAX), Some(predicted));
            assert_eq!(after, trial);
        }
        let t = CLEAR[log.count()];
        let mut cast = Crossing::launch(log, t).unwrap();
        let result = cast.advance(&c, &mut log, 200).unwrap();
        assert_eq!(result.obstacle, None);
        assert_eq!(result.step, leg.steps());
        cast.rewind(u16::MAX);
        assert_eq!(cast.next_step(), leg.steps());
    }
    assert_eq!(log.starts(), CLEAR);
    assert!(log.trip(766).is_none());
    assert_eq!(log.next(), None);
    assert_eq!(Log::restore(&c, log.starts()), Some(log));
}

#[test]
fn the_cabin_hits_the_arch_between_two_deep_stations() {
    let c = Coast::new().unwrap();
    let mut log = Log::restore(&c, [420, 0, 0]).unwrap();
    let mut boat = Crossing::launch(log, 705).unwrap();
    let route = boat.trip();
    assert!(route.point(&c, 0).depth() >= DRAUGHT);
    assert!(route.point(&c, route.leg.steps()).depth() >= DRAUGHT);
    let hit = boat.advance(&c, &mut log, u16::MAX).unwrap();
    assert_eq!(hit.obstacle, Some(Hazard::Arch));
    assert!(hit.point.index.abs_diff(ARCH) <= 1);
    assert!(hit.point.water + HEIGHT > BRIDGE);
    boat.rewind(23);
    assert_eq!(boat.next_step(), hit.step - 23);
    assert_eq!(boat.advance(&c, &mut log, 23), None);
    assert_eq!(boat.advance(&c, &mut log, 1), Some(hit));
    boat.rewind(u16::MAX);
    assert_eq!(boat.next_step(), 0);
    assert_eq!(log.starts(), [420, 0, 0]);
    assert_eq!(
        log.trip(530).unwrap().forecast(&c).obstacle,
        Some(Hazard::Ground)
    );
    assert_eq!(
        Log::default().trip(730).unwrap().forecast(&c).obstacle,
        Some(Hazard::Flood)
    );
    let last = Log::restore(&c, [420, 687, 0]).unwrap();
    assert_eq!(
        last.trip(755).unwrap().forecast(&c).obstacle,
        Some(Hazard::Dark)
    );
    assert_eq!(
        last.trip(738).unwrap().forecast(&c).obstacle,
        Some(Hazard::Sun)
    );
}

#[test]
fn histories_cannot_be_spliced_and_invalid_files_never_light_the_lamp() {
    use inf_core::save::{Kind, Save};
    let c = Coast::new().unwrap();
    let mut log = Log::restore(&c, CLEAR).unwrap();
    assert_eq!(Log::unpack(&c, &log.pack()), Some(log));
    assert_eq!(log.undo().unwrap().leg, Leg::Return);
    let mut other = Crossing::launch(log, 746).unwrap();
    log.undo();
    let mut second = Crossing::launch(log, 685).unwrap();
    second.advance(&c, &mut log, 200);
    other.advance(&c, &mut log, 200);
    assert_eq!(log.starts(), [420, 685, 0]);
    assert!(log.undo().is_some());
    assert!(log.undo().is_some());
    assert!(log.undo().is_none());
    assert_eq!(log, Log::default());
    for starts in [
        [420, 0, 746],
        [209, 0, 0],
        [420, 430, 0],
        [640, 687, 746],
        [420, 705, 746],
        [420, 687, 755],
        [420, 687, u16::MAX],
    ] {
        assert!(Log::restore(&c, starts).is_none());
        let [a, b, d] = starts;
        let mut file = Save::new(Kind::Profile);
        file.put(b"TIDE", &[1, a, b, d]);
        assert!(Log::unpack(&c, &file.encode()).is_none());
    }
    let mut file = Save::new(Kind::Profile);
    file.put(b"TIDE", &[2u16, 420, 687, 746]);
    assert!(Log::unpack(&c, &file.encode()).is_none());
    file.put(b"TIDE", &[1u16, 420, 687, 746]);
    file.put(b"NEXT", &[2u16]);
    assert!(Log::unpack(&c, &file.encode()).is_none());
}
