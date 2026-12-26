use super::*;
use crate::{
    app::work::{self, Done},
    explore::Explorer,
};
fn run(book: bool) -> Box<History> {
    let Done::Folk(h, _) = work::run(&history(book)) else {
        panic!()
    };
    h
}

#[test]
fn two_towns_can_only_compare_notes_across_histories() {
    let a = run(false);
    let mut n = Network::new(&a).unwrap();
    assert!(!n.pair() && n.revise(&a).is_none());
    let start = Plate {
        second: 440,
        mask: 0,
    };
    let initial = n.expose(start);
    assert_eq!(initial.eyes.map(|v| v.is_some()), [true, true, false]);
    assert!(n.street(Plate { mask: 4, ..start }, 2).is_none());
    let b = run(true);
    assert!(Network::new(&b).is_none());
    n.revise(&b).unwrap();
    assert!(n.pair());
    assert_eq!(n.expose(start), initial);
    assert_eq!(n.scribe, "娜德");
    assert_eq!(
        n.sites.each_ref().map(|q| q.name.as_str()),
        ["科贡斯", "娜玛港", "苏玛"]
    );
    for (i, s) in n.sites.iter().enumerate() {
        for revised in [false, true] {
            let c = s.census(revised).unwrap();
            assert!(c.past);
            assert_eq!(
                c.works(),
                match i {
                    0 => !revised,
                    1 => true,
                    _ => revised,
                }
            );
            let p = Plate {
                second: 439,
                mask: if revised { 7 } else { 0 },
            };
            let (a, e) = n.street(p, i).unwrap();
            assert!(a.sane() && e.sane());
            assert_eq!(e.signs.is_empty(), !revised);
            let x = Explorer::at(&a);
            let l = x.here.land.as_ref().unwrap();
            assert_eq!(l.seed, e.world);
            assert!(((x.feet.unwrap().dir - s.dir).len() * l.radius - 12.).abs() < 0.01);
            assert_eq!(x.years, years(p.second));
        }
    }
    let mut successes = vec![];
    let mut closest = (2., 0.);
    for mask in 0..8 {
        for second in 0..=LAST {
            let p = Plate { mask, second };
            let shot = n.expose(p);
            if shot.crossing && shot.total {
                let d = shot.delta.unwrap().abs();
                if d < closest.0 {
                    closest.0 = d;
                    closest.1 = second as f64;
                }
            }
            if shot.matches() {
                eprintln!(
                    "mask {mask}, second {second}, coverage {:?}, delta {:.8}",
                    shot.eyes.map(|v| v.unwrap().covered),
                    shot.delta.unwrap()
                );
                successes.push(p);
                assert_eq!(Plate::read(&p.pack()), Some(p));
                assert!((4..=6).contains(&mask) && mask != 5)
            }
        }
    }
    eprintln!("closest {closest:?}");
    assert_eq!(
        successes,
        [
            Plate {
                second: 439,
                mask: 4
            },
            Plate {
                second: 439,
                mask: 6
            }
        ]
    );
    assert!(closest.0 > 0.006 && closest.0 < 0.007);
    for p in successes {
        let shot = n.expose(p);
        assert_eq!(
            n.expose(Plate {
                mask: p.mask ^ 2,
                ..p
            }),
            shot
        );
        assert!(
            !n.expose(Plate {
                second: p.second + 3,
                ..p
            })
            .matches()
        );
        assert!(
            !n.expose(Plate {
                second: p.second - 3,
                ..p
            })
            .matches()
        );
        assert!(
            !n.expose(Plate {
                mask: p.mask | 8,
                ..p
            })
            .matches()
        );
        assert!(
            !n.expose(Plate {
                mask: p.mask & 3,
                ..p
            })
            .matches()
        );
    }
}

#[test]
fn a_plate_is_a_bounded_observation_request() {
    for (second, mask) in [(0, 0), (LAST, 7), (LAST + 1, 2), (100, 255)] {
        let p = Plate { second, mask };
        let mut raw = p.pack();
        assert_eq!(Plate::read(&raw).is_some(), second <= LAST && mask < 8);
        raw.push(0);
        assert!(Plate::read(&raw).is_none());
        raw.pop();
        raw[8] ^= 4;
        assert!(Plate::read(&raw).is_none());
    }
}
