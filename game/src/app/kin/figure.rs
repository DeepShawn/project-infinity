//! Transparent orthographic view of the same articulated skin seen on land.
//! Only screen-space strokes go to UI. Vertices remain in metres until pose,
//! yaw and pitch have been applied, with a single scale for both bodies.
use crate::app::pen::{IVORY, Pen, mix, of};
use inf_core::{Quat, V3, mesh::Mesh, v3};
use inf_life::{
    body::{Act, Frame, Pose, gait, part},
    fauna::{Genome, family::Origin},
};

pub(super) struct Figure {
    pub body: Genome,
    frame: Frame,
    mesh: Mesh,
    edges: Vec<(u16, u16)>,
    pose: Pose,
    projected: Vec<[f32; 3]>,
    middle: [f32; 2],
    span: [f32; 3],
}

fn trans(pose: &Pose, bone: i8, v: V3) -> V3 {
    let i = bone as usize * 2;
    let [x, y, z, w] = pose[i].map(f64::from);
    let [dx, dy, dz, s] = pose[i + 1].map(f64::from);
    Quat { x, y, z, w }.rot(v) * s + v3(dx, dy, dz)
}

impl Figure {
    pub fn new(body: Genome, origin: Origin) -> Self {
        let frame = Frame::new(&body.form(origin.role(), origin.legs()), origin.role());
        let mesh = frame.mesh(2);
        let mut edges = Vec::with_capacity(mesh.index.len());
        for tri in mesh.index.chunks_exact(3) {
            for i in 0..3 {
                let (a, b) = (tri[i], tri[(i + 1) % 3]);
                if a != b {
                    edges.push((a.min(b), a.max(b)))
                }
            }
        }
        edges.sort_unstable();
        edges.dedup();
        Self {
            body,
            frame,
            mesh,
            edges,
            pose: vec![],
            projected: vec![],
            middle: [0.; 2],
            span: [0.; 3],
        }
    }

    pub fn verts(&self) -> usize {
        self.mesh.verts.len()
    }

    pub fn pose(&mut self, t: f64, g: f64, yaw: f32) {
        let speed = 0.54 * (9.81 * g * self.frame.form.leg).sqrt();
        let phase = t * speed / gait(&self.frame.form, speed, g).stride.max(0.001);
        self.pose.clear();
        self.frame.pose(
            &Act {
                speed,
                time: t,
                phase,
                gaze: [0.2 * (0.73 * t).sin(), 0.08 * (t * 1.3).sin()],
                ..Act::default()
            },
            g,
            &mut self.pose,
        );
        let (sin, cos) = yaw.sin_cos();
        self.projected.clear();
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for v in &self.mesh.verts {
            let [a, b, k, _] = v.mark;
            let src = v.at();
            let x = trans(&self.pose, a, src);
            let p = if a == b || k == 0 {
                x
            } else {
                x + (trans(&self.pose, b, src) - x) * (k as f64 / 127.)
            };
            let depth = cos * p.z as f32 + sin * p.x as f32;
            let pos = [
                cos * p.x as f32 - sin * p.z as f32,
                -p.y as f32 * 0.989 + depth * 0.148,
                depth,
            ];
            self.projected.push(pos);
            for j in 0..3 {
                lo[j] = lo[j].min(pos[j]);
                hi[j] = hi[j].max(pos[j]);
            }
        }
        self.middle = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
        self.span = std::array::from_fn(|i| (hi[i] - lo[i]).max(0.0001));
    }

    pub fn scale(&self, w: f32, h: f32) -> f32 {
        (w / self.span[0]).min(h / self.span[1])
    }

    pub fn draw(&self, p: &mut Pen, x: f32, y: f32, k: f32, color: [f32; 3]) {
        let project = |i: usize| {
            let [a, b, d] = self.projected[i];
            (
                x + (a - self.middle[0]) * k,
                y + (b - self.middle[1]) * k,
                (0.5 + d / self.span[2]).clamp(0., 1.),
            )
        };
        let u = p.u;
        let radius = 0.55 * k * self.span[0].max(self.span[1]);
        p.ui.glow(x, y, radius * 1.8, of(color, 0.095));
        for &(a, b) in &self.edges {
            let (ax, ay, az) = project(a as usize);
            let (bx, by, bz) = project(b as usize);
            let light = (az + bz) * 0.5;
            p.ui.line(
                ax,
                ay,
                bx,
                by,
                u * (0.45 + light * 0.6),
                of(color, 0.066 + 0.35 * light),
            );
        }
        for (i, v) in self.mesh.verts.iter().enumerate() {
            let (a, b, d) = project(i);
            let eye = v.mark[3] == part::EYE;
            p.ui.disc(
                a,
                b,
                u * if eye { 1.1 } else { 0.54 + 0.48 * d },
                of(
                    mix(color, IVORY, if eye { 0.98 } else { 0.35 * d }),
                    0.26 + 0.64 * d,
                ),
            );
        }
    }
}
