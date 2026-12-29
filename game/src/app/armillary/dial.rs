//! One projection for drawing the chart, sampling a flight and picking a star.
use super::{Act, Chart, places};
use crate::{
    app::{
        pen::*,
        touch::{id, nth},
    },
    armillary::{Guide, PORTS, chart, compass, diagram, ports},
};
use inf_core::{Rot4, V4};
use inf_dimension::transport::Arc3;
use inf_renderer::Align::Center;
use std::f32::consts::TAU;

pub(super) const MINT: [f32; 3] = [0.38, 0.92, 0.82];
pub(super) const SUN: [f32; 3] = [1., 0.80, 0.52];
const NIGHT: [f32; 3] = [0.035, 0.075, 0.135];
const LAPIS: [f32; 3] = [0.31, 0.61, 1.];

#[derive(Clone, Copy)]
pub(super) struct Dial {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}

impl Dial {
    fn project(self, world: V4) -> [f32; 2] {
        let [u, v] = diagram(world);
        [self.x + self.r * v as f32, self.y - self.r * u as f32]
    }
    fn place(self, i: usize) -> [f32; 2] {
        self.project(chart().point(i).expect("star"))
    }
    fn edge(self, p: &mut Pen, from: usize, to: usize, width: f32, rgba: [f32; 4]) {
        let s = chart();
        let Some(arc) = Arc3::between(s.point(from).unwrap(), s.point(to).unwrap()) else {
            return;
        };
        let mut last = self.place(from);
        for j in 1..=18 {
            let pos = self.project(arc.sample(V4::ZERO, j as f64 / 18.).unwrap().0);
            p.ui.line(last[0], last[1], pos[0], pos[1], width, rgba);
            last = pos;
        }
    }

    fn ground(self, p: &mut Pen, t: f32) {
        let Self { x, y, r } = self;
        let u = p.u;
        p.ui.glow(x, y, 1.75 * r, of([0.09, 0.32, 0.62], 0.44));
        p.ui.glow(x - r * 0.55, y + r * 0.4, r, of([0.15, 0.41, 0.45], 0.18));
        for i in 0..180 {
            let d = inf_core::mix64(1977 + i);
            let [a, b, z] = [0, 16, 32].map(|k| (d >> k & 65535_u64) as f32 / 65536.);
            p.ui.disc(
                x + (a - 0.5) * 2.84 * r,
                y + (b - 0.5) * 2.39 * r,
                (0.42 + z * 0.6) * u,
                of(
                    if i % 7 == 0 { SUN } else { IVORY },
                    0.12 + 0.33 * z + 0.065 * (t + z * TAU).sin(),
                ),
            );
        }
        for (k, a, c) in [
            (1.119, 0.22, BRASS),
            (1.105, 0.32, BRASS),
            (1., 0.29, LAPIS),
            (std::f32::consts::FRAC_1_SQRT_2, 0.3, BLUE),
            (0.53, 0.24, BRASS),
        ] {
            p.ui.ring(x, y, r * k, u, of(c, a))
        }
        for j in 0..144 {
            let (s, c) = (TAU * j as f32 / 144.).sin_cos();
            let (a, z) = if j % 12 == 0 {
                (0.8, 0.047)
            } else if j % 6 == 0 {
                (0.59, 0.032)
            } else {
                (0.27, 0.013)
            };
            p.ui.line(
                x + 1.103 * r * c,
                y + 1.103 * r * s,
                x + (1.103 - z) * r * c,
                y + (1.103 - z) * r * s,
                u,
                of(BRASS, a),
            );
        }
    }

    /// The central crystal is the very same labelled 24-cell as the
    /// surrounding map. A rotating XW / YZ orthographic view avoids hiding
    /// the vertices that coincide in any one particular view.
    fn crystal(self, p: &mut Pen, t: f32, active: usize) {
        let Self { x, y, r } = self;
        let u = p.u;
        let rot = Rot4::plane(1, 2, 0.63 + 0.16 * t as f64)
            * Rot4::plane(0, 3, 0.81 + 0.3 * t as f64)
            * Rot4::plane(0, 1, 0.45);
        let points: [_; PORTS] = std::array::from_fn(|i| {
            let v = rot.apply(chart().point(i).unwrap());
            [
                x + 0.325 * r * v.x as f32,
                y - 0.074 * r - 0.325 * r * v.y as f32,
                v.w as f32,
            ]
        });
        for i in 0..PORTS {
            let [a, b, k] = points[i];
            for j in ports(chart().neighbours(i)).filter(|j| *j > i) {
                let [c, d, z] = points[j];
                p.ui.line(
                    a,
                    b,
                    c,
                    d,
                    u,
                    if i == active || j == active {
                        of(SUN, 0.67)
                    } else {
                        of(BLUE, 0.25 + 0.09 * (k + z))
                    },
                );
            }
        }
        for (i, [a, b, k]) in points.into_iter().enumerate() {
            if i == active {
                p.ui.glow(a, b, 18. * u, of(SUN, 0.95));
                p.ui.disc(a, b, 3. * u, of(SUN, 1.))
            } else {
                p.ui.disc(a, b, (1.36 + 0.5 * k) * u, of(IVORY, 0.78 + 0.2 * k));
            }
        }
        p.text(
            x,
            y + 0.361 * r,
            (16. * u).min(0.128 * r),
            places::PLACES[active].0,
            Center,
            of(IVORY, 1.),
        );
    }

    /// Plane plus a depth gauge display all three components of a unit
    /// tangent. Gold is the target, ivory is the carried needle.
    fn needle(self, p: &mut Pen, actual: [f64; 3], goal: Option<[f64; 3]>) {
        let unit = p.u;
        let r = self.r * 0.32;
        let x = self.x - 0.052 * self.r;
        let y = self.y;
        let rail = x + 1.31 * r;
        p.ui.glow(x, y, 1.38 * r, of(BLUE, 0.2));
        p.ui.ring(x, y, r, unit, of(IVORY, 0.45));
        for j in 0..24 {
            let (s, c) = (TAU * j as f32 / 24.).sin_cos();
            let q = if j % 6 == 0 { 0.79 } else { 0.94 };
            p.ui.line(
                x + c * q * r,
                y + s * q * r,
                x + c * r,
                y + s * r,
                unit,
                of(IVORY, 0.5),
            );
        }
        p.ui.line(rail, y - r, rail, y + r, 1.2 * unit, of(BLUE, 0.65));
        for k in [-1., 0., 1.] {
            p.ui.line(
                rail - 0.075 * r,
                y + k * r,
                rail + 0.075 * r,
                y + k * r,
                unit,
                of(BLUE, 0.7),
            );
        }
        let px = (11.5 * unit).min(0.255 * r);
        p.text(x, y - 1.09 * r, px, "北", Center, of(BLUE, 1.));
        p.text(x, y + 1.31 * r, px, "南", Center, of(BLUE, 1.));
        for (v, target) in [(goal, true), (Some(actual), false)] {
            let Some([n, e, d]) = v else { continue };
            let (a, b) = (x + r * e as f32, y - r * n as f32);
            let yy = y - r * d as f32;
            let c = if target { SUN } else { IVORY };
            if target {
                p.ui.line(x, y, a, b, 3.6 * unit, of(c, 0.53));
                p.ui.ring(a, b, 5.1 * unit, 1.6 * unit, of(c, 1.));
                p.ui.ring(rail, yy, 5.1 * unit, 1.6 * unit, of(c, 1.));
            } else {
                p.ui.line(x, y, a, b, 1.75 * unit, of(c, 1.));
                for (xx, zz) in [(a, b), (rail, yy)] {
                    p.ui.glow(xx, zz, 10. * unit, of(MINT, 0.7));
                    p.ui.disc(xx, zz, 2.75 * unit, of(c, 1.));
                }
            }
        }
        p.ui.disc(x, y, 1.6 * unit, of(SUN, 1.));
    }

    fn nearest(self, at: [f32; 2]) -> (usize, f32) {
        (0..PORTS)
            .map(|i| {
                let [a, b] = self.place(i);
                (i, (a - at[0]).hypot(b - at[1]))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    }
    const HOLD: f32 = 0.42;

    fn owners() -> impl Iterator<Item = u64> {
        (0..PORTS)
            .map(|i| nth(id("port"), i))
            .chain([id("orbit-dial")])
    }

    /// A held finger may move between reachable stars. Lift anywhere to
    /// discard the trial. Only a short stationary tap can extend the log.
    pub(super) fn probe(self, p: &Pen) -> Option<usize> {
        let finger = Self::owners()
            .filter_map(|key| p.touch.on(key))
            .find(|f| !f.up && !f.lost && f.age >= Self::HOLD)?;
        let (to, d) = self.nearest(finger.pos);
        (d <= self.reach(p)).then_some(to)
    }

    fn reach(self, p: &Pen) -> f32 {
        (0.182 * self.r).max(22. * p.u)
    }

    fn touch(self, p: &mut Pen, playing: bool) -> Act {
        let r = self.r;
        // Disjoint squares for named hit areas. The gaps between them
        // also belong to the dial and use the same nearest-centre test.
        let w = (r * 0.258).min(54. * p.u);
        p.touch.area(
            id("orbit-dial"),
            self.x - 1.13 * r,
            self.y - 1.13 * r,
            2.26 * r,
            2.26 * r,
        );
        for i in 0..PORTS {
            let [a, b] = self.place(i);
            p.touch
                .area(nth(id("port"), i), a - w * 0.5, b - w * 0.5, w, w);
        }
        for owner in Self::owners() {
            let Some(f) = p.touch.on(owner) else { continue };
            if !f.up || f.lost || (playing && f.age >= Self::HOLD) {
                continue;
            }
            let dx = f.pos[0] - f.start[0];
            let dy = f.pos[1] - f.start[1];
            if !playing && dx.abs() > 44. * p.u && dx.abs() > dy.abs() * 1.5 {
                return Act::Page(if dx > 0. { -1 } else { 1 });
            }
            if f.moved || dx.hypot(dy) > 15. * p.u {
                continue;
            }
            let (i, d) = self.nearest(f.start);
            if d <= self.reach(p) {
                return Act::Port(i);
            }
            if !playing && (f.start[0] - self.x).hypot(f.start[1] - self.y) <= 0.46 * r {
                return Act::Launch;
            }
        }
        Act::None
    }
}
impl Chart {
    pub(super) fn dial(&self, p: &mut Pen, d: Dial, calm: bool, help: Option<Guide>) -> Act {
        let u = p.u;
        let t = if calm { 0. } else { (p.time % 2048.) as f32 };
        let point = self.point();
        let r = self.route();
        let picking = self.mail() && self.desk.selecting();
        let legal = if picking {
            self.cut_mask()
        } else if self.playing() {
            ports(chart().neighbours(point))
                .filter(|&i| self.preview_to(i).is_some())
                .fold(0, |m, i| m | (1 << i))
        } else {
            chart().neighbours(point)
        };
        let group = places::group(point);
        let on_path = help.unwrap_or_default().next;
        d.ground(p, t);
        let Dial { x, y, r: radius } = d;
        let mut bearing = r.here().bearing();
        let mut traveller = None;
        if let Some(f) = self.flight
            && let Some((a, b)) = f.start.here().transit(f.end, smooth(f.t) as f64)
        {
            bearing = compass(a, b);
            traveller = Some(d.project(a));
        }
        let trial = self.preview.map(|r| r.here().port());
        if let Some(q) = self.preview {
            bearing = q.here().bearing();
            traveller = None;
        }
        if self.light() || (self.mail() && self.desk.testing()) {
            // Leave a cool outline either side of a coincident gold route.
            let mut last = 0;
            for &i in self.reference_arm().hops() {
                d.edge(p, last, usize::from(i), 5.6 * u, of([0.46, 0.60, 1.], 0.31));
                last = usize::from(i);
            }
        }
        for i in ports(if picking { 0 } else { legal }) {
            let (c, z, k) = if trial == Some(i) {
                (MINT, 1., 2.6)
            } else if on_path & 1 << i != 0 {
                (MINT, 0.85, 1.75)
            } else if self.playing() {
                (BLUE, 0.51, 1.)
            } else {
                (BLUE, 0.27, 0.98)
            };
            d.edge(p, point, i, k * u, of(c, z));
        }
        if self.playing() {
            let mut at = 0;
            for &next in r.hops() {
                d.edge(p, at, usize::from(next), 1.85 * u, of(SUN, 0.85));
                at = usize::from(next);
            }
        }
        p.ui.disc(x, y, 0.509 * radius, of(NIGHT, 0.87));
        p.ui.ring(x, y, 0.508 * radius, 1.27 * u, of(BRASS, 0.38));
        if self.mail() || self.light() {
            self.lamps(p, d);
        } else if self.playing() {
            d.needle(p, bearing, self.log.test().target())
        } else {
            d.crystal(p, t, point)
        }
        let radius = (0.128 * radius).min(20. * u);
        let fs = (0.814 * radius).min(16. * u);
        for i in 0..PORTS {
            let active = point == i;
            let good = trial.map_or(on_path & 1 << i != 0, |to| to == i);
            let home = self.playing() && i == 0;
            let family = !self.playing() && group == places::group(i);
            let access = !self.playing() || legal & 1 << i != 0;
            let [x, y] = d.place(i);
            let c = if active {
                SUN
            } else if good {
                MINT
            } else if family || home {
                BRASS
            } else {
                BLUE
            };
            let size = radius
                * if active {
                    1.08
                } else if access || home {
                    1.
                } else {
                    0.87
                };
            if active || family || good {
                p.ui.glow(
                    x,
                    y,
                    size * 2.15,
                    of(c, if active || good { 0.67 } else { 0.21 }),
                );
                p.ui.ring(
                    x,
                    y,
                    size + 3. * u,
                    1.28 * u,
                    of(c, if active || good { 0.86 } else { 0.51 }),
                );
            }
            let fill = if active {
                SUN
            } else if good {
                MINT
            } else if family {
                mix(INK, SUN, 0.18)
            } else if access {
                mix(INK, LAPIS, 0.27)
            } else {
                INK
            };
            p.ui.disc(x, y, size, of(fill, 0.99));
            p.ui.ring(
                x,
                y,
                size,
                1.22 * u,
                of(c, if access || home { 0.9 } else { 0.21 }),
            );
            let color = if active || good {
                INK
            } else if home || family {
                SUN
            } else {
                IVORY
            };
            p.text(
                x,
                y + fs * 0.35,
                fs,
                &format!("{:02}", i + 1),
                Center,
                of(color, if access || active || home { 1. } else { 0.41 }),
            );
        }
        if self.mail()
            && let Some(stamp) = self.desk.seal()
        {
            let [a, b] = d.place(stamp.lost());
            let size = radius * 1.05;
            p.ui.disc(a, b, size, of([0.13, 0.027, 0.04], 0.96));
            p.ui.ring(a, b, size, 1.8 * u, of(RED, 1.));
            for s in [-1., 1.] {
                let k = size * 0.42;
                p.ui.line(a - k, b - k * s, a + k, b + k * s, 2.2 * u, of(RED, 0.97));
            }
        }
        if let Some([a, b]) = traveller {
            p.ui.glow(a, b, 14. * u, of(IVORY, 0.95));
            p.ui.disc(a, b, 3. * u, of(IVORY, 1.));
        }
        let mut act = d.touch(p, self.playing());
        if self.light() && self.plate.book.test() == crate::armillary::spin::Task::Bench {
            let k = d.r * 0.66;
            let key = id("phase-light");
            if p.press(key, d.x - k / 2., d.y - k / 2., k, k).clicked
                && p.touch.on(key).is_some_and(|f| f.tapped())
            {
                act = Act::Phase;
            }
        }
        act
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_ports_have_an_unambiguous_circular_touch_target() {
        let d = Dial {
            x: 17.,
            y: 23.,
            r: 1.,
        };
        for i in 0..PORTS {
            let [a, b] = d.place(i);
            for k in 0..72 {
                let (s, c) = (TAU * k as f32 / 72.).sin_cos();
                assert_eq!(d.nearest([a + 0.182 * c, b + 0.182 * s]).0, i);
            }
        }
    }
}
