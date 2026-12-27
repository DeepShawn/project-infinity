//! The proof and the picture share the same three solid sections. Each
//! face is projected independently, with its original normal and corners.
use crate::app::pen::*;
use crate::facets::TOLERANCE;
use inf_core::{Quat, V3, v3};
use inf_dimension::{Section, fit::Contact};

pub(super) const JADE: [f32; 3] = [0.40, 0.97, 0.90];
pub(super) const HONEY: [f32; 3] = [1.0, 0.76, 0.40];
const EYE: f64 = 4.8;

pub(super) struct View {
    q: Quat,
    x: f32,
    y: f32,
    scale: f32,
}
impl View {
    pub fn new(x: f32, y: f32, scale: f32, yaw: f32, pitch: f32) -> Self {
        let q = Quat::axis_angle(V3::X, pitch as f64) * Quat::axis_angle(V3::Y, yaw as f64);
        Self { q, x, y, scale }
    }
    fn project(&self, u: V3) -> [f32; 2] {
        let p = self.q.rot(u);
        let zoom = self.scale * (EYE / (EYE - p.z)) as f32;
        [self.x + zoom * p.x as f32, self.y - zoom * p.y as f32]
    }
    pub fn instrument(&self, p: &mut Pen, light: f32) {
        let (x, y, u, r) = (self.x, self.y, p.u, self.scale);
        let t = p.time as f32;
        p.ui.glow(x, y, r * 1.62, of([0.07, 0.28, 0.43], 0.48));
        p.ui.ring(x, y, r, 0.7 * u, of(JADE, 0.20));
        p.ui.ring(x, y, r * 0.61, 0.6 * u, of(JADE, 0.08));
        for i in 0..48 {
            let a = i as f32 * std::f32::consts::TAU / 48.;
            let (sy, cx) = a.sin_cos();
            let size = if i % 12 == 0 {
                9.
            } else if i % 4 == 0 {
                5.
            } else {
                2.
            };
            let reach = r + size * u;
            p.ui.line(
                x + cx * r,
                y + sy * r,
                x + cx * reach,
                y + sy * reach,
                0.85 * u,
                of(
                    if i % 12 == 0 { HONEY } else { JADE },
                    if i % 4 == 0 { 0.57 } else { 0.22 },
                ),
            );
        }
        for a in [t * 0.18, t * 0.18 + std::f32::consts::PI] {
            p.ui.arc(x, y, r, 1.05 * u, a, a + 0.5, of(JADE, 0.46));
        }
        if light > 0. {
            p.ui.glow(x, y, r * 1.24, of(HONEY, light * 0.73));
            p.ui.ring(
                x,
                y,
                r * (1.0 - light * 0.55),
                1.5 * u,
                of(HONEY, light * 0.92),
            );
        }
    }
    pub fn solid(&self, p: &mut Pen, s: &Section, front: bool, exact: bool) {
        let u = p.u;
        let key = v3(-0.39, 0.76, 0.52).norm();
        let fill = v3(0.69, -0.63, 0.38).norm();
        for f in &s.faces {
            let points = s.face(f);
            let normal = self.q.rot(f.normal);
            let towards = normal.dot(V3::Z * EYE - self.q.rot(points[0])) / EYE;
            if (towards > 0.) != front {
                continue;
            }
            let lit = normal.dot(key).max(0.) as f32;
            let blue = normal.dot(fill).max(0.) as f32;
            let reflect = (1. - (towards.abs() as f32).min(1.)).powi(3);
            let glass = mix(
                [0.035, 0.13, 0.20],
                if exact { HONEY } else { JADE },
                0.10 + 0.64 * lit,
            );
            let tint = mix(glass, [0.24, 0.44, 0.96], blue * 0.80);
            let color = mix(tint, IVORY, reflect * 0.4 + 0.26 * lit.powi(5));
            let mid = self
                .project(points.iter().copied().fold(V3::ZERO, |a, b| a + b) / points.len() as f64);
            let edge = mix(if exact { HONEY } else { JADE }, IVORY, lit * 0.8);
            let mut a = self.project(points[points.len() - 1]);
            for &v in points {
                let b = self.project(v);
                p.ui.facet(
                    a,
                    b,
                    mid,
                    of(color, if front { 0.69 } else { 0.14 }),
                    of(
                        mix(color, edge, 0.13 + reflect * 0.2),
                        if front { 0.77 } else { 0.09 },
                    ),
                );
                p.ui.line(
                    a[0],
                    a[1],
                    b[0],
                    b[1],
                    if front { 1.2 * u } else { 0.72 * u },
                    of(edge, if front { 0.85 } else { 0.28 }),
                );
                if front {
                    p.ui.disc(b[0], b[1], 1.45 * u, of(IVORY, 0.88));
                }
                a = b;
            }
        }
    }
    /// Wire for the empty mould. Edges under the observer are deliberately
    /// thinner so turning the pair reveals slanted, recessed openings.
    pub fn ghost(&self, p: &mut Pen, s: &Section, front: bool) {
        for f in &s.faces {
            let points = s.face(f);
            let facing = self
                .q
                .rot(f.normal)
                .dot(V3::Z * EYE - self.q.rot(points[0]))
                > 0.;
            if facing != front {
                continue;
            }
            let mut a = self.project(points[points.len() - 1]);
            for &v in points {
                let b = self.project(v);
                if front {
                    p.ui.line(a[0], a[1], b[0], b[1], 2.8 * p.u, of(INK, 0.49));
                }
                p.ui.line(
                    a[0],
                    a[1],
                    b[0],
                    b[1],
                    if front { 1.65 * p.u } else { 0.75 * p.u },
                    of(HONEY, if front { 0.97 } else { 0.44 }),
                );
                if front {
                    p.ui.disc(b[0], b[1], 1.8 * p.u, of(HONEY, 0.97));
                }
                a = b;
            }
        }
    }
    pub fn witness(&self, p: &mut Pen, hit: Contact) {
        if hit.distance <= TOLERANCE {
            return;
        }
        let [x, y] = self.project(hit.corner);
        let [a, b] = self.project(hit.foot);
        let c = if hit.missing { HONEY } else { [1., 0.48, 0.36] };
        let pulse = 0.5 + 0.5 * (p.time as f32 * 3.7).sin();
        p.ui.line(x, y, a, b, 3.6 * p.u, of(INK, 0.71));
        p.ui.line(x, y, a, b, 1.8 * p.u, of(c, 1.));
        p.ui.glow(x, y, 18. * p.u, of(c, 0.74));
        p.ui.disc(x, y, 2.7 * p.u, of(IVORY, 1.));
        p.ui.ring(x, y, (5.8 + 1.9 * pulse) * p.u, 1.25 * p.u, of(c, 0.96));
        p.ui.disc(a, b, 2.4 * p.u, of(c, 1.));
    }
}
