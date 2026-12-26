//! Perspective map of two independent orbits. Distances (including the W
//! coordinate) are in AU. Marker radii are enlarged for touch-size screens.
mod post;
use super::{Harbor, Lens, draw::Layout};
use crate::app::{Cx, pen::*};
use inf_core::{Quat, Rng, V3, V4, m, v3};
use inf_physics::cosmos::BodyKind;
use inf_renderer::{Layer, Look, deep::Camera, space::*};

pub(super) const ICE: [f32; 3] = [0.48, 0.88, 1.];
pub(super) const SIGNALS: [[f32; 3]; 3] = [[0.32, 0.96, 0.72], [1., 0.51, 0.35], [0.78, 0.63, 1.]];
const AQUA: [f32; 3] = [0.28, 0.79, 1.];
const AMBER: [f32; 3] = [1., 0.58, 0.21];
const GOLD: [f32; 3] = [1., 0.85, 0.44];
const VIOLET: [f32; 3] = [0.66, 0.57, 1.];
const TAU: f32 = std::f32::consts::TAU;

#[derive(Clone, Copy)]
struct Projection {
    size: [f64; 2],
    cam: Camera,
    // Orthogonal YW rotation, before the ordinary camera transform.
    s: f64,
    c: f64,
}
impl Projection {
    fn new(h: &Harbor, cx: &Cx, l: &Layout) -> Self {
        let goal = h.goal.map(|g| g.target.pos).into_iter();
        let path = h.plan.route.iter().step_by(3).map(|s| s.state.pos);
        let stars = h.plan.world.many.lines[1]
            .time
            .now
            .cosmos
            .bodies
            .iter()
            .filter(|b| b.kind == BodyKind::Star)
            .map(|b| b.pos);
        Self::fit(h.lens, cx, l, goal.chain(path).chain(stars))
    }
    fn fit(lens: Lens, cx: &Cx, l: &Layout, positions: impl Iterator<Item = V4>) -> Self {
        let [left, top, w, height] = l.field.map(f64::from);
        let size = [f64::from(cx.w), f64::from(cx.h)];
        let Lens {
            azimuth,
            tilt,
            zoom,
            fourth,
        } = lens;
        let q = Quat::axis_angle(V3::Y, azimuth) * Quat::axis_angle(V3::X, -tilt);
        let [right, up, back] = [V3::X, V3::Y, V3::Z].map(|v| q.rot(v));
        let (s, c) = m::sincos(fourth);
        // Fit the mapped route and the destination together. Use the plan's
        // common clock so a fall-through never jumps the observer's camera.
        let mut bounds = [[-1.08_f64, 1.08_f64], [-0.99_f64, 0.99_f64]];
        let mut include = |v: V4| {
            let p = v3(v.x, v.y * c + v.w * s, v.z);
            for (a, axis) in [right, up].into_iter().enumerate() {
                let pos = p.dot(axis);
                bounds[a][0] = bounds[a][0].min(pos);
                bounds[a][1] = bounds[a][1].max(pos);
            }
        };
        for pos in positions {
            include(pos);
        }
        let [[x0, x1], [y0, y1]] = bounds;
        let pixels = zoom * 0.80 * (w / (x1 - x0)).min(height / (y1 - y0));
        let eye = back * 30.
            + right * ((x0 + x1) * 0.5 + (size[0] * 0.5 - left - w * 0.5) / pixels)
            + up * ((y0 + y1) * 0.5 + (top + height * 0.5 - size[1] * 0.5) / pixels);
        let cam = Camera {
            eye,
            axes: [right, up, back],
            tan: size.map(|n| n / (60. * pixels)),
            time: cx.time as f32,
        };
        Self { size, cam, s, c }
    }
    fn lift(&self, v: V4) -> V3 {
        v3(v.x, v.y * self.c + v.w * self.s, v.z)
    }
    fn px(&self, v: V4) -> [f32; 2] {
        let v = self.lift(v) - self.cam.eye;
        let [r, u, b] = self.cam.axes;
        let z = (-v.dot(b)).max(0.001);
        [
            ((1. + v.dot(r) / (self.cam.tan[0] * z)) * 0.5 * self.size[0]) as f32,
            ((1. - v.dot(u) / (self.cam.tan[1] * z)) * 0.5 * self.size[1]) as f32,
        ]
    }
}

pub(super) struct Scene {
    p: Projection,
    balls: Vec<Ball>,
    suns: [Option<Sun>; 2],
    lines: Vec<Line>,
    dust: Vec<Speck>,
    size: f32,
    escape: f32,
}
impl Scene {
    pub fn new(h: &Harbor, cx: &Cx, l: &Layout) -> Self {
        let p = Projection::new(h, cx, l);
        let f = h.current();
        let now = f.sample();
        let mut lines = Vec::with_capacity(1200);
        let mut balls = Vec::with_capacity(3);
        let mut suns = [None; 2];
        // When the ice world crosses, its original sun is left behind.
        // Always show the stars of the active gravity field.
        let scene = f.world.now();
        for b in &scene.bodies {
            let pos = p.lift(b.pos);
            let t = f64::from(f.time()) * 0.006;
            let star = b.kind == BodyKind::Star;
            let tint = if star {
                if now.line == 0 {
                    [0.72, 0.88, 1.]
                } else if b.mass < 0.34 {
                    [1., 0.56, 0.36]
                } else {
                    [1., 0.85, 0.58]
                }
            } else {
                [0.47, 0.76, 0.97]
            };
            if star {
                let index = usize::from(suns[0].is_some());
                suns[index] = Some(Sun {
                    pos,
                    color: tint,
                    bright: if index == 0 { 1. } else { 0.19 },
                });
            }
            let scale = p.cam.tan[0] * 60. / p.size[0];
            let radius = if star {
                (0.153 * b.mass.sqrt()).max(7. * f64::from(l.u) * scale)
            } else {
                0.065_f64.max(5.5 * f64::from(l.u) * scale)
            };
            balls.push(Ball {
                kind: if star { Kind::Star } else { Kind::Bare },
                pos,
                radius,
                spin: Quat::axis_angle(V3::Y, t),
                chart: 0,
                seed: (b.look % 997) as f32 / 997.,
                tint,
                temp: if star {
                    if now.line == 0 { 7700. } else { 4900. }
                } else {
                    195.
                },
                power: if star { 1.28 } else { 0.16 },
                air: if star { [0.; 3] } else { [0.4, 0.61, 0.94] },
                scale: if star { 0. } else { 0.095 },
                cloud: 0.,
                cloud_tint: [1.; 3],
                ring: [0.; 4],
            });
        }
        let mut push = |a, b, width, color| {
            lines.push(Line {
                a,
                b,
                width,
                fade: 1.,
                color,
            })
        };
        // Rings form the departure plane. The vertical dashed shadows under a
        // four-dimensional route are the component removed by hiding W.
        for r in [0.5, 1., 1.5, 2., 2.5, 3.] {
            let mut a = v3(r, 0., 0.);
            for i in 1..=128 {
                let (s, c) = m::sincos(f64::from(i) * 2. * m::PI / 128.);
                let b = v3(r * c, 0., r * s);
                push(a, b, 0.44, of(BLUE, if r == 1. { 0.177 } else { 0.063 }));
                if i % 4 == 0 {
                    push(b * 0.991, b * 1.009, 0.51, of(BLUE, 0.148));
                }
                a = b;
            }
        }
        for (i, pair) in h.plan.route.windows(2).enumerate() {
            let color = if pair[0].line == 0 { AQUA } else { AMBER };
            let a = p.lift(pair[0].state.pos);
            let b = p.lift(pair[1].state.pos);
            let done = i < f.time() as usize;
            if done || i % 6 < 3 {
                push(
                    a,
                    b,
                    if done { 1.03 } else { 0.68 },
                    of(color, if done { 0.84 } else { 0.38 }),
                );
            }
            if i % 18 == 0 && (a.y).abs() > 0.05 {
                push(a, v3(a.x, 0., a.z), 0.42, of(VIOLET, 0.32));
            }
            if i % 5 < 3 && a.y.abs() > 0.05 {
                push(v3(a.x, 0., a.z), v3(b.x, 0., b.z), 0.53, of(VIOLET, 0.22));
            }
        }
        if let Some(g) = h.goal {
            let here = p.lift(now.state.pos);
            let there = p.lift(g.target.pos);
            let n = if h.flight.is_none() { 22 } else { 0 };
            for k in 0..n {
                let v = (here - there) / f64::from(n);
                let a = there + v * f64::from(k);
                push(a, a + v * 0.35, 0.51, of(GOLD, 0.38));
            }
        }
        let (size, dust) = Self::background(cx, l, p, h.plan.sky.seed);
        let sep = f.time().abs_diff(f.dial.gate());
        let escape = if h.flight.is_some() && !cx.profile.calm {
            (1. - sep as f32 / 13.).max(0.)
        } else {
            0.
        };
        Self {
            p,
            lines,
            balls,
            suns,
            dust,
            size,
            escape,
        }
    }
    fn background(cx: &Cx, l: &Layout, p: Projection, seed: u64) -> (f32, Vec<Speck>) {
        let size = (cx.r.scene_size().1 as f32 / (cx.h / l.u)).clamp(0.7, 2.0) * 1.96;
        let mut rng = Rng::new(seed ^ 0xbad5eed);
        let count = [850, 1400, 2060, 2900][cx.gov.tier.min(3)];
        let mut dust = Vec::with_capacity(count);
        let [right, up, back] = p.cam.axes;
        for _ in 0..count {
            let x = rng.range(-1.2, 1.2);
            let y = if rng.f64() > 0.5 {
                rng.range(-1.2, 1.2)
            } else {
                x * 0.33 + rng.range(-0.4, 0.4) + rng.range(-0.14, 0.14)
            };
            let z = rng.range(60., 140.);
            // Positions in this stream are camera relative.
            let world = right * (x * z * p.cam.tan[0]) + up * (y * z * p.cam.tan[1]) - back * z;
            let value = rng.f64();
            let alpha = if value < 0.12 {
                4
            } else {
                (29. + 111. * value.powi(9)) as u8
            };
            dust.push(Speck {
                pos: world.f32(),
                tint: if rng.f64() < 0.8 {
                    [110, 155, 225, alpha]
                } else {
                    [227, 184, 134, alpha]
                },
            });
        }
        (size, dust)
    }
    pub fn markers(&self, h: &Harbor, cx: &mut Cx, l: &Layout) {
        let f = h.current();
        let now = f.sample();
        let p = self.p;
        let [left, top, w, height] = l.field;
        let ui = &mut cx.r.ui;
        let old = ui.clip;
        ui.clip = [left, top, left + w, top + height];
        let u = l.u;
        let hrs = if cx.profile.calm { 0. } else { cx.time as f32 };
        let [sx, sy] = p.px(h.plan.route[0].state.pos);
        ui.ring(sx, sy, 4.8 * u, 1.45 * u, of(AQUA, 0.7));
        ui.disc(sx, sy, 1.6 * u, of(AQUA, 0.95));
        // These marks are spaced in simulated time. Faster arcs get
        // visibly wider gaps, including acceleration near a star.
        for item in h.plan.route.iter().step_by(15) {
            let [x, y] = p.px(item.state.pos);
            ui.disc(
                x,
                y,
                1.33 * u,
                of(if item.line == 0 { AQUA } else { GOLD }, 0.79),
            );
        }
        if let Some(v) = h.plan.route.get(f.dial.gate() as usize) {
            let [x, y] = p.px(v.state.pos);
            let r = 12. * u;
            ui.glow(
                x,
                y,
                r * (2.6 + self.escape * 3.),
                of(AQUA, 0.22 + self.escape * 0.49),
            );
            for (flat, angle, col) in [(0.62, hrs * 0.38, AQUA), (0.47, -hrs * 0.53 - 0.6, AMBER)] {
                ui.arc_tilt(x, y, r, 1.45 * u, 0., TAU - 0.02, flat, angle, of(col, 1.));
            }
            ui.ring(x, y, r * 1.32, 0.8 * u, of(IVORY, 0.35));
        }
        let arrow = |ui: &mut inf_renderer::Ui, origin: V4, velocity: V4, color: [f32; 3]| {
            let [x, y] = p.px(origin);
            let [a, b] = p.px(origin + velocity * 0.054);
            let delta = [a - x, b - y];
            let n = delta[0].hypot(delta[1]);
            if n < 5. * u {
                return;
            }
            let (c, s) = (delta[0] / n, delta[1] / n);
            ui.line(x, y, a, b, 1.2 * u, of(color, 0.70));
            for k in [-1., 1.] {
                ui.line(
                    a,
                    b,
                    a - 5. * u * c + k * 3. * u * s,
                    b - 5. * u * s - k * 3. * u * c,
                    1.3 * u,
                    of(color, 0.97),
                );
            }
        };
        if let Some(goal) = h.goal {
            let [x, y] = p.px(goal.target.pos);
            let tint = if h.arrived() { [0.5, 1., 0.8] } else { GOLD };
            ui.glow(x, y, 28. * u, of(tint, 0.32));
            ui.ring(x, y, 11. * u, 1.5 * u, of(tint, 0.99));
            for k in 0..4 {
                let a = TAU * k as f32 * 0.25;
                let (s, c) = a.sin_cos();
                ui.line(
                    x + 8. * u * c,
                    y + 8. * u * s,
                    x + 16. * u * c,
                    y + 16. * u * s,
                    1.6 * u,
                    of(tint, 1.),
                );
            }
            ui.disc(x, y, 1.7 * u, of(tint, 1.));
            arrow(ui, goal.target.pos, goal.target.vel, tint);
        }
        let [x, y] = p.px(now.state.pos);
        arrow(ui, now.state.pos, now.state.vel, AQUA);
        ui.glow(x, y, 15. * u, of(AQUA, 0.49));
        ui.ring(x, y, 7.7 * u, 1.2 * u, of(AQUA, 0.94));
        ui.clip = old;
    }
    pub fn show(&self, cx: &mut Cx) {
        let cam = self.p.cam;
        let scene = SpaceView {
            cam,
            fade: 1.,
            near: 0.03,
            far: 768.,
            balls: &self.balls,
            suns: self.suns,
            hole: None,
            lines: &self.lines,
            specks: &self.dust,
            speck_size: self.size,
            sky: 0.,
            sky_turn: Quat::ID,
            stars: None,
            living: None,
            realm: 0.,
        };
        let look = Look {
            tan: cam.tan.map(|v| v as f32),
            time: cam.time,
            exposure: 1.09,
            bloom: 0.085,
            fringe: 0.035 * self.escape,
            contrast: 1.01,
            ..Look::default()
        };
        cx.show(&[Layer::Space(scene)], look, false)
    }
}
