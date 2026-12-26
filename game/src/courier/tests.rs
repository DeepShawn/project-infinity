use super::*;
use crate::{bot::Bot, draft::CELL, sandbox::scenes::HERE};
use inf_core::V4;

fn hit(value: f64) -> Event {
    Event::Impact { pos: V4::ZERO, of: [24, 10], vapour: false, energy: value }
}

#[test]
fn a_flash_is_not_enough() {
    let boom = Event::Impact { pos: V4::ZERO, of: [24, 0], vapour: true, energy: 0.001 };
    assert!(Spark::best(&[boom, hit(f64::NAN), hit(-0.1), hit(f64::INFINITY), hit(1e-48)], HERE).is_none());
    assert!(Spark::best(&[Event::Bounce { pos: V4::ZERO, of: [24, 10], energy: 1.0 }], HERE).is_none());
    let flash = Spark::best(&[hit(2e-7), hit(1e-7)], HERE).unwrap();
    // Identical physical quantities measured with a different length, mass and time unit.
    let other = Spark::observe(&hit(1e-7), Unit { au: 3., year: 6., sun: 8. }).unwrap();
    assert!((other.joules / flash.joules - 1.).abs() < 1e-12);
    assert!((flash.joules / 8.936e30 - 1.0).abs() < 0.002);
    assert!((flash.arrive(10) / flash.arrive(11) - 10.).abs() < 1e-12);
}

#[test]
fn a_real_impact_can_be_received_and_the_return_envelope_is_walkable() {
    let (tick, hit) = survey::collision().unwrap();
    let (x, _) = square();
    let unchanged = survey::history(&x, vec![]).unwrap();
    let mut mail = Letter::collect(hit);
    assert_eq!(mail.step(), 1);
    let mut parts = vec![];
    for layers in [0, hit.filters(), hit.filters() - 5] {
        mail.adjust(layers);
        assert!(mail.result.is_none());
        let sign = hit.sign(layers);
        let changed = survey::history(&x, vec![sign]).unwrap();
        assert!(!mail.observe(&changed, &unchanged));
        assert!(!mail.observe(&unchanged, &unchanged));
        assert!(mail.observe(&unchanged, &changed));
        let r = mail.result.as_ref().unwrap();
        println!(
            "tick={} energy={:e} layers={} kind={} homes {}→{} ruins {}→{} accepted {}",
            tick,
            hit.joules,
            layers,
            sign.kind,
            r.before,
            r.after,
            r.old,
            r.ruins,
            r.accepted()
        );
        assert_eq!(Letter::unpack(&mail.pack()).as_ref(), Some(&mail));
        parts.push(mail.board().is_some());
    }
    assert_eq!(parts, [false, false, true]);
    assert_eq!(mail.step(), 2);
    let level = mail.board().unwrap().level().unwrap();
    let mut b = Bot::new(level);
    b.limit = 280;
    assert!(b.finish().is_err());
    assert!(!b.s.now().done && b.me().feet.z > 0.0 && b.me().feet.w.abs() < 1e-6);
    b.walk(0., CELL).unwrap();
    b.turn(V4::X).unwrap();
    b.walk4(0., CELL, CELL).unwrap();
    b.walk4(0., -CELL, CELL).unwrap();
    b.turn(V4::W).unwrap();
    b.finish().unwrap();
    assert!(b.s.now().done);
}

#[test]
fn a_link_or_a_partial_local_letter_cannot_award_a_stamp() {
    let mut mail = Letter::default();
    let mut packet = Save::new(Kind::World);
    packet.put(b"MAIL", &mail);
    assert!(Letter::unpack(&packet.encode()).is_none());
    mail.sealed = true;
    assert!(Letter::unpack(&mail.pack()).is_none());
    mail.spark = Some(Spark { bodies: [2, 3], joules: 1e31 });
    assert!(Letter::unpack(&mail.pack()).is_none());
    mail.sealed = false;
    mail.layers = 100;
    assert!(Letter::unpack(&mail.pack()).is_none());
}
