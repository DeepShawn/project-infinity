use super::*;
use crate::rigid::Solid;
use inf_core::{v3, v4};
use inf_spacetime::Gate;

fn point(space: SpaceId, pos: V4) -> Point {
    Point { space, pos }
}
fn gate(space: SpaceId, pos: V4, out: V4, s: f64) -> Gate {
    Gate::upright(space, pos, out, v3(s, 2. * s, 2. * s))
}
fn link(ar: &mut Arena, a: Gate, b: Gate) {
    let i = ar.net.gates.len() as u16;
    ar.net.gates.extend([a, b]);
    ar.net.connect(i, i + 1);
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-7, "{a} != {b}")
}

#[test]
fn chart_origins_and_fourth_axis_do_not_leak_into_the_mix() {
    let ear = Point::default();
    let mut a = Arena::default();
    let mut count = 0;
    for shift in [-8000., 0., 2300.] {
        for axis in [V4::W, -V4::Z, V4::X] {
            a.net.gates.clear();
            let b = v4(shift, 150., 9., 10.);
            let source = point(1, b + axis * 6.);
            assert!(listen(&a, ear, source).arrivals().is_empty());
            link(
                &mut a,
                gate(0, -V4::Z * 2., V4::Z, 1.),
                gate(1, b, axis, 2.),
            );
            let path = listen(&a, ear, source);
            assert_eq!(path.arrivals().len(), 1);
            let f = path.front[0];
            close(f.length, 8.);
            close(f.apparent, 5.);
            close(f.seconds(), 8. / 343.);
            close(f.pan(V4::X) as f64, 0.);
            close((f.direction + V4::Z).len(), 0.);
            let r = listen(&a, source, ear).front[0];
            close(f.length, r.length);
            close(r.apparent, 10.);
            close((r.direction + axis).len(), 0.);
            a.net.disconnect(0);
            assert!(listen(&a, ear, source).arrivals().is_empty());
            count += 1;
        }
    }
    println!("{count} translated and rotated charts, 8 m physical, 5 m vs 10 m apparent");
}
#[test]
fn oblique_paths_are_reciprocal_and_cannot_pass_outside_the_frame() {
    let mut a = Arena::default();
    let ear = Point::default();
    let centre = V4::X * 100.;
    link(
        &mut a,
        gate(0, -V4::Z * 2., V4::Z, 1.),
        gate(1, centre, -V4::Z, 2.),
    );
    let mut good = 0;
    for k in -300..=300 {
        let s = k as f64 / 50.;
        let src = point(1, centre + v4(s, 0., -6., 0.));
        let here = listen(&a, ear, src);
        let back = listen(&a, src, ear);
        if s.abs() > 5. {
            assert!(here.arrivals().is_empty() && back.arrivals().is_empty());
        } else {
            let f = here.arrivals()[0];
            let r = back.arrivals()[0];
            close(f.length, r.length);
            close(f.apparent, (25. + s * s * 0.25).sqrt());
            close(f.length, 1.6 * f.apparent);
            close(r.apparent, 2. * f.apparent);
            close(f.pan(V4::X) as f64, s * 0.5 / f.apparent);
            good += 1;
        }
    }
    assert_eq!(good, 501);
}
#[test]
fn a_shortcut_may_be_in_the_same_room_but_the_first_crossing_must_match() {
    let mut a = Arena::default();
    let ear = Point::default();
    let sound = point(0, -V4::Z * 10.);
    link(
        &mut a,
        gate(0, -V4::Z * 2., V4::Z, 1.),
        gate(0, -V4::Z * 8., -V4::Z, 1.),
    );
    let path = listen(&a, ear, sound);
    assert_eq!(path.arrivals().len(), 1);
    close(path.front[0].length, 4.);
    assert_eq!(path.front[0].gates[0], 0);
    let wall = Solid::new(0, -V4::Z * 9., V4::splat(0.25));
    a.solids.push(wall);
    assert!(listen(&a, ear, sound).arrivals().is_empty());
    let knock = point(0, wall.center);
    close(listen(&a, ear, knock).front[0].length, 3.);
    a.solids[0].on = false;
    link(
        &mut a,
        gate(0, -V4::Z, V4::Z, 0.5),
        gate(1, V4::X, -V4::Z, 0.5),
    );
    assert!(listen(&a, ear, sound).arrivals().is_empty());
}
#[test]
fn hear_yourself_twice_in_a_closed_corridor_without_amplifying_forever() {
    let mut a = Arena::default();
    let ear = Point::default();
    link(
        &mut a,
        gate(0, -V4::Z * 4., V4::Z, 2.),
        gate(0, V4::Z * 4., -V4::Z, 2.),
    );
    let sounds = listen(&a, ear, ear);
    assert!(sounds.limited);
    let times = sounds.front.map(|p| p.length);
    assert_eq!(times, [0., 8., 8., 16., 16.]);
    assert_eq!(sounds.front[1].pan(V4::Z), -1.);
    assert_eq!(sounds.front[2].pan(V4::Z), 1.);
    assert!(sounds.front[1].level(1.) > sounds.front[3].level(1.));
    println!("corridor {times:?}");
    for i in 0..80 {
        let x = V4::X * (i + 1) as f64;
        link(&mut a, gate(0, x, -V4::X, 0.1), gate(1, -x, V4::X, 0.1));
    }
    let saturated = listen(&a, ear, ear);
    assert!(saturated.limited && saturated.arrivals().len() <= VOICES);
    assert_eq!(saturated.front[0].length, 0.);
}
#[test]
fn bad_distance_does_not_schedule_a_voice() {
    let a = Arena::default();
    for d in [f64::NAN, f64::INFINITY, FAR + 0.01] {
        assert!(
            listen(&a, Point::default(), point(0, V4::X * d))
                .arrivals()
                .is_empty()
        );
    }
}

/// Construct the two rays independently in their local charts. The
/// expected answers never call Gate::map_to or the image solver.
#[test]
fn paired_four_dimensional_rays_have_one_flight_time_and_two_ranges() {
    use inf_core::{M4, Rot4};
    let mut accepted = 0;
    let mut refused = 0;
    let mut worst_time = 0.0f64;
    for angle in [-1.31, -0.27, 0., 0.55, 1.7] {
        let r = Rot4::plane(0, 3, angle)
            .mat()
            .mul_m(&Rot4::plane(2, 3, angle * 0.6).mat());
        let shift = v4(7300., -120., 35., 2250.);
        for scale in [0.125, 0.5, 1., 1.75, 4., 8.] {
            let mut arena = Arena::default();
            let front = Gate {
                rot: M4::ID,
                ..gate(0, V4::ZERO, V4::Z, 1.)
            };
            let back = Gate {
                rot: r,
                ..gate(1, shift, V4::Z, scale)
            };
            link(&mut arena, front, back);
            for i in -4..=4 {
                let x = i as f64 * 0.21;
                let y = (i * i - 8) as f64 * 0.09;
                let w = (i + 1) as f64 * 0.26;
                let incident = v4(x, y, -1., w);
                let outgoing = v4(-x, y, 1., w);
                let factor = (x * x + y * y + 1. + w * w).sqrt();
                let (a, b) = (2.5, 9.);
                for (px, py, pw, inside) in [
                    (0., 0., 0., true),
                    (0.99999, -1.99999, 1.99999, true),
                    (-0.99999, 1.99999, -1.99999, true),
                    (1.00001, 0., 0., false),
                    (0., -2.00001, 0., false),
                    (0., 0., 2.00001, false),
                ] {
                    let ear = point(0, v4(px, py, 0., pw) - incident * a);
                    let exit = shift + r.mul_v(v4(-px, py, 0., pw) * scale);
                    let source = point(1, exit + r.mul_v(outgoing * b));
                    let here = listen(&arena, ear, source);
                    let there = listen(&arena, source, ear);
                    if !inside {
                        assert!(here.arrivals().is_empty() && there.arrivals().is_empty());
                        refused += 1;
                        continue;
                    }
                    assert_eq!((here.len, there.len), (1, 1));
                    let (h, t) = (here.front[0], there.front[0]);
                    close(h.length, (a + b) * factor);
                    close(t.length, h.length);
                    close(h.apparent, (a + b / scale) * factor);
                    close(t.apparent, (b + a * scale) * factor);
                    close((h.direction - incident / factor).len(), 0.);
                    close((t.direction + r.mul_v(outgoing) / factor).len(), 0.);
                    let expected = (a + b) * factor / 343.;
                    worst_time = worst_time
                        .max((h.seconds() - expected).abs())
                        .max((t.seconds() - expected).abs());
                    let block =
                        Solid::new(1, exit + r.mul_v(outgoing * (0.35 * b)), V4::splat(0.08));
                    arena.solids.push(block);
                    assert!(listen(&arena, ear, source).arrivals().is_empty());
                    assert!(listen(&arena, source, ear).arrivals().is_empty());
                    arena.solids.clear();
                    accepted += 1;
                }
            }
        }
    }
    assert_eq!((accepted, refused), (810, 810));
    println!(
        "{accepted} reciprocal pairs, {refused} aperture misses, {accepted} occlusions, maximum time error {worst_time:e} seconds"
    );
}

#[test]
fn four_seams_arrive_but_a_fifth_is_reported_as_outside_the_search() {
    let mut arena = Arena::default();
    let ear = point(0, V4::Z * 3.);
    let mut expected = 3.;
    let mut apparent = 3.;
    let mut factor = 1.;
    for (i, scale) in [0.25, 2., 0.5, 4., 1.].into_iter().enumerate() {
        let k = i as SpaceId;
        let start = if k == 0 { V4::ZERO } else { -V4::Z * 4. };
        link(
            &mut arena,
            gate(k, start, V4::Z, 1.),
            gate(k + 1, V4::ZERO, -V4::Z, scale),
        );
        factor *= scale;
        expected += 4.;
        apparent += 4. / factor;
        let source = point(k + 1, -V4::Z * 4.);
        let paths = listen(&arena, ear, source);
        let reverse = listen(&arena, source, ear);
        if i < MAX_HOPS {
            assert_eq!((paths.len, reverse.len), (1, 1));
            close(paths.front[0].length, expected);
            close(reverse.front[0].length, expected);
            close(paths.front[0].apparent, apparent);
            close(reverse.front[0].apparent, apparent * factor);
            assert_eq!(paths.front[0].hops as usize, i + 1);
            for j in 0..=i {
                assert_eq!(paths.front[0].gates[j], 2 * j as u16);
            }
        } else {
            assert!(paths.limited && reverse.limited);
            assert_eq!((paths.len, reverse.len), (0, 0));
        }
    }
}
