//! Star systems, the painted sky and black holes that bend it.

use crate::{deep::{Cam, Camera, Deep}, gpu::*, post::Post, post::Targets};
use bytemuck::{Pod, Zeroable};
use inf_core::{Quat, V3};
use wgpu::*;

mod batch;
mod dust;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod images;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod corona;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod atlas;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod optics;

const _: () = assert!(size_of::<Inst>() == batch::STRIDE as usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Ground, Gas, Bare, Star }
/// One ball. Positions and lengths are in the unit of the layer.
#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub kind: Kind, pub pos: V3, pub radius: f64, /** From the body's own frame to the world's. */ pub spin: Quat,
    /// Layer of the chart texture for `Kind::Ground`.
    pub chart: u32, pub seed: f32,
    /// Colour as seen from afar. `power` is the brightness of a star, or how hot the ground glows, from 0 to 1.
    pub tint: [f32; 3], pub temp: f32, pub power: f32,
    /// Scattering colour times density, and scale height over radius. For gas: the second colour of its bands.
    pub air: [f32; 3], pub scale: f32, pub cloud: f32, pub cloud_tint: [f32; 3],
    /// Inner and outer edge in radii, hue, density (0 for none).
    pub ring: [f32; 4],
}
#[derive(Clone, Copy, Debug)]
pub struct Sun { pub pos: V3, pub color: [f32; 3], pub bright: f32 }
/// A black hole: horizon radius, the axis of its disc of gas, and how bright that is.
#[derive(Clone, Copy, Debug)]
pub struct Hole { pub pos: V3, pub horizon: f64, pub axis: V3, pub glow: f32 }
/// A line from `a` to `b`; `fade` is the opacity at `b` relative to `a`.
#[derive(Clone, Copy, Debug)]
pub struct Line { pub a: V3, pub b: V3, pub width: f32, pub fade: f32, pub color: [f32; 4] }
/// A point of light. With an opacity below [`HAZE`] it is a wide faint veil instead.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Speck { pub pos: [f32; 3], pub tint: [u8; 4] }

#[derive(Clone, Copy, Debug)]
pub struct SpaceView<'a> {
    pub cam: Camera, pub fade: f32, /** Shapes the depth curve; about the closest thing worth separating. */ pub near: f64, pub far: f64,
    pub balls: &'a [Ball], pub suns: [Option<Sun>; 2], pub hole: Option<Hole>, pub lines: &'a [Line],
    /// Positions relative to the camera already.
    pub specks: &'a [Speck], pub speck_size: f32,
    pub sky: f32, pub sky_turn: Quat, /** The stars of the galaxy around us, sharper than the painted sky has them. */ pub stars: Option<crate::deep::GalaxyView>, /** Chart layer of the planet whose life map is loaded. */ pub living: Option<u32>, /** How strongly the lands of its nations are coloured. */ pub realm: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U { c: Cam, suns: [[f32; 4]; 4], hole: [f32; 4], disc: [f32; 4], more: [f32; 4], sky: [f32; 4], extra: [f32; 4] }
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Inst { at: [f32; 4], axis: [f32; 4], look: [f32; 4], air: [f32; 4], ring: [f32; 4], tint: [f32; 4] }
/// Specks fainter than this are haze.
pub const HAZE: u8 = 25;
static BALL: [VertexAttribute; 6] = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4];
static LINE: [VertexAttribute; 3] = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
static DUST: [VertexAttribute; 2] = vertex_attr_array![0 => Float32x3, 1 => Unorm8x4];

struct Pipes { planet: RenderPipeline, star: RenderPipeline, ring: RenderPipeline, line: RenderPipeline, dust: RenderPipeline, sky: RenderPipeline, clear: RenderPipeline, lens: RenderPipeline, samples: u32 }
pub struct Space { atlas_epoch: u64, module: Option<ShaderModule>, pipes: Option<Pipes>, charts: Option<Charts>, sky: Option<SkyCube>, bind: Option<(u64, BindGroup)>,
    #[cfg(test)] reference: bool,
    #[cfg(test)] draws: std::sync::atomic::AtomicUsize,
}
struct Charts { tex: Texture, layers: u32 }
/// Side of the squares in which the sky is painted.
const TILE: u32 = 128;
struct SkyCube { size: u32, faces: Vec<TextureView>, depth: TextureView, key: u64, todo: usize }
/// Where things went in this frame's buffers.
pub struct Ready { off: u32, items: Vec<batch::Item>, front: usize, lines: (u32, u32), dust: [(u32, u32); 2], sky: bool, lens: bool }

pub const CHART: usize = 384;
pub const CHARTS: u32 = 24;
const MIPS: u32 = 5;
/// Right, up and back of the camera that paints each face of a cube map (mirrored, as cube maps are).
pub fn face_axes(i: usize) -> [V3; 3] {
    let (x, y, z) = (V3::X, V3::Y, V3::Z);
    match i { 0 => [-z, y, -x], 1 => [z, y, x], 2 => [x, -z, -y], 3 => [x, z, y], 4 => [x, y, -z], _ => [-x, y, z] }
}

impl Space {
    pub(crate) fn forget_screen(&mut self) { self.bind = None }
    /// The index of a planet chart is valid only for this lifetime of
    /// the atlas. A shared-uniform rebind does not change this number.
    pub fn atlas_epoch(&self) -> u64 { self.atlas_epoch }

    /// Allocated cube face size and array layers. Zero means absent.
    pub fn atlas_size(&self) -> (u32, u32) {
        (self.sky.as_ref().map_or(0, |c| c.size), self.charts.as_ref().map_or(0, |c| c.layers))
    }

    pub(crate) fn drop_atlas(&mut self) -> bool {
        if self.sky.is_none() && self.charts.is_none() { return false }
        self.sky = None;
        self.charts = None;
        self.atlas_epoch = self.atlas_epoch.wrapping_add(1);
        true
    }

    pub fn new() -> Space { Space { atlas_epoch: 0, module: None, pipes: None, charts: None, sky: None, bind: None,
        #[cfg(test)] reference: false,
        #[cfg(test)] draws: Default::default(),
    } }
    fn pipes(&mut self, g: &Gpu, s: &Shared, samples: u32) {
        if self.pipes.as_ref().is_some_and(|p| p.samples == samples) { return }
        let m = self.module.get_or_insert_with(|| g.modules("space", &[include_str!("../../../shaders/air.wgsl"), include_str!("../../../shaders/photon.wgsl"), include_str!("../../../shaders/space.wgsl")]));
        let (ball, line, dust) = ([vertex(&BALL, batch::STRIDE as usize, true)], [vertex(&LINE, 48, true)], [vertex(&DUST, 16, true)]);
        let le = CompareFunction::LessEqual;
        let on = |name, vs, fs, buffers, blend, depth, strip| Pipe { buffers, format: Some(g.caps.hdr), samples, blend, depth: Some(depth), strip, ..Pipe::new(name, m, vs, fs) }.build(g, s);
        self.pipes = Some(Pipes {
            planet: on("planet", "vs_planet", "fs_planet", &ball, Blend::Over, (true, le), true), star: on("star", "vs_star", "fs_star", &ball, Blend::Over, (false, le), true),
            ring: on("ring", "vs_ring", "fs_ring", &ball, Blend::Over, (false, le), true), line: on("line", "vs_line", "fs_line", &line, Blend::Add, (false, le), true), dust: on("specks", "vs_dust", "fs_dust", &dust, Blend::Add, (false, le), true),
            sky: on("sky", "vs_full", "fs_sky", &[], Blend::Add, (false, CompareFunction::Always), false), clear: on("clear depth", "vs_full", "fs_clear", &[], Blend::Hidden, (true, CompareFunction::Always), false),
            lens: on("lens", "vs_lens", "fs_lens", &[], Blend::Off, (false, CompareFunction::Always), true), samples,
        });
    }
    /// Loads the picture of a planet's surface, `CHART` × `CHART / 2` texels of sRGB-like colour.
    pub fn add_chart(&mut self, g: &Gpu, s: &mut Shared, layer: u32, map: &[[u8; 4]]) {
        let c = self.charts.get_or_insert_with(|| {
            let tex = g.device.create_texture(&TextureDescriptor { label: Some("charts"), size: Extent3d { width: CHART as u32, height: CHART as u32 / 2, depth_or_array_layers: CHARTS }, mip_level_count: MIPS, sample_count: 1, dimension: TextureDimension::D2, format: TextureFormat::Rgba8Unorm, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: Some(TextureViewDimension::D2Array) });
            s.views.charts = tex.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
            Charts { tex, layers: CHARTS }
        });
        if layer >= c.layers { return }
        let (mut w, mut h, mut d) = (CHART, CHART / 2, map.to_vec());
        for m in 0..MIPS {
            g.queue.write_texture(TexelCopyTextureInfo { texture: &c.tex, mip_level: m, origin: Origin3d { x: 0, y: 0, z: layer }, aspect: TextureAspect::All }, bytemuck::cast_slice(&d), TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w as u32 * 4), rows_per_image: Some(h as u32) }, Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 });
            let (nw, nh) = (w / 2, h / 2);
            d = (0..nw * nh).map(|i| { let (x, y) = (i % nw * 2, i / nw * 2); core::array::from_fn(|k| ((d[y * w + x][k] as u32 + d[y * w + x + 1][k] as u32 + d[(y + 1) * w + x][k] as u32 + d[(y + 1) * w + x + 1][k] as u32 + 2) / 4) as u8) }).collect();
            (w, h) = (nw, nh);
        }
        s.rebind(g);
    }
    /// Paints the sky as seen from inside a galaxy, a few squares of 128 pixels per call, so that no
    /// frame has to wait for it. Returns true when all six faces are done.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_sky(&mut self, g: &Gpu, s: &mut Shared, deep: &mut Deep, key: u64, galaxy: u64, eye: V3, time: f64, band: f32, size: u32, squares: u32) -> bool {
        if self.sky.as_ref().is_none_or(|c| c.size != size) {
            let t = g.texture_as("sky", (size, size, 6), TextureDimension::D2, g.caps.hdr, TextureUsages::RENDER_ATTACHMENT, Some(TextureViewDimension::Cube));
            s.views.sky = t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..Default::default() });
            let faces = (0..6).map(|i| t.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2), base_array_layer: i, array_layer_count: Some(1), ..Default::default() })).collect();
            self.sky = Some(SkyCube { size, faces, depth: g.target("sky depth", size, size, DEPTH, 1, TextureUsages::empty()), key: 0, todo: 0 });
            s.rebind(g);
        }
        let c = self.sky.as_mut().unwrap();
        if c.key != key { c.key = key; c.todo = 0 }
        let cuts = size.div_ceil(TILE);
        let all = (6 * cuts * cuts) as usize;
        if c.todo >= all { return true }
        let i = c.todo / (cuts * cuts) as usize;
        let from = c.todo as u32 % (cuts * cuts);
        let to = (from + squares).min(cuts * cuts);
        let cam = Camera { eye, axes: face_axes(i), tan: [1.0, 1.0], time: 0.0 };
        let mut view = |bright, key_light| deep.prepare_galaxy(g, s, &crate::deep::GalaxyView { key: galaxy, cam, fade: 1.0, time, bright, key_light, stars: 1.0 }, (size, size), 1);
        let (Some(b), Some(r)) = (view(band, true), view(0.6, false)) else { return false };
        s.flush(g);
        let mut e = g.device.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("sky"), color_attachments: &[Some(RenderPassColorAttachment { view: &c.faces[i], depth_slice: None, resolve_target: None, ops: Operations { load: if from == 0 { LoadOp::Clear(Color::BLACK) } else { LoadOp::Load }, store: StoreOp::Store } })], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &c.depth, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Discard }), stencil_ops: Some(Operations { load: LoadOp::Clear(0), store: StoreOp::Discard }) }), ..Default::default() });
            for k in from..to {
                p.set_scissor_rect(k % cuts * TILE, k / cuts * TILE, TILE.min(size - k % cuts * TILE), TILE.min(size - k / cuts * TILE));
                deep.draw_band(&s.plain, &mut p, &b, 1);
            }
            if to == cuts * cuts { p.set_scissor_rect(0, 0, size, size); deep.draw_stars(s, &s.plain, &mut p, &r, 1) }
        }
        g.queue.submit([e.finish()]);
        c.todo += (to - from) as usize;
        c.todo >= all
    }
    pub fn prepare(&mut self, g: &Gpu, s: &mut Shared, v: &SpaceView, size: (u32, u32), part: [f32; 2], samples: u32, steps: u32) -> Ready {
        self.pipes(g, s, samples);
        let eye = v.cam.eye;
        let q4 = |q: Quat| [q.x as f32, q.y as f32, q.z as f32, q.w as f32];
        let mut suns = [[0.0; 4]; 4];
        for (i, x) in v.suns.iter().enumerate() { if let Some(x) = x { let p = (x.pos - eye).f32(); suns[i * 2] = [p[0], p[1], p[2], x.bright]; suns[i * 2 + 1] = [x.color[0], x.color[1], x.color[2], 0.0] } }
        let (mut hole, mut disc, mut lens, mut reach) = ([0.0; 4], [0.0; 4], false, 1.0);
        if let Some(h) = &v.hole {
            let p = ((h.pos - eye) / h.horizon).f32();
            let far = (h.pos - eye).len() / h.horizon;
            // Out to where the bending would move the picture by about a pixel.
            let px = 2.0 * v.cam.tan[1] / size.1 as f64;
            reach = (2.0 / px).clamp(12.0, 60.0) as f32;
            hole = [p[0], p[1], p[2], h.horizon as f32];
            disc = [h.axis.x as f32, h.axis.y as f32, h.axis.z as f32, h.glow];
            lens = 13.0 / far > px * 0.8;
        }
        let u = U { c: v.cam.gpu(size, v.fade, v.near, v.far), suns, hole, disc, more: [steps as f32, reach, v.sky, v.living.map_or(0.0, |l| l as f32 + 1.0)], sky: q4(v.sky_turn), extra: [part[0], part[1], v.speck_size, v.realm] };
        let off = s.uniform(&u);
        // Far to near; what lies in front of a black hole is drawn after it.
        let mut order: Vec<(f64, usize)> = v.balls.iter().enumerate().map(|(i, b)| ((b.pos - eye).len(), i)).collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        let edge = v.hole.map_or(-1.0, |h| (h.pos - eye).len());
        let front = order.iter().position(|o| o.0 < edge).unwrap_or(order.len());
        let mut items = Vec::with_capacity(order.len());
        for (_, i) in &order {
            let b = &v.balls[*i];
            let r = b.radius;
            let p = ((b.pos - eye) / r).f32();
            let star = b.kind == Kind::Star;
            let ring = if b.ring[3] > 0.0 { b.ring } else { [b.cloud_tint[0], b.cloud_tint[1], b.cloud_tint[2], 0.0] };
            let one = Inst { at: [p[0], p[1], p[2], r as f32], axis: q4(b.spin), look: [match b.kind { Kind::Ground => 0.0, Kind::Gas => 1.0, Kind::Bare => 2.0, Kind::Star => 3.0 }, b.chart as f32, b.seed, if star { b.temp } else { b.scale }], air: [b.air[0], b.air[1], b.air[2], b.cloud], ring, tint: [b.tint[0], b.tint[1], b.tint[2], b.power] };
            items.push((star, s.stream.push(&[one]), b.ring[3] > 0.0));
        }
        let lines: Vec<[f32; 12]> = v.lines.iter().map(|l| { let (a, b) = ((l.a - eye).f32(), (l.b - eye).f32()); [a[0], a[1], a[2], l.width, b[0], b[1], b[2], l.fade, l.color[0], l.color[1], l.color[2], l.color[3]] }).collect();
        Ready { off, items, front, lines: (s.stream.push(&lines), lines.len() as u32), dust: dust::upload(&mut s.stream, v, lens), sky: v.sky > 0.0 && self.sky.is_some(), lens }
    }
    /// Whether this view needs the scene drawn so far as a picture.
    pub fn needs_copy(r: &Ready) -> bool { r.lens }
    /// Clears the depth and draws the painted sky.
    pub fn draw_sky(&self, s: &Shared, p: &mut RenderPass, r: &Ready) {
        let Some(pp) = &self.pipes else { return };
        p.set_bind_group(0, &s.main, &[r.off]);
        p.set_pipeline(&pp.clear);
        p.draw(0..3, 0..1);
        if r.sky { p.set_pipeline(&pp.sky); p.draw(0..3, 0..1) }
    }
    /// Everything behind the black hole, or simply everything if there is none.
    pub fn draw(&self, s: &Shared, p: &mut RenderPass, r: &Ready) {
        let Some(pp) = &self.pipes else { return };
        p.set_bind_group(0, &s.main, &[r.off]);
        self.balls(s, p, r, pp, 0..if r.lens { r.front } else { r.items.len() });
        if r.lens { self.dust(s, p, r.dust[0], pp) } else { self.rest(s, p, r, pp) }
    }
    fn balls(&self, s: &Shared, p: &mut RenderPass, r: &Ready, pp: &Pipes, range: std::ops::Range<usize>) {
        #[cfg(test)]
        if self.reference {
            for &(star, off, ring) in &r.items[range] {
                p.set_vertex_buffer(0, s.stream.at(off));
                p.set_pipeline(if star { &pp.star } else { &pp.planet });
                p.draw(0..4, 0..1);
                if ring { p.set_pipeline(&pp.ring); p.draw(0..4, 0..1) }
                self.draws.fetch_add(1 + usize::from(ring), std::sync::atomic::Ordering::Relaxed);
            }
            return;
        }
        // Each instance carries its own spin, surface and lighting. A lens
        // samples a copy of the distant half, so never group across this range.
        for run in batch::runs(&r.items[range], true) {
            p.set_vertex_buffer(0, s.stream.at(run.offset));
            p.set_pipeline(if run.star { &pp.star } else { &pp.planet });
            p.draw(0..4, 0..run.count);
            if let Some(off) = run.ring {
                if off != run.offset { p.set_vertex_buffer(0, s.stream.at(off)) }
                p.set_pipeline(&pp.ring);
                p.draw(0..4, 0..1);
            }
            #[cfg(test)]
            self.draws.fetch_add(1 + usize::from(run.ring.is_some()), std::sync::atomic::Ordering::Relaxed);
        }
    }
    fn dust(&self, s: &Shared, p: &mut RenderPass, (offset, n): (u32, u32), pp: &Pipes) {
        if n > 0 { p.set_pipeline(&pp.dust); p.set_vertex_buffer(0, s.stream.at(offset)); p.draw(0..4, 0..n) }
    }
    fn rest(&self, s: &Shared, p: &mut RenderPass, r: &Ready, pp: &Pipes) {
        self.dust(s, p, r.dust[1], pp);
        if r.lines.1 > 0 { p.set_pipeline(&pp.line); p.set_vertex_buffer(0, s.stream.at(r.lines.0)); p.draw(0..4, 0..r.lines.1) }
    }
    /// The hole itself, reading the copied scene, and whatever is in front of it.
    pub fn draw_lens(&mut self, g: &Gpu, s: &Shared, t: &Targets, epoch: u64, p: &mut RenderPass, r: &Ready) {
        let Some(back) = &t.back else { return };
        if self.bind.as_ref().is_none_or(|b| b.0 != epoch) { self.bind = Some((epoch, s.with_screen(g, back))) }
        let pp = self.pipes.as_ref().unwrap();
        p.set_bind_group(0, &self.bind.as_ref().unwrap().1, &[r.off]);
        p.set_pipeline(&pp.lens);
        p.draw(0..4, 0..1);
        p.set_bind_group(0, &s.main, &[r.off]);
        self.balls(s, p, r, pp, r.front..r.items.len());
        self.rest(s, p, r, pp);
    }
    /// Copies what has been drawn, for `draw_lens`.
    pub fn copy(&self, post: &Post, g: &Gpu, s: &Shared, t: &mut Targets, e: &mut CommandEncoder, r: &Ready, extent: (u32, u32)) { post.snapshot(g, s, t, r.off, e, extent) }
}
impl Default for Space { fn default() -> Self { Space::new() } }
