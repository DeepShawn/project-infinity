//! Streamed terrain and instanced settlements. Tile positions remain
//! relative to the camera until the last projection. All terrain heights,
//! plants, house meshes, pedestrians and bones come from the live world.
use super::{
    Buffer, Map, Paper, mix,
    raster::{Projection, f3, rgba},
};
use crate::{
    land::{LandView, quarters},
    wild::{ROW, Set, WildView},
};
use inf_core::{
    Quat, V3,
    mesh::{Mesh, Point, Prop, from_f16},
    v3,
};
use inf_universe::planet::{GRID, VERTS, Vert};
use std::collections::HashMap;

impl Paper {
    pub(super) fn surface(&mut self, v: &LandView) {
        if v.fade <= 0. {
            return;
        }
        self.backdrop(v.cam, v.sky_turn, v.sky);
        let height = v.cam.eye.len() - v.radius;
        // The GPU's log-depth coefficient uses *sea level*. It is not
        // the front clip. High on a plateau it can be tens of metres
        // even when the ground sits just below the camera.
        let near = 0.05;
        let size = (self.scene.width as u32, self.scene.height as u32);
        let p = Projection::new(&self.scene, v.cam, near);
        let up = v.cam.eye.norm();
        let air = (v.air[1] * 4. + v.air[2]).min(1.)
            * (1. - height.max(0.) / (v.scale * 12.).max(1.)).max(0.) as f32;
        let sun = (v.sun.dot(up) as f32 * 2.8 + 0.36).clamp(0.04, 1.) * v.bright;
        let (edge, moon, night) = v.solar.map_or((0.0052, V3::ZERO, 0.), |s| s.chords());
        let aa = (1.2 * v.cam.tan[0] / size.0.max(1) as f64).max(1e-8);
        let fill = |d: f64| {
            let q = (0.5 - 0.5 * d / aa).clamp(0., 1.);
            (q * q * (3. - 2. * q)) as f32
        };
        let heat = if v.filtered { 0.012 } else { 1. };
        if air > 0. || v.solar.is_some() {
            for y in 0..self.scene.height {
                for x in 0..self.scene.width {
                    let ray = p.ray(x as f32 + 0.5, y as f32 + 0.5).norm();
                    let horizon = (1. - ray.dot(up).abs() as f32).powi(4);
                    let horizon_dot = ray.dot(up);
                    let star = if v.solar.is_some() && horizon_dot >= 0. {
                        fill((ray - v.sun).len() - edge)
                    } else {
                        0.
                    };
                    let shadow = if night > 0. && horizon_dot >= 0. {
                        fill((ray - moon).len() - night)
                    } else {
                        0.
                    };
                    let disk = (ray.dot(v.sun) as f32).max(0.).powi(128);
                    let c = std::array::from_fn(|i| {
                        heat * sun
                            * ((0.12 + v.air[i].sqrt() * 0.56) * (1. + horizon * 0.5)
                                + disk * v.sun_color[i])
                    });
                    let pixel = &mut self.scene.ink[y * self.scene.width + x];
                    let air_mix = if v.filtered {
                        1.
                    } else {
                        air * (0.48 + 0.46 * sun)
                    };
                    Buffer::blend(pixel, rgba(c, 239., v.fade * air_mix));
                    if shadow > 0. {
                        Buffer::blend(pixel, rgba(c, 239., v.fade * shadow))
                    }
                    if star > shadow {
                        Buffer::blend(pixel, rgba(v.sun_color, 285., v.fade * (star - shadow)))
                    }
                }
            }
        }
        let tiles = self.land.visible_local(v, size, near);
        let mut cells = Vec::with_capacity(VERTS);
        let mut grass = Vec::new();
        for (id, mask) in tiles {
            let Some((center, points, turf)) = self.land.local(v.planet, id) else {
                continue;
            };
            if points.len() < VERTS {
                continue;
            }
            if mask != 0 {
                let span = id.span() * v.radius;
                let gap = (center - v.cam.eye).len().max(0.1);
                let extent = p.scale[1] as f64 * span / gap;
                let stride = if extent < 16. {
                    8
                } else if extent < 54. {
                    4
                } else if extent < 128. {
                    2
                } else {
                    1
                };
                let surface = Tile {
                    center,
                    v,
                    p,
                    air,
                    life: &self.life,
                };
                cells.clear();
                cells.resize(VERTS, Cell::default());
                for y in (0..=GRID).step_by(stride) {
                    for x in (0..=GRID).step_by(stride) {
                        if mask != quarters::FULL && mask & quarters::touching(x, y) == 0 {
                            continue;
                        }
                        let i = y * (GRID + 1) + x;
                        cells[i] = surface.cell(points[i])
                    }
                }
                for i in (GRID + 1) * (GRID + 1)..VERTS {
                    cells[i] = surface.cell(points[i])
                }
                let mut quad = |a: usize, b: usize, c: usize, d: usize| {
                    for tri in [[a, b, c], [c, b, d]] {
                        let [i, j, k] = tri;
                        let color = std::array::from_fn(|m| {
                            (cells[i].color[m] + cells[j].color[m] + cells[k].color[m]) / 3.
                        });
                        self.scene
                            .fill(p, tri.map(|i| cells[i].view), rgba(color, 1., v.fade))
                    }
                };
                for y in (0..GRID).step_by(stride) {
                    for x in (0..GRID).step_by(stride) {
                        if mask & quarters::bit(x, y) == 0 {
                            continue;
                        }
                        let a = y * (GRID + 1) + x;
                        let b = a + stride * (GRID + 1);
                        quad(a, a + stride, b, b + stride)
                    }
                }
                for side in 0..4 {
                    let rim = |k| match side {
                        0 => k,
                        1 => (GRID + 1) * GRID + k,
                        2 => k * (GRID + 1),
                        _ => k * (GRID + 1) + GRID,
                    };
                    for i in (0..GRID).step_by(stride) {
                        if mask & quarters::edge_bit(side, i) == 0 {
                            continue;
                        }
                        let s = (GRID + 1) * (GRID + 1 + side) + i;
                        quad(rim(i), rim(i + stride), s, s + stride)
                    }
                }
            }
            if let Some(w) = v.wild
                && w.lush > 0.
                && w.turf.contains(&id)
            {
                for a in turf.iter().take((turf.len() as f32 * w.lush) as usize) {
                    let eye = center - v.cam.eye + f3(a.pos);
                    if eye.len2() < (w.far as f64).powi(2) {
                        grass.push((eye, a))
                    }
                }
            }
        }
        if let Some(w) = v.wild.filter(|_| v.fade >= 0.8) {
            let mut world = Forest {
                p,
                w,
                meshes: &self.meshes,
                sun: v.sun * f64::from(v.bright),
                budget: 64_000,
                dst: &mut self.scene,
                verts: Vec::new(),
            };
            if let Some(herd) = w.herd {
                world.items(herd.sets, herd.items, herd.bones)
            }
            world.items(w.sets, w.items, &[]);
            for (eye, item) in grass {
                if world.budget == 0 {
                    break;
                }
                let id = w.blade[usize::from(eye.len() > w.far as f64 * 0.45)];
                world.one(id, eye, item, &[]);
            }
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Cell {
    view: V3,
    color: [f32; 3],
}
struct Tile<'a> {
    center: V3,
    v: &'a LandView<'a>,
    p: Projection,
    air: f32,
    life: &'a Map,
}
impl Tile<'_> {
    fn cell(&self, pt: Vert) -> Cell {
        let v = self.v;
        let mut pos = f3(pt.pos);
        let radial = (self.center + pos).norm();
        let mut depth = pt.deep as f64;
        if pt.nrm[3] > 63 {
            depth += v.tide.height(radial);
            pos += radial * (depth.max(0.) - (pt.deep as f64).max(0.));
        }
        let n = v3(pt.nrm[0] as f64, pt.nrm[1] as f64, pt.nrm[2] as f64) / 127.;
        let light = (v.sun.dot(n) as f32).max(0.) * v.bright.min(1.3);
        let mut c = [pt.col[0], pt.col[1], pt.col[2]].map(|k| k as f32);
        if depth > 0. && v.sea != 0 {
            let sea = if v.sea == 2 {
                [246., 91., 22.]
            } else {
                [11., 62., 99.]
            };
            let wet = (depth as f32 * 0.4).min(1.);
            for i in 0..3 {
                c[i] = mix(c[i], sea[i], wet)
            }
        } else if v.living {
            let [plant, lamp, crop, nation] = self.life.life(radial);
            c[1] += plant as f32 * 0.15;
            c[0] += crop as f32 * 0.18 + lamp as f32 * (1. - light.min(1.)) * 0.6;
            c[2] += nation as f32 * v.realm * 0.35
        }
        let point = (self.center - v.cam.eye) + pos;
        let haze = (point.len() / (v.scale * 3.).max(250.)) as f32;
        let color = std::array::from_fn(|i| {
            let diffuse = if v.sea == 2 && depth > 0. {
                1.
            } else {
                0.24 + (light * v.sun_color[i]).max(0.).sqrt() * 0.82
            };
            mix(
                c[i] * diffuse,
                86. + 98. * v.air[i],
                haze.min(0.85) * self.air,
            )
        });
        Cell {
            view: self.p.relative(point),
            color,
        }
    }
}

struct Forest<'a> {
    p: Projection,
    w: WildView<'a>,
    meshes: &'a HashMap<u64, (Mesh, f64)>,
    sun: V3,
    budget: usize,
    dst: &'a mut Buffer,
    verts: Vec<Cell>,
}
fn skin(pt: &Point, row: &[[f32; 4]]) -> V3 {
    let base = pt.at();
    if row.len() < ROW {
        return base;
    }
    let get = |i: i8| {
        let start = 4 + i.max(0) as usize * 2;
        let Some(&[x, y, z, w]) = row.get(start) else {
            return base;
        };
        let Some(&[a, b, c, k]) = row.get(start + 1) else {
            return base;
        };
        let q = Quat {
            x: x as f64,
            y: y as f64,
            z: z as f64,
            w: w as f64,
        };
        q.rot(base) * k as f64 + f3([a, b, c])
    };
    let b = get(pt.mark[0]);
    b + (get(pt.mark[1]) - b) * (pt.mark[2] as f64 / 127.)
}
impl Forest<'_> {
    fn items(&mut self, sets: &[Set], items: &[Prop], bones: &[[f32; 4]]) {
        let mut order = Vec::with_capacity(items.len());
        for batch in sets {
            for a in items
                .iter()
                .skip(batch.from as usize)
                .take(batch.many as usize)
            {
                let d = f3(a.pos).len2();
                order.push((d, batch.mesh, a))
            }
        }
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, id, a) in order {
            if self.budget == 0 {
                break;
            }
            let row = if bones.is_empty() {
                &[][..]
            } else {
                let i = from_f16(a.size[3]).round() as usize;
                bones.chunks_exact(ROW).nth(i).unwrap_or_default()
            };
            self.one(id, f3(a.pos), a, row)
        }
    }
    fn one(&mut self, id: u64, pos: V3, a: &Prop, row: &[[f32; 4]]) {
        let Some((m, radius)) = self.meshes.get(&id) else {
            return;
        };
        if m.index.is_empty() || a.tint[3] < 18 {
            return;
        }
        let [sx, sy, sz, lamp] = a.size.map(from_f16);
        let [x, y, z, w] = a.turn.map(|k| k as f64 / 32767.);
        let q = Quat { x, y, z, w }.norm();
        let center = self.p.relative(pos);
        let scale = sx.abs().max(sy.abs()).max(sz.abs());
        let reach = scale * radius;
        if center.z + reach < self.p.near {
            return;
        }
        if (center.x.abs() - reach) > (center.z + reach) * self.p.cam.tan[0]
            || (center.y.abs() - reach) > (center.z + reach) * self.p.cam.tan[1]
        {
            return;
        }
        if let Some((at, r)) = self.w.open
            && (pos - at).len() < r
            && row.is_empty()
        {
            return;
        }
        let alpha = (a.tint[3] as f32 / 255.).min(1.);
        let light = if row.is_empty() {
            lamp.min(1.) as f32
        } else {
            0.
        };
        let breeze = self.w.wind
            * (self.w.storm as f64 * (2. * self.p.cam.time as f64 + pos.x * 0.2).sin() * sy);
        self.verts.clear();
        for pt in &m.verts {
            let vertex = skin(pt, row);
            let local = v3(vertex.x * sx, vertex.y * sy, vertex.z * sz);
            let offset = if row.is_empty() {
                breeze * from_f16(pt.pos[3])
            } else {
                V3::ZERO
            };
            let view = self.p.relative(pos + q.rot(local) + offset);
            let normal = q.rot(pt.normal());
            // Vertex paint and instance tint are encoded at half gain.
            // Account for sky fill even on the backs of thin blades.
            let incidence = normal.dot(self.sun) as f32;
            let shade = 0.84 + 0.94 * incidence.max(0.).sqrt();
            let color = std::array::from_fn(|i| {
                let base = pt.col[i] as f32 * a.tint[i] as f32 / 255.;
                base * shade + [4., 6., 10.][i] + light * [57., 37., 15.][i]
            });
            self.verts.push(Cell { view, color })
        }
        for t in m.index.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| self.verts[t[i] as usize]);
            let color = std::array::from_fn(|i| (a.color[i] + b.color[i] + c.color[i]) / 3.);
            self.dst
                .fill(self.p, [a.view, b.view, c.view], rgba(color, 1., alpha))
        }
        self.budget = self.budget.saturating_sub(m.tris());
    }
}
