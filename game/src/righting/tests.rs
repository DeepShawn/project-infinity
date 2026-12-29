use super::*;
use crate::armillary::{PORTS, ports};
use inf_core::save::{Kind as Format, Save, tag};

fn p(i: u8) -> Shape {
    Shape::at(i).unwrap()
}

fn fly(f: &mut Flight, path: &[u8]) {
    for &i in path {
        assert!(f.step(p(i)), "{} {:?}", i, f.track.path());
    }
}

fn guide(f: &mut Flight) {
    let n = f.remaining().unwrap();
    for i in (0..n).rev() {
        assert!(f.step(f.suggestion().unwrap()));
        assert_eq!(f.remaining(), Some(i));
    }
    assert!(f.solved());
    assert_eq!(f.suggestion(), None);
}

#[test]
fn orbiting_one_cell_and_reversing_an_arm() {
    let mut f = Flight::new(Dock::level(0).unwrap());
    assert_eq!(f.card(false).unwrap().raw(KEY), Some([1, 0, 0].as_slice()));
    assert_eq!(f.remaining(), Some(4));
    fly(&mut f, &[5, 6, 1, 0]);
    assert!(f.track.closed());
    assert_eq!(f.track.hull.degrees(), -CELL);
    assert_eq!(f.remaining(), None);
    assert!(!f.solved());
    assert!(!f.step(p(1)));
    for _ in 0..4 {
        assert!(f.undo());
    }
    assert!(!f.undo());
    fly(&mut f, &[1, 6, 5, 0]);
    assert!(f.solved());
    assert_eq!(f.track.area(), 1);
    assert_eq!(f.track.sample(4.), Some(f.track.hull.stopped()));
    assert_eq!(f.track.sample(4.01), None);
    assert_eq!(f.track.sample(-0.01), None);
    assert_eq!(f.track.sample(f64::NAN), None);
    let mid = f.track.sample(1.5).unwrap();
    assert!((mid.hull.to_degrees() - 5.25).abs() < 1e-13);
    assert!(mid.kinetic() > 0.);
    assert!(!f.step(p(5)));
}

fn round_trip(f: &mut Flight) {
    let challenge = f.card(false).unwrap();
    assert!(f.card(true).is_none());
    guide(f);
    let reply = f.card(true).unwrap();
    let guest = Flight::read(&Save::from_code(&reply.to_code(), &[]).unwrap()).unwrap();
    assert!(guest.solved());
    assert_eq!(guest.dock(), f.dock);
    assert_eq!(guest.track(), f.track);
    assert_eq!(guest.card(false).unwrap().encode(), challenge.encode());
    for i in 0..f.track.count() {
        let pose = f.track.sample(i as f64 + 0.5).unwrap();
        let [a, b] = pose.angular_momentum();
        assert!((a + b).abs() < 1e-12);
    }
}

#[test]
fn all_challenges_and_all_outbound_ports_use_the_measured_angle() {
    for i in 0..LEVELS {
        let dock = Dock::level(i).unwrap();
        let mut f = Flight::new(dock);
        assert_eq!(f.remaining(), Some(dock.limit()));
        round_trip(&mut f);
    }
    let mut bins = [0, 0];
    for h in 0..PORTS {
        let start = Course::new(h).unwrap();
        assert!(Dock::transfer(start).is_none());
        for a in ports(start.choices()) {
            let first = start.step(a).unwrap();
            for b in ports(first.choices()) {
                let outbound = first.step(b).unwrap().step(h).unwrap();
                let dock = Dock::transfer(outbound).unwrap();
                assert_eq!(dock.target(), Some(outbound.route().angle()));
                let mut f = Flight::new(dock);
                round_trip(&mut f);
                assert!((dock.target().unwrap() - f.track.hull.degrees()).abs() <= CAPTURE);
                assert!((dock.target().unwrap() - f.track.hull.degrees()).abs() > 0.08);
                bins[usize::from(dock.area == 7)] += 1;
            }
        }
    }
    assert_eq!(bins, [384, 192]);
}

#[test]
fn a_players_closed_stroke_creates_a_fresh_question_without_the_answer() {
    let mut maker = Flight::new(Dock::maker());
    assert!(maker.card(false).is_none());
    assert!(maker.toggle(p(6)));
    assert!(!maker.toggle(p(0)));
    fly(&mut maker, &[1, 0]);
    assert!(maker.seal().is_none());
    maker.reset();
    fly(&mut maker, &[1, 2, 7]);
    assert!(!maker.toggle(p(2)));
    assert!(!maker.step(p(6)));
    assert!(maker.seal().is_none());
    fly(&mut maker, &[12, 11, 10, 5, 0]);
    assert_eq!(maker.track.area(), 4);
    let packet = maker.card(false).unwrap();
    assert_eq!(packet.raw(KEY).unwrap(), &[1, 2, 20, 8, 64, 0, 0, 0]);
    let mut guest = Flight::read(&packet).unwrap();
    assert_eq!(guest.track.count(), 0);
    assert_eq!(guest.remaining(), Some(8));
    assert!(!guest.toggle(p(6)));
    round_trip(&mut guest);
    assert_eq!(guest.track, maker.track);
}

#[test]
fn refuse_unreachable_grids_false_replies_and_noncanonical_headers() {
    let valid = [1, 2, 17, 4, 0, 0, 0, 0];
    let mail = |b: &[u8]| {
        let mut s = Save::new(Format::World);
        s.chunks.push((tag(KEY), b.to_vec()));
        s
    };
    let raw = |b: &[u8]| Flight::read(&mail(b));
    assert!(raw(&valid).is_some());
    for (ix, invalid) in [
        (0, 0),
        (0, 2),
        (1, 3),
        (2, 16),
        (2, 33),
        (2, 18),
        (3, 0),
        (3, 9),
        (3, 18),
        (4, 1),
        (4, 64),
        (7, 2),
    ] {
        let mut b = valid;
        b[ix] = invalid;
        assert!(raw(&b).is_none(), "{b:?}");
    }
    for prefix in 0..valid.len() {
        assert!(raw(&valid[..prefix]).is_none());
    }
    for tail in [
        &[1, 6, 5][..],
        &[0, 6, 5, 0],
        &[1, 6, 5, 33],
        &[5, 6, 1, 0],
        &[1, 6, 5, 0, 5],
    ] {
        assert!(raw(&[&valid[..], tail].concat()).is_none());
    }
    for data in [
        &[1, 0, 255][..],
        &[1, 1, 0, 0, 0],
        &[1, 1, 0, 255, 0],
        &[1, 1, 25, 0, 1],
    ] {
        assert!(raw(data).is_none());
    }
    let mut s = mail(&valid);
    s.chunks.push((tag(b"XXXX"), vec![]));
    assert!(Flight::read(&s).is_none());
    let mut extra = mail(&valid);
    extra.chunks[0].1.extend([1; 4096]);
    assert!(Flight::read(&extra).is_none());
}
