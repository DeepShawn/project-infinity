use super::*;
use crate::web::grow;

#[test]
fn each_crossing_is_a_change_in_membership() {
    let mut proof = [0; 2];
    for seed in [1, 7, 13] {
        let w = grow(seed, 32, 24_000);
        let cloud = sample(&w.parcels);
        for &centre in &w.knots {
            let s =
                Infall::find(&cloud, centre).unwrap_or_else(|| panic!("sparse {seed} {centre:?}"));
            assert_eq!(s.counts(0), [0, 0]);
            assert_eq!(s.counts(LAST), [COUNT, COUNT]);
            let mut seen = [0; 2];
            for k in 0..=LAST {
                let compare = s
                    .currents
                    .each_ref()
                    .map(|c| c.events.iter().filter(|&&j| j <= k).count());
                assert_eq!(s.counts(k), compare);
                match s.evidence(k) {
                    Some(Proof::Together) => seen[0] += 1,
                    Some(Proof::Apart) => seen[1] += 1,
                    None => {}
                }
            }
            assert!(seen[0].max(seen[1]) >= 8 && seen[0].min(seen[1]) == 0);
            for i in 0..2 {
                proof[i] += seen[i]
            }
            assert!(s.evidence(LAST + 1).is_none());
        }
    }
    assert!(proof.iter().all(|&x| x > 0));
}
#[test]
fn the_boundary_is_inclusive_and_the_earlier_step_is_outside() {
    let a = Trace {
        q: [1., 0., 0.],
        psi: [-1., 0., 0.],
    };
    assert_eq!(a.cross(V3::ZERO, 0.25, false), 500);
    assert_eq!(a.cross(V3::ZERO, 0.24999999999, false), 501);
    let b = Trace {
        q: [0., 0., 0.],
        psi: [1., 0., 0.],
    };
    assert_eq!(b.cross(V3::ZERO, 0.25, true), 500);
    assert_eq!(b.cross(V3::ZERO, 0.250000001, true), 501);
}
#[test]
fn sparse_or_simultaneous_flows_cannot_manufacture_a_win() {
    let a = Trace {
        q: [1., 0., 0.],
        psi: [-1., 0., 0.],
    };
    assert!(Infall::find(&[a; COUNT - 1], V3::ZERO).is_none());
    assert!(Infall::find(&[a; 48], V3::ZERO).is_none());
    let mut group = [a; COUNT * 2];
    let b = Trace {
        q: [0., 0., 0.],
        psi: [1., 0., 0.],
    };
    group[COUNT..].fill(b);
    assert!(Infall::find(&group, V3::ZERO).is_none());
    for g in &mut group[..HALF] {
        g.q[0] = 0.5;
        g.psi[0] = -0.5
    }
    for g in &mut group[COUNT..COUNT + HALF] {
        g.psi[0] = 0.5
    }
    let s = Infall::find(&group, V3::ZERO).unwrap();
    assert_eq!(
        s.currents.each_ref().map(Current::window),
        [[840, 919], [80, 159]]
    );
    assert_eq!(s.counts(839), [0, 12]);
    assert_eq!(s.counts(840), [6, 12]);
    assert_eq!(s.counts(920), [12, 12]);
    assert_eq!(s.evidence(839), Some(Proof::Apart));
    assert_eq!(s.evidence(840), None);
    assert!(Infall::find(&group, V3::splat(f64::NAN)).is_none());
    group[1].q[0] = f32::INFINITY;
    assert!(Infall::find(&group, V3::ZERO).is_none());
}
#[test]
fn same_subset_as_the_thinned_software_sky() {
    for n in [0, 1, 44_000, 44_001, 60_000, 110_123, 220_001] {
        let particles: Vec<_> = (0..n)
            .map(|i| Parcel {
                q: [i as f32, 1., 2.],
                ..Default::default()
            })
            .collect();
        let every = particles.len().div_ceil(PAPER_LIMIT).max(1);
        let thin = particles.iter().step_by(every).copied().collect::<Vec<_>>();
        let picked = sample(&particles);
        assert!(picked.len() <= PAPER_LIMIT / 2);
        assert_eq!(picked, sample(&thin));
    }
}
