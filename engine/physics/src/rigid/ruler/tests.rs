use super::*;
use crate::rigid::{Shape, Solid, raycast};
use inf_core::{m, v3, v4};
use inf_spacetime::Gate;

fn floor(q: f64) -> Arena {
    let mut a = Arena::default();
    let open = |k| v3(k, 2. * k, k);
    a.net
        .gates
        .push(Gate::upright(0, V4::Z * -4., V4::Z, open(1.)));
    a.net
        .gates
        .push(Gate::upright(0, V4::Z * 4., V4::Z * -1., open(q)));
    a.net.connect(0, 1);
    a.solids
        .push(Solid::new(0, V4::Z * -5., v4(9., 9., 0.1, 9.)));
    a
}
fn read(a: &Arena, o: V4, d: V4) -> Reading {
    measure(a, &[], 0, o, d, 200., None).unwrap()
}
fn loop_at(a: &Arena, o: V4, d: V4) -> Circuit {
    let r = read(a, o, d);
    let End::Loop(c) = r.end else {
        panic!("unclosed {:?}", r.end)
    };
    c
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} {b}");
}
#[test]
fn a_twelve_metre_infinite_hallway_and_its_reverse() {
    let a = floor(2.);
    let forward = loop_at(&a, V4::ZERO, V4::Z * -1.);
    assert_eq!((forward.anchor, forward.period), (0, 1));
    close(forward.ratio, 2.);
    close(forward.first, 4.);
    close(forward.lap, 4.);
    let Extent::Finite(limit) = forward.extent else {
        panic!("no finite limit")
    };
    close(limit, 12.);
    for i in 0..128 {
        close(forward.after(i).unwrap(), 12. - 8. * 0.5_f64.powi(i as i32));
    }
    let back = loop_at(&a, V4::ZERO, V4::Z);
    close(back.ratio, 0.5);
    assert_eq!(back.extent, Extent::Infinite);
    for i in 0..10 {
        close(
            back.after(i).unwrap(),
            4. + 16. * (2_f64.powi(i as i32) - 1.),
        );
    }
    assert_eq!(back.after(u32::MAX), None);
    let even = loop_at(&floor(1.), V4::ZERO, V4::Z * -1.);
    assert_eq!(even.extent, Extent::Infinite);
    close(even.after(1_000_000).unwrap(), 8_000_004.);
}
#[test]
fn do_not_infer_a_loop_from_a_repeated_room_or_a_repeated_aperture() {
    let mut a = floor(2.);
    let straight = V4::Z * -1.;
    for k in 1..=16 {
        let start = V4::X * 0.8 / 2_f64.powi(k);
        let r = read(&a, start, straight);
        assert_eq!(r.end, End::Hit(What::Solid(0)));
        assert_eq!(r.crossings(), k as usize + 1);
        assert!(r.distance() < 12.);
    }
    let r = read(&a, V4::ZERO, v4(0.002, 0., -1., 0.));
    assert_eq!(r.end, End::Hit(What::Solid(0)));
    let p = V4::X * 0.01;
    assert_eq!(
        read(&floor(1.), V4::ZERO, straight + p * 0.1).end,
        End::Budget
    );
    a.net.disconnect(1);
    assert_eq!(read(&a, V4::ZERO, straight).end, End::Hit(What::Solid(0)));
}
#[test]
fn a_body_can_appear_between_successive_visits() {
    let a = floor(2.);
    let mut stone = Rigid::new(42, 0, V4::Z * 2., Shape::Ball(0.5), 3.);
    let line = |s: &Rigid, skip| {
        measure(
            &a,
            std::slice::from_ref(s),
            0,
            V4::ZERO,
            V4::Z * -1.,
            50.,
            skip,
        )
        .unwrap()
    };
    let r = line(&stone, None);
    assert_eq!(r.end, End::Hit(What::Body(42)));
    assert_eq!(r.crossings(), 1);
    close(r.distance(), 4.75);
    close(r.legs[1].apparent(), 0.75);
    assert_eq!(r.point(4.), Some((0, V4::Z * -4.)));
    assert_eq!(r.point(4.25), Some((0, V4::Z * 3.5)));
    assert!(r.point(5.).is_none() && r.point(-1.).is_none());
    assert!(matches!(line(&stone, Some(42)).end, End::Loop(_)));
    stone.pos.w += 1.;
    assert!(matches!(line(&stone, None).end, End::Loop(_)));
}
#[test]
fn two_rooms_with_perpendicular_axes_and_an_independent_length_unit() {
    let mut a = floor(2.);
    a.net.gates[1] = Gate::upright(1, V4::X * 100., V4::X, v3(2., 4., 2.));
    a.net.connect(0, 1);
    let wall = Solid::new(1, V4::X * 111., v4(1., 5., 5., 5.));
    a.solids.push(wall);
    let r = read(&a, V4::ZERO, V4::Z * -1.);
    assert_eq!(r.end, End::Hit(What::Solid(1)));
    assert_eq!(r.point(7.), Some((1, V4::X * 106.)));
    close(r.distance(), 9.);
    let h = raycast(&a, &[], 0, V4::ZERO, V4::Z * -1., 50., None).unwrap();
    assert!((r.distance() - h.dist).abs() < 1e-6);
    assert_eq!(r.legs[1].b, h.point);
    a.solids[1].on = false;
    a.net
        .gates
        .push(Gate::upright(1, V4::X * 110., V4::X * -1., v3(1., 2., 2.)));
    a.net
        .gates
        .push(Gate::upright(0, V4::Z * 2., V4::Z * -1., v3(1.5, 3., 2.)));
    a.net.connect(2, 3);
    let c = loop_at(&a, V4::ZERO, V4::Z * -1.);
    assert_eq!(c.period, 2);
    close(c.lap, 7.);
    close(c.ratio, 3.);
    close(c.after(2).unwrap(), 4. + 7. + 7. / 3.);
    let Extent::Finite(limit) = c.extent else {
        panic!("failed")
    };
    close(limit, 14.5);
}
#[test]
fn limits_degeneracies_and_nonfinite_inputs() {
    let a = floor(1. + 1e-12);
    let q = loop_at(&a, V4::ZERO, V4::Z * -1.);
    assert_eq!(q.extent, Extent::Indeterminate);
    let r = measure(&a, &[], 0, V4::ZERO, V4::Z * -1., 5., None).unwrap();
    assert_eq!(r.end, End::Range);
    close(r.distance(), 5.);
    for max in [0., -1., f64::INFINITY, f64::NAN] {
        assert!(measure(&a, &[], 0, V4::ZERO, V4::Z, max, None).is_none());
    }
    assert!(measure(&a, &[], 0, V4::ZERO, V4::ZERO, 100., None).is_none());
    assert!(measure(&a, &[], 0, V4::X * f64::NAN, V4::Z, 100., None).is_none());
    let mut z = floor(1.);
    z.net.gates[1].pos = z.net.gates[0].pos;
    let d = read(&z, V4::ZERO, V4::Z * -1.);
    assert_eq!(d.end, End::Budget);
    assert_eq!(d.legs.len(), MAX_LEGS);
}
#[test]
fn analytical_projection_agrees_with_direct_iteration() {
    for k in 2..130 {
        let s = m::exp(0.018 * f64::from(k - 40));
        let a = floor(s);
        let q = loop_at(&a, V4::ZERO, V4::Z * -1.);
        let mut distance = 4.;
        let mut unit = s;
        for n in 1..=24 {
            distance += 8. / unit;
            unit *= s;
            let prediction = q.after(n).unwrap();
            assert!((prediction - distance).abs() < distance * 1e-10);
        }
    }
}
