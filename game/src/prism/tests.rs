use super::*;
use crate::{
    app::work::{self, Done, Task},
    explore::{Steer, cradle},
};
use inf_core::{Codec, v3};

fn view() -> Aim {
    Aim {
        eye: v3(0., 0., 3.),
        axes: [V3::X, V3::Y, V3::Z],
        tan: [0.4, 0.8],
        size: [360., 720.],
    }
}

#[test]
fn rays_from_the_phone_pick_the_real_peak() {
    let mut eye = view();
    assert_eq!(eye.project(V3::ZERO), Some([180., 360.]));
    assert_eq!(eye.project(eye.eye + V3::Z), None);
    assert_eq!(eye.project(eye.eye - V3::Z + V3::X), None);
    let cloud = inf_universe::web::grow(7, 32, 24_000);
    assert!(cloud.knots.len() >= 4);
    for yaw in [0., 0.3, 1.5, -2.1] {
        let (a, b) = m::sincos(yaw);
        eye.axes = [v3(b, 0., -a), V3::Y, v3(a, 0., b)];
        eye.eye = eye.axes[2] * 3.;
        let all = eye.marks(&cloud.knots);
        let bright = jewels(&all, 116., 600., 360., 1.);
        assert!(bright.len() >= 2);
        for m in &bright {
            let found = hit(&all, &bright, m.at, 1.).unwrap();
            assert_eq!(found.id, m.id);
            let ray = (eye.axes[0] * ((m.at[0] as f64 / 180. - 1.) * 0.4)
                + eye.axes[1] * ((1. - m.at[1] as f64 / 360.) * 0.8)
                - eye.axes[2])
                .norm();
            assert!(
                ray.cross((cloud.knots[m.id as usize] - eye.eye).norm())
                    .len()
                    < 2e-7
            );
        }
        assert!(hit(&all, &bright, [0., 0.], 1.).is_none());
    }
}

#[test]
fn from_the_ball_to_the_selected_land_and_back() {
    for (seed, rank) in [(7, 0u16), (7, 3), (832, 9)] {
        let t = Task::Landfall { seed, knot: rank };
        let req = t.to_bytes();
        let reply = work::run_bytes(&req);
        let Done::Landfall(q) = Done::from_bytes(&reply).unwrap() else {
            panic!()
        };
        assert!(q.matches(seed, rank));
        assert!(!q.matches(seed + 1, rank));
        assert!(!q.matches(seed, rank + 1));
        assert_eq!(q.as_ref(), &Route::new(seed, rank));
        if rank == 0 {
            assert_eq!(q.path, cradle(seed, &Rules::home()))
        }
        let peaks = inf_universe::web::grow(seed, 32, 24_000).knots;
        assert!(q.depart(&[], &view()).is_none());
        let mut x = q.depart(&peaks, &view()).unwrap();
        let mut seen = [false; 4];
        let mut steps = 0;
        for _ in 0..7200 {
            x.step(1. / 60., &Steer::default());
            seen[0] |= x.here.galaxy.is_some();
            seen[1] |= x.here.system.is_some();
            seen[2] |= x.here.land.is_some();
            seen[3] |= x.feet.is_some();
            steps += 1;
            if seen[3] && x.goal.is_none() && x.route.is_empty() && !x.landing {
                break;
            }
        }
        println!(
            "{seed} {rank} {} {} {} {} {steps} steps; {seen:?}",
            q.galaxy, q.name, q.climate, q.radius
        );
        assert_eq!(seen, [true; 4]);
        assert!(steps < 7200);
        assert_eq!(x.here.land.as_ref().unwrap().seed, q.surface);
        assert_eq!(x.here.path.knot, q.path.knot);
        assert!(x.address().sane());
        let reopened = Explorer::at(&x.address());
        assert_eq!(reopened.here.land.unwrap().name, q.name);
    }
}
