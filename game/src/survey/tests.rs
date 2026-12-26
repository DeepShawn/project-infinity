use super::*;
use crate::{
    chamber::{Cmd, Input, What2},
    level::{EYE, at},
    levels,
    session::Session,
};
use inf_spacetime::World;

fn level(id: &str) -> Level {
    let l = levels::build(levels::stage(id).unwrap());
    assert_eq!(l.fault(), None);
    l
}
fn fire(s: &mut Session, cmd: Cmd) {
    s.step(Input {
        cmds: vec![cmd],
        ..Input::default()
    });
}
fn reading(s: &Session, i: usize) -> Reading {
    let world = s.now();
    world.built.stations[i].read(world, 0).unwrap()
}

#[test]
fn two_sides_of_the_same_corridor() {
    let mut s = Session::new(level("horizon"));
    let a = reading(&s, 0);
    let b = reading(&s, 1);
    let (End::Loop(forward), End::Loop(backward)) = (a.end, b.end) else {
        panic!("{a:?}\n{b:?}")
    };
    assert_eq!(forward.extent, Extent::Finite(12.));
    assert_eq!(backward.extent, Extent::Infinite);
    assert_eq!(forward.after(4), Some(11.5));
    assert_eq!(backward.after(4), Some(244.));
    assert_eq!(forward.ratio * backward.ratio, 1.);
    assert_eq!(s.now().sheets[0].signals, 0);
    fire(&mut s, Cmd::Survey(1));
    assert_eq!(s.now().sheets[0].signals, 2);
    fire(&mut s, Cmd::Survey(255));
    assert_eq!(s.now().sheets[0].signals, 2);
    fire(&mut s, Cmd::Survey(0));
    assert_eq!(s.now().sheets[0].signals, 3);
    let restored = Session::restore(&s.store()).unwrap();
    assert_eq!(restored.now().hash(), s.now().hash());
}
#[test]
fn an_obstruction_prevents_a_certificate_then_falls_out_of_the_beam() {
    let mut l = level("horizon");
    l.cube(0, at(0., EYE, -1.45), 0.23, 3);
    let mut s = Session::new(l);
    assert!(matches!(reading(&s, 0).end, End::Hit(_)));
    fire(&mut s, Cmd::Survey(0));
    assert_eq!(s.now().sheets[0].signals, 0);
    for _ in 0..70 {
        s.step(Input::default());
    }
    fire(&mut s, Cmd::Survey(0));
    assert_eq!(s.now().sheets[0].signals, 1);
    assert!(s.leave(false));
    s.watch(0);
    assert!(matches!(reading(&s, 0).end, End::Hit(_)));
    assert_eq!(s.now().sheets[0].signals, 0);
    s.give_up();
    assert_eq!(s.now().sheets[0].signals, 1);
}
#[test]
fn changing_the_past_changes_the_echoes_measurement() {
    let mut s = Session::new(level("spindle"));
    fire(&mut s, Cmd::Survey(0));
    assert_eq!(s.now().sheets[0].signals, 0);
    fire(&mut s, Cmd::Sew(0, 3));
    assert!(matches!(reading(&s, 0).end, End::Hit(_)));
    fire(&mut s, Cmd::Sew(2, 1));
    let r = reading(&s, 0);
    let End::Loop(path) = r.end else {
        panic!("{r:?}")
    };
    assert_eq!(
        (path.ratio, path.extent, path.period),
        (4., Extent::Finite(16.), 2)
    );
    assert_eq!(r.legs.len(), 3);
    for (leg, exact) in r.legs.iter().zip([4., 7., 2.]) {
        assert!((leg.apparent() - exact).abs() < 1e-12);
    }
    for _ in 0..16 {
        s.step(Input::default());
    }
    fire(&mut s, Cmd::Survey(0));
    assert_eq!(s.now().sheets[0].signals, 1);
    let mut unbroken = Session::restore(&s.store()).unwrap();
    for q in [&mut s, &mut unbroken] {
        assert!(q.leave(false));
        q.watch(6);
        assert_eq!(q.now().sheets[0].signals, 0);
        assert!(q.arrive());
    }
    fire(&mut s, Cmd::Unsew(2));
    unbroken.step(Input::default());
    for _ in 7..20 {
        s.step(Input::default());
        unbroken.step(Input::default());
    }
    assert_eq!(s.now().tick, 20);
    assert!(s.now().events.iter().any(|e| e.kind == What2::Deny));
    assert_eq!(s.now().sheets[0].signals, 0);
    assert_eq!(unbroken.now().sheets[0].signals, 1);
    assert_ne!(unbroken.now().hash(), s.now().hash());
    assert_eq!(
        Session::restore(&s.store()).unwrap().now().hash(),
        s.now().hash()
    );
}
#[test]
fn definitions_are_opt_in_bounded_and_validate_space_dimension_and_bits() {
    let mut l = level("spindle");
    for row in [
        "0 0 0 0 0 1 -Z 12",
        "0 9 0 0 0 0 -Z 4",
        "0 0 NaN 0 0 0 +X 1",
        "0 0 0 0 0 0 -W 12",
        "0 0 0 0 0 0 +Z 1e99",
        "88 0 0 0 0 0 +Z ∞",
        "0 0 0 0 0 0 +Z 12 run",
    ] {
        l.script = format!("尺规 1\n{row}");
        assert!(l.fault().is_some(), "{row}");
    }
    l.script = "尺规 1\n".to_owned() + &"0 0 0 0 0 0 +Z 12\n".repeat(9);
    assert!(l.fault().is_some());
    l.script = "尺规 1\n0 0 0 1 1 0 +W ∞".to_string();
    l.four = true;
    assert_eq!(stations(&l).unwrap()[0].direction, V4::W);
    l.powers &= !power::SURVEY;
    assert_eq!(stations(&l), Some(vec![]));
}
