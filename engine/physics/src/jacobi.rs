//! Planar circular restricted three-body problem. Unit separation and
//! mean motion, total mass times G equals one. The two primaries follow
//! a prescribed circular orbit and do not react to the massless probe.
//! The axes turn with the binary, positive y is up. Time is in radians.
use inf_core::m;

pub const MU: f64 = 0.2;
pub const SUN: f64 = -MU;
pub const MOON: f64 = 1. - MU;
pub const SUN_RADIUS: f64 = 0.09;
pub const MOON_RADIUS: f64 = 0.056;
pub const RIM: f64 = 1.48;
pub const DURATION: f64 = 6.;
pub const PER_SECOND: usize = 128;
pub const RENDEZVOUS: f64 = 0.24;
pub const LAGOON: f64 = 0.18;
pub const L4: [f64; 2] = [0.5 - MU, 0.866_025_403_784_438_6];
pub const LAUNCH: [f64; 2] = [0.24, -0.12];

/// Twice the dimensionless effective potential. In the allowed region,
/// this equals the Jacobi integral plus the squared speed in this frame.
pub fn potential(x: f64, y: f64) -> f64 {
    let rr = |a: f64| ((x - a) * (x - a) + y * y).sqrt();
    x * x + y * y + 2. * (1. - MU) / rr(SUN) + 2. * MU / rr(MOON)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Probe {
    pub x: f64,
    pub y: f64,
    pub u: f64,
    pub v: f64,
}

impl Probe {
    pub fn launch(speed: f64, angle: f64) -> Self {
        let (s, c) = m::sincos(angle);
        Self {
            x: LAUNCH[0],
            y: LAUNCH[1],
            u: speed * c,
            v: speed * s,
        }
    }
    pub fn jacobi(self) -> f64 {
        potential(self.x, self.y) - self.u * self.u - self.v * self.v
    }
    /// Change both position and velocity to inertial barycentric axes.
    pub fn inertial(self, t: f64) -> Self {
        let (s, c) = m::sincos(t);
        let (a, b) = (self.u - self.y, self.v + self.x);
        Self {
            x: c * self.x - s * self.y,
            y: s * self.x + c * self.y,
            u: c * a - s * b,
            v: s * a + c * b,
        }
    }
    #[inline]
    fn radius2(self, cx: f64, cy: f64) -> f64 {
        let x = self.x - cx;
        let y = self.y - cy;
        x * x + y * y
    }
    #[inline]
    pub fn derivative(self) -> Self {
        let a = self.radius2(SUN, 0.);
        let b = self.radius2(MOON, 0.);
        let d = (1. - MU) / (a * a.sqrt());
        let e = MU / (b * b.sqrt());
        Self {
            x: self.u,
            y: self.v,
            u: self.x + 2. * self.v - d * (self.x - SUN) - e * (self.x - MOON),
            v: self.y - 2. * self.u - (d + e) * self.y,
        }
    }
    #[inline]
    fn offset(self, k: Self, h: f64) -> Self {
        Self {
            x: self.x + h * k.x,
            y: self.y + h * k.y,
            u: self.u + h * k.u,
            v: self.v + h * k.v,
        }
    }
    #[inline]
    fn step(self, dt: f64) -> Self {
        let a = self.derivative();
        let b = self.offset(a, 0.5 * dt).derivative();
        let c = self.offset(b, 0.5 * dt).derivative();
        let d = self.offset(c, dt).derivative();
        let delta = a.offset(b, 2.).offset(c, 2.).offset(d, 1.);
        self.offset(delta, dt / 6.)
    }
    fn substeps(self) -> usize {
        let a = self.radius2(SUN, 0.);
        let b = self.radius2(MOON, 0.);
        if a < 0.17 * 0.17 || b < 0.135 * 0.135 {
            4
        } else if a < 0.30 * 0.30 || b < 0.23 * 0.23 {
            2
        } else {
            1
        }
    }
    /// Locate an event using the dynamics, not a line between display samples.
    fn root(self, h: f64, p: impl Fn(Self) -> bool) -> f64 {
        let (mut lo, mut hi) = (0., h);
        for _ in 0..28 {
            let mid = (lo + hi) * 0.5;
            if p(self.step(mid)) {
                hi = mid
            } else {
                lo = mid
            }
        }
        (lo + hi) * 0.5
    }
    // Outside at both ends does not exclude a chord through the disc.
    // Bound the approach first, then locate periapsis if necessary.
    fn ingress(self, next: Self, h: f64, x: f64, y: f64, r: f64) -> Option<f64> {
        let rr = r * r;
        let inside = |z: Self| z.radius2(x, y) <= rr;
        if self.radius2(x, y) <= rr {
            return None;
        }
        if inside(next) {
            return Some(self.root(h, inside));
        }
        if self.radius2(x, y) > (r + 0.008) * (r + 0.008) {
            return None;
        }
        let outward = |z: Self| (z.x - x) * z.u + (z.y - y) * z.v >= 0.;
        if outward(self) || !outward(next) {
            return None;
        }
        let near = self.root(h, outward);
        inside(self.step(near)).then(|| self.root(near, inside))
    }
}

/// The Jacobi level at which each neck opens. The acceleration along x
/// is strictly increasing between successive point-mass singularities.
#[derive(Debug, Clone, Copy)]
pub struct Neck {
    pub x: f64,
    pub level: f64,
}
impl Neck {
    fn between(mut a: f64, mut b: f64) -> Self {
        for _ in 0..56 {
            let x = (a + b) * 0.5;
            let p = Probe {
                x,
                y: 0.,
                u: 0.,
                v: 0.,
            };
            if p.derivative().u < 0. { a = x } else { b = x }
        }
        let x = (a + b) * 0.5;
        Self {
            x,
            level: potential(x, 0.),
        }
    }
    pub fn speed(self) -> f64 {
        (potential(LAUNCH[0], LAUNCH[1]) - self.level).sqrt()
    }
}
pub fn necks() -> [Neck; 3] {
    static LIST: std::sync::OnceLock<[Neck; 3]> = std::sync::OnceLock::new();
    *LIST.get_or_init(|| {
        [
            Neck::between(SUN, MOON),
            Neck::between(MOON, 2.),
            Neck::between(-2., SUN),
        ]
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Time,
    Sun,
    Moon,
    Rim,
}

/// Times of first crossings. Zero means not reached (the start is
/// strictly outside all target discs and away from all sections).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Log {
    pub inner: f64,
    pub near: f64,
    pub right: f64,
    pub left: f64,
    pub back: f64,
    pub lagoon: f64,
}
pub const INNER_WIDTH: f64 = 0.18;
pub const RIGHT_WIDTH: f64 = 0.30;
pub const LEFT_WIDTH: f64 = 0.40;
impl Log {
    pub fn times(self) -> [f64; 6] {
        [
            self.inner,
            self.near,
            self.right,
            self.left,
            self.back,
            self.lagoon,
        ]
    }
    fn update(&mut self, p: Probe, q: Probe, t: f64, h: f64, n: [Neck; 3]) {
        let crossing = |at: &mut f64, x: f64, width: f64, sign: f64| {
            if *at == 0. && (p.x - x) * sign <= 0. && (q.x - x) * sign > 0. {
                let dt = p.root(h, |r| (r.x - x) * sign >= 0.);
                if p.step(dt).y.abs() < width {
                    *at = t + dt
                }
            }
        };
        crossing(&mut self.inner, n[0].x, INNER_WIDTH, 1.);
        crossing(&mut self.right, n[1].x, RIGHT_WIDTH, 1.);
        crossing(&mut self.left, n[2].x, LEFT_WIDTH, -1.);
        if self.inner > 0. {
            crossing(&mut self.back, n[0].x, INNER_WIDTH, -1.);
            if self.near == 0.
                && let Some(dt) = p.ingress(q, h, MOON, 0., RENDEZVOUS)
            {
                self.near = t + dt;
            }
        }
        if self.lagoon == 0.
            && let Some(dt) = p.ingress(q, h, L4[0], L4[1], LAGOON)
        {
            self.lagoon = t + dt;
        }
    }
}

/// Discrete, portable launch sheet. Direction increases counterclockwise
/// from the line towards the secondary. Speed is in hundredths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Burn {
    speed: u8,
    heading: u8,
}
impl Burn {
    pub fn new(speed: u8, heading: u8) -> Option<Self> {
        ((60..=124).contains(&speed) && speed.is_multiple_of(2) && heading < 72)
            .then_some(Self { speed, heading })
    }
    pub fn heading(self) -> u8 {
        self.heading
    }
    pub fn speed(self) -> u8 {
        self.speed
    }
    pub fn angle(self) -> f64 {
        self.heading as f64 * (m::TAU / 72.)
    }
    pub fn start(self) -> Probe {
        Probe::launch(self.speed as f64 * 0.01, self.angle())
    }
}

const STEPS: usize = 8;
const STEP: f64 = 1. / (PER_SECOND * STEPS) as f64;

/// Exact reconstruction keys are a burn and an elapsed time. The display
/// cache includes the endpoint even if an absorbing surface cuts a step.
#[derive(Clone, Debug)]
pub struct Flight {
    pub burn: Burn,
    pub level: f64,
    pub points: Vec<Probe>,
    pub log: Log,
    pub duration: f64,
    pub end: End,
    pub drift: f64,
}

impl Flight {
    pub fn trace(burn: Burn) -> Self {
        let mut p = burn.start();
        let mut points = Vec::with_capacity(PER_SECOND * DURATION as usize + 1);
        points.push(p);
        let level = p.jacobi();
        let mut drift = 0.0_f64;
        let mut log = Log::default();
        let neck = necks();
        let mut t = 0.;
        let mut end = End::Time;
        'flight: for _ in 0..(PER_SECOND * DURATION as usize) {
            for _ in 0..STEPS {
                let count = p.substeps();
                let dt = STEP / count as f64;
                for _ in 0..count {
                    let mut q = p.step(dt);
                    // No two absorbing surfaces are within one step.
                    let mut h = dt;
                    if let Some(hit) = p.ingress(q, dt, SUN, 0., SUN_RADIUS) {
                        h = hit;
                        end = End::Sun;
                    } else if let Some(hit) = p.ingress(q, dt, MOON, 0., MOON_RADIUS) {
                        h = hit;
                        end = End::Moon;
                    } else if q.radius2(0., 0.) >= RIM * RIM {
                        h = p.root(dt, |z| z.radius2(0., 0.) >= RIM * RIM);
                        end = End::Rim;
                    }
                    if end != End::Time {
                        q = p.step(h)
                    }
                    log.update(p, q, t, h, neck);
                    drift = drift.max((q.jacobi() - level).abs());
                    t += h;
                    p = q;
                    if end != End::Time {
                        points.push(p);
                        break 'flight;
                    }
                }
            }
            points.push(p);
        }
        Self {
            burn,
            level,
            points,
            log,
            duration: t,
            end,
            drift,
        }
    }
    pub fn sample_time(&self, i: usize) -> f64 {
        (i as f64 / PER_SECOND as f64).min(self.duration)
    }
    /// Repeat the dyadic substeps in the final partial sample. This also
    /// works for short flights whose last two points are very close.
    pub fn at(&self, elapsed: f64) -> Probe {
        if elapsed >= self.duration {
            return *self.points.last().unwrap();
        }
        let i = (elapsed * PER_SECOND as f64) as usize;
        let mut p = self.points[i];
        let mut rest = elapsed - self.sample_time(i);
        while rest > 0. {
            let count = p.substeps();
            let dt = STEP / count as f64;
            for _ in 0..count {
                if rest <= dt {
                    return p.step(rest);
                }
                p = p.step(dt);
                rest -= dt;
            }
        }
        p
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-10, "{a} != {b}")
    }
    fn flight(s: u8, a: u8) -> Flight {
        Flight::trace(Burn::new(s, a).unwrap())
    }

    #[test]
    fn equilibrium_necks_and_triangular_station() {
        for (i, n) in necks().into_iter().enumerate() {
            near(
                n.x,
                [0.4380759585384446, 1.2710486907398817, -1.0828394642022436][i],
            );
            let p = Probe {
                x: n.x,
                y: 0.,
                u: 0.,
                v: 0.,
            };
            near(p.derivative().u, 0.);
            near(Probe::launch(n.speed(), 2.3).jacobi(), n.level);
            assert!(Probe::launch(n.speed() - 1e-4, 2.3).jacobi() > p.jacobi());
        }
        let z = Probe {
            x: L4[0],
            y: L4[1],
            u: 0.,
            v: 0.,
        };
        near(z.derivative().u, 0.);
        near(z.derivative().v, 0.);
        near(z.jacobi(), 2.84);
    }

    #[test]
    fn live_velocity_rotates_with_the_position() {
        let p = Probe::launch(0.96, 0.86);
        let q = p.inertial(m::PI / 2.);
        near(q.x, -p.y);
        near(q.y, p.x);
        near(q.u, -p.v - p.x);
        near(q.v, p.u - p.y);
        let t = 1.83;
        let h = 1e-6;
        let a = p.step(-h).inertial(t - h);
        let b = p.step(h).inertial(t + h);
        let z = p.inertial(t);
        assert!(((b.x - a.x) / (2. * h) - z.u).abs() < 1e-9);
        assert!(((b.y - a.y) / (2. * h) - z.v).abs() < 1e-9);
    }

    #[test]
    fn rewind_and_subframe_contact() {
        let a = flight(86, 1);
        assert_eq!(a.end, End::Sun);
        assert!(a.log.inner > 0. && a.log.inner < a.log.near && a.log.near < a.log.back);
        near(a.at(a.log.back).x, necks()[0].x);
        near(a.at(a.log.near).radius2(MOON, 0.), RENDEZVOUS.powi(2));
        near(a.at(9.).radius2(SUN, 0.), SUN_RADIUS.powi(2));
        assert_eq!(a.at(-1.), a.burn.start());
        assert_eq!(a.at(f64::NAN), a.burn.start());
        for (i, &p) in a.points.iter().enumerate().rev() {
            assert_eq!(a.at(a.sample_time(i)), p);
            let t = a.sample_time(i) * 0.997;
            assert!((a.at(t).jacobi() - a.level).abs() < 1e-8);
        }
        assert_ne!(
            a.sample_time(a.points.len() - 1) * PER_SECOND as f64,
            (a.points.len() - 1) as f64
        );
        let b = flight(86, 2);
        assert_eq!(b.end, End::Moon);
        assert_eq!(b.log.back, 0.);
        near(b.at(10.).radius2(MOON, 0.), MOON_RADIUS.powi(2));
        let c = flight(90, 1);
        assert_eq!(c.end, End::Rim);
        near(c.at(10.).radius2(0., 0.), RIM.powi(2));
        let d = flight(118, 18);
        assert_eq!(d.end, End::Time);
        assert_eq!(d.duration, DURATION);
        near(d.at(d.log.lagoon).radius2(L4[0], L4[1]), LAGOON.powi(2));
    }

    #[test]
    fn a_shallow_ingress_can_begin_and_end_in_one_step() {
        let p = Probe {
            x: 0.5,
            y: 0.33,
            u: 1.2,
            v: 0.1,
        };
        let mid = p.step(STEP * 0.5);
        let r = 0.07;
        let speed = (mid.u * mid.u + mid.v * mid.v).sqrt();
        let cx = mid.x - mid.v / speed * (r - 1e-7);
        let cy = mid.y + mid.u / speed * (r - 1e-7);
        let q = p.step(STEP);
        assert!(p.radius2(cx, cy) > r * r && q.radius2(cx, cy) > r * r);
        let enter = p.ingress(q, STEP, cx, cy, r).unwrap();
        assert!(enter > 0. && enter < STEP * 0.5);
        near(p.step(enter).radius2(cx, cy), r * r);
        assert!(p.ingress(q, STEP, cx, cy, r - 2e-7).is_none());
    }

    #[test]
    fn range_is_the_same_for_share_codes_and_the_pad() {
        for i in 0..=255 {
            assert_eq!(
                Burn::new(i, 0).is_some(),
                (60..=124).contains(&i) && i % 2 == 0
            );
            assert_eq!(Burn::new(124, i).is_some(), i < 72);
        }
    }
}
