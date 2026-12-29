//! Rooms seen through gates seen through gates.
//!
//! The eye lives in four dimensions and sees one three-dimensional slice. For every space in view
//! the boxes are cut by that slice on the CPU; the cut is cached until the slice moves. A gate
//! is drawn by marking its opening in the stencil buffer, clearing the depth there, and drawing
//! the far space with the eye carried through the gate's similarity. All of it happens in a
//! single render pass, so tile-based phone GPUs never have to spill and reload the picture.

pub(crate) mod paper;
use crate::gpu::*;
use bytemuck::{Pod, Zeroable};
use inf_core::{M4, Mat4f, Sim4, StateHasher, V3, V4, gpu as gm, v3};
use inf_dimension::{polytope::{Kind, Polytope}, slice::{Hyperplane, Section}};
use inf_spacetime::Gate;
use std::collections::HashMap;
use wgpu::*;

/// Light and air of one space.
#[derive(Clone, Copy, Debug)]
pub struct Mood {
    /// Towards the sun, in world axes, and its light.
    pub sun: V4, pub sun_color: [f32; 3], pub bright: f32,
    pub zenith: [f32; 3], pub horizon: [f32; 3], pub ground: [f32; 3],
    pub fog: f32, pub stars: f32, /** How much sky light gets in. */ pub open: f32,
    pub tone: [f32; 3], pub accent: [f32; 3], /** Share of the painted sky (the real galaxy). */ pub painted: f32,
}
impl Mood {
    /// Late morning in an ivory court.
    pub fn day() -> Mood { Mood { sun: V4 { x: 0.45, y: 0.78, z: 0.42, w: 0.0 }.norm(), sun_color: [1.0, 0.83, 0.60], bright: 2.1, zenith: [0.055, 0.155, 0.38], horizon: [0.46, 0.55, 0.62], ground: [0.16, 0.14, 0.12], fog: 0.0022, stars: 0.0, open: 0.85, tone: [0.66, 0.60, 0.51], accent: [1.0, 0.62, 0.25], painted: 0.0 } }
    /// Under the open universe.
    pub fn night() -> Mood { Mood { sun: V4 { x: -0.5, y: 0.6, z: 0.35, w: 0.0 }.norm(), sun_color: [0.62, 0.74, 1.0], bright: 0.9, zenith: [0.004, 0.007, 0.020], horizon: [0.022, 0.034, 0.070], ground: [0.008, 0.010, 0.018], fog: 0.006, stars: 1.0, open: 1.5, tone: [0.62, 0.61, 0.62], accent: [0.45, 0.72, 1.0], painted: 0.0 } }
}

/// Surface kinds; the numbers are shared with `chamber.wgsl`.
pub mod mat { pub const IVORY: u8 = 0; pub const INK: u8 = 1; pub const BRASS: u8 = 2; pub const CARGO: u8 = 3; pub const PLATE: u8 = 4; pub const DOOR: u8 = 5; pub const LIGHT: u8 = 6; pub const GLASS: u8 = 7; pub const SCREEN: u8 = 8; pub const MOSS: u8 = 9; pub const CELL: u8 = 10; }

#[derive(Clone, Copy, Debug)]
pub struct BoxItem { pub space: u16, pub center: V4, pub half: V4, pub rot: M4, pub mat: u8, pub seed: u8, /** Colour, and how strongly it shines. */ pub tint: [f32; 4] }
#[derive(Clone, Copy, Debug)]
pub struct CellItem { pub space: u16, pub kind: Kind, pub sim: Sim4, pub tint: [f32; 4] }
#[derive(Clone, Copy, Debug)]
pub struct GateItem { pub gate: Gate, /** Where it leads, if anywhere. */ pub map: Option<(Sim4, u16)>, pub tint: [f32; 4] }
#[derive(Clone, Copy, Debug)]
pub struct Lamp { pub space: u16, pub pos: V4, pub reach: f32, pub color: [f32; 3] }
#[derive(Clone, Copy, Debug)]
pub struct Beam { pub space: u16, pub a: V4, pub b: V4, pub width: f32, pub color: [f32; 4] }
#[derive(Clone, Copy, Debug)]
pub struct Mote { pub space: u16, pub pos: V4, pub size: f32, pub color: [f32; 4] }
/// Someone in a cloak. `echo` is 0 for a person made of matter and 1 for one made of memory.
#[derive(Clone, Copy, Debug)]
pub struct Figure { pub space: u16, pub feet: V4, pub up: V4, pub facing: V4, pub size: f64, pub echo: f32, pub color: [f32; 4], /** The one whose eyes these are: only seen through gates. */ pub me: bool }

#[derive(Clone, Copy, Debug)]
pub struct Eye { pub space: u16, pub pos: V4, /** Right, up, back and the unseen direction. */ pub axes: M4, /** Tangents of half the field of view. */ pub tan: [f64; 2], pub near: f64 }

pub struct Room<'a> {
    pub moods: &'a [Mood], pub up: &'a [V4],
    /// Boxes that never move. `rev` must change when they do.
    pub fixed: &'a [BoxItem], pub rev: u64, pub moving: &'a [BoxItem], pub cells: &'a [CellItem],
    pub gates: &'a [GateItem], pub lamps: &'a [Lamp], pub beams: &'a [Beam], pub motes: &'a [Mote], pub figures: &'a [Figure],
    pub eye: Eye, pub time: f32, /** Strength of hints of things just beyond the slice. */ pub hint: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vtx { pos: [f32; 3], nrm: [i8; 4], loc: [f32; 4], half: [f32; 4], grad: [u8; 4], tint: [u8; 4], mat: [u8; 4] }
static VTX: [VertexAttribute; 7] = vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Float32x4, 3 => Float32x4, 4 => Unorm8x4, 5 => Unorm8x4, 6 => Uint8x4];
static LINE: [VertexAttribute; 3] = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
static MOTE: [VertexAttribute; 2] = vertex_attr_array![0 => Float32x4, 1 => Float32x4];
static BODY: [VertexAttribute; 1] = vertex_attr_array![0 => Float32x4];
static BODY_AT: [VertexAttribute; 6] = vertex_attr_array![1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct View { vp: Mat4f, eye: [f32; 4], clip: [f32; 4], up: [f32; 4], sun: [f32; 4], sun_color: [f32; 4], zenith: [f32; 4], horizon: [f32; 4], ground: [f32; 4], accent: [f32; 4], right: [f32; 4], top: [f32; 4], back: [f32; 4], tone: [f32; 4], shadow: Mat4f, lamps: [[f32; 4]; 16], more: [f32; 4] }

/// Three axes that span the slice with normal `ana`, chosen so that ordinary space keeps x, y, z.
fn basis(ana: V4) -> M4 {
    let s = if ana.w < 0.0 { -1.0 } else { 1.0 };
    let b = V4::W * s;
    let c = b.dot(ana);
    if c > 1.0 - 1e-12 { return M4 { c: [V4::X, V4::Y, V4::Z, b] } }
    // The smallest rotation that carries b to ana.
    let turn = |v: V4| { let h = b + ana; v - h * (h.dot(v) / (1.0 + c)) + ana * (2.0 * b.dot(v)) };
    M4 { c: [turn(V4::X), turn(V4::Y), turn(V4::Z), ana] }
}
fn b8(v: f64) -> i8 { (v * 127.0).round() as i8 }
fn u8c(c: [f32; 4]) -> [u8; 4] { c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8) }

type Key = (u16, [i64; 5], bool);
fn key(space: u16, ana: V4, off: f64, hint: bool) -> Key { let q = |v: f64| (v * 1e6).round() as i64; (space, [q(ana.x), q(ana.y), q(ana.z), q(ana.w), q(off)], hint) }

struct Mesh { buf: Option<Buffer>, data: Vec<Vtx>, n: u32, lo: V3, hi: V3, used: u64, seen: u32 }

fn put_box(out: &mut Vec<Vtx>, s: &mut Section, h: &Hyperplane, b: &BoxItem, hint: f64) {
    s.clear();
    let mut plane = *h;
    let mut ghost = 0u8;
    let mut tint = u8c(b.tint);
    if !s.add_box(h, b.center, b.half, &b.rot) {
        if hint <= 0.0 { return }
        // How far away along the unseen axis does it begin?
        let ana = h.ana();
        let reach: f64 = (0..4).map(|i| b.half[i] * b.rot.c[i].dot(ana).abs()).sum();
        let d = h.depth(b.center);
        let gap = d.abs() - reach;
        if gap > hint { return }
        plane = h.shifted(d.signum() * (gap + (0.08 * reach).min(0.04)));
        if !s.add_box(&plane, b.center, b.half, &b.rot) { return }
        ghost = (60.0 + 195.0 * (1.0 - gap / hint)) as u8;
        tint = if d > 0.0 { [255, 150, 60, 255] } else { [90, 110, 255, 255] };
    }
    let g3: [V3; 4] = core::array::from_fn(|k| h.dir(b.rot.c[k]));
    for f in &s.faces {
        let v = s.face(f);
        let n = f.normal;
        let mut grad = [0u8; 4];
        for k in 0..4 { let g = g3[k] - n * n.dot(g3[k]); grad[k] = (g.len().min(1.0) * 255.0) as u8 }
        let at = |p: V3| { let l = b.rot.tmul_v(plane.lift(p) - b.center); Vtx { pos: p.f32(), nrm: [b8(n.x), b8(n.y), b8(n.z), 0], loc: l.f32(), half: b.half.f32(), grad, tint, mat: [b.mat, b.seed, (f.cell / 2) as u8, ghost] } };
        fan(out, v, n, at);
    }
}
/// Triangles of a convex face, counter-clockwise seen from outside.
fn fan(out: &mut Vec<Vtx>, v: &[V3], n: V3, at: impl Fn(V3) -> Vtx) {
    let ccw = (v[1] - v[0]).cross(v[2] - v[0]).dot(n) > 0.0;
    let a = at(v[0]);
    let mut prev = at(v[1]);
    for p in &v[2..] { let c = at(*p); if ccw { out.extend([a, prev, c]) } else { out.extend([a, c, prev]) } prev = c; }
}
fn put_cell(out: &mut Vec<Vtx>, s: &mut Section, h: &Hyperplane, p: &Polytope, c: &CellItem) {
    s.clear();
    p.section(h, &c.sim, s);
    let tint = u8c(c.tint);
    for f in &s.faces {
        let v = s.face(f);
        let n = f.normal;
        let mid = v.iter().fold(V3::ZERO, |a, b| a + *b) / v.len() as f64;
        for i in 0..v.len() {
            let (a, b) = (v[i], v[(i + 1) % v.len()]);
            let d = (mid - a).cross((b - a).norm()).len();
            let at = |p: V3, q: f64| Vtx { pos: p.f32(), nrm: [b8(n.x), b8(n.y), b8(n.z), 0], loc: [q as f32, 0.0, 0.0, 0.0], half: [0.0; 4], grad: [0; 4], tint, mat: [mat::CELL, f.cell as u8, 0, 0] };
            if (a - mid).cross(b - mid).dot(n) > 0.0 { out.extend([at(mid, d), at(a, 0.0), at(b, 0.0)]) } else { out.extend([at(mid, d), at(b, 0.0), at(a, 0.0)]) }
        }
    }
}

struct Door { mark: (u32, u32), veil: (u32, u32), child: Option<usize>, closed: bool, dist: f64, rect: [f64; 4], item: usize }
struct Node { off: u32, flip: bool, cut: bool, level: u32, fixed: Key, /** Where the fixed mesh sits in this frame's stream, if it is not on the GPU yet. */ sent: Option<u32>, moving: (u32, u32), beams: (u32, u32), motes: (u32, u32), bodies: (u32, u32), doors: Vec<Door>, rect: [f64; 4], eye: Eye, scale: f64 }

/// Limits chosen by the quality settings.
#[derive(Clone, Copy, Debug)]
pub struct Limits { /** Levels of gates within gates. */ pub depth: u32, /** Spaces drawn in one frame. */ pub views: usize, /** Side of a shadow map; 0 switches shadows off. */ pub shadow: u32 }

struct Pipes { solid: [[RenderPipeline; 2]; 2], shadow: RenderPipeline, sky: RenderPipeline, mark: RenderPipeline, reset: RenderPipeline, leave: RenderPipeline, far: RenderPipeline, pool: RenderPipeline, veil: RenderPipeline, beam: RenderPipeline, mote: RenderPipeline, body: RenderPipeline, samples: u32 }
struct Shadows { size: u32, layers: Vec<(TextureView, u64)>, all: TextureView, jobs: Vec<Job> }
struct Job { layer: usize, off: u32, fixed: Key, sent: Option<u32>, moving: (u32, u32) }

pub struct Chamber {
    module: ShaderModule, pipes: Option<Pipes>, meshes: HashMap<Key, Mesh>, rev: u64, frame: u64,
    shapes: HashMap<Kind, Polytope>, lathe: Buffer, lathe_n: u32, collar: f32,
    shadows: Option<Shadows>, nodes: Vec<Node>, size: (u32, u32), over: bool, buf: Vec<Vtx>, sec: Section,
    /// Numbers for the performance panel: spaces drawn and triangles in the last frame.
    pub stats: (usize, u32),
}
const LAYERS: u32 = 3;

impl Chamber {
    pub fn new(g: &Gpu) -> Chamber {
        // Profile of the cloak: height and radius, for someone 1.72 tall.
        let prof: [(f64, f64); 17] = [(0.0, 0.34), (0.05, 0.345), (0.12, 0.33), (0.35, 0.275), (0.65, 0.235), (0.95, 0.225), (1.18, 0.235), (1.30, 0.225), (1.38, 0.175), (1.42, 0.10), (1.45, 0.095), (1.48, 0.125), (1.54, 0.148), (1.61, 0.14), (1.67, 0.105), (1.705, 0.055), (1.72, 0.0)];
        let mut v: Vec<[f32; 4]> = vec![];
        let n = 28;
        for w in prof.windows(2) {
            let slope = |i: usize| { let (a, b) = (prof[i.saturating_sub(1)], prof[(i + 1).min(prof.len() - 1)]); -(b.1 - a.1) / (b.0 - a.0).max(1e-3) };
            let i = prof.iter().position(|p| *p == w[0]).unwrap();
            let (s0, s1) = (slope(i), slope(i + 1));
            for k in 0..n {
                let a = |k: usize| (k as f64 / n as f64 * std::f64::consts::TAU) as f32;
                let p = |k: usize, q: (f64, f64), s: f64| [a(k), q.0 as f32, q.1 as f32, s as f32];
                v.extend([p(k, w[0], s0), p(k, w[1], s1), p(k + 1, w[0], s0), p(k + 1, w[0], s0), p(k, w[1], s1), p(k + 1, w[1], s1)]);
            }
        }
        Chamber { module: g.module("chamber", include_str!("../../../shaders/chamber.wgsl")), pipes: None, meshes: HashMap::new(), rev: u64::MAX, frame: 0, shapes: HashMap::new(), lathe: g.buffer("figure", bytemuck::cast_slice(&v), BufferUsages::VERTEX), lathe_n: v.len() as u32, collar: 1.40, shadows: None, nodes: vec![], size: (1, 1), over: false, buf: vec![], sec: Section::default(), stats: (0, 0) }
    }
    fn pipes(&mut self, g: &Gpu, s: &Shared, samples: u32) {
        if self.pipes.as_ref().is_some_and(|p| p.samples == samples) { return }
        let m = &self.module;
        let mesh = [vertex(&VTX, size_of::<Vtx>(), false)];
        let line = [vertex(&LINE, 48, true)];
        let mote = [vertex(&MOTE, 32, true)];
        let body = [vertex(&BODY, 16, false), vertex(&BODY_AT, 96, true)];
        let f = Some(g.caps.hdr);
        let le = CompareFunction::LessEqual;
        let solid = |cut: bool, flip: bool| Pipe { buffers: &mesh, format: f, samples, depth: Some((true, CompareFunction::Less)), mask: Mask::Inside, cull: Some((Face::Back, if flip { FrontFace::Cw } else { FrontFace::Ccw })), ..Pipe::new("solid", m, "vs", if cut { "fs_cut" } else { "fs" }) }.build(g, s);
        let on = |name: &'static str, vs, fs, buffers, blend, depth, mask, strip| Pipe { buffers, format: f, samples, blend, depth: Some(depth), mask, strip, ..Pipe::new(name, m, vs, fs) }.build(g, s);
        let any = CompareFunction::Always;
        self.pipes = Some(Pipes {
            solid: [[solid(false, false), solid(false, true)], [solid(true, false), solid(true, true)]],
            shadow: Pipe { buffers: &mesh, depth: Some((true, CompareFunction::Less)), ..Pipe::new("shadow", m, "vs_shadow", "") }.build(g, s),
            sky: on("sky", "vs_full", "fs_sky", &[], Blend::Off, (false, le), Mask::Inside, false),
            mark: on("mark", "vs", "fs_none", &mesh, Blend::Hidden, (false, le), Mask::Enter, false),
            reset: on("reset", "vs_full", "fs_none", &[], Blend::Hidden, (true, any), Mask::Inside, false),
            leave: on("leave", "vs", "fs_none", &mesh, Blend::Hidden, (true, any), Mask::Leave, false),
            far: on("far", "vs", "fs_far", &mesh, Blend::Off, (true, le), Mask::Inside, false),
            pool: on("pool", "vs", "fs_veil", &mesh, Blend::Off, (true, le), Mask::Inside, false),
            veil: on("veil", "vs", "fs_veil", &mesh, Blend::Over, (false, le), Mask::Inside, false),
            beam: on("beam", "vs_beam", "fs_beam", &line, Blend::Add, (false, le), Mask::Inside, true),
            mote: on("mote", "vs_mote", "fs_mote", &mote, Blend::Add, (false, le), Mask::Inside, true),
            body: on("figure", "vs_figure", "fs_figure", &body, Blend::Off, (true, CompareFunction::Less), Mask::Inside, false),
            samples,
        });
    }
    fn mesh(&mut self, r: &Room, h: &Hyperplane, k: Key) {
        let f = self.frame;
        if let Some(m) = self.meshes.get_mut(&k) { if m.used != f { m.used = f; m.seen += 1 } return }
        let mut data = vec![];
        for b in r.fixed.iter().filter(|b| b.space == k.0) { put_box(&mut data, &mut self.sec, h, b, if k.2 { 1.6 } else { 0.0 }) }
        let (mut lo, mut hi) = (V3::splat(f64::MAX), V3::splat(f64::MIN));
        for v in &data { let p = v3(v.pos[0] as f64, v.pos[1] as f64, v.pos[2] as f64); lo = lo.min_v(p); hi = hi.max_v(p) }
        if data.is_empty() { lo = V3::splat(-1.0); hi = V3::splat(1.0) }
        self.meshes.insert(k, Mesh { buf: None, n: data.len() as u32, data, lo, hi, used: f, seen: 0 });
    }

    /// Decides what is visible and writes this frame's data. `size` is the picture in pixels.
    pub fn prepare(&mut self, g: &Gpu, s: &mut Shared, r: &Room, lim: Limits, size: (u32, u32), samples: u32, over: bool) {
        self.pipes(g, s, samples);
        self.size = size;
        self.over = over;
        self.frame += 1;
        self.nodes.clear();
        if self.rev != r.rev { self.rev = r.rev; self.meshes.clear() }
        let f = self.frame;
        self.meshes.retain(|_, m| f - m.used < 240);
        if self.shadows.as_ref().is_none_or(|q| q.size != lim.shadow) { self.make_shadows(g, s, lim.shadow) }
        else if s.caster != 1 && let Some(q) = &self.shadows { s.views.shadow = q.all.clone(); s.caster = 1; s.rebind(g) }
        if let Some(q) = &mut self.shadows { q.jobs.clear() }
        let (moving, cells, figures) = Self::images(r);
        let r = Room { moving: &moving, cells: &cells, figures: &figures, ..*r };
        let mut lit: Vec<(Key, usize, Mat4f, f32)> = vec![];
        self.node(s, &r, r.eye, 1.0, None, [-1.0, -1.0, 1.0, 1.0], 0, &mut lit);
        // Largest openings first, until the budget is spent.
        loop {
            if self.nodes.len() >= lim.views { break }
            let mut best = (0.0004, 0, 0);
            for (i, n) in self.nodes.iter().enumerate() {
                if n.level >= lim.depth { continue }
                for (j, d) in n.doors.iter().enumerate() {
                    if d.child.is_some() || d.closed { continue }
                    let a = (d.rect[2] - d.rect[0]) * (d.rect[3] - d.rect[1]) * 0.25;
                    if a > best.0 { best = (a, i, j) }
                }
            }
            if best.0 <= 0.0004 { break }
            let (n, d) = (&self.nodes[best.1], &self.nodes[best.1].doors[best.2]);
            let it = &r.gates[d.item];
            let (t, sp) = it.map.unwrap();
            let far = &r.gates[it.gate.link.unwrap() as usize].gate;
            let eye = Eye { space: sp, pos: t.point(n.eye.pos), axes: t.r.mul_m(&n.eye.axes), ..n.eye };
            let (scale, rect, level) = (n.scale / t.s, d.rect, n.level + 1);
            let id = self.nodes.len();
            self.node(s, &r, eye, scale, Some((far.rot.c[2], far.pos)), rect, level, &mut lit);
            self.nodes[best.1].doors[best.2].child = Some(id);
        }
        // Meshes that were asked for twice stay on the GPU; others travel with the frame.
        for m in self.meshes.values_mut() {
            if m.used == f && m.buf.is_none() && m.seen >= 1 && m.n > 0 { m.buf = Some(g.buffer("room", bytemuck::cast_slice(&m.data), BufferUsages::VERTEX)); m.data = vec![] }
        }
        let mut sent: HashMap<Key, u32> = HashMap::new();
        for n in &mut self.nodes { let m = &self.meshes[&n.fixed]; if m.buf.is_none() && m.n > 0 { n.sent = Some(*sent.entry(n.fixed).or_insert_with(|| s.stream.push(&m.data))) } }
        if let Some(q) = &mut self.shadows { for j in &mut q.jobs { j.sent = sent.get(&j.fixed).copied() } }
        self.stats = (self.nodes.len(), self.nodes.iter().map(|n| (self.meshes[&n.fixed].n + n.moving.1) / 3).sum());
    }

    /// Things that reach through a gate also exist on the other side of it.
    fn images(r: &Room) -> (Vec<BoxItem>, Vec<CellItem>, Vec<Figure>) {
        let (mut boxes, mut cells, mut figures) = (r.moving.to_vec(), r.cells.to_vec(), r.figures.to_vec());
        for g in r.gates {
            let Some((t, sp)) = g.map else { continue };
            let near = |space: u16, p: V4, reach: f64| { let l = g.gate.local(p); space == g.gate.space && l.z.abs() < reach && g.gate.inside(l, reach * 0.5) };
            for b in r.moving { if near(b.space, b.center, b.half.len()) { boxes.push(BoxItem { space: sp, center: t.point(b.center), half: b.half * t.s, rot: t.r.mul_m(&b.rot), ..*b }) } }
            for c in r.cells { if near(c.space, c.sim.t, c.sim.s) { cells.push(CellItem { space: sp, sim: t.then_after(&c.sim), ..*c }) } }
            for q in r.figures.iter().filter(|q| !q.me) { if near(q.space, q.feet + q.up * (0.86 * q.size), 0.9 * q.size) { figures.push(Figure { space: sp, feet: t.point(q.feet), up: t.dir(q.up), facing: t.dir(q.facing), size: q.size * t.s, ..*q }) } }
        }
        (boxes, cells, figures)
    }
    fn node(&mut self, s: &mut Shared, r: &Room, eye: Eye, scale: f64, clip: Option<(V4, V4)>, rect: [f64; 4], level: u32, lit: &mut Vec<(Key, usize, Mat4f, f32)>) {
        let ana = eye.axes.c[3];
        let off = ana.dot(eye.pos);
        let h = Hyperplane { origin: ana * off, frame: basis(ana) };
        let hint = r.hint > 0.0;
        let k = key(eye.space, ana, off, hint);
        self.mesh(r, &h, k);
        let at = h.project(eye.pos);
        let [rt, up, bk] = [0, 1, 2].map(|i| h.dir(eye.axes.c[i]));
        let flip = rt.cross(up).dot(bk) < 0.0;
        // Moving things are cut afresh for every view.
        let mut buf = std::mem::take(&mut self.buf);
        buf.clear();
        for b in r.moving.iter().filter(|b| b.space == eye.space) { put_box(&mut buf, &mut self.sec, &h, b, if hint { 1.6 } else { 0.0 }) }
        for c in r.cells.iter().filter(|c| c.space == eye.space) { let p = self.shapes.entry(c.kind).or_insert_with(|| Polytope::new(c.kind)); put_cell(&mut buf, &mut self.sec, &h, p, c) }
        let moving = (s.stream.push(&buf), buf.len() as u32);
        let mood = &r.moods[eye.space as usize];
        let down = r.up[eye.space as usize];
        let v4f = |v: V3, w: f32| [v.x as f32, v.y as f32, v.z as f32, w];
        let c4 = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];

        // The nearest lamps, among them the glow of open gates.
        let mut ls: Vec<(f64, [f32; 4], [f32; 4])> = vec![];
        let mut lamp = |pos: V4, reach: f32, color: [f32; 3]| {
            let d = (pos - eye.pos).len();
            let miss = (h.depth(pos).abs() / reach as f64).min(1.0);
            let k = ((1.0 - miss * miss) * (1.0 - miss * miss)) as f32;
            if k > 0.01 { ls.push((d, v4f(h.project(pos), reach), c4(color.map(|c| c * k), 0.0))) }
        };
        for l in r.lamps.iter().filter(|l| l.space == eye.space) { lamp(l.pos, l.reach, l.color) }
        for g in r.gates.iter().filter(|g| g.gate.space == eye.space) {
            let size = g.gate.half.x.max(g.gate.half.y);
            let c: [f32; 3] = match g.map { Some((_, sp)) => { let m = &r.moods[sp as usize]; core::array::from_fn(|i| (m.horizon[i] * 0.5 + m.zenith[i] * 0.3 + m.sun_color[i] * m.bright * 0.12) * m.open.min(1.2) * 1.6 + g.tint[i] * 0.12) } None => core::array::from_fn(|i| g.tint[i] * 0.35) };
            lamp(g.gate.pos + g.gate.rot.c[2] * (0.5 * size), (size * 5.0) as f32, c);
        }
        ls.sort_by(|a, b| a.0.total_cmp(&b.0));
        ls.truncate(8);
        let mut lamps = [[0.0; 4]; 16];
        for (i, l) in ls.iter().enumerate() { lamps[i * 2] = l.1; lamps[i * 2 + 1] = l.2 }

        // One shadow map per space and slice.
        let sun = h.dir(mood.sun);
        let sun = if sun.len() > 0.05 { sun.norm() } else { h.dir(down).norm() };
        let (mut layer, mut shadow, mut texel) = (-1.0, gm::IDENT, 0.02);
        if let Some(q) = &mut self.shadows && q.size > 0 && mood.bright > 0.0 {
            if let Some(x) = lit.iter().find(|x| x.0 == k) { layer = x.1 as f32; shadow = x.2; texel = x.3 }
            else if lit.len() < q.layers.len() {
                let m = &self.meshes[&k];
                let half = (m.hi - m.lo).len() * 0.5;
                let (mid, rad) = if half < 26.0 { ((m.hi + m.lo) * 0.5, half) } else { (at, 26.0) };
                let ax = sun.any_perp();
                let ay = sun.cross(ax);
                // Move in whole texels, or edges would crawl as the eye moves.
                let step = 2.0 * rad / q.size as f64;
                let snap = |v: f64| (v / step).round() * step;
                let (cx, cy, cz) = (snap(mid.dot(ax)), snap(mid.dot(ay)), mid.dot(sun));
                let depth = half.max(rad) * 1.02;
                let row = |v: V3, k: f64| [(v.x * k) as f32, (v.y * k) as f32, (v.z * k) as f32];
                let (a, b, c) = (row(ax, 1.0 / rad), row(ay, 1.0 / rad), row(sun, -0.5 / depth));
                shadow = [[a[0], b[0], c[0], 0.0], [a[1], b[1], c[1], 0.0], [a[2], b[2], c[2], 0.0], [(-cx / rad) as f32, (-cy / rad) as f32, (0.5 + 0.5 * cz / depth) as f32, 1.0]];
                texel = step as f32;
                let id = lit.len();
                layer = id as f32;
                lit.push((k, id, shadow, texel));
                let mut hs = StateHasher::new();
                hs.u64(k.0 as u64).u64(r.rev).u64(q.size as u64);
                for v in k.1 { hs.u64(v as u64); }
                hs.bytes(bytemuck::cast_slice(&buf)).bytes(bytemuck::cast_slice(&shadow));
                let id64 = hs.finish();
                if q.layers[id].1 != id64 { q.layers[id].1 = id64; q.jobs.push(Job { layer: id, off: 0, fixed: k, sent: None, moving }) }
            }
        }
        self.buf = buf;

        let proj = gm::perspective(2.0 * inf_core::m::atan2(eye.tan[1], 1.0), eye.tan[0] / eye.tan[1], eye.near, 900.0);
        let rot = [[rt.x as f32, up.x as f32, bk.x as f32, 0.0], [rt.y as f32, up.y as f32, bk.y as f32, 0.0], [rt.z as f32, up.z as f32, bk.z as f32, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let cut = clip.map_or([0.0, 0.0, 0.0, 1.0], |(n, p)| v4f(h.dir(n), (n.dot(h.origin - p) + 0.004 / scale) as f32));
        let view = View {
            vp: gm::mul(&proj, &rot), eye: v4f(at, scale as f32), clip: cut, up: v4f(h.dir(down).norm(), r.time),
            sun: v4f(sun, mood.bright), sun_color: c4(mood.sun_color, layer), zenith: c4(mood.zenith, mood.painted), horizon: c4(mood.horizon, mood.fog), ground: c4(mood.ground, mood.stars), accent: c4(mood.accent, mood.open),
            right: v4f(rt, eye.tan[0] as f32), top: v4f(up, eye.tan[1] as f32), back: v4f(bk, 0.0), tone: c4(mood.tone, ls.len() as f32), shadow, lamps, more: [r.hint, 0.0, 0.0, texel],
        };
        let u = s.uniform(&view);
        if let Some(q) = &mut self.shadows && let Some(j) = q.jobs.last_mut() && j.fixed == k && j.off == 0 { j.off = u }

        // Lines and points that lie in (or very near) the slice.
        let near = |p: V4| (1.0 - (h.depth(p).abs() / 0.35) as f32).max(0.0);
        let lines: Vec<[f32; 12]> = r.beams.iter().filter(|b| b.space == eye.space).filter_map(|b| { let k = near(b.a).min(near(b.b)); (k > 0.0).then(|| { let (p, q) = (h.project(b.a).f32(), h.project(b.b).f32()); [p[0], p[1], p[2], b.width, q[0], q[1], q[2], 0.0, b.color[0], b.color[1], b.color[2], b.color[3] * k] }) }).collect();
        let dots: Vec<[f32; 8]> = r.motes.iter().filter(|m| m.space == eye.space).filter_map(|m| { let k = near(m.pos); (k > 0.0).then(|| { let p = h.project(m.pos).f32(); [p[0], p[1], p[2], m.size, m.color[0], m.color[1], m.color[2], m.color[3] * k] }) }).collect();
        let people: Vec<[f32; 24]> = r.figures.iter().filter(|q| q.space == eye.space && !(q.me && level == 0)).filter_map(|q| {
            let d = h.depth(q.feet) / q.size;
            if d.abs() > 0.4 { return None }
            let up = h.dir(q.up).norm();
            let f = h.dir(q.facing);
            let f = (f - up * f.dot(up)).norm();
            let side = up.cross(f);
            let p = h.project(q.feet);
            let z = q.size;
            let mut o = [0.0; 24];
            for (i, v) in [v4f(p, d as f32), v4f(side * z, 0.0), v4f(up * z, 0.0), v4f(f * z, 0.0), q.color, [q.echo, self.collar, 0.0, 0.0]].iter().enumerate() { o[i * 4..i * 4 + 4].copy_from_slice(v) }
            Some(o)
        }).collect();

        // Openings that face us.
        let mut doors = vec![];
        for (i, it) in r.gates.iter().enumerate() {
            let g = &it.gate;
            if g.space != eye.space { continue }
            let l = g.local(eye.pos);
            if l.z <= 0.0 { continue }
            // Seen from far above or far beside, or edge-on in the fourth direction: nothing to do.
            let deep = 0.09 / scale;
            let tray = BoxItem { space: g.space, center: g.pos - g.rot.c[2] * (0.5 * deep), half: V4 { x: g.half.x, y: g.half.y, z: 0.5 * deep, w: g.half.z }, rot: g.rot, mat: 0, seed: it.map.is_none() as u8, tint: it.tint };
            let mut v = vec![];
            put_box(&mut v, &mut self.sec, &h, &tray, 0.0);
            let mut front = vec![];
            for f in &self.sec.faces { if f.cell == 5 { front = self.sec.face(f).to_vec() } }
            if front.is_empty() { continue }
            let to_view = |p: V3| { let q = (p - at) * scale; v3(q.dot(rt), q.dot(up), -q.dot(bk)) };
            let Some(bound) = extent(&front.iter().map(|p| to_view(*p)).collect::<Vec<_>>(), eye.tan) else { continue };
            let q = [bound[0].max(rect[0]), bound[1].max(rect[1]), bound[2].min(rect[2]), bound[3].min(rect[3])];
            if q[0] >= q[2] || q[1] >= q[3] { continue }
            // The front stays open; of the rest only the inside is visible.
            let facing = |t: &[Vtx]| { let n = v3(t[0].nrm[0] as f64, t[0].nrm[1] as f64, t[0].nrm[2] as f64); let p = v3(t[0].pos[0] as f64, t[0].pos[1] as f64, t[0].pos[2] as f64); n.dot(at - p) };
            let is_front = |t: &[Vtx]| t[0].mat[2] == 2 && v3(t[0].nrm[0] as f64, t[0].nrm[1] as f64, t[0].nrm[2] as f64).dot(h.dir(g.rot.c[2])) > 0.0;
            let inner: Vec<Vtx> = v.chunks(3).filter(|t| !is_front(t) && facing(t) < 0.0).flatten().copied().collect();
            let veil: Vec<Vtx> = v.chunks(3).filter(|t| is_front(t)).flatten().copied().collect();
            let mark = (s.stream.push(&inner), inner.len() as u32);
            let veil = (s.stream.push(&veil), veil.len() as u32);
            doors.push(Door { mark, veil, child: None, closed: it.map.is_none(), dist: (g.pos - eye.pos).len(), rect: q, item: i });
        }
        doors.sort_by(|a, b| a.dist.total_cmp(&b.dist));
        let beams = (s.stream.push(&lines), lines.len() as u32);
        let motes = (s.stream.push(&dots), dots.len() as u32);
        let bodies = (s.stream.push(&people), people.len() as u32);
        self.nodes.push(Node { off: u, flip, cut: clip.is_some() || hint, level, fixed: k, sent: None, moving, beams, motes, bodies, doors, rect, eye, scale });
    }

    fn make_shadows(&mut self, g: &Gpu, s: &mut Shared, size: u32) {
        let real = size.max(1);
        let t = g.texture_as("shadows", (real, real, LAYERS), TextureDimension::D2, TextureFormat::Depth32Float, TextureUsages::RENDER_ATTACHMENT, Some(TextureViewDimension::D2Array));
        let layers = (0..LAYERS).map(|i| (t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2), base_array_layer: i, array_layer_count: Some(1), ..Default::default() }), 0)).collect();
        let all = t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
        s.views.shadow = all.clone();
        s.caster = 1;
        s.rebind(g);
        self.shadows = Some(Shadows { size, layers, all, jobs: vec![] });
    }
    fn verts<'a>(&'a self, s: &'a Shared, k: &Key, sent: Option<u32>) -> Option<(BufferSlice<'a>, u32)> {
        let m = &self.meshes[k];
        if m.n == 0 { return None }
        match (&m.buf, sent) { (Some(b), _) => Some((b.slice(..), m.n)), (None, Some(o)) => Some((s.stream.at(o), m.n)), _ => None }
    }
    /// Renders the shadow maps that changed. Runs before the scene pass.
    pub fn shadows(&self, s: &Shared, e: &mut CommandEncoder) {
        let (Some(q), Some(pp)) = (&self.shadows, &self.pipes) else { return };
        for j in &q.jobs {
            let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("shadow"), color_attachments: &[], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &q.layers[j.layer].0, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }), stencil_ops: None }), ..Default::default() });
            p.set_pipeline(&pp.shadow);
            p.set_bind_group(0, &s.plain, &[j.off]);
            if let Some((b, n)) = self.verts(s, &j.fixed, j.sent) { p.set_vertex_buffer(0, b); p.draw(0..n, 0..1) }
            if j.moving.1 > 0 { p.set_vertex_buffer(0, s.stream.at(j.moving.0)); p.draw(0..j.moving.1, 0..1) }
        }
    }
    pub fn draw(&self, s: &Shared, p: &mut RenderPass) {
        if self.nodes.is_empty() { return }
        if self.over {
            // Rooms stand in front of whatever was drawn, with a depth of their own.
            p.set_bind_group(0, &s.main, &[self.nodes[0].off]);
            p.set_stencil_reference(0);
            p.set_pipeline(&self.pipes.as_ref().unwrap().reset);
            p.draw(0..3, 0..1);
        }
        self.draw_node(s, p, 0)
    }
    fn draw_node(&self, s: &Shared, p: &mut RenderPass, id: usize) {
        let (n, pp) = (&self.nodes[id], self.pipes.as_ref().unwrap());
        let (w, h) = (self.size.0 as f64, self.size.1 as f64);
        let window = |p: &mut RenderPass, r: &[f64; 4]| {
            let (x0, x1) = (((r[0] * 0.5 + 0.5) * w).floor().clamp(0.0, w), ((r[2] * 0.5 + 0.5) * w).ceil().clamp(0.0, w));
            let (y0, y1) = (((0.5 - r[3] * 0.5) * h).floor().clamp(0.0, h), ((0.5 - r[1] * 0.5) * h).ceil().clamp(0.0, h));
            p.set_scissor_rect(x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32);
        };
        let mesh = |p: &mut RenderPass, m: (u32, u32)| if m.1 > 0 { p.set_vertex_buffer(0, s.stream.at(m.0)); p.draw(0..m.1, 0..1) };
        window(p, &n.rect);
        p.set_bind_group(0, &s.main, &[n.off]);
        p.set_stencil_reference(n.level);
        p.set_pipeline(&pp.solid[n.cut as usize][n.flip as usize]);
        if let Some((b, k)) = self.verts(s, &n.fixed, n.sent) { p.set_vertex_buffer(0, b); p.draw(0..k, 0..1) }
        mesh(p, n.moving);
        if n.bodies.1 > 0 {
            p.set_pipeline(&pp.body);
            p.set_vertex_buffer(0, self.lathe.slice(..));
            p.set_vertex_buffer(1, s.stream.at(n.bodies.0));
            p.draw(0..self.lathe_n, 0..n.bodies.1);
        }
        for d in n.doors.iter().filter(|d| d.closed) { p.set_pipeline(&pp.pool); mesh(p, d.veil) }
        if id > 0 || !self.over { p.set_pipeline(&pp.sky); p.draw(0..3, 0..1) }
        for d in n.doors.iter().filter(|d| !d.closed) {
            let Some(c) = d.child else { p.set_pipeline(&pp.far); mesh(p, d.mark); p.set_pipeline(&pp.veil); mesh(p, d.veil); continue };
            p.set_pipeline(&pp.mark);
            mesh(p, d.mark);
            window(p, &d.rect);
            p.set_stencil_reference(n.level + 1);
            p.set_pipeline(&pp.reset);
            p.draw(0..3, 0..1);
            self.draw_node(s, p, c);
            window(p, &n.rect);
            p.set_bind_group(0, &s.main, &[n.off]);
            p.set_stencil_reference(n.level + 1);
            p.set_pipeline(&pp.leave);
            mesh(p, d.mark);
            p.set_stencil_reference(n.level);
            p.set_pipeline(&pp.veil);
            mesh(p, d.veil);
        }
        if n.beams.1 > 0 { p.set_pipeline(&pp.beam); p.set_vertex_buffer(0, s.stream.at(n.beams.0)); p.draw(0..4, 0..n.beams.1) }
        if n.motes.1 > 0 { p.set_pipeline(&pp.mote); p.set_vertex_buffer(0, s.stream.at(n.motes.0)); p.draw(0..4, 0..n.motes.1) }
    }
}
/// Bounding rectangle on the screen (−1..1) of a polygon in view space (z forwards).
fn extent(v: &[V3], tan: [f64; 2]) -> Option<[f64; 4]> {
    const NEAR: f64 = 1e-3;
    let mut r = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut put = |p: V3| { let (x, y) = (p.x / (p.z * tan[0]), p.y / (p.z * tan[1])); r = [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)] };
    for i in 0..v.len() {
        let (a, b) = (v[i], v[(i + 1) % v.len()]);
        if a.z > NEAR { put(a) }
        if (a.z > NEAR) != (b.z > NEAR) { put(a.lerp(b, (NEAR - a.z) / (b.z - a.z))) }
    }
    (r[0] < 1.0 && r[1] < 1.0 && r[2] > -1.0 && r[3] > -1.0).then_some([r[0].max(-1.0), r[1].max(-1.0), r[2].min(1.0), r[3].min(1.0)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::{Biv4, Rng, Rot4};
    #[test] fn slice_axes_are_orthonormal_and_steady() {
        let mut r = Rng::new(3);
        for _ in 0..200 {
            let a = r.unit4();
            let b = basis(a);
            assert!((b.mul_v(V4::W) - a).len() < 1e-9 || (b.c[3] - a).len() < 1e-9);
            for i in 0..4 { for j in 0..4 { assert!((b.c[i].dot(b.c[j]) - if i == j { 1.0 } else { 0.0 }).abs() < 1e-9) } }
        }
        assert_eq!(basis(V4::W), M4::ID);
    }
    #[test] fn boxes_are_closed_and_face_outwards() {
        // The signed volume of the triangles equals the volume of the section.
        let mut r = Rng::new(9);
        for _ in 0..60 {
            let b = BoxItem { space: 0, center: V4 { x: 1.0, ..V4::ZERO }, half: V4 { x: 1.0, y: 0.7, z: 0.4, w: 0.9 }, rot: Rot4::exp(Biv4::from_arr(core::array::from_fn(|_| r.range(-2.0, 2.0)))).mat(), mat: 0, seed: 0, tint: [1.0; 4] };
            let a = r.unit4();
            let h = Hyperplane { origin: a * a.dot(b.center), frame: basis(a) };
            let (mut v, mut s) = (vec![], Section::default());
            put_box(&mut v, &mut s, &h, &b, 0.0);
            let p = |t: &Vtx| v3(t.pos[0] as f64, t.pos[1] as f64, t.pos[2] as f64);
            let vol: f64 = v.chunks(3).map(|t| p(&t[0]).dot(p(&t[1]).cross(p(&t[2]))) / 6.0).sum();
            assert!(vol > 0.0 && (vol - s.volume()).abs() < 1e-4 * vol, "{vol} {}", s.volume());
            for t in &v { for k in 0..4 { assert!(t.loc[k].abs() <= t.half[k] + 1e-5) } }
        }
    }
    #[test] fn openings_are_bounded_on_screen() {
        let q = [v3(-1.0, -1.0, 2.0), v3(1.0, -1.0, 2.0), v3(1.0, 1.0, 2.0), v3(-1.0, 1.0, 2.0)];
        assert_eq!(extent(&q, [1.0, 1.0]), Some([-0.5, -0.5, 0.5, 0.5]));
        assert_eq!(extent(&q.map(|p| v3(p.x, p.y, -p.z)), [1.0, 1.0]), None);
        // Half behind us: the opening may reach the edge of the picture.
        let w = [v3(-0.5, -1.0, -1.0), v3(-0.5, 1.0, -1.0), v3(-0.5, 1.0, 3.0), v3(-0.5, -1.0, 3.0)];
        let e = extent(&w, [1.0, 1.0]).unwrap();
        assert!(e[0] == -1.0 && e[2] < 0.0);
    }
}
