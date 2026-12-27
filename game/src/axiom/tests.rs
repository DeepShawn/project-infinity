use super::*;
use crate::sandbox::{Eye, World};
use inf_spacetime::World as _;
#[test]
fn the_entire_grid_uses_saved_sandbox_inputs_and_one_year_of_real_positions() {
    let mut single = 0;
    let mut merged = 0;
    for i in 0..WORLDS {
        let p = Point::new(i).unwrap();
        let mut a = Flight::begin(p);
        let mut b = Flight::begin(p);
        let w = p.initial(i % 4);
        let data = w.save(&Eye::new(&w.recipe, w.now()));
        let (loaded, _) = World::load(&data, 0).unwrap();
        let mut reference = loaded.now().clone();
        assert_eq!(reference.hash(), a.world.hash());
        assert!(reference.momentum().len() < 1e-11);
        assert_eq!(reference.laws.g, f64::from(p.gravity()) / 100.);
        assert_eq!(reference.laws.collide, Collide::Merge);
        assert!(a.advance(0).is_none());
        assert!(a.advance(TICKS - 1).is_none());
        let r = a.advance(1).unwrap();
        while b.advance(17).is_none() {}
        assert_eq!(Some(r), b.advance(1));
        assert_eq!(a.world.hash(), b.world.hash());
        assert_eq!(a.samples.len(), TICKS + 1);
        assert!((a.world.years - 1.).abs() < 1e-10);
        let mut peak = 0f64;
        let mut closest = f64::MAX;
        let mut prev = 3;
        for (t, s) in a.samples.iter().enumerate() {
            if t > 0 {
                reference.advance(1. / 240., None);
            }
            assert_eq!(s.count, reference.bodies.len());
            assert!(s.count <= prev && s.count > 0);
            prev = s.count;
            for body in &reference.bodies {
                assert_eq!(s.at(body.id), Some(body.pos));
                let d = body.pos.len();
                assert!(d.is_finite());
                peak = peak.max(d);
                for other in &reference.bodies {
                    if other.id != body.id {
                        closest = closest.min((body.pos - other.pos).len());
                    }
                }
            }
        }
        assert_eq!(reference.hash(), a.world.hash());
        assert_eq!(r.peak, (peak * 1000.).round() as u32);
        assert_eq!(r.closest, (closest * 1000.).round() as u32);
        assert!(r.peak >= r.outer);
        if r.stars == 1 {
            single += 1
        }
        if r.stars < 3 {
            merged += 1
        }
        eprintln!(
            "grid {i} {} {} {} {} {} {}",
            p.gravity(),
            p.speed(),
            r.stars,
            r.peak,
            r.closest,
            r.outer
        );
    }
    eprintln!("mergers {merged}, single {single}");
    assert_eq!(Point::new(WORLDS), None);
    assert_eq!(Point::CENTER.speed(), 100);
    assert_eq!(Point::CENTER.gravity(), 100);
}

use super::rule::*;

#[test]
fn generated_laws_obey_both_inclusive_boundaries_in_the_quiet_machine() {
    let mut n = 0;
    for m in Measure::ALL {
        for lower in [false, true] {
            let a = Clause {
                measure: m,
                lower,
                amount: m.start().amount,
            };
            let mut c = Claim::simple(a);
            for k in 0..3 {
                let judge = c.compile().expect("generated predicates compile");
                for off in -1..=1 {
                    let v = (a.value() as i32 + off) as u32;
                    for stars in [1, 3] {
                        let f = Facts {
                            peak: v,
                            closest: v,
                            outer: v,
                            stars,
                        };
                        let check = |t: Clause| {
                            if t.lower {
                                t.measure.read(f) >= t.value()
                            } else {
                                t.measure.read(f) <= t.value()
                            }
                        };
                        let expected = match c.b {
                            None => check(c.a),
                            Some((true, b)) => check(c.a) && check(b),
                            Some((false, b)) => check(c.a) || check(b),
                        };
                        assert_eq!(judge.evaluate(f), Some(expected), "{} {f:?}", c.law());
                        n += 1;
                    }
                }
                if k == 0 {
                    assert_eq!(c.join(), "单句");
                }
                c.cycle();
            }
            assert_eq!(c, Claim::simple(a));
        }
    }
    assert_eq!(n, 144);
}

#[test]
fn a_letter_can_only_select_a_predicate_and_an_optional_world() {
    use inf_core::{
        Codec,
        save::{Kind, Save},
    };
    let mut claim = Claim::simple(Measure::Peak.start());
    for _ in 0..3 {
        for witness in [
            None,
            Some(Point::CENTER),
            Point::new(0),
            Point::new(WORLDS - 1),
        ] {
            let note = Note { claim, witness };
            let s = note.save();
            let raw = s.encode();
            assert!(raw.len() <= 24);
            assert_eq!(
                Note::read(&Save::bounded(&raw, &[], 64).unwrap()),
                Some(note)
            );
            let mut extra = s.clone();
            extra.put(b"PASS", &true);
            assert!(Note::read(&extra).is_none());
            let mut wrong = s.clone();
            wrong.kind = Kind::Script;
            assert!(Note::read(&wrong).is_none());
            let bytes = s.raw(KEY).unwrap();
            for n in 0..bytes.len() {
                assert!(Note::from_bytes(&bytes[..n]).is_err())
            }
            for (idx, bad) in [
                (0, 2),
                (1, 49),
                (1, 254),
                (2, 8),
                (3, 0),
                (3, 255),
                (4, 3),
                (5, 8),
                (6, 0),
                (6, 255),
            ] {
                if idx < bytes.len() {
                    let mut v = bytes.to_vec();
                    v[idx] = bad;
                    assert!(Note::from_bytes(&v).is_err());
                }
            }
        }
        claim.cycle();
    }
}

#[test]
fn checking_a_claim_does_not_move_the_stars_or_forge_a_verdict() {
    use super::board::*;
    let first = LESSONS[0].claim;
    let mut b = Board::new(Mode::Author, first).unwrap();
    b.step(120);
    assert_eq!(b.live(), None);
    b.select(Point::new(43).unwrap());
    assert_eq!(b.tested(), 0);
    b.step(240);
    assert_eq!(b.live(), Some(false));
    b.toggle_survey();
    b.step(2);
    assert!(b.surveying());
    b.select(Point::CENTER);
    assert!(!b.surveying());
    b.step(240);
    assert_eq!(b.tested(), 2);
    assert_eq!(b.live(), Some(true));
    assert_eq!(b.response(), None);
    b.toggle_survey();
    for _ in 0..(WORLDS + 1) * 10 {
        b.step(24);
    }
    assert_eq!(b.tested(), WORLDS);
    assert!(!b.surveying());
    let original = b.flight.world.hash();
    let always = Claim::simple(Clause {
        measure: Measure::Closest,
        lower: true,
        amount: 6,
    });
    assert!(b.edit(always));
    assert_eq!(b.inquiry(), Inquiry::CheckedGrid);
    assert_eq!(b.rejected(), 0);
    for (lesson, n) in LESSONS.iter().zip([10usize, 2, 1]) {
        assert!(b.edit(lesson.claim));
        assert_eq!(b.rejected(), n, "{}", lesson.title);
    }
    assert_eq!(
        b.inquiry(),
        Inquiry::Counterexample(Point::new(43).unwrap())
    );
    assert_eq!(b.flight.world.hash(), original);
    b.select(Point::new(43).unwrap());
    assert_eq!(b.response(), None);
    b.step(240);
    let note = b.response().unwrap();
    let sent = Note::read(&note.save()).unwrap();
    let mut r = Board::new(Mode::Guest(sent), always).unwrap();
    assert_eq!(r.tested(), 0);
    assert!(!r.edit(always));
    assert_eq!(r.inquiry(), Inquiry::Unknown);
    r.step(239);
    assert!(r.response().is_none());
    r.step(1);
    assert_eq!(r.response(), Some(sent));
    assert_eq!(r.tested(), 1);
    assert_eq!(r.flight.world.hash(), b.flight.world.hash());
    // A maliciously changed witness triggers simulation, never an award.
    let mut fake = Board::new(
        Mode::Guest(Note {
            witness: Some(Point::CENTER),
            ..sent
        }),
        always,
    )
    .unwrap();
    fake.step(240);
    assert_eq!(fake.live(), Some(true));
    assert_eq!(fake.inquiry(), Inquiry::Unknown);
    assert_eq!(fake.response(), None);
}
