//! What stands on the ground: plants, stones, houses. Many instances of few meshes, lit like the
//! land they stand on, and the shadows they cast.

use crate::gpu::*;
use inf_core::{V3, mesh::{Mesh, Point, Prop}};
use inf_universe::planet::TileId;
use std::{cell::Cell, collections::HashMap};
use wgpu::*;

/// So many of the items, beginning with one of them, look like this mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set { pub mesh: u64, pub from: u32, pub many: u32 }
/// A shadow map and what casts shadows into it.
#[derive(Clone, Copy, Debug)]
pub struct Cast<'a> { /** Changes whenever anything else here does: the map is drawn only then. */ pub rev: u64, /** Its middle in metres from the planet's centre; items are placed relative to it. */ pub at: V3, /** Towards the sun. */ pub sun: V3, pub range: f64, pub items: &'a [Prop], pub sets: &'a [Set] }
/// A town plan in its local tangent plane. All distances are in metres.
#[derive(Clone, Copy, Debug)]
pub struct Streets {
    pub centre: V3, pub x: V3, pub z: V3, pub radius: f64,
    pub first: f64, pub pitch: f64, pub age: usize,
}
#[derive(Clone, Copy, Debug)]
pub struct WildView<'a> {
    /// Placed relative to the eye.
    pub items: &'a [Prop], pub sets: &'a [Set],
    pub casts: [Option<Cast<'a>>; CASTS], /** Side of a shadow map; 0 for none. */ pub side: u32,
    /// Tiles whose grass is drawn, the mesh of one bunch, and how far it is seen.
    pub turf: &'a [TileId], /** Near and far. */ pub blade: [u64; 2], pub far: f32, /** Share of the bunches that is drawn. */ pub lush: f32,
    /** Direction and strength. */ pub wind: V3, pub storm: f32,
    /// What moves about.
    pub herd: Option<Herd<'a>>,
    /// Whatever grows between the eye and this ball, relative to the eye, makes room for the view.
    pub open: Option<(V3, f64)>,
    pub streets: Option<Streets>,
}
/// Animals: every one has a row of bones, and `size[3]` of its item says which.
#[derive(Clone, Copy, Debug)]
pub struct Herd<'a> { pub items: &'a [Prop], pub sets: &'a [Set], /** Rows of [`ROW`] vectors: four for the hide, then two for each bone. */ pub bones: &'a [[f32; 4]], /** What casts shadows. This map is drawn for every picture. */ pub cast: Option<Cast<'a>> }
/// Length of a row of bones.
pub const ROW: usize = 76;
/// Shadow maps of what stands still. One more is for what moves.
pub const CASTS: usize = 2;
const LAYERS: usize = CASTS + 1;
static POINT: [VertexAttribute; 4] = vertex_attr_array![0 => Float16x4, 1 => Snorm8x4, 2 => Unorm8x4, 7 => Snorm8x4];
static PROP: [VertexAttribute; 4] = vertex_attr_array![3 => Float32x3, 4 => Unorm8x4, 5 => Snorm16x4, 6 => Float16x4];

struct Body { verts: Buffer, index: Buffer, n: u32 }
struct Pipes { main: RenderPipeline, shadow: RenderPipeline, beast: RenderPipeline, prowl: RenderPipeline, samples: u32 }
struct Maps { side: u32, layers: Vec<(TextureView, u64)>, all: TextureView }
#[derive(Default)]
pub struct Wild { module: Option<ShaderModule>, pipes: Option<Pipes>, bodies: HashMap<u64, Body>, turf: HashMap<(u64, TileId), (Buffer, u32)>, maps: Option<Maps>, bones: Option<(Texture, u32)>, /** Triangles of the last picture. */ pub drawn: Cell<u32> }
struct Job { layer: usize, off: u32, items: u32, sets: Vec<Set>, /** Drawn once and kept, or drawn for this picture. */ moving: bool }
#[derive(Default)]
pub struct Ready { off: u32, items: u32, sets: Vec<Set>, jobs: Vec<Job>, turf: Vec<((u64, TileId), u32, u32, usize)>, blade: [u64; 2], herd: (u32, Vec<Set>) }

/// From places relative to `origin` to a shadow map.
pub fn matrix(at: V3, sun: V3, range: f64, origin: V3) -> [[f32; 4]; 4] {
    let (r, deep) = (sun.any_perp(), range + 160.0);
    let u = sun.cross(r);
    let o = origin - at;
    let c = |a: [f64; 3], w: f64| [a[0] as f32, a[1] as f32, a[2] as f32, w as f32];
    let k = |i: usize| c([r.arr()[i] / range, u.arr()[i] / range, -0.5 * sun.arr()[i] / deep], 0.0);
    [k(0), k(1), k(2), c([o.dot(r) / range, o.dot(u) / range, 0.5 - 0.5 * o.dot(sun) / deep], 1.0)]
}

impl Wild {
    pub fn has(&self, mesh: u64) -> bool { self.bodies.contains_key(&mesh) }
    pub fn add(&mut self, g: &Gpu, key: u64, m: &Mesh) {
        if m.index.is_empty() { return }
        self.bodies.insert(key, Body { verts: g.buffer("thing", bytemuck::cast_slice::<Point, u8>(&m.verts), BufferUsages::VERTEX), index: g.buffer("thing index", bytemuck::cast_slice(&m.index), BufferUsages::INDEX), n: m.index.len() as u32 });
    }
    pub fn keep(&mut self, f: impl Fn(u64) -> bool) { self.bodies.retain(|k, _| f(*k)) }
    pub fn sow(&mut self, g: &Gpu, planet: u64, id: TileId, v: &[Prop]) {
        if !v.is_empty() { self.turf.insert((planet, id), (g.buffer("grass", bytemuck::cast_slice(v), BufferUsages::VERTEX), v.len() as u32)); }
    }
    /// Grass lives as long as the ground it grows on.
    pub fn mow(&mut self, stays: impl Fn(&(u64, TileId)) -> bool) { self.turf.retain(|k, _| stays(k)) }
    /// Forgets the meshes of another world.
    pub fn clear(&mut self) { self.bodies.clear() }
    fn pipes(&mut self, g: &Gpu, s: &Shared, samples: u32) {
        if self.pipes.as_ref().is_some_and(|p| p.samples == samples) { return }
        let m = self.module.get_or_insert_with(|| g.modules("wild", &[include_str!("../../../shaders/air.wgsl"), include_str!("../../../shaders/ground.wgsl"), include_str!("../../../shaders/wild.wgsl")]));
        let b = [vertex(&POINT, size_of::<Point>(), false), vertex(&PROP, size_of::<Prop>(), true)];
        self.pipes = Some(Pipes {
            main: Pipe { buffers: &b, format: Some(g.caps.hdr), samples, cover: true, depth: Some((true, CompareFunction::Less)), ..Pipe::new("wild", m, "vs", "fs") }.build(g, s),
            shadow: Pipe { buffers: &b, depth: Some((true, CompareFunction::Less)), ..Pipe::new("wild shadow", m, "vs_shadow", "fs_shadow") }.build(g, s),
            beast: Pipe { buffers: &b, format: Some(g.caps.hdr), samples, cover: true, depth: Some((true, CompareFunction::Less)), ..Pipe::new("beasts", m, "vs_beast", "fs_beast") }.build(g, s),
            prowl: Pipe { buffers: &b, depth: Some((true, CompareFunction::Less)), ..Pipe::new("beast shadow", m, "vs_beast_shadow", "fs_beast_shadow") }.build(g, s),
            samples,
        });
    }
    /// Makes room for shadow maps, and has them bound.
    fn maps(&mut self, g: &Gpu, s: &mut Shared, side: u32) {
        if side == 0 { return }
        let fresh = self.maps.as_ref().is_none_or(|m| m.side != side);
        if fresh {
            let t = g.texture_as("land shadows", (side, side, LAYERS as u32), TextureDimension::D2, TextureFormat::Depth32Float, TextureUsages::RENDER_ATTACHMENT, Some(TextureViewDimension::D2Array));
            let layers = (0..LAYERS as u32).map(|i| (t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2), base_array_layer: i, array_layer_count: Some(1), ..Default::default() }), 0)).collect();
            self.maps = Some(Maps { side, layers, all: t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() }) });
        }
        if fresh || s.caster != 2 { s.views.shadow = self.maps.as_ref().unwrap().all.clone(); s.caster = 2; s.rebind(g) }
    }
    /// `uniform` hands out the numbers for a pass whose items have their origin at a place.
    pub fn prepare(&mut self, g: &Gpu, s: &mut Shared, planet: u64, v: &WildView, samples: u32, main: u32, near: &dyn Fn(&TileId) -> bool, uniform: &mut dyn FnMut(&mut Shared, Place) -> u32) -> Ready {
        self.pipes(g, s, samples);
        self.maps(g, s, v.side);
        let mut r = Ready { off: main, blade: v.blade, sets: v.sets.iter().filter(|q| q.many > 0 && self.has(q.mesh)).copied().collect(), ..Ready::default() };
        if !v.items.is_empty() { r.items = s.stream.push(v.items) }
        if let Some(m) = &mut self.maps && v.side > 0 {
            for (i, c) in v.casts.iter().enumerate().filter_map(|(i, c)| c.as_ref().map(|c| (i, c))) {
                if m.layers[i].1 == c.rev && c.rev != 0 { continue }
                m.layers[i].1 = c.rev;
                let sets = c.sets.iter().filter(|q| q.many > 0 && self.bodies.contains_key(&q.mesh)).copied().collect();
                let off = uniform(s, Place::Cast(i));
                r.jobs.push(Job { layer: i, off, items: if c.items.is_empty() { 0 } else { s.stream.push(c.items) }, sets, moving: false });
            }
        }
        if let Some(h) = v.herd.as_ref().filter(|h| h.bones.len() >= ROW) {
            self.pose(g, s, h.bones);
            let known = |v: &[Set]| -> Vec<Set> { v.iter().filter(|q| q.many > 0 && self.has(q.mesh)).copied().collect() };
            if !h.items.is_empty() { r.herd = (s.stream.push(h.items), known(h.sets)) }
            if let Some(c) = h.cast.filter(|_| v.side > 0) { let off = uniform(s, Place::Cast(CASTS)); r.jobs.push(Job { layer: CASTS, off, items: if c.items.is_empty() { 0 } else { s.stream.push(c.items) }, sets: known(c.sets), moving: true }) }
        }
        for (id, near) in v.turf.iter().map(|t| (t, near(t))) {
            let Some(t) = self.turf.get(&(planet, *id)) else { continue };
            let n = (t.1 as f32 * v.lush) as u32;
            if n > 0 { let off = uniform(s, Place::Tile(*id)); r.turf.push(((planet, *id), off, n, !near as usize)) }
        }
        r
    }
    /// Hands the bones of this picture to the graphics chip.
    fn pose(&mut self, g: &Gpu, s: &mut Shared, bones: &[[f32; 4]]) {
        let n = ((bones.len() / ROW) as u32).min(1024);
        if self.bones.as_ref().is_none_or(|b| b.1 < n) {
            let high = n.next_power_of_two().max(32);
            let t = g.texture("bones", (ROW as u32, high, 1), TextureDimension::D2, TextureFormat::Rgba32Float, TextureUsages::COPY_DST);
            s.set_bones(g, &t.create_view(&Default::default()));
            self.bones = Some((t, high));
        }
        g.upload(&self.bones.as_ref().unwrap().0, (0, 0, 0), (ROW as u32, n, 1), 16, bytemuck::cast_slice(&bones[..n as usize * ROW]));
    }
    fn sets(&self, s: &Shared, p: &mut RenderPass, items: u32, sets: &[Set]) {
        for q in sets {
            let Some(b) = self.bodies.get(&q.mesh) else { continue };
            p.set_vertex_buffer(0, b.verts.slice(..));
            p.set_vertex_buffer(1, s.stream.at(items + q.from * size_of::<Prop>() as u32));
            p.set_index_buffer(b.index.slice(..), IndexFormat::Uint16);
            p.draw_indexed(0..b.n, 0, 0..q.many);
            self.drawn.set(self.drawn.get() + b.n / 3 * q.many);
        }
    }
    /// Renders the shadow maps that are out of date. Runs before the picture.
    pub fn shadows(&self, s: &Shared, e: &mut CommandEncoder, r: &Ready) {
        let (Some(m), Some(pp)) = (&self.maps, &self.pipes) else { return };
        for j in &r.jobs {
            let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("land shadow"), color_attachments: &[], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &m.layers[j.layer].0, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }), stencil_ops: None }), ..Default::default() });
            p.set_pipeline(if j.moving { &pp.prowl } else { &pp.shadow });
            p.set_bind_group(0, &s.plain, &[j.off]);
            self.sets(s, &mut p, j.items, &j.sets);
        }
        self.drawn.set(0);
    }
    pub fn draw(&self, s: &Shared, p: &mut RenderPass, r: &Ready) {
        let Some(pp) = &self.pipes else { return };
        p.set_pipeline(&pp.main);
        p.set_bind_group(0, &s.main, &[r.off]);
        self.sets(s, p, r.items, &r.sets);
        if !r.herd.1.is_empty() { p.set_pipeline(&pp.beast); self.sets(s, p, r.herd.0, &r.herd.1); p.set_pipeline(&pp.main) }
        for (i, key) in r.blade.iter().enumerate() {
            let Some(b) = self.bodies.get(key) else { return };
            p.set_vertex_buffer(0, b.verts.slice(..));
            p.set_index_buffer(b.index.slice(..), IndexFormat::Uint16);
            for (k, off, n, _) in r.turf.iter().filter(|t| t.3 == i) {
                p.set_bind_group(0, &s.main, &[*off]);
                p.set_vertex_buffer(1, self.turf[k].0.slice(..));
                p.draw_indexed(0..b.n, 0, 0..*n);
                self.drawn.set(self.drawn.get() + b.n / 3 * n);
            }
        }
    }
}
/// What the items of a pass are placed relative to.
#[derive(Clone, Copy, Debug)]
pub enum Place { Eye, Tile(TileId), Cast(usize) }

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::v3;
    #[test] fn what_is_nearer_to_the_sun_is_nearer_in_the_map() {
        let sun = v3(0.4, 0.8, -0.3).norm();
        let at = v3(6.0e6, 1.0e6, -2.0e6);
        let m = matrix(at, sun, 90.0, at + v3(3.0, 1.0, 2.0));
        let f = |q: V3| { let q = q - v3(3.0, 1.0, 2.0); let q = [q.x as f32, q.y as f32, q.z as f32, 1.0]; let mut o = [0.0f32; 4]; for c in 0..4 { for r in 0..4 { o[r] += m[c][r] * q[c] } } o };
        let o = f(V3::ZERO);
        assert!(o[0].abs() < 1e-5 && o[1].abs() < 1e-5 && (o[2] - 0.5).abs() < 1e-5 && o[3] == 1.0);
        let n = f(sun * 40.0);
        assert!(n[2] < o[2] && n[0].abs() < 1e-5, "along the sun nothing moves sideways");
        assert!(f(sun.any_perp() * 90.0)[0] > 0.999);
        // Things at the rim stay between the two ends of the map's depth.
        assert!((0.0..1.0).contains(&f(sun * 240.0)[2]) && (0.0..1.0).contains(&f(sun * -240.0)[2]));
    }
}
