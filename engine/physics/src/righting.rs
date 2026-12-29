//! Turning a free body with alternating changes to its shape.
//!
//! Clockwise angles from the docking reference are positive. A hull with
//! moment of inertia 1 carries two opposite sliders of mass 1/2 each, on a
//! massless, independently rotating shaft through its centre of mass.
//! The actuator angle φ increases *against* the hull angle θ. Thus
//! L = (1 + r²) θ' − r² φ'. A symmetric slide carries no angular momentum.
//! In vacuum, starting at rest, dθ = r²/(1 + r²) dφ. The motors supply work.
//! All knots use integer units. Rendering and scrub speed cannot change a knot.
use inf_core::m;

pub const SIDE: u8 = 5;
pub const POINTS: u8 = SIDE * SIDE;
pub const TICK: f64 = 1.5; // degrees
pub const STEP: f64 = 30.; // degrees per hinge step
const RAD: f64 = m::PI / 180.;

/// Grid coordinate in shape space. Right extends, up opens the hinge.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Shape(u8);

impl Shape {
    pub const HOME: Self = Self(0);

    pub fn at(index: u8) -> Option<Self> {
        (index < POINTS).then_some(Self(index))
    }
    pub fn id(self) -> u8 {
        self.0
    }
    pub fn x(self) -> u8 {
        self.0 % SIDE
    }
    pub fn y(self) -> u8 {
        self.0 / SIDE
    }
    pub fn adjacent(self, next: Self) -> bool {
        self.x().abs_diff(next.x()) + self.y().abs_diff(next.y()) == 1
    }
    pub fn neighbours(self) -> impl Iterator<Item = Self> {
        // Keep this order stable for deterministic live guidance.
        let n = self.0;
        [
            n.checked_add(1),
            n.checked_add(SIDE),
            n.checked_sub(1),
            n.checked_sub(SIDE),
        ]
        .into_iter()
        .flatten()
        .filter_map(Self::at)
        .filter(move |to| self.adjacent(*to))
    }
    /// In twentieths. The radius varies nonlinearly along the horizontal axis.
    fn leverage(self) -> i32 {
        4 + 3 * i32::from(self.x())
    }
    pub fn delta(self, to: Self) -> Option<i32> {
        self.adjacent(to)
            .then(|| self.leverage() * (i32::from(to.y()) - i32::from(self.y())))
    }
}

/// One resting state. The heading is deliberately unwrapped.
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hull {
    shape: Shape,
    ticks: i32,
}

impl Hull {
    pub fn shape(self) -> Shape {
        self.shape
    }
    pub fn ticks(self) -> i32 {
        self.ticks
    }
    pub fn degrees(self) -> f64 {
        TICK * f64::from(self.ticks)
    }
    pub fn move_to(self, to: Shape) -> Option<Self> {
        Some(Self {
            shape: to,
            ticks: self.ticks.checked_add(self.shape.delta(to)?)?,
        })
    }
    pub fn stopped(self) -> Pose {
        self.pose(self.shape, 0., 0.)
    }
    /// Time and velocities in units of one stroke. An invalid stroke is
    /// never interpolated. At every junction the mechanism is at rest.
    pub fn sample(self, to: Shape, t: f64) -> Option<Pose> {
        if !t.is_finite() {
            return None;
        }
        let end = self.move_to(to)?;
        if t <= 0. {
            return Some(self.stopped());
        }
        if t >= 1. {
            return Some(end.stopped());
        }
        Some(self.pose(to, t * t * (3. - 2. * t), 6. * t * (1. - t)))
    }
    fn pose(self, to: Shape, s: f64, speed: f64) -> Pose {
        let from = self.shape;
        let shift = f64::from(to.leverage() - from.leverage()) / 20.;
        let k = f64::from(from.leverage()) / 20. + shift * s;
        let radius = m::sqrt(k / (1. - k));
        let dr = speed * shift / (2. * radius * (1. - k) * (1. - k));
        let turn = (f64::from(to.y()) - f64::from(from.y())) * STEP * RAD;
        let hinge = f64::from(from.y()) * STEP * RAD + s * turn;
        let hull = self.degrees() * RAD + k * turn * s;
        let omega = k * turn * speed;
        Pose {
            hull,
            radius,
            arm: hull + m::PI * 0.5 - hinge,
            omega,
            dr,
            arm_speed: omega - turn * speed,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    /// Absolute clockwise angles from the original heading in radians.
    pub hull: f64,
    pub arm: f64,
    pub radius: f64,
    pub omega: f64,
    pub dr: f64,
    pub arm_speed: f64,
}

impl Pose {
    /// The other mass is at the negative of this point.
    pub fn weight(self) -> [f64; 2] {
        let (s, c) = m::sincos(self.arm);
        [s * self.radius, -c * self.radius]
    }
    pub fn angular_momentum(self) -> [f64; 2] {
        [self.omega, self.radius * self.radius * self.arm_speed]
    }
    pub fn kinetic(self) -> f64 {
        let tangent = self.arm_speed * self.radius;
        (self.omega * self.omega + self.dr * self.dr + tangent * tangent) * 0.5
    }
}

#[cfg(test)]
mod tests;
