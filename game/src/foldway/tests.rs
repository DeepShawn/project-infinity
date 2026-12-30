use crate::{
    chamber::{Act, Input},
    fix::Pair,
    foldway::{Crossings, LETTER, RATIO, Stride},
    parallax::VISITS,
    session::Session,
};
fn march(s: &mut Session, stride: &mut Stride, until_arrival: bool) {
    // Feed taps and straight walking only. Continue to hold for another
    // second to test that a long press cannot slide past the pan.
    stride.press(s.now(), false);
    let mut brake_ticks = 0;
    for i in 0..630 {
        if i % 6 == 0 {
            stride.press(s.now(), true);
        }
        let walk = stride.next_input(s.now(), [0; 2]);
        s.step(Input {
            walk,
            ..Input::default()
        });
        if until_arrival && s.now().done {
            return;
        }
        if *stride == Stride::Braking {
            assert_eq!(walk, [0; 2]);
            brake_ticks += 1;
            if brake_ticks == 60 && !until_arrival {
                assert!(Stride::over(s.now(), 1.1));
                return;
            }
        }
    }
    panic!("missed the pan or destination at {}", s.now().tick);
}
fn lift(s: &mut Session) {
    let tap = Stride::reach(s.now()).expect("seal must be within reach");
    s.step(Input {
        tap,
        act: Act::Tap,
        ..Input::default()
    });
    assert_eq!(s.me().unwrap().held, Some(0));
}
fn lower(s: &mut Session) {
    s.step(Input {
        act: Act::Drop,
        ..Input::default()
    });
    for _ in 0..60 {
        s.step(Input::default());
    }
    assert!(s.me().unwrap().held.is_none());
}
fn run(j: usize, cross: &Crossings, p: &Pair, home: usize, early: bool) {
    let (l, r) = cross.bridge(p, home).unwrap();
    let mut s = Session::new(l);
    for _ in 0..40 {
        s.step(Input::default());
    }
    lift(&mut s);
    let mut stride = Stride::Off;
    for lap in 0..=j {
        march(&mut s, &mut stride, false);
        let c = s.now();
        assert_eq!(c.sheets[0].kept, 0);
        assert_eq!(c.me().unwrap().space, 1);
        let size = (0..=lap).fold(1., |z, _| z * RATIO);
        assert_eq!(c.me().unwrap().size, size);
        let b = &c.bodies[0];
        assert!((b.mass - LETTER * size * size * size).abs() < 1e-8);
        assert_eq!(b.mass >= f64::from(r.limit), j == lap);
        println!(
            "{} -> {} pass {} tick {} actor {} cargo {:.6} z {:.6}",
            r.names[0],
            r.names[1],
            lap + 1,
            c.tick,
            size,
            b.mass,
            b.pos.z
        );
        if early && lap < j {
            lower(&mut s);
            assert_eq!(s.now().sheets[0].signals, 0);
            lift(&mut s);
        }
    }
    lower(&mut s);
    assert_eq!(s.now().sheets[0].kept, 1);
    march(&mut s, &mut stride, true);
    assert!(s.now().done);
    assert_eq!(s.now().sheets[0].signals, 1);
    println!("arrived tick {}", s.now().tick);
}
#[test]
fn release_with_optional_early_attempts() {
    for (j, v) in VISITS.into_iter().enumerate() {
        let (x, h, _) = v.reconstruct().unwrap();
        let land = x.here.land.as_ref().unwrap();
        let p = Pair::find(j, land.seed, land.radius, &h).unwrap();
        let towns = Crossings::at(&p, &h).unwrap();
        for home in 0..2 {
            run(j, &towns, &p, home, false);
            if j > 0 {
                run(j, &towns, &p, home, true);
            }
        }
    }
}
use crate::bot::Bot;
fn hall() -> crate::level::Level {
    let (x, h, _) = VISITS[0].reconstruct().unwrap();
    let l = x.here.land.as_ref().unwrap();
    let pair = Pair::find(0, l.seed, l.radius, &h).unwrap();
    Crossings::at(&pair, &h)
        .unwrap()
        .bridge(&pair, 0)
        .unwrap()
        .0
}
#[test]
fn returning_through_the_same_gate_undoes_the_scale() {
    let mut b = Bot::new(hall());
    b.wait(28);
    b.take(0).unwrap();
    for (g, q) in [(0, RATIO), (1, 1.), (3, 1.), (1, 1. / RATIO)] {
        b.enter(g).unwrap();
        println!(
            "transition g {g} walker {} seal {}",
            b.me().space,
            b.s.now().bodies[0].space
        );
        // At the threshold a seal held in front can still be a room away.
        b.walk(0., 0.).unwrap();
        b.wait(36);
        let c = b.s.now();
        let v = &c.bodies[0];
        println!(
            "g {g} size {} mass {} z {} feet {:.3} held {:?}",
            b.me().size,
            v.mass,
            v.pos.z,
            b.me().feet.z,
            b.me().held
        );
        assert_eq!(b.me().held, Some(0));
        assert!((b.me().size - q).abs() < 1e-9);
        assert!((v.mass - LETTER * q * q * q).abs() < 1e-7);
    }
    assert_eq!(b.s.now().sheets[0].kept, 0);
}
#[test]
fn a_large_person_cannot_certify_the_load() {
    let mut b = Bot::new(hall());
    b.wait(28);
    b.walk(2., 3.).unwrap();
    b.walk(2., -2.).unwrap();
    b.enter(0).unwrap();
    b.walk(0., 0.).unwrap();
    b.wait(30);
    assert_eq!(b.me().space, 1);
    assert!(b.me().size > 1.2);
    assert_eq!(b.s.now().sheets[0].kept, 0);
    b.walk(0., -3.3).unwrap();
    assert!(!b.s.now().done);
}

#[test]
fn if_the_carrier_backs_up_the_seal_can_still_be_abroad() {
    let mut b = Bot::new(hall());
    b.wait(28);
    b.take(0).unwrap();
    b.enter(0).unwrap();
    b.wait(36);
    b.enter(1).unwrap();
    b.wait(36);
    let c = b.s.now();
    assert_eq!(b.me().space, 0);
    assert_eq!(b.me().size, 1.);
    assert_eq!(c.bodies[0].space, 1);
    assert_eq!(c.bodies[0].mass, 23.4375);
    assert!(!Stride::over(c, 1.1));
    b.walk(0., 0.).unwrap();
    let c = b.s.now();
    assert_eq!(c.bodies[0].space, 0);
    assert!((c.bodies[0].mass - LETTER).abs() < 1e-8);
}
