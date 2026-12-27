use super::*;
use crate::{
    chamber::{Cmd, Input},
    level::{Lever, Pulse, at},
    session::Session,
};
use inf_core::Codec;
use inf_spacetime::World;

fn duet() -> Level {
    let mut l = Level::new("试钟");
    l.powers |= power::CHIME | power::REWIND | power::FORK;
    l.goal.pos = at(0., 2., -4.);
    l.script = "合唱 1\n18 12 9\n3 4".into();
    for i in 0..2 {
        l.levers.push(Lever {
            space: 0,
            center: at(-1. + 2. * i as f64, 1., -2.),
            half: inf_core::v4(0.1, 0.15, 0.1, 0.1),
            signal: i,
            once: false,
            lock: None,
        })
    }
    l
}

#[test]
fn only_explicit_well_bounded_scores_have_switches() {
    let mut l = duet();
    assert_eq!(Score::parse(&l).unwrap().all(), 7);
    for bad in [
        "合唱 2\n18 12 9\n3 4",
        "合唱 1\n8 12 12\n3 4",
        "合唱 1\n7 12 0\n3 4",
        "合唱 1\n12 12 0\n0 3",
        "合唱 1\n12 12 0\n4 5",
        "合唱 1\n12 12 0\n4 3 2",
        "合唱 1\n12 12 0\n3 4\nend",
        "合唱 1\n12 12 0 3\n3 4",
        "合唱 1\n12 61 0\n4 3",
    ] {
        l.script = bad.into();
        assert!(Score::parse(&l).is_none(), "{bad}");
        assert!(l.fault().is_some())
    }
    let mut l = duet();
    l.pulses.push(Pulse {
        signal: 2,
        every: 4.,
        on: 0.1,
        shift: 0.,
    });
    assert!(Score::parse(&l).is_none());
    l.powers &= !power::CHIME;
    assert!(!Score::parse(&l).unwrap().active());
    assert!(Session::new(l).now().sheets[0].trails.is_empty());
    assert_eq!(
        Cmd::from_bytes(&Cmd::Strike(3).to_bytes()).unwrap(),
        Cmd::Strike(3)
    );
}

fn press(s: &mut Session, index: u8) {
    s.step(Input {
        cmds: vec![Cmd::Strike(index)],
        ..Input::default()
    });
}
fn wait(s: &mut Session, t: u64) {
    for _ in 0..t {
        s.step(Input::default())
    }
}
fn clock(s: &Session, k: usize) -> Clock {
    s.now().built.chime.clock(&s.now().sheets[k]).unwrap()
}

#[test]
fn independent_integer_reference_for_each_pair_of_strike_times() {
    let s = Score::parse(&duet()).unwrap();
    for a in 0u64..36 {
        for b in (a + 1)..60 {
            let c = Clock([b * 18 + 1, a + 1, b + 1, 0, 0, 0, 0, 0]);
            let want = (b..=b + 24).find(|t| {
                *t > a && *t > b && (*t - a) % 3 == 0 && (*t - b) % 4 == 0 && *t % 12 == 9
            });
            assert_eq!(want, c.meeting(&s));
            assert_eq!(want, (b..=b + 24).find(|&t| c.signals(&s, t) == 7));
        }
    }
}

#[test]
fn idle_time_duplicate_overwrite_and_saved_progress() {
    let mut s = Session::new(duet());
    assert_eq!(s.level().fault(), None);
    let score = s.now().built.chime.clone();
    assert!(score.active());
    wait(&mut s, 5);
    press(&mut s, 99);
    assert!(!clock(&s, 0).started());
    press(&mut s, 0);
    press(&mut s, 1);
    assert_eq!(clock(&s, 0).strike(1), None);
    wait(&mut s, 16);
    press(&mut s, 1);
    assert_eq!(clock(&s, 0).meeting(&score), Some(9));
    wait(&mut s, 18 * 8 - 2);
    assert_ne!(s.now().sheets[0].signals, 7);
    wait(&mut s, 1);
    assert_eq!(s.now().sheets[0].signals, 7);
    let mut t = Session::restore(&s.store()).unwrap();
    assert_eq!(s.now().hash(), t.now().hash());
    press(&mut s, 0);
    assert_eq!(clock(&s, 0).meeting(&score), Some(21));
    assert_ne!(s.now().sheets[0].signals, 7);
    wait(&mut s, 17);
    press(&mut s, 0);
    assert_eq!(clock(&s, 0).meeting(&score), None);
    wait(&mut t, 200);
    let mut broken = s.now().sheets[0].clone();
    broken.trails[0][7] = 1;
    assert!(!score.sane(&broken, 0));
    broken.trails[0] = [50, 2, 2, 0, 0, 0, 0, 0];
    assert!(!score.sane(&broken, 0));
    assert_eq!(clock(&t, 0).meeting(&score), Some(21));
}

#[test]
fn a_future_clock_grafted_onto_an_idle_past_keeps_its_own_time() {
    let mut s = Session::new(duet());
    wait(&mut s, 30);
    press(&mut s, 0);
    wait(&mut s, 18);
    press(&mut s, 1);
    wait(&mut s, 36);
    let old = clock(&s, 0);
    assert!(s.leave(true));
    s.watch(9);
    assert!(s.arrive());
    wait(&mut s, 1);
    assert_eq!(s.now().sheets.len(), 2);
    assert!(!clock(&s, 0).started());
    assert_eq!(clock(&s, 1).elapsed(), old.elapsed() + 1);
    assert_eq!(clock(&s, 1).strike(1), Some(1));
    press(&mut s, 1);
    assert_eq!(clock(&s, 0).strike(1), Some(0));
    assert_eq!(clock(&s, 1).strike(1), Some(1));
    let now = Session::restore(&s.store()).unwrap();
    assert_eq!(s.now().hash(), now.now().hash());
    assert!(s.tl.verify());
}

#[test]
fn a_finished_room_is_rebuilt_by_inputs_alone() {
    use crate::{
        bot::Bot,
        levels,
        session::reel::{Reel, Source},
    };
    for name in ["chime", "tower"] {
        let n = levels::STAGES.iter().position(|r| r.id == name).unwrap();
        let stage = &levels::STAGES[n];
        let l = levels::build(stage);
        assert_eq!(l.fault(), None);
        let mut bot = Bot::new(l);
        (stage.solve)(&mut bot).unwrap();
        assert!(bot.s.now().done && bot.s.tl.verify());
        let raw = Reel::capture(&bot.s, Source::stage(n, None).unwrap())
            .unwrap()
            .encode()
            .unwrap();
        let mut replay = Reel::read(&raw).unwrap().start().unwrap();
        while !replay.advance(13).unwrap() {}
        assert!(replay.verified());
        assert_eq!(replay.session().now().hash(), bot.s.now().hash());
        if name == "tower" {
            assert_eq!(replay.reel().turns(), 1)
        }
    }
}
