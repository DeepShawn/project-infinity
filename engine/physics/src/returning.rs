//! Self-consistent elastic scattering at a one-way time gate.
//!
//! The table lies in the XZ plane. Each history has at most one transit
//! and one collision. The entrance accepts centres, not disc edges.
//! There is no preferred solution when several histories close.
use inf_core::{V4, m, v3, v4};
use inf_spacetime::Gate;

pub const RADIUS: f64 = 15.;
pub const BALL: f64 = 0.75;
pub const APERTURE: f64 = 3.75;
pub const IN: f64 = 6.;
pub const OUT: f64 = 4.;
pub const OFFSET: f64 = 1.25;
pub const START: V4 = v4(-RADIUS, 0., 0., 0.);
const D: f64 = 2. * BALL;

fn point(x: f64, z: f64) -> V4 {
    v4(x, 0., z, 0.)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    level: i8,
    ticks: u8,
}
impl Setting {
    pub fn new(level: i8, ticks: u8) -> Option<Self> {
        ((-42..=42).contains(&level) && (32..=80).contains(&ticks)).then_some(Self { level, ticks })
    }
    pub fn level(self) -> i8 {
        self.level
    }
    pub fn ticks(self) -> u8 {
        self.ticks
    }
    pub fn height(self) -> f64 {
        f64::from(self.level) * 0.125
    }
    pub fn delay(self) -> f64 {
        f64::from(self.ticks) * 0.25
    }
    pub fn gates(self) -> [Gate; 2] {
        let make =
            |x, h| Gate::upright(0, point(x, self.height() + h), -V4::X, v3(APERTURE, 1., 1.));
        let mut a = make(IN, OFFSET);
        a.link = Some(1);
        [a, make(OUT, -OFFSET)]
    }

    /// Write n=(-c,s), c>0, for the contact normal from old to young.
    /// Elastic exchange of normal velocity plus the gate's half-turn
    /// imply that the departing young disc is tangent to the contact:
    /// v=(s²,sc). Eliminating impact time and both gate crossings gives
    /// s (T c - 2r) = 2H. The derivative changes sign just twice.
    pub fn histories(self) -> Vec<History> {
        let [a, b] = self.gates();
        let map = a.map_to(&b);
        let t = self.delay();
        let mut all = Vec::with_capacity(3);
        let entering = point(IN, 0.);
        if a.enter(START, point(RADIUS, 0.)).is_none() {
            all.push(History::straight());
        } else if self.height().abs() >= BALL {
            let entry = RADIUS + IN;
            let exit = entry - t;
            let old = map.point(entering);
            let velocity = map.vector(V4::X);
            all.push(History {
                event: None,
                trip: Some(Trip {
                    entry,
                    exit,
                    entrance: entering,
                    returning: old,
                }),
                final_run: Run::to_rim(exit, old, velocity),
            })
        }
        let p = D / t;
        let c = (p + (8. + p * p).sqrt()) * 0.25;
        let turn = (1. - c * c).sqrt();
        let f = |s: f64| s * (t * (1. - s * s).sqrt() - D) - 2. * self.height();
        for (mut l, mut r) in [(-1., -turn), (-turn, turn), (turn, 1.)] {
            let (fl, fr) = (f(l), f(r));
            if fl * fr > 0. {
                continue;
            }
            // A zero at |s|=1 merely grazes, giving the direct transit.
            // At s=0 the stopped young disc cannot enter.
            if fl == 0. {
                r = l
            } else if fr == 0. {
                l = r
            } else {
                for _ in 0..56 {
                    let mid = 0.5 * (l + r);
                    if f(mid) * fl > 0. { l = mid } else { r = mid }
                }
            }
            let s = 0.5 * (l + r);
            if s.abs() < 1e-12 || s.abs() >= 1. {
                continue;
            }
            let c = (1. - s * s).sqrt();
            let x = (IN + OUT - t * s * s - D * c) * 0.5;
            let gap = (IN - x) / (s * s);
            if !(0. < gap && gap < t) {
                continue;
            }

            let impact = RADIUS + x;
            let entry = impact + gap;
            let exit = entry - t;
            let young = point(x, 0.);
            let normal = point(-c, s);
            let incoming = V4::X;
            let outgoing = point(s * s, s * c);
            let entrance = young + outgoing * gap;
            if !a.inside(a.local(entrance), 0.) {
                continue;
            }
            let returning = map.point(entrance);
            let from_future = map.vector(outgoing);
            let old = returning + from_future * (impact - exit);
            let impulse = normal * ((incoming - from_future).dot(normal));
            let after = from_future + impulse;
            let final_run = Run::to_rim(impact, old, after);
            // Exclude any path requiring a second transit.
            if a.enter(old, final_run.last()).is_some() {
                continue;
            }
            if all
                .iter()
                .any(|h| h.event.is_some_and(|z| (z.normal.z - s).abs() < 1e-11))
            {
                continue;
            }
            all.push(History {
                event: Some(Contact {
                    impact,
                    young,
                    old,
                    normal,
                    outgoing,
                    from_future,
                }),
                trip: Some(Trip {
                    entry,
                    exit,
                    entrance,
                    returning,
                }),
                final_run,
            })
        }
        all
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub start: f64,
    pub stop: f64,
    pub from: V4,
    pub velocity: V4,
}
impl Run {
    fn to_rim(start: f64, from: V4, velocity: V4) -> Self {
        let p = from.dot(velocity);
        let vv = velocity.len2();
        let delta = ((p * p + vv * (RADIUS * RADIUS - from.len2())).sqrt() - p) / vv;
        Self {
            start,
            stop: start + delta,
            from,
            velocity,
        }
    }
    pub fn at(self, t: f64) -> V4 {
        self.from + self.velocity * (t - self.start)
    }
    pub fn last(self) -> V4 {
        self.at(self.stop)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub impact: f64,
    pub young: V4,
    pub old: V4,
    pub normal: V4,
    pub outgoing: V4,
    pub from_future: V4,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trip {
    pub entry: f64,
    pub exit: f64,
    pub entrance: V4,
    pub returning: V4,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct History {
    pub event: Option<Contact>,
    pub trip: Option<Trip>,
    pub final_run: Run,
}
impl History {
    fn straight() -> Self {
        Self {
            event: None,
            trip: None,
            final_run: Run::to_rim(0., START, V4::X),
        }
    }
    pub fn duration(self) -> f64 {
        self.final_run.stop.max(self.trip.map_or(0., |p| p.entry))
    }
    pub fn angle(self) -> f64 {
        let q = self.final_run.last();
        m::atan2(q.z, q.x) * 180. / m::PI
    }
    /// Ordered by proper age. For the older disc, age equals table
    /// time plus the backward jump even if the result precedes its cause.
    pub fn segments(self) -> [Option<Run>; 4] {
        let Some(t) = self.trip else {
            return [Some(self.final_run), None, None, None];
        };
        let first = Run {
            start: 0.,
            stop: self.event.map_or(t.entry, |e| e.impact),
            from: START,
            velocity: V4::X,
        };
        let to_gate = self.event.map(|e| Run {
            start: e.impact,
            stop: t.entry,
            from: e.young,
            velocity: e.outgoing,
        });
        let echo = self.event.map(|e| Run {
            start: t.exit,
            stop: e.impact,
            from: t.returning,
            velocity: e.from_future,
        });
        [Some(first), to_gate, echo, Some(self.final_run)]
    }
    /// The two positions at a shared table time. Never blend the
    /// outgoing body across the spatial jump.
    pub fn at(self, t: f64) -> [Option<V4>; 2] {
        let mut pair = [None, None];
        for (i, run) in self.segments().into_iter().enumerate() {
            if let Some(r) = run
                && (r.start..=r.stop).contains(&t)
            {
                pair[i / 2] = Some(r.at(t))
            }
        }
        pair
    }
    /// Missing events use zero. The last two can arrive in either order.
    pub fn times(self) -> [f64; 4] {
        [
            self.trip.map_or(0., |g| g.exit),
            self.event.map_or(0., |e| e.impact),
            self.trip.map_or(0., |g| g.entry),
            self.final_run.stop,
        ]
    }
    pub fn next(self, t: f64) -> f64 {
        self.times()
            .into_iter()
            .filter(|&s| s > t)
            .reduce(f64::min)
            .unwrap_or(0.)
    }
}

#[cfg(test)]
mod tests;
