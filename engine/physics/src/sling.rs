//! Restricted planar motion in a sampled three-star field. A probe has
//! negligible mass and leaves the ephemeris unchanged. Locations are in
//! AU and time in years. The absorbing discs represent unsafe approaches,
//! not the radii of the stellar photospheres.
use inf_core::m;

pub type Xz = [f64; 2];
pub type Sky = [Xz; 3];
pub const LAUNCH: Xz = [0., -1.56];
pub const EDGE: f64 = 1.72;
pub const LIMIT: f64 = 0.16;
pub const SOFT: f64 = 0.08;
pub const PORTS: u8 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Gate(u8),
    Hot(u8),
    Drifting,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub end: End,
    /// Time on the sampled ephemeris, measured in steps.
    pub tick: f64,
    pub at: Xz,
}
pub fn port([x, z]: Xz) -> u8 {
    let phase = (m::atan2(x, z) / m::TAU * PORTS as f64 + 0.5).floor();
    phase.rem_euclid(PORTS as f64) as u8
}

#[inline]
fn sub(a: Xz, b: Xz) -> Xz {
    [a[0] - b[0], a[1] - b[1]]
}
#[inline]
fn drift(a: Xz, b: Xz, t: f64) -> Xz {
    [a[0] + b[0] * t, a[1] + b[1] * t]
}
#[inline]
fn dot(a: Xz, b: Xz) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
/// Earliest entry of p+t*d into the absorbing disc. Reject at the
/// minimum of the segment before taking any square roots. Use the
/// conjugate of the smaller root for a start just outside the surface.
#[inline]
fn ingress(p: Xz, d: Xz) -> Option<f64> {
    let c = dot(p, p) - LIMIT * LIMIT;
    if c <= 0. {
        return Some(0.);
    }
    let b = -dot(p, d);
    if b <= 0. {
        return None;
    }
    let a = dot(d, d);
    if b > a && c + a > 2. * b {
        return None;
    }
    let h = b * b - a * c;
    if h < 0. {
        return None;
    }
    let t = c / (b + m::sqrt(h));
    (t <= 1.).then_some(t)
}
fn intercept(p: Xz, step: Xz, sky: &Sky, next: &Sky) -> Option<(End, f64)> {
    let mut best = None;
    let mut time = 1.;
    let end = drift(p, step, 1.);
    if dot(end, end) >= EDGE * EDGE {
        let a = dot(step, step);
        let b = dot(p, step);
        let c = dot(p, p) - EDGE * EDGE;
        time = ((m::sqrt(b * b - a * c) - b) / a).clamp(0., 1.);
        best = Some(End::Gate(port(drift(p, step, time))));
    }
    for i in 0..3 {
        // Limit the sweep to the part of the step before leaving the
        // ring, including the motion of the star itself.
        let rel = sub(step, sub(next[i], sky[i]));
        if let Some(t) = ingress(sub(p, sky[i]), rel)
            && (t < time || t == time && !matches!(best, Some(End::Hot(_))))
        {
            time = t;
            best = Some(End::Hot(i as u8));
        }
    }
    best.map(|reason| (reason, time))
}

/// The accumulated drift uses leapfrog half-turn velocities. The
/// callback sees exactly the path used to judge a flight, including the
/// partial step that touches a gate or a safety boundary.
pub fn shoot(
    history: &[Sky],
    dt: f64,
    gm: f64,
    mut velocity: Xz,
    mut visit: impl FnMut(Xz),
) -> Landing {
    let mut p = LAUNCH;
    visit(p);
    for (i, skies) in history.windows(2).enumerate() {
        let mut acceleration = [0.; 2];
        for star in skies[0] {
            let d = sub(star, p);
            let r2 = dot(d, d) + SOFT * SOFT;
            acceleration = drift(acceleration, d, gm / (r2 * m::sqrt(r2)));
        }
        velocity = drift(velocity, acceleration, if i == 0 { dt * 0.5 } else { dt });
        let step = [dt * velocity[0], dt * velocity[1]];
        if let Some((end, t)) = intercept(p, step, &skies[0], &skies[1]) {
            let at = drift(p, step, t);
            visit(at);
            return Landing {
                end,
                tick: i as f64 + t,
                at,
            };
        }
        p = drift(p, step, 1.);
        visit(p);
    }
    Landing {
        end: End::Drifting,
        at: p,
        tick: history.len().saturating_sub(1) as f64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FAR: Sky = [[8., 0.]; 3];

    #[test]
    fn intersect_static_and_moving_discs_between_samples() {
        let mut a = FAR;
        let mut b = FAR;
        a[2] = [-1., -1.06];
        b[2] = [1., -1.06];
        let hit = shoot(&[a, b], 1., 0., [0., 1.], |_| {});
        assert_eq!(hit.end, End::Hot(2));
        assert!((hit.tick - (0.5 - LIMIT / m::sqrt(5.))).abs() < 1e-12);
        assert_eq!(ingress([LIMIT, 0.], [1., 0.]), Some(0.));
        assert_eq!(ingress([1., 0.], [-0.25, 0.]), None);
        assert_eq!(ingress([1., 0.], [0., 0.]), None);
        // A hit after the exit is outside the simulation.
        a[2] = [0., 2.];
        assert_eq!(shoot(&[a, a], 1., 0., [0., 10.], |_| {}).end, End::Gate(0));
        a[2] = [0., 1.5];
        assert_eq!(shoot(&[a, a], 1., 0., [0., 10.], |_| {}).end, End::Hot(2));
    }

    #[test]
    fn grazing_and_simultaneous_contacts_choose_the_earliest_event() {
        // The line just touches the exclusion disc. A tiny shift outward
        // removes the contact, and a shift inward makes the entry earlier.
        let d = [-2., 0.];
        assert_eq!(ingress([1., LIMIT], d), Some(0.5));
        assert_eq!(ingress([1., LIMIT + 1e-9], d), None);
        assert!(ingress([1., LIMIT - 1e-9], d).unwrap() < 0.5);

        // The probe reaches the outer ring and two moving stars at exactly
        // the same instant. The event is unsafe and index order breaks ties.
        let sky = [FAR[0], [LIMIT, 0.5], [LIMIT, 0.5]];
        let end = [FAR[0], [LIMIT, 2. * EDGE - 0.5], [LIMIT, 2. * EDGE - 0.5]];
        let step = [0., 2. * EDGE];
        assert_eq!(
            intercept([0., 0.], step, &FAR, &FAR),
            Some((End::Gate(0), 0.5))
        );
        let contact = intercept([0., 0.], step, &sky, &end);
        assert_eq!(contact, Some((End::Hot(1), 0.5)));
    }

    #[test]
    fn a_free_probe_reaches_each_gate_at_the_analytic_time() {
        for i in 0..PORTS {
            let phi = m::TAU * i as f64 / 12.;
            let target = [EDGE * m::sin(phi), EDGE * m::cos(phi)];
            let v = sub(target, LAUNCH).map(|x| x * 2.);
            let mut path = Vec::new();
            let hit = shoot(&[FAR; 12], 0.07, 0., v, |p| path.push(p));
            assert_eq!(hit.end, End::Gate(i));
            assert!((hit.tick - 0.5 / 0.07).abs() < 1e-10);
            assert_eq!(path.last(), Some(&hit.at));
            assert_eq!(path[0], LAUNCH);
            assert!(sub(hit.at, target).iter().all(|x| x.abs() < 1e-10));
        }
        assert_eq!(
            shoot(&[FAR; 12], 1., 0., [0., 0.], |_| {}).end,
            End::Drifting
        );
    }
}
