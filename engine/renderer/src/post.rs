//! From linear light to the screen: occlusion, bloom, exposure, colour, antialiasing.

use crate::gpu::*;
use bytemuck::{Pod, Zeroable};
use wgpu::*;

/// Finishing touches chosen by the game.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub exposure: f32, pub bloom: f32, pub vignette: f32, pub grain: f32,
    /// Colour fringes towards the edges; strong while time runs backwards.
    pub fringe: f32,
    /// Pulls the picture towards (or away from) the middle.
    pub warp: f32,
    /// 1 is full colour, 0 is monochrome.
    pub color: f32, pub contrast: f32,
    pub tint: [f32; 3],
    /// Covers the picture with a colour; `w` is the amount.
    pub veil: [f32; 4],
    /// Strength of ambient occlusion; needs distances in the scene's alpha channel.
    pub ao: f32,
    /// Tangents of half the field of view.
    pub tan: [f32; 2],
    pub time: f32,
    /// How far the eye gets used to the dark or to glare: 0 not at all, 1 completely.
    pub adapt: f32,
}
impl Look {
    /// A calibrated solar filter. Glare depends on previous frames in the
    /// natural view and can appreciably fill in the shadow of a partial eclipse.
    pub fn solar_filter(tan: [f64; 2]) -> Self {
        Self {
            tan: tan.map(|v| v as f32),
            bloom: 0.,
            grain: 0.,
            vignette: 0.,
            ..Self::default()
        }
    }
}
impl Default for Look { fn default() -> Self { Look { adapt: 0.0, exposure: 1.0, bloom: 0.06, vignette: 0.25, grain: 0.012, fringe: 0.0, warp: 0.0, color: 1.0, contrast: 1.0, tint: [1.0; 3], veil: [0.0; 4], ao: 0.0, tan: [1.0; 2], time: 0.0 } } }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U { uv: [f32; 4], a: [f32; 4], b: [f32; 4], c: [f32; 4], d: [f32; 4], e: [f32; 4], f: [f32; 4] }

const LEVELS: usize = 5;
pub struct Targets {
    pub w: u32, pub h: u32, pub samples: u32,
    pub scene: TextureView, pub many: Option<TextureView>, pub depth: TextureView,
    bloom: Vec<(TextureView, u32, u32)>, ao: [TextureView; 2], ldr: TextureView,
    /// Copy of the finished picture for screens inside the game.
    pub shot: TextureView, pub shot_size: (u32, u32),
    /// Copy of the scene for passes that bend it.
    pub back: Option<TextureView>,
}
impl Targets {
    pub fn new(g: &Gpu, w: u32, h: u32, samples: u32) -> Targets {
        let t = TextureUsages::TEXTURE_BINDING;
        let hdr = g.caps.hdr;
        let (mut bw, mut bh) = (w, h);
        let bloom = (0..LEVELS).map(|_| { bw = (bw / 2).max(1); bh = (bh / 2).max(1); (g.target("bloom", bw, bh, hdr, 1, t), bw, bh) }).collect();
        let half = |n| g.target(n, w / 2, h / 2, TextureFormat::R8Unorm, 1, t);
        let k = (720.0 / w.max(h) as f32).min(1.0);
        let shot_size = ((w as f32 * k) as u32, (h as f32 * k) as u32);
        Targets {
            w, h, samples,
            scene: g.target("scene", w, h, hdr, 1, t), many: (samples > 1).then(|| g.target("scene ×4", w, h, hdr, samples, TextureUsages::empty())),
            depth: g.target("depth", w, h, DEPTH, samples, TextureUsages::empty()),
            bloom, ao: [half("ao"), half("ao blurred")], ldr: g.target("ldr", w, h, TextureFormat::Rgba8Unorm, 1, t),
            shot: g.target("shot", shot_size.0, shot_size.1, TextureFormat::Rgba8Unorm, 1, t), shot_size, back: None,
        }
    }
    /// Begins drawing the scene. The target is cleared to black, infinitely far away.
    pub fn scene<'e>(&self, e: &'e mut CommandEncoder, first: bool) -> RenderPass<'e> {
        let load = if first { LoadOp::Clear(Color { r: 0.0, g: 0.0, b: 0.0, a: 6.0e4 }) } else { LoadOp::Load };
        let (view, resolve) = match &self.many { Some(m) => (m, Some(&self.scene)), None => (&self.scene, None) };
        e.begin_render_pass(&RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: resolve, ops: Operations { load, store: StoreOp::Store } })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &self.depth, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Discard }), stencil_ops: Some(Operations { load: LoadOp::Clear(0), store: StoreOp::Discard }) }),
            ..Default::default()
        })
    }
}

pub struct Post {
    layout: BindGroupLayout, down: RenderPipeline, up: RenderPipeline, ao: RenderPipeline, blur: RenderPipeline, grade: RenderPipeline, last: RenderPipeline, direct: RenderPipeline, shot: RenderPipeline, copy: RenderPipeline,
    clamp: Sampler,
    binds: Option<Binds>,
}
struct Binds { key: (usize, u64), down: Vec<BindGroup>, up: Vec<BindGroup>, ao: BindGroup, blur: BindGroup, grade: BindGroup, last: BindGroup }
/// Which steps run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steps { pub bloom: bool, pub ao: bool, pub smooth: bool, pub shot: bool }

impl Post {
    pub(crate) fn forget_targets(&mut self) { self.binds = None }
    pub fn new(g: &Gpu) -> Post {
        let d = &g.device;
        let tex = |b| BindGroupLayoutEntry { binding: b, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None };
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("post"), entries: &[
            BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None }, count: None },
            BindGroupLayoutEntry { binding: 2, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Sampler(SamplerBindingType::Filtering), count: None },
            tex(10), tex(11), tex(12),
        ] });
        let pl = d.create_pipeline_layout(&PipelineLayoutDescriptor { label: Some("post"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let m = g.module("post", include_str!("../../../shaders/post.wgsl"));
        let mk = |fs: &str, format, add: bool| d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(fs), layout: Some(&pl),
            vertex: VertexState { module: &m, entry_point: Some(if fs == "grade" { "vs_grade" } else { "vs" }), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format, blend: add.then_some(BlendState { color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Add }, alpha: BlendComponent::REPLACE }), write_mask: ColorWrites::ALL })] }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
        });
        let (hdr, out) = (g.caps.hdr, g.config.format);
        let clamp = d.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });
        Post { down: mk("down", hdr, false), up: mk("up", hdr, true), ao: mk("ao", TextureFormat::R8Unorm, false), blur: mk("blur", TextureFormat::R8Unorm, false), grade: mk("grade", TextureFormat::Rgba8Unorm, false), last: mk("last", out, false), direct: mk("grade", out, false), shot: mk("last", TextureFormat::Rgba8Unorm, false), copy: mk("copy", hdr, false), layout, clamp, binds: None }
    }
    fn bind(&self, g: &Gpu, s: &Shared, a: &TextureView, b: &TextureView, c: &TextureView) -> BindGroup {
        let t = |k, v| BindGroupEntry { binding: k, resource: BindingResource::TextureView(v) };
        g.device.create_bind_group(&BindGroupDescriptor { label: Some("post"), layout: &self.layout, entries: &[
            BindGroupEntry { binding: 0, resource: BindingResource::Buffer(BufferBinding { buffer: s.uni.buf(), offset: 0, size: std::num::NonZeroU64::new(1024) }) },
            BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&self.clamp) }, t(10, a), t(11, b), t(12, c),
        ] })
    }
    /// Copies the scene so that a following pass can read it.
    pub fn snapshot(&self, g: &Gpu, s: &Shared, t: &mut Targets, off: u32, e: &mut CommandEncoder, extent: (u32, u32)) {
        let back = t.back.get_or_insert_with(|| g.target("scene copy", extent.0, extent.1, g.caps.hdr, 1, TextureUsages::TEXTURE_BINDING));
        let b = self.bind(g, s, &t.scene, &t.scene, &t.scene);
        let mut p = pass(e, "copy", back, LoadOp::Clear(Color::BLACK));
        p.set_pipeline(&self.copy);
        p.set_bind_group(0, &b, &[off]);
        p.draw(0..3, 0..1);
    }
    /// Uniform offsets for this frame. `used` is the part of the targets that holds the picture.
    pub fn prepare(&self, s: &mut Shared, t: &Targets, used: (u32, u32), look: &Look, steps: Steps) -> Vec<u32> {
        let (w, h) = (t.w as f32, t.h as f32);
        let full = [used.0 as f32 / w, used.1 as f32 / h];
        let mut u = U {
            uv: [full[0], full[1], 1.0 / w, 1.0 / h],
            a: [look.exposure, if steps.bloom { look.bloom } else { 0.0 }, look.vignette, look.grain],
            b: [look.fringe, look.warp, look.color, look.contrast],
            c: [look.tint[0], look.tint[1], look.tint[2], if steps.ao { look.ao } else { 0.0 }],
            d: look.veil,
            e: [look.tan[0], look.tan[1], look.time.rem_euclid(64.0), used.0 as f32 / used.1.max(1) as f32],
            f: [if steps.bloom { look.adapt } else { 0.0 }, 0.0, 0.0, 0.0],
        };
        let mut v = vec![s.uniform(&u)];
        // Each bloom level reads the one above it.
        let mut size = (t.w, t.h);
        for b in &t.bloom { u.uv = [full[0], full[1], 1.0 / size.0 as f32, 1.0 / size.1 as f32]; v.push(s.uniform(&u)); size = (b.1, b.2); }
        u.uv = [full[0], full[1], 1.0 / size.0 as f32, 1.0 / size.1 as f32];
        v.push(s.uniform(&u));
        v
    }
    #[allow(clippy::too_many_arguments)]
    /// Runs every step and leaves the last pass open on `out`, ready for the interface.
    pub fn run<'e>(&mut self, g: &Gpu, s: &Shared, t: &Targets, used: (u32, u32), steps: Steps, off: &[u32], epoch: u64, e: &'e mut CommandEncoder, out: &TextureView, window: [f32; 4]) -> RenderPass<'e> {
        let key = (&raw const *t as usize ^ (t.w as usize) << 20 ^ t.h as usize, epoch);
        if self.binds.as_ref().is_none_or(|b| b.key != key) {
            let mut down = vec![self.bind(g, s, &t.scene, &t.scene, &t.scene)];
            for i in 0..LEVELS - 1 { down.push(self.bind(g, s, &t.bloom[i].0, &t.scene, &t.scene)) }
            let up = (0..LEVELS - 1).map(|i| self.bind(g, s, &t.bloom[i + 1].0, &t.scene, &t.scene)).collect();
            self.binds = Some(Binds { key, down, up, ao: self.bind(g, s, &t.scene, &t.scene, &t.scene), blur: self.bind(g, s, &t.scene, &t.ao[0], &t.scene), grade: self.bind(g, s, &t.scene, &t.bloom[0].0, &t.ao[1]), last: self.bind(g, s, &t.ldr, &t.ldr, &t.ldr) });
        }
        let b = self.binds.as_ref().unwrap();
        let part = |w: u32, h: u32| ((w as f32 * used.0 as f32 / t.w as f32).ceil(), (h as f32 * used.1 as f32 / t.h as f32).ceil());
        let go = |p: &mut RenderPass, pipe: &RenderPipeline, bind: &BindGroup, off: u32, size: Option<(f32, f32)>| { p.set_pipeline(pipe); p.set_bind_group(0, bind, &[off]); if let Some(s) = size { p.set_viewport(0.0, 0.0, s.0, s.1, 0.0, 1.0) } p.draw(0..3, 0..1) };
        if steps.ao {
            for (pipe, bind, to) in [(&self.ao, &b.ao, &t.ao[0]), (&self.blur, &b.blur, &t.ao[1])] { let mut p = pass(e, "ao", to, LoadOp::Clear(Color::WHITE)); go(&mut p, pipe, bind, off[0], Some(part(t.w / 2, t.h / 2))) }
        }
        if steps.bloom {
            for (i, l) in t.bloom.iter().enumerate() { let mut p = pass(e, "bloom down", &l.0, LoadOp::Clear(Color::BLACK)); go(&mut p, &self.down, &b.down[i], off[1 + i], Some(part(l.1, l.2))) }
            for i in (0..LEVELS - 1).rev() { let l = &t.bloom[i]; let mut p = pass(e, "bloom up", &l.0, LoadOp::Load); go(&mut p, &self.up, &b.up[i], off[(3 + i).min(LEVELS + 1)], Some(part(l.1, l.2))) }
        }
        if steps.smooth || steps.shot {
            { let mut p = pass(e, "grade", &t.ldr, LoadOp::Clear(Color::BLACK)); go(&mut p, &self.grade, &b.grade, off[0], Some((used.0 as f32, used.1 as f32))) }
            if steps.shot { let mut p = pass(e, "shot", &t.shot, LoadOp::Clear(Color::BLACK)); go(&mut p, &self.shot, &b.last, off[0], None) }
            let mut p = pass(e, "last", out, LoadOp::Clear(Color::BLACK));
            p.set_viewport(window[0], window[1], window[2], window[3], 0.0, 1.0);
            go(&mut p, &self.last, &b.last, off[0], None);
            p
        } else {
            let mut p = pass(e, "grade", out, LoadOp::Clear(Color::BLACK));
            p.set_viewport(window[0], window[1], window[2], window[3], 0.0, 1.0);
            go(&mut p, &self.direct, &b.grade, off[0], None);
            p
        }
    }
}
