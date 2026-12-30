//! Cosmic webs and galaxies: a few buffers that never change, moved by formulas on the GPU.

use crate::gpu::*;
use bytemuck::{Pod, Zeroable};
use inf_core::V3;
use inf_universe::{galaxy::{Form, Galaxy, Mote}, web::{Parcel, Web}};
use crate::recent::Recent;
use wgpu::*;

/// A camera in open space. Positions are f64 in the layer's own unit of length.
#[derive(Clone, Copy, Debug)]
pub struct Camera { pub eye: V3, /** Right, up, back. */ pub axes: [V3; 3], pub tan: [f64; 2], pub time: f32 }
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Cam { pub right: [f32; 4], pub top: [f32; 4], pub back: [f32; 4], pub eye: [f32; 4], pub size: [f32; 4] }
impl Camera {
    /// `near` and `far` shape the depth curve; nothing is clipped at either end.
    pub fn gpu(&self, size: (u32, u32), fade: f32, near: f64, far: f64) -> Cam {
        let f = |v: V3, w: f32| [v.x as f32, v.y as f32, v.z as f32, w];
        let k = 1.0 / near;
        Cam { right: f(self.axes[0], self.tan[0] as f32), top: f(self.axes[1], self.tan[1] as f32), back: f(self.axes[2], self.time), eye: f(self.eye, fade), size: [size.0 as f32, size.1 as f32, k as f32, (1.0 / inf_core::m::log2(far * k + 1.0)) as f32] }
    }
}

/// A universe seen as a ball of glass, in units of its radius.
#[derive(Clone, Copy, Debug)]
pub struct WebView { pub key: u64, pub cam: Camera, pub fade: f32, /** Growth factor: 0 at the beginning, 1 today. */ pub growth: f32, pub hue: f32, pub bright: f32, pub dial: bool, pub glass: bool }
/// A galaxy in units of its radius.
#[derive(Clone, Copy, Debug)]
pub struct GalaxyView { pub key: u64, pub cam: Camera, pub fade: f32, pub time: f64, pub bright: f32, /** `bright` is the exposure of the band, not a share of the stars' light. */ pub key_light: bool, /** Extra light of single stars, for a camera among them. */ pub stars: f32 }

/// One of the many galaxies of a cluster, seen from outside.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Isle { /** Relative to the camera. */ pub pos: [f32; 3], pub radius: f32, pub axis: [f32; 3], pub bright: f32, /** 0 blue … 1 old and yellow. */ pub age: f32, /** Turns of its arms, radians. */ pub twist: f32, pub seed: f32, /** 0 a disc … 1 a ball. */ pub round: f32 }
#[derive(Clone, Copy, Debug)]
pub struct IsleView<'a> { pub cam: Camera, pub fade: f32, pub isles: &'a [Isle], pub bright: f32 }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U { c: Cam, a: [f32; 4], b: [f32; 4], d: [f32; 4], e: [f32; 4], f: [f32; 4] }
static TWO: [VertexAttribute; 2] = vertex_attr_array![0 => Float32x4, 1 => Float32x4];
static THREE: [VertexAttribute; 3] = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

use inf_universe::web::infall::{self, Infall, Trace};
struct WebBuf { buf: Buffer, n: u32, knots: Vec<V3>, traces: Vec<Trace> }
struct GalBuf { buf: Buffer, n: [usize; 3], g: Galaxy }
struct Pipes { web: RenderPipeline, star: RenderPipeline, cloud: RenderPipeline, dust: RenderPipeline, glass: RenderPipeline, isle: RenderPipeline, band: RenderPipeline, samples: u32 }
pub struct Deep { module: Option<ShaderModule>, pipes: Vec<Pipes>, webs: Recent<WebBuf, 3>, gals: Recent<GalBuf, 4> }
/// What to draw this frame, after its uniforms were written.
pub enum Ready { Web(u64, u32, bool), Galaxy(u64, u32), Isles(u32, u32, u32) }

impl Deep {
    pub fn new() -> Deep { Deep { module: None, pipes: vec![], webs: Recent::new(), gals: Recent::new() } }
    pub fn clear(&mut self) { self.webs.clear(); self.gals.clear() }
    pub fn cached(&self) -> (usize, usize) { (self.webs.len(), self.gals.len()) }
    pub fn has_web(&self, key: u64) -> bool { self.webs.contains_key(&key) }
    /// Where the galaxies of a web are, richest first.
    pub fn knots(&self, key: u64) -> Option<&[V3]> { self.webs.get(&key).map(|w| &w.knots[..]) }
    pub(super) fn infall(&self, key: u64, index: usize) -> Option<Infall> {
        let w = self.webs.get(&key)?;
        Infall::find(&w.traces, *w.knots.get(index)?)
    }
    /// The laws that shape galaxies have changed.
    pub fn forget_galaxies(&mut self) { self.gals.clear() }
    pub fn has_galaxy(&self, key: u64) -> bool { self.gals.contains_key(&key) }
    pub fn add_web(&mut self, g: &Gpu, key: u64, w: &Web) {
        debug_assert_eq!(size_of::<Parcel>(), 32);
        self.webs.insert(key, || WebBuf { buf: g.sprites("web", bytemuck::cast_slice(&w.parcels), 32), n: w.parcels.len() as u32, knots: w.knots.clone(), traces: infall::sample(&w.parcels) });
    }
    pub fn add_galaxy(&mut self, g: &Gpu, key: u64, gal: &Galaxy, stars: usize) {
        let (v, n) = gal.motes(stars);
        self.gals.insert(key, || GalBuf { buf: g.sprites("galaxy", bytemuck::cast_slice::<Mote, u8>(&v), 32), n, g: gal.clone() });
    }
    fn pipes(&mut self, g: &Gpu, s: &Shared, samples: u32) {
        if self.pipes.iter().any(|p| p.samples == samples) { return }
        let m = self.module.get_or_insert_with(|| g.module("deep", include_str!("../../../shaders/deep.wgsl")));
        let b = [vertex(&TWO, 32, false)];
        let on = |name, vs, fs, blend| Pipe { buffers: &b, format: Some(g.caps.hdr), samples, blend, depth: Some((false, CompareFunction::Always)), ..Pipe::new(name, m, vs, fs) }.build(g, s);
        self.pipes.push(Pipes {
            web: on("web", "vs_web", "fs_soft", Blend::Add), star: on("stars", "vs_star", "fs_soft", Blend::Add), cloud: on("clouds", "vs_cloud", "fs_cloud", Blend::Add), dust: on("dust", "vs_dust", "fs_dust", Blend::Multiply),
            glass: Pipe { format: Some(g.caps.hdr), samples, blend: Blend::Add, depth: Some((false, CompareFunction::Always)), ..Pipe::new("glass", m, "vs_glass", "fs_glass") }.build(g, s),
            isle: Pipe { buffers: &[vertex(&THREE, 48, true)], format: Some(g.caps.hdr), samples, blend: Blend::Add, depth: Some((false, CompareFunction::Always)), strip: true, ..Pipe::new("isles", m, "vs_isle", "fs_isle") }.build(g, s),
            band: Pipe { format: Some(g.caps.hdr), samples, blend: Blend::Add, depth: Some((false, CompareFunction::Always)), ..Pipe::new("band", m, "vs_glass", "fs_band") }.build(g, s), samples,
        });
    }
    pub fn prepare_web(&mut self, g: &Gpu, s: &mut Shared, v: &WebView, size: (u32, u32), samples: u32) -> Option<Ready> {
        self.pipes(g, s, samples);
        let b = self.webs.touch(&v.key)?;
        s.make_quads(g, b.n);
        // The same light spread over more parcels.
        let share = 90_000.0 / b.n as f32;
        let u = U { c: v.cam.gpu(size, v.fade, 1e-3, 100.0), a: [v.growth, 0.0052 * share.powf(0.33), v.bright * share.powf(0.8), v.hue], b: [1.06, v.dial as u8 as f32, 0.0, 0.0], d: [0.0; 4], e: [0.0; 4], f: [0.0; 4] };
        Some(Ready::Web(v.key, s.uniform(&u), v.glass))
    }
    pub fn prepare_galaxy(&mut self, g: &Gpu, s: &mut Shared, v: &GalaxyView, size: (u32, u32), samples: u32) -> Option<Ready> {
        self.pipes(g, s, samples);
        let b = self.gals.touch(&v.key)?;
        s.make_quads(g, b.n.iter().sum::<usize>() as u32);
        // The disc's own axes: its spin is `tilt`.
        let y = b.g.tilt;
        let x = y.any_perp();
        let z = x.cross(y);
        let f = |v: V3, w: f64| [v.x as f32, v.y as f32, v.z as f32, w as f32];
        let round = match b.g.form { Form::Elliptic => 1.0, _ => 0.0 };
        let share = if v.key_light { 1.0 } else { 60_000.0 / b.n[0] as f32 };
        // `turn(a)` is linear beyond an inner radius; the shader needs its slope and that radius.
        let inner = if b.g.turn(0.3) == 0.0 { 0.32 } else { 0.0 };
        let slope = (b.g.turn(1.0) - b.g.turn(0.5)) / 0.5;
        let u = U { c: v.cam.gpu(size, v.fade, 1e-4, 100.0), a: [(v.time % 4000.0) as f32, slope as f32, inner, v.bright * share], b: f(x, b.g.thick), d: f(y, b.g.bulge), e: f(z, round), f: [v.stars, 0.0, 0.0, 0.0] };
        Some(Ready::Galaxy(v.key, s.uniform(&u)))
    }
    pub fn prepare_isles(&mut self, g: &Gpu, s: &mut Shared, v: &IsleView, size: (u32, u32), samples: u32) -> Ready {
        self.pipes(g, s, samples);
        let u = U { c: v.cam.gpu(size, v.fade, 1e-3, 1e4), a: [0.0, 0.0, 0.0, v.bright], b: [0.0; 4], d: [0.0; 4], e: [0.0; 4], f: [0.0; 4] };
        Ready::Isles(s.uniform(&u), s.stream.push(v.isles), v.isles.len() as u32)
    }
    /// The faint light of a galaxy that surrounds the camera; `r` comes from `prepare_galaxy`.
    pub fn draw_band(&self, bind: &BindGroup, p: &mut RenderPass, r: &Ready, samples: u32) {
        let (Some(pp), Ready::Galaxy(_, off)) = (self.pipes.iter().find(|p| p.samples == samples), r) else { return };
        p.set_bind_group(0, bind, &[*off]);
        p.set_pipeline(&pp.band);
        p.draw(0..3, 0..1);
    }
    /// The stars of a galaxy without its clouds.
    pub fn draw_stars(&self, s: &Shared, bind: &BindGroup, p: &mut RenderPass, r: &Ready, samples: u32) {
        let (Some(pp), Ready::Galaxy(k, off)) = (self.pipes.iter().find(|p| p.samples == samples), r) else { return };
        let b = &self.gals[k];
        p.set_bind_group(0, bind, &[*off]);
        p.set_vertex_buffer(0, b.buf.slice(..));
        p.set_pipeline(&pp.star);
        s.sprites(p, 0..b.n[0] as u32);
    }
    pub fn draw(&self, s: &Shared, p: &mut RenderPass, r: &Ready, samples: u32) { self.draw_on(s, &s.main, p, r, samples) }
    /// Draws with a given bind group: a pass that paints the sky must not have the sky bound.
    pub fn draw_on(&self, s: &Shared, bind: &BindGroup, p: &mut RenderPass, r: &Ready, samples: u32) {
        let Some(pp) = self.pipes.iter().find(|p| p.samples == samples) else { return };
        match r {
            Ready::Web(k, off, glass) => {
                let b = &self.webs[k];
                p.set_bind_group(0, bind, &[*off]);
                p.set_pipeline(&pp.web);
                p.set_vertex_buffer(0, b.buf.slice(..));
                s.sprites(p, 0..b.n);
                if *glass { p.set_pipeline(&pp.glass); p.draw(0..3, 0..1) }
            }
            Ready::Isles(off, at, n) => if *n > 0 { p.set_bind_group(0, bind, &[*off]); p.set_pipeline(&pp.isle); p.set_vertex_buffer(0, s.stream.at(*at)); p.draw(0..4, 0..*n) },
            Ready::Galaxy(k, off) => {
                let b = &self.gals[k];
                p.set_bind_group(0, bind, &[*off]);
                p.set_vertex_buffer(0, b.buf.slice(..));
                let (a, c, d) = (b.n[0] as u32, (b.n[0] + b.n[1]) as u32, (b.n[0] + b.n[1] + b.n[2]) as u32);
                p.set_pipeline(&pp.cloud);
                s.sprites(p, a..c);
                p.set_pipeline(&pp.star);
                s.sprites(p, 0..a);
                if d > c { p.set_pipeline(&pp.dust); s.sprites(p, c..d) }
            }
        }
    }
}
impl Default for Deep { fn default() -> Self { Deep::new() } }
/// Direction and position helpers for a galaxy's disc: where `Galaxy::place` ends up in the frame the shader uses.
pub fn in_disc(g: &Galaxy, p: V3) -> V3 { let y = g.tilt; let x = y.any_perp(); let z = x.cross(y); x * p.x + y * p.y + z * p.z }
