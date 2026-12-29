//! Software section renderer. Use the very same section builder, linked
//! images and similarity transforms as Chamber. A masked depth buffer
//! takes the place of each level of the stencil attachment.
use super::*;
use crate::{
    Quality,
    deep::Camera,
    soft::{
        Buffer as Sheet, mix,
        raster::{Plane, Projection, f3, rgba},
    },
};
mod faces;

#[derive(Default)]
pub(crate) struct Slices {
    rev: Option<u64>,
    fixed: HashMap<Key, Vec<Vtx>>,
    moving: Vec<Vtx>,
    shapes: HashMap<Kind, Polytope>,
    section: Section,
    screens: Vec<Vec<f32>>,
    last: Sheet,
    views: usize,
    triangles: u32,
}
#[derive(Clone, Copy)]
struct Viewpoint {
    eye: Eye,
    level: u32,
    scale: f64,
    clip: Option<(V4, V4)>,
}
impl Viewpoint {
    fn project(&self, s: &Sheet, time: f32, h: &Hyperplane) -> Projection {
        let eye = self.eye;
        let c = Camera {
            eye: h.project(eye.pos),
            axes: [0, 1, 2].map(|i| h.dir(eye.axes.c[i])),
            tan: eye.tan,
            time,
        };
        let mut p = Projection::new(s, c, eye.near / self.scale);
        if let Some((n, at)) = self.clip {
            p.cut = Some(Plane {
                normal: p.relative(h.dir(n)),
                bias: n.dot(eye.pos - at) + 0.004 / self.scale,
            })
        }
        p
    }

    fn through(&self, door: &GateItem, r: &Room) -> Option<Self> {
        let (t, space) = door.map?;
        let gate = r.gates.get(door.gate.link? as usize)?.gate;
        if gate.space != space || t.s <= 0. {
            return None;
        }
        Some(Self {
            eye: Eye {
                space,
                pos: t.point(self.eye.pos),
                axes: t.r.mul_m(&self.eye.axes),
                ..self.eye
            },
            scale: self.scale / t.s,
            level: self.level + 1,
            clip: Some((gate.out(), gate.pos)),
        })
    }
}

impl Slices {
    pub(crate) fn mirror(&mut self, scene: Option<&Sheet>) {
        if let Some(s) = scene {
            self.last.width = s.width;
            self.last.height = s.height;
            self.last.ink.clone_from(&s.ink)
        } else if self.last.width != 0 {
            self.last = Sheet::default()
        }
    }
    pub(crate) fn paint(
        &mut self,
        dst: &mut Sheet,
        r: &Room,
        q: Quality,
        over: bool,
    ) -> (usize, u32) {
        if self.rev != Some(r.rev) {
            self.fixed.clear();
            self.rev = Some(r.rev)
        }
        self.views = 0;
        self.triangles = 0;
        let (moving, cells, figures) = Chamber::images(r);
        let r = Room {
            moving: &moving,
            cells: &cells,
            figures: &figures,
            ..*r
        };
        let view = Viewpoint {
            eye: r.eye,
            level: 0,
            scale: 1.,
            clip: None,
        };
        self.paint_space(dst, &r, view, q, over);
        (self.views, self.triangles)
    }

    fn paint_space(&mut self, dst: &mut Sheet, r: &Room, view: Viewpoint, q: Quality, over: bool) {
        let eye = view.eye;
        let space = eye.space;
        let Some(mood) = r.moods.get(space as usize) else {
            return;
        };
        let Some(up) = r.up.get(space as usize) else {
            return;
        };
        self.views += 1;
        let ana = eye.axes.c[3];
        let off = ana.dot(eye.pos);
        let h = Hyperplane {
            origin: ana * off,
            frame: basis(ana),
        };
        let p = view.project(dst, r.time, &h);
        let up = h.dir(*up).norm();
        sky(dst, p, up, h.dir(mood.sun).norm(), mood, over);
        let k = key(space, ana, off, r.hint > 0.);
        let reach = if r.hint > 0. { 1.6 } else { 0. };
        if self.fixed.len() >= 10 && !self.fixed.contains_key(&k) {
            self.fixed.clear()
        }
        let fixed = self.fixed.entry(k).or_insert_with(|| {
            let mut out = Vec::new();
            for b in r.fixed.iter().filter(|b| b.space == space) {
                put_box(&mut out, &mut self.section, &h, b, reach)
            }
            out
        });
        let moving = &mut self.moving;
        moving.clear();
        for b in r.moving.iter().filter(|b| b.space == space) {
            put_box(moving, &mut self.section, &h, b, reach)
        }
        for c in r.cells.iter().filter(|c| c.space == space) {
            let shape = self
                .shapes
                .entry(c.kind)
                .or_insert_with(|| Polytope::new(c.kind));
            put_cell(moving, &mut self.section, &h, shape, c);
        }
        self.triangles += (fixed.len() + moving.len()) as u32 / 3;
        faces::solids(dst, p, r, view, &h, [fixed, moving], &self.last);
        visitors(dst, p, r, view, &h);
        // Only visible fragments may look through a gate. A nearer box,
        // an occluding portal or a parent mask all stop the traversal.
        let mut doors: Vec<_> = r
            .gates
            .iter()
            .filter(|it| it.gate.space == space && it.gate.local(eye.pos).z > 0.)
            .collect();
        doors.sort_by(|a, b| {
            (a.gate.pos - eye.pos)
                .len2()
                .total_cmp(&(b.gate.pos - eye.pos).len2())
        });
        for it in doors {
            let g = it.gate;
            let deep = 0.09 / view.scale;
            self.section.clear();
            let half = V4 {
                x: g.half.x,
                y: g.half.y,
                z: 0.5 * deep,
                w: g.half.z,
            };
            if !self
                .section
                .add_box(&h, g.pos - g.out() * (0.5 * deep), half, &g.rot)
            {
                continue;
            }
            let Some(face) = self.section.faces.iter().find(|f| f.cell == 5) else {
                continue;
            };
            let front: Vec<_> = self.section.face(face).iter().map(|&v| p.view(v)).collect();
            let door = Projection {
                near: 0.00001 / view.scale,
                ..p
            };
            let mut mask = Vec::new();
            for pair in front[1..].windows(2) {
                let tri = [front[0], pair[0], pair[1]];
                door.triangle(tri, |t| {
                    dst.cover(t, |s, i, z| {
                        // Mark once even where two triangles share an edge.
                        mask.push(i);
                        s.depth[i] = z * (1. + 2e-5);
                    })
                })
            }
            if mask.is_empty() {
                continue;
            }
            let tint = it.tint;
            if self.views < q.views
                && view.level < q.depth
                && mask.len() > 5
                && let Some(child) = view.through(it, r)
            {
                // Behind the aperture a different unit of length applies.
                // Restore the parent's z at the gate after the child returns.
                let mut z = self.screens.pop().unwrap_or_default();
                z.resize(dst.depth.len(), f32::INFINITY);
                z.fill(f32::INFINITY);
                for &i in &mask {
                    z[i] = 0.
                }
                std::mem::swap(&mut z, &mut dst.depth);
                self.paint_space(dst, r, child, q, false);
                std::mem::swap(&mut z, &mut dst.depth);
                self.screens.push(z)
            } else {
                for &i in &mask {
                    let k = if it.map.is_some() { 38. } else { 10. };
                    dst.ink[i] = [
                        (8. + k * tint[0]) as u8,
                        (12. + k * tint[1]) as u8,
                        (24. + k * tint[2]) as u8,
                        255,
                    ]
                }
            }
            for i in 0..front.len() {
                let a = front[i];
                let b = front[(i + 1) % front.len()];
                let rgb = [tint[0], tint[1], tint[2]].map(f32::sqrt);
                dst.line(door, [a, b], 4.5, rgba(rgb, 190., 0.27));
                dst.line(
                    door,
                    [a, b],
                    1.55,
                    rgba(rgb, 280., if it.map.is_some() { 1. } else { 0.45 }),
                )
            }
        }
    }
}

fn sky(dst: &mut Sheet, p: Projection, up: V3, sun: V3, m: &Mood, over: bool) {
    let sky = m.zenith.map(f32::sqrt);
    let ground = m.ground.map(f32::sqrt);
    let horizon = m.horizon.map(f32::sqrt);
    for (i, pixel) in dst.ink.iter_mut().enumerate() {
        if dst.depth[i].is_infinite() {
            continue;
        }
        let d = p
            .ray((i % dst.width) as f32 + 0.5, (i / dst.width) as f32 + 0.5)
            .norm();
        let h = d.dot(up) as f32;
        let edge = if h > 0. { sky } else { ground };
        let glare = d.dot(sun).max(0.).powi(96) as f32;
        let c = std::array::from_fn(|j| {
            mix(horizon[j], edge[j], h.abs().sqrt()) + glare * m.sun_color[j]
        });
        Sheet::blend(pixel, rgba(c, 237., if over { 1. - m.painted } else { 1. }))
    }
}

fn visitors(dst: &mut Sheet, p: Projection, r: &Room, view: Viewpoint, h: &Hyperplane) {
    let space = view.eye.space;
    let near = |v: V4| (1. - h.depth(v).abs() as f32 / 0.35).max(0.);
    for b in r.beams.iter().filter(|v| v.space == space) {
        let k = near(b.a).min(near(b.b)) * b.color[3];
        let [a, b0] = [b.a, b.b].map(|v| p.view(h.project(v)));
        let width = (b.width * p.scale[1] * 2. / ((a.z + b0.z) as f32).max(0.05)).clamp(0.9, 5.);
        let c = [b.color[0], b.color[1], b.color[2]];
        dst.line(p, [a, b0], width + 2.8, rgba(c, 200., 0.27 * k));
        dst.line(p, [a, b0], width, rgba(c, 300., k))
    }
    for m in r.motes.iter().filter(|v| v.space == space) {
        if let Some(dot) = p.dot(p.view(h.project(m.pos))) {
            let size = (m.size * p.scale[1] * dot.inv).clamp(1., 15.);
            dst.glow(
                dot,
                size,
                [
                    255. * m.color[0],
                    255. * m.color[1],
                    255. * m.color[2],
                    m.color[3] * near(m.pos),
                ],
            )
        }
    }
    for q in r
        .figures
        .iter()
        .filter(|v| v.space == space && !(v.me && view.level == 0))
    {
        if h.depth(q.feet).abs() > 0.4 * q.size {
            continue;
        }
        let up = h.dir(q.up).norm() * q.size;
        let eye = h.project(q.feet);
        let side = up.cross(h.dir(q.facing)).norm() * q.size;
        let front = side.cross(up).norm() * q.size;
        let rgb = [q.color[0], q.color[1], q.color[2]];
        let alpha = 1. - q.echo * 0.4;
        let at =
            |k: f64, b: f64| eye + up * k + (side * b.cos() + front * b.sin()) * (0.32 - 0.093 * k);
        for i in 0..10 {
            let a = i as f64 * std::f64::consts::TAU / 10.;
            let b = a + std::f64::consts::TAU / 10.;
            let c = rgba(rgb, 172. + 44. * a.sin() as f32, alpha);
            for tri in [
                [at(0.07, a), at(0.07, b), at(1.36, a)],
                [at(1.36, a), at(1.36, b), at(0.07, b)],
            ] {
                dst.fill(p, tri.map(|v| p.view(v)), c)
            }
        }
        let head = eye + up * 1.54;
        if p.dot(p.view(head)).is_some() {
            dst.sphere(p, head, q.size * 0.186, |n, _| {
                rgba(rgb, 191. + 57. * n.y as f32, alpha)
            });
            let mask = [-0.10, 0.10].map(|d| p.view(head + front * 0.166 + side * d));
            dst.line(p, mask, 1.5, [255., 239., 191., alpha])
        }
    }
}
