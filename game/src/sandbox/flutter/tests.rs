use super::*;
use inf_core::v4;

fn dance() -> World {
    World::new(Recipe::new(scenes::find("eight").unwrap(), 1, 0), 0)
}

fn experiment(w: &World, power: i32) -> Forecast {
    Forecast::start(w, Trio::new(w, None).unwrap(), power).unwrap()
}

fn future(w: &World, power: i32) -> Forecast {
    let mut f = experiment(w, power);
    f.run(STEPS);
    f
}

fn bytes(w: &World) -> Vec<u8> {
    w.save(&Eye::new(&w.recipe, w.now()))
}

#[test]
fn only_the_other_two_stars_receive_the_impulse() {
    let w = dance();
    let mut f = experiment(&w, 300);
    let control = &f.lines[0];
    let kicked = &f.lines[1];
    let [p0, a0, b0] = f.trio.bodies(&control.now).unwrap();
    let [p1, a1, b1] = f.trio.bodies(&kicked.now).unwrap();
    assert_eq!(p0, p1);
    assert_ne!(a0.vel, a1.vel);
    assert_ne!(b0.vel, b1.vel);
    assert!(control.input_at(w.tick()).unwrap().matter.cmds.is_empty());
    assert_eq!(kicked.input_at(w.tick()).unwrap().matter.cmds.len(), 2);
    assert_eq!(f.samples[0].apart, 0.);
    f.run(STEPS);
    assert_eq!(f.stop, Some(Stop::Horizon));
    let first = f.first.unwrap();
    assert!(
        first > 1
            && f.samples[..first].iter().all(|s| s.apart < 1.)
            && f.samples[first].apart >= 1.
    );
    assert_eq!(first, 209);
}

#[test]
fn first_crossing_changes_on_a_single_detent_in_either_direction() {
    let w = dance();
    for (power, first, peak) in [
        (-295, Some(213), 1.003047978_f64),
        (-294, None, 0.999844907),
        (100, None, 0.367520257),
        (263, None, 0.996379469),
        (264, Some(214), 1.000359355),
        (300, Some(209), 1.144589143),
    ] {
        let a = future(&w, power);
        assert_eq!(a.stop, Some(Stop::Horizon));
        assert_eq!(a.first, first);
        let actual = a.samples.iter().map(|s| s.apart).fold(0., f64::max);
        assert!((actual - peak).abs() < 1e-8, "{power} {actual}");
    }
}

#[test]
fn conservation_in_an_unequal_four_dimensional_pair() {
    let mut w = dance();
    let c = &mut w.many.cur_mut().now.cosmos;
    c.laws.dim = 4;
    c.bodies[0].mass = 9.;
    c.bodies[1].mass = 2.;
    c.bodies[0].pos += v4(0., 3., -0.2, 1.2);
    c.bodies[1].vel += v4(0.2, 3., 1., -4.);
    for strength in [-LIMIT, -10, 1, 72, LIMIT] {
        let f = experiment(&w, strength);
        let [p, a, b] = f.trio.bodies(w.now()).unwrap();
        let [q, m, n] = f.trio.bodies(&f.lines[1].now).unwrap();
        assert_eq!(p, q);
        let left = (m.vel - a.vel) * a.mass;
        let right = (n.vel - b.vel) * b.mass;
        let dr = b.pos - a.pos;
        let refspeed = (w.now().laws.big_g() * (a.mass + b.mass) / dr.len()).sqrt();
        let dv = dr * (refspeed * strength as f64 / 1e4 / dr.len());
        assert!((left + right).len() < 2e-14);
        assert!(((n.vel - b.vel) - (m.vel - a.vel) - dv).len() < 2e-14);
        for i in 0..4 {
            for j in 0..i {
                let [d, l] = [dr.arr(), left.arr()];
                assert!((d[i] * l[j] - d[j] * l[i]).abs() < 5e-14)
            }
        }
    }
}

#[test]
fn scrub_and_reload_both_real_futures_without_overwriting_the_parent() {
    let mut w = dance();
    for _ in 0..37 {
        w.live(1. / 60.)
    }
    w.look_at(9);
    let old = w.many.cur().end();
    let original = identity(&w);
    let mut f = experiment(&w, 300);
    while f.stop.is_none() {
        f.run(7)
    }
    let other = future(&w, 300);
    assert_eq!(f.samples, other.samples);
    let times = [0, 1, 13, 79, 150, f.samples.len() - 1];
    f.commit(&mut w, 79).unwrap();
    assert_eq!(w.tick(), 89);
    assert_eq!(w.lever, 0.);
    assert!(w.past() && w.ghost().is_some());
    let (mut read, _) = World::load(&bytes(&w), 2).unwrap();
    assert_eq!((read.many.active, read.twin), (2, Some(1)));
    assert_eq!(read.many.lines[0].time.end(), old);
    assert_eq!(read.many.lines[0].time.tick, 9);
    for (i, l) in read.many.lines.iter_mut().skip(1).enumerate() {
        assert_eq!((l.parent, l.born, l.time.start()), (Some(0), 9, 9));
        for k in times {
            l.time.seek(10 + k as u64);
            let p = other.trio.bodies(&l.time.now).unwrap().map(|b| b.pos);
            assert_eq!(p, other.samples[k].positions[i]);
        }
        l.time.seek(9);
        let mut e = Writer::new();
        l.time.now.save(&mut e);
        assert_eq!(e.buf, original[..e.buf.len()]);
    }
    read.enter(0);
    read.look_at(9);
    assert_eq!(identity(&read), original);
}

#[test]
fn zero_strength_is_a_null_test_with_the_same_clock() {
    let w = dance();
    let f = future(&w, 0);
    assert_eq!(f.first, None);
    assert_eq!(f.samples.len(), STEPS + 1);
    assert!(
        f.samples
            .iter()
            .all(|s| s.apart == 0. && s.positions[0] == s.positions[1])
    );
    assert_eq!(f.lines[0].now.hash(), f.lines[1].now.hash());
    let z = future(&w, 100);
    for k in 0..z.samples.len() {
        assert_eq!(
            z.lines[0].input_at(k as u64).unwrap().matter.dt,
            z.lines[1].input_at(k as u64).unwrap().matter.dt
        );
    }
}

#[test]
fn invalid_selection_stale_preview_and_full_tree_are_atomic() {
    let mut w = dance();
    let before = bytes(&w);
    let mut trio = Trio::new(&w, None).unwrap();
    let mut observers = std::collections::BTreeSet::new();
    for _ in 0..3 {
        observers.insert(trio.witness);
        let _ = trio.bodies(w.now()).unwrap();
        trio.next(w.now(), 0);
    }
    assert_eq!(observers.len(), 3);
    assert!(matches!(
        Forecast::start(&w, trio, i32::MIN),
        Err(Fault::Range)
    ));
    trio.pair[0] = trio.witness;
    assert!(matches!(
        Forecast::start(&w, trio, 1),
        Err(Fault::NeedThree)
    ));
    let f = future(&w, 100);
    assert_eq!(before, bytes(&w));
    w.live(1. / 60.);
    let after = bytes(&w);
    assert_eq!(f.commit(&mut w, 0), Err(Fault::Changed));
    assert_eq!(after, bytes(&w));
    let f = future(&w, 50);
    while w.many.lines.len() < w.many.max - 1 {
        w.many.fork().unwrap();
    }
    let full = bytes(&w);
    assert_eq!(f.commit(&mut w, 1), Err(Fault::Full));
    assert_eq!(full, bytes(&w));
}

#[test]
fn first_impact_does_not_substitute_merged_bodies() {
    let mut w = dance();
    let c = &mut w.many.cur_mut().now.cosmos;
    for b in &mut c.bodies {
        b.radius = 1.;
    }
    let f = future(&w, 10);
    assert_eq!(f.stop, Some(Stop::Contact(3)));
    for l in &f.lines {
        assert_eq!(l.end(), 1);
    }
    assert_eq!(f.samples.len(), 1);
    assert_eq!(f.commit(&mut w, 0), Err(Fault::NoSample));
}
