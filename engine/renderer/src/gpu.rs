//! Device, shared resources and the small helpers every pass uses.
//!
//! The lowest common denominator is WebGL 2: no storage buffers, no compute. All passes share one
//! bind-group layout, so switching pipelines never needs a new layout, and one uniform buffer
//! with dynamic offsets, so nothing is allocated while a frame is drawn.

use bytemuck::Pod;
use std::sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering}};
use wgpu::*;

pub const DEPTH: TextureFormat = TextureFormat::Depth24PlusStencil8;
const WINDOW: u64 = 1024;

#[derive(Clone, Debug)]
pub struct Caps { /** Colour format of the scene: half floats where possible. */ pub hdr: TextureFormat, pub gl: bool, pub compute: bool, pub msaa: bool, pub name: String, pub backend: String, pub max_texture: u32 }

pub struct Gpu {
    pub device: Device, pub queue: Queue,
    pub surface: Option<Surface<'static>>, pub config: SurfaceConfiguration,
    pub caps: Caps, lost: Arc<AtomicBool>, adapter: Adapter, /** Pictures that have been handed over but are not finished; counted only where nobody else holds us back. */ flying: Option<Arc<AtomicU32>>,
}
impl Gpu {
    /// Whether the system has taken the device away. Nothing can be drawn with it any more.
    pub fn lost(&self) -> bool { self.lost.load(Ordering::Relaxed) }
    /// Hands over the work of a picture. Windows of the system hold back whoever draws faster than
    /// they can show; a browser's WebGPU takes everything, and the queue grows without a word.
    pub fn hand_over(&self, work: CommandBuffer) {
        self.queue.submit([work]);
        let Some(f) = self.flying.clone() else { return };
        f.fetch_add(1, Ordering::Relaxed);
        self.queue.on_submitted_work_done(move || { f.fetch_sub(1, Ordering::Relaxed); });
    }
    /// Whether the device still has more to do than it should. Whoever draws now only waits longer.
    pub fn behind(&self) -> bool { self.flying.as_ref().is_some_and(|f| f.load(Ordering::Relaxed) >= 2) }
    pub async fn new(instance: &Instance, surface: Option<Surface<'static>>, w: u32, h: u32) -> Result<Gpu, String> {
        let adapter = instance.request_adapter(&RequestAdapterOptions { compatible_surface: surface.as_ref(), power_preference: PowerPreference::HighPerformance, ..Default::default() }).await.map_err(|e| format!("没有可用的图形适配器：{e}"))?;
        Gpu::with(adapter, surface, w, h).await
    }
    /// The same on a chip that has been chosen already.
    pub async fn with(adapter: Adapter, surface: Option<Surface<'static>>, w: u32, h: u32) -> Result<Gpu, String> {
        let info = adapter.get_info();
        let gl = info.backend == Backend::Gl;
        let base = if gl { Limits::downlevel_webgl2_defaults() } else { Limits::downlevel_defaults() };
        let limits = base.using_resolution(adapter.limits());
        let max_texture = limits.max_texture_dimension_2d;
        let (device, queue) = adapter.request_device(&DeviceDescriptor { required_limits: limits, ..Default::default() }).await.map_err(|e| format!("无法创建图形设备：{e}"))?;
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        device.set_device_lost_callback(move |why, text| { // A browser also says "destroyed" when it was its own graphics process that gave up.
            if why != DeviceLostReason::Destroyed || cfg!(target_arch = "wasm32") { log::warn!("图形设备丢失：{text}"); flag.store(true, Ordering::Relaxed) } });
        // A faulty draw call should cost a picture, not the game.
        device.on_uncaptured_error(Arc::new(|e: Error| log::error!("图形错误：{e}")));
        let f = adapter.get_texture_format_features(TextureFormat::Rgba16Float);
        let ok = f.allowed_usages.contains(TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING) && f.flags.contains(TextureFormatFeatureFlags::BLENDABLE | TextureFormatFeatureFlags::FILTERABLE);
        let hdr = if ok { TextureFormat::Rgba16Float } else { TextureFormat::Rgba8Unorm };
        let caps = Caps { hdr, gl, compute: !gl && adapter.get_downlevel_capabilities().flags.contains(DownlevelFlags::COMPUTE_SHADERS), msaa: ok && f.flags.contains(TextureFormatFeatureFlags::MULTISAMPLE_X4 | TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE), name: info.name.clone(), backend: format!("{:?}", info.backend), max_texture };
        let mut config = SurfaceConfiguration { usage: TextureUsages::RENDER_ATTACHMENT, format: TextureFormat::Rgba8Unorm, width: w.max(1), height: h.max(1), present_mode: PresentMode::AutoVsync, desired_maximum_frame_latency: 2, alpha_mode: CompositeAlphaMode::Auto, view_formats: vec![], color_space: Default::default() };
        if let Some(s) = &surface {
            config = s.get_default_config(&adapter, w.max(1), h.max(1)).ok_or("画布无法用于这个图形设备")?;
            // The last shader writes display-ready values, so prefer a format that stores them as they are.
            let all = s.get_capabilities(&adapter).formats;
            let plain = config.format.remove_srgb_suffix();
            if all.contains(&plain) { config.format = plain } else if let Some(f) = all.iter().find(|f| matches!(f, TextureFormat::Rgba8Unorm | TextureFormat::Bgra8Unorm)) { config.format = *f }
            s.configure(&device, &config);
        }
        log::info!("图形：{} / {} / 画布 {:?} / 场景 {:?}", caps.backend, caps.name, config.format, hdr);
        Ok(Gpu { device, queue, surface, config, caps, lost, adapter, flying: (info.backend == Backend::BrowserWebGpu).then(Default::default) })
    }
    /// The window goes away for a while, as when a phone shows another program. All else stays.
    pub fn detach(&mut self) { self.surface = None }
    /// Another window takes the place of the old one.
    pub fn attach(&mut self, s: Surface<'static>, w: u32, h: u32) -> Result<(), String> {
        if !s.get_capabilities(&self.adapter).formats.contains(&self.config.format) { return Err("新的窗口不能用原来的格式".into()) }
        (self.config.width, self.config.height) = (w.clamp(1, self.caps.max_texture), h.clamp(1, self.caps.max_texture));
        s.configure(&self.device, &self.config);
        self.surface = Some(s);
        Ok(())
    }
    /// A device without a window, for tests and screenshots.
    pub async fn headless(w: u32, h: u32) -> Result<Gpu, String> {
        // Tests and tools have nobody else to tell about mistakes.
        if log::set_logger(&Loud).is_ok() { log::set_max_level(log::LevelFilter::Warn) }
        let mut d = InstanceDescriptor::new_without_display_handle();
        d.backends = Backends::PRIMARY | Backends::GL;
        Gpu::new(&Instance::new(d), None, w, h).await
    }
    /// A texture to draw a picture into, and the way to read it back as RGBA bytes.
    pub fn canvas(&self) -> Texture {
        self.device.create_texture(&TextureDescriptor { label: Some("canvas"), size: Extent3d { width: self.config.width, height: self.config.height, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: self.config.format, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC, view_formats: &[], texture_binding_view_dimension: None })
    }
    /// Sprites that never change, as plain triangles: every record is stored once for each corner.
    /// One instance per sprite would need a quarter of the memory, but to begin an instance costs
    /// software renderers, and many chips in phones, far more than to draw its two triangles.
    pub fn sprites(&self, name: &str, records: &[u8], stride: usize) -> Buffer {
        let mut v = Vec::with_capacity(records.len() * 4);
        for r in records.chunks_exact(stride) { for _ in 0..4 { v.extend_from_slice(r) } }
        self.buffer(name, &v, BufferUsages::VERTEX)
    }
    /// Copies a picture into memory the processor can read; also returns the length of its rows.
    fn fetch(&self, t: &Texture) -> (Buffer, u32) {
        let (w, h) = (t.width(), t.height());
        let row = (w * 4).next_multiple_of(256);
        let b = self.device.create_buffer(&BufferDescriptor { label: None, size: (row * h) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = self.device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(t.as_image_copy(), TexelCopyBufferInfo { buffer: &b, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } }, Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        self.queue.submit([e.finish()]);
        (b, row)
    }
    /// The pixels of a picture as RGBA, without waiting: a browser does not let one wait.
    #[cfg(target_arch = "wasm32")]
    pub fn read_soon(&self, t: &Texture, f: impl FnOnce(Vec<u8>) + 'static) {
        let (w, h, swap) = (t.width() as usize, t.height() as usize, swapped(t));
        let (b, row) = self.fetch(t);
        let c = b.clone();
        b.slice(..).map_async(MapMode::Read, move |r| {
            let Some(d) = r.ok().and_then(|_| c.slice(..).get_mapped_range().ok()) else { return f(vec![]) };
            let mut v: Vec<u8> = (0..h).flat_map(|y| d[y * row as usize..][..w * 4].to_vec()).collect();
            if swap { for p in v.chunks_exact_mut(4) { p.swap(0, 2) } }
            f(v)
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(&self, t: &Texture) -> Vec<u8> {
        let (w, h) = (t.width(), t.height());
        let (b, row) = self.fetch(t);
        let s = b.slice(..);
        s.map_async(MapMode::Read, |r| r.expect("读回失败"));
        self.device.poll(PollType::wait_indefinitely()).expect("读回失败");
        let d = s.get_mapped_range().expect("读回失败");
        let mut v: Vec<u8> = (0..h as usize).flat_map(|y| d[y * row as usize..][..w as usize * 4].to_vec()).collect();
        // Windows and phones like to store blue first.
        if swapped(t) { for p in v.chunks_exact_mut(4) { p.swap(0, 2) } }
        v
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.clamp(1, self.caps.max_texture), h.clamp(1, self.caps.max_texture));
        if (w, h) == (self.config.width, self.config.height) { return }
        self.config.width = w;
        self.config.height = h;
        if let Some(s) = &self.surface { s.configure(&self.device, &self.config) }
    }
    pub fn module(&self, name: &str, src: &str) -> ShaderModule { self.modules(name, &[src]) }
    /// A shader made of several files; the common part always comes first.
    pub fn modules(&self, name: &str, src: &[&str]) -> ShaderModule {
        let full = [include_str!("../../../shaders/common.wgsl"), &src.concat()].concat();
        self.device.create_shader_module(ShaderModuleDescriptor { label: Some(name), source: ShaderSource::Wgsl(full.into()) })
    }
    pub fn target(&self, name: &str, w: u32, h: u32, format: TextureFormat, samples: u32, usage: TextureUsages) -> TextureView {
        self.device.create_texture(&TextureDescriptor { label: Some(name), size: Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: TextureDimension::D2, format, usage: usage | TextureUsages::RENDER_ATTACHMENT, view_formats: &[], texture_binding_view_dimension: None }).create_view(&Default::default())
    }
    pub fn texture(&self, name: &str, size: (u32, u32, u32), dim: TextureDimension, format: TextureFormat, usage: TextureUsages) -> Texture { self.texture_as(name, size, dim, format, usage, None) }
    /// OpenGL decides once and for all whether a texture is an array or a cube, so shaders that
    /// want one of these have to say so here.
    pub fn texture_as(&self, name: &str, size: (u32, u32, u32), dim: TextureDimension, format: TextureFormat, usage: TextureUsages, seen: Option<TextureViewDimension>) -> Texture {
        self.device.create_texture(&TextureDescriptor { label: Some(name), size: Extent3d { width: size.0, height: size.1, depth_or_array_layers: size.2 }, mip_level_count: 1, sample_count: 1, dimension: dim, format, usage: usage | TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: seen })
    }
    /// Uploads a rectangle of texels; `bpp` is bytes per texel.
    pub fn upload(&self, t: &Texture, origin: (u32, u32, u32), size: (u32, u32, u32), bpp: u32, data: &[u8]) {
        upload(&self.queue, t, origin, size, bpp, data);
    }
    pub fn buffer(&self, name: &str, data: &[u8], usage: BufferUsages) -> Buffer {
        let b = self.device.create_buffer(&BufferDescriptor { label: Some(name), size: (data.len() as u64).next_multiple_of(4).max(16), usage: usage | BufferUsages::COPY_DST, mapped_at_creation: false });
        if !data.is_empty() { self.queue.write_buffer(&b, 0, &pad(data)) }
        b
    }
}
pub(crate) fn upload(queue: &Queue, t: &Texture, origin: (u32, u32, u32), size: (u32, u32, u32), bpp: u32, data: &[u8]) {
    queue.write_texture(TexelCopyTextureInfo { texture: t, mip_level: 0, origin: Origin3d { x: origin.0, y: origin.1, z: origin.2 }, aspect: TextureAspect::All }, data, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.0 * bpp), rows_per_image: Some(size.1) }, Extent3d { width: size.0, height: size.1, depth_or_array_layers: size.2 });
}
struct Loud;
impl log::Log for Loud {
    fn enabled(&self, m: &log::Metadata) -> bool { m.level() <= log::Level::Warn }
    fn log(&self, r: &log::Record) { if self.enabled(r.metadata()) { eprintln!("{}: {}", r.level(), r.args()) } }
    fn flush(&self) {}
}
fn swapped(t: &Texture) -> bool { matches!(t.format(), TextureFormat::Bgra8Unorm | TextureFormat::Bgra8UnormSrgb) }
/// `v / 65536` as an IEEE half float.
fn half(v: u32) -> u16 {
    if v == 0 { return 0 }
    let e = 31 - v.leading_zeros() as i32;
    let exp = e - 16 + 15;
    if exp <= 0 { return 0 }
    let mant = if e >= 10 { (v >> (e - 10)) & 0x3ff } else { (v << (10 - e)) & 0x3ff };
    (exp as u16) << 10 | mant as u16
}
fn pad(d: &[u8]) -> std::borrow::Cow<'_, [u8]> { if d.len().is_multiple_of(4) { d.into() } else { let mut v = d.to_vec(); v.resize(d.len().next_multiple_of(4), 0); v.into() } }

/// A buffer rebuilt every frame: filled on the CPU while the frame is described, uploaded once.
pub struct Stream { name: &'static str, usage: BufferUsages, align: usize, tail: usize, pub cpu: Vec<u8>, buf: Buffer, cap: usize }
impl Stream {
    pub fn new(g: &Gpu, name: &'static str, usage: BufferUsages, cap: usize, align: usize, tail: usize) -> Stream {
        Stream { name, usage, align, tail, cpu: Vec::with_capacity(cap), buf: Self::make(g, name, usage, cap), cap }
    }
    fn make(g: &Gpu, name: &str, usage: BufferUsages, cap: usize) -> Buffer { g.device.create_buffer(&BufferDescriptor { label: Some(name), size: cap as u64, usage: usage | BufferUsages::COPY_DST, mapped_at_creation: false }) }
    pub fn push<T: Pod>(&mut self, d: &[T]) -> u32 {
        let at = self.cpu.len().next_multiple_of(self.align);
        self.cpu.resize(at, 0);
        self.cpu.extend_from_slice(bytemuck::cast_slice(d));
        at as u32
    }
    /// Uploads everything. Returns true if the buffer had to be replaced by a larger one.
    pub fn flush(&mut self, g: &Gpu) -> bool {
        let need = (self.cpu.len() + self.tail).next_multiple_of(4);
        self.cpu.resize(need, 0);
        let grown = need > self.cap;
        if grown { self.cap = need.next_power_of_two(); self.buf = Self::make(g, self.name, self.usage, self.cap) }
        if !self.cpu.is_empty() { g.queue.write_buffer(&self.buf, 0, &self.cpu) }
        self.cpu.clear();
        grown
    }
    pub fn capacity(&self) -> usize { self.cap }
    pub fn buf(&self) -> &Buffer { &self.buf }
    pub fn at(&self, off: u32) -> BufferSlice<'_> { self.buf.slice(off as u64..) }
}

/// Textures that passes may sample. Whatever is not in use is a one-texel stand-in.
pub struct Shared {
    /// Two triangles for each sprite of [`Gpu::sprites`], and for how many there are.
    quads: Option<(Buffer, u32)>,
    /// Also changes on offscreen passes that run before Renderer::render_to.
    pub(crate) revision: u64,
    pub layout: BindGroupLayout, pub pipes: PipelineLayout,
    pub uni: Stream, pub stream: Stream,
    pub main: BindGroup, /** The same without textures that are being drawn into. */ pub plain: BindGroup,
    pub views: Views, blank: Views, /** Whose shadows are bound: 1 those of rooms, 2 those of the open ground. */ pub caster: u8,
    linear: Sampler, clamp: Sampler, compare: Sampler,
}
#[derive(Clone)]
pub struct Views { pub noise: TextureView, pub charts: TextureView, pub sky: TextureView, pub shadow: TextureView, pub screen: TextureView, pub life: TextureView, /** Bones of animals: numbers, not colours. */ pub bones: TextureView }
impl Shared {
    pub fn new(g: &Gpu) -> Shared {
        let d = &g.device;
        let tex = |b, dim, ty| BindGroupLayoutEntry { binding: b, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Texture { sample_type: ty, view_dimension: dim, multisampled: false }, count: None };
        let smp = |b, t| BindGroupLayoutEntry { binding: b, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Sampler(t), count: None };
        let f = TextureSampleType::Float { filterable: true };
        let layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("shared"), entries: &[
            BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None }, count: None },
            smp(1, SamplerBindingType::Filtering), smp(2, SamplerBindingType::Filtering), tex(3, TextureViewDimension::D3, f), tex(4, TextureViewDimension::D2Array, f), tex(5, TextureViewDimension::Cube, f),
            tex(6, TextureViewDimension::D2Array, TextureSampleType::Depth), smp(7, SamplerBindingType::Comparison), tex(8, TextureViewDimension::D2, f), tex(9, TextureViewDimension::D2, f), tex(10, TextureViewDimension::D2, TextureSampleType::Float { filterable: false }),
        ] });
        let pipes = d.create_pipeline_layout(&PipelineLayoutDescriptor { label: Some("shared"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let s = |a, m, c: Option<CompareFunction>| d.create_sampler(&SamplerDescriptor { address_mode_u: a, address_mode_v: a, address_mode_w: a, mag_filter: m, min_filter: m, mipmap_filter: if c.is_some() { MipmapFilterMode::Nearest } else { MipmapFilterMode::Linear }, compare: c, ..Default::default() });
        let (linear, clamp, compare) = (s(AddressMode::Repeat, FilterMode::Linear, None), s(AddressMode::ClampToEdge, FilterMode::Linear, None), s(AddressMode::ClampToEdge, FilterMode::Linear, Some(CompareFunction::LessEqual)));
        // Four independent layers of random bytes, tiling every 64 texels.
        let n = 64u32;
        // Half floats, because eight bits show steps wherever noise is magnified.
        let noise = g.texture("noise", (n, n, n), TextureDimension::D3, TextureFormat::Rgba16Float, TextureUsages::COPY_DST);
        let mut r = inf_core::Rng::new(0x0153);
        let bytes: Vec<u8> = (0..n * n * n * 2).flat_map(|_| { let v = r.next_u32(); let (a, b) = (half(v & 0xffff), half(v >> 16)); [a as u8, (a >> 8) as u8, b as u8, (b >> 8) as u8] }).collect();
        g.upload(&noise, (0, 0, 0), (n, n, n), 8, &bytes);
        let one = |name, layers, format, dim: TextureViewDimension, usage| {
            let t = g.texture_as(name, (1, 1, layers), TextureDimension::D2, format, usage, Some(dim));
            if format == TextureFormat::Rgba8Unorm { g.upload(&t, (0, 0, 0), (1, 1, layers), 4, &vec![0u8; 4 * layers as usize]) }
            t.create_view(&TextureViewDescriptor { dimension: Some(dim), ..Default::default() })
        };
        let views = Views {
            noise: noise.create_view(&Default::default()),
            charts: one("no charts", 2, TextureFormat::Rgba8Unorm, TextureViewDimension::D2Array, TextureUsages::COPY_DST),
            sky: one("no sky", 6, TextureFormat::Rgba8Unorm, TextureViewDimension::Cube, TextureUsages::COPY_DST),
            shadow: one("no shadow", 2, TextureFormat::Depth32Float, TextureViewDimension::D2Array, TextureUsages::RENDER_ATTACHMENT),
            screen: one("no screen", 1, TextureFormat::Rgba8Unorm, TextureViewDimension::D2, TextureUsages::COPY_DST),
            life: one("no life", 1, TextureFormat::Rgba8Unorm, TextureViewDimension::D2, TextureUsages::COPY_DST),
            bones: one("no bones", 1, TextureFormat::Rgba32Float, TextureViewDimension::D2, TextureUsages::COPY_DST),
        };
        let uni = Stream::new(g, "uniforms", BufferUsages::UNIFORM, 1 << 16, 256, WINDOW as usize);
        let stream = Stream::new(g, "stream", BufferUsages::VERTEX, 1 << 19, 16, 0);
        let bind = |v: &Views| Self::bind(g, &layout, uni.buf(), v, &linear, &clamp, &compare);
        let (main, plain) = (bind(&views), bind(&views));
        Shared { quads: None, revision: 0, main, plain, blank: views.clone(), views, caster: 0, layout, pipes, uni, stream, linear, clamp, compare }
    }
    fn bind(g: &Gpu, l: &BindGroupLayout, u: &Buffer, v: &Views, a: &Sampler, b: &Sampler, c: &Sampler) -> BindGroup {
        let t = |b, v| BindGroupEntry { binding: b, resource: BindingResource::TextureView(v) };
        let s = |b, v| BindGroupEntry { binding: b, resource: BindingResource::Sampler(v) };
        g.device.create_bind_group(&BindGroupDescriptor { label: Some("shared"), layout: l, entries: &[
            BindGroupEntry { binding: 0, resource: BindingResource::Buffer(BufferBinding { buffer: u, offset: 0, size: std::num::NonZeroU64::new(WINDOW) }) },
            s(1, a), s(2, b), t(3, &v.noise), t(4, &v.charts), t(5, &v.sky), t(6, &v.shadow), s(7, c), t(8, &v.screen), t(9, &v.life), t(10, &v.bones),
        ] })
    }
    /// Bones are needed for shadows as well as for the picture.
    pub fn set_bones(&mut self, g: &Gpu, v: &TextureView) { self.views.bones = v.clone(); self.blank.bones = v.clone(); self.rebind(g) }
    /// Call after changing `views` or when the uniform buffer was replaced.
    pub fn rebind(&mut self, g: &Gpu) {
        self.revision = self.revision.wrapping_add(1);
        self.main = Self::bind(g, &self.layout, self.uni.buf(), &self.views, &self.linear, &self.clamp, &self.compare);
        self.plain = Self::bind(g, &self.layout, self.uni.buf(), &self.blank, &self.linear, &self.clamp, &self.compare);
    }
    /// The UI has its own group. Reuse the unfiltered numeric texture
    /// binding for an optional compute result without changing animal poses.
    pub fn custom(&self, g: &Gpu, screen: &TextureView, life: &TextureView, image: Option<&TextureView>) -> BindGroup {
        let v = Views { screen: screen.clone(), life: life.clone(), bones: image.unwrap_or(&self.blank.bones).clone(), ..self.blank.clone() };
        Self::bind(g, &self.layout, self.uni.buf(), &v, &self.linear, &self.clamp, &self.compare)
    }
    /// The full shared set with another picture in the `screen` slot.
    pub fn with_screen(&self, g: &Gpu, screen: &TextureView) -> BindGroup {
        let v = Views { screen: screen.clone(), ..self.views.clone() };
        Self::bind(g, &self.layout, self.uni.buf(), &v, &self.linear, &self.clamp, &self.compare)
    }
    pub(crate) fn trim(&mut self, g: &Gpu, dropped_atlas: bool) {
        // Both a texture view and the group built from it keep an atlas
        // alive. Reuse the type-correct fallback views of the plain pass.
        if dropped_atlas {
            self.views.sky = self.blank.sky.clone();
            self.views.charts = self.blank.charts.clone();
        }
        // Index buffers are rebuilt in prepare_* before their next draw.
        self.quads = None;
        // This stream may also have grown on a sky pass. Reduce both CPU
        // and device capacity only once everything has been submitted.
        let shrink = self.uni.cpu.is_empty() && self.uni.cap > 1 << 16;
        if shrink {
            let u = &self.uni;
            self.uni = Stream::new(g, u.name, u.usage, 1 << 16, u.align, u.tail);
        }
        if shrink || dropped_atlas { self.rebind(g) }
        if self.stream.cpu.is_empty() && self.stream.cap > 1024 * 1024 {
            let s = &self.stream;
            self.stream = Stream::new(g, s.name, s.usage, 1024 * 1024, s.align, s.tail);
        }
    }
    /// Makes sure that so many sprites can be drawn with [`Shared::sprites`].
    pub fn make_quads(&mut self, g: &Gpu, n: u32) {
        if self.quads.as_ref().is_some_and(|q| q.1 >= n) { return }
        let n = n.next_power_of_two().max(1 << 14);
        let v: Vec<u32> = (0..n).flat_map(|i| [0, 1, 2, 2, 1, 3].map(|k| i * 4 + k)).collect();
        self.quads = Some((g.buffer("quads", bytemuck::cast_slice(&v), BufferUsages::INDEX), n));
    }
    /// Draws some of the sprites of the buffer that is bound.
    pub fn sprites(&self, p: &mut RenderPass, r: std::ops::Range<u32>) {
        let Some((b, n)) = &self.quads else { return };
        p.set_index_buffer(b.slice(..), IndexFormat::Uint32);
        p.draw_indexed(r.start * 6..r.end.min(*n) * 6, 0, 0..1);
    }
    pub fn uniform<T: Pod>(&mut self, v: &T) -> u32 { debug_assert!(size_of::<T>() as u64 <= WINDOW); self.uni.push(std::slice::from_ref(v)) }
    pub fn flush(&mut self, g: &Gpu) { if self.uni.flush(g) { self.rebind(g) } self.stream.flush(g); }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blend { Off, /** Colour is already multiplied by alpha. */ Over, Add, /** Darkens what is behind. */ Multiply, /** Writes nothing. */ Hidden }
/// How a pipeline treats the stencil buffer, which holds the depth of gate recursion.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mask { /** Draw only inside the current level. */ Inside, /** Enter: raise the level where visible. */ Enter, /** Leave: lower the level again. */ Leave, Ignore }

/// Description of a render pipeline, with the choices that differ between passes.
pub struct Pipe<'a> {
    pub name: &'a str, pub module: &'a ShaderModule, pub vs: &'a str, pub fs: &'a str,
    pub buffers: &'a [Option<VertexBufferLayout<'a>>],
    pub format: Option<TextureFormat>, pub blend: Blend, pub samples: u32,
    pub depth: Option<(bool, CompareFunction)>, pub mask: Mask,
    pub cull: Option<(Face, FrontFace)>, pub strip: bool, /** Alpha says how many samples of a pixel are covered. */ pub cover: bool,
}
impl<'a> Pipe<'a> {
    pub fn new(name: &'a str, module: &'a ShaderModule, vs: &'a str, fs: &'a str) -> Pipe<'a> {
        Pipe { name, module, vs, fs, buffers: &[], format: None, blend: Blend::Off, samples: 1, depth: None, mask: Mask::Ignore, cull: None, strip: false, cover: false }
    }
    pub fn build(&self, g: &Gpu, s: &Shared) -> RenderPipeline {
        let keep = StencilOperation::Keep;
        let st = match self.mask {
            Mask::Ignore => StencilFaceState::IGNORE,
            Mask::Inside => StencilFaceState { compare: CompareFunction::Equal, fail_op: keep, depth_fail_op: keep, pass_op: keep },
            Mask::Enter => StencilFaceState { compare: CompareFunction::Equal, fail_op: keep, depth_fail_op: keep, pass_op: StencilOperation::IncrementClamp },
            Mask::Leave => StencilFaceState { compare: CompareFunction::Equal, fail_op: keep, depth_fail_op: keep, pass_op: StencilOperation::DecrementClamp },
        };
        // Alpha of the scene target holds distance, so translucent things must leave it alone.
        let scene = self.format == Some(g.caps.hdr) && self.depth.is_some();
        let alpha = |c: BlendComponent| if scene { BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add } } else { c };
        let c = |s, d| BlendComponent { src_factor: s, dst_factor: d, operation: BlendOperation::Add };
        let blend = match self.blend {
            Blend::Off | Blend::Hidden => None,
            Blend::Over => { let k = c(BlendFactor::One, BlendFactor::OneMinusSrcAlpha); Some(BlendState { color: k, alpha: alpha(k) }) }
            Blend::Add => { let k = c(BlendFactor::One, BlendFactor::One); Some(BlendState { color: k, alpha: alpha(k) }) }
            Blend::Multiply => { let k = c(BlendFactor::Zero, BlendFactor::Src); Some(BlendState { color: k, alpha: alpha(k) }) }
        };
        // wgpu borrows the descriptor only during pipeline creation. An
        // optional slot provides a slice of length zero or one on the stack.
        let targets = self.format.map(|format| Some(ColorTargetState {
            format, blend, write_mask: if self.blend == Blend::Hidden { ColorWrites::empty() } else { ColorWrites::ALL },
        }));
        g.device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(self.name), layout: Some(&s.pipes),
            vertex: VertexState { module: self.module, entry_point: Some(self.vs), compilation_options: Default::default(), buffers: self.buffers },
            // Without colours a fragment shader is only needed to cut holes.
            fragment: (targets.is_some() || !self.fs.is_empty()).then_some(FragmentState {
                module: self.module, entry_point: Some(self.fs), compilation_options: Default::default(), targets: targets.as_slice(),
            }),
            primitive: PrimitiveState { topology: if self.strip { PrimitiveTopology::TriangleStrip } else { PrimitiveTopology::TriangleList }, cull_mode: self.cull.map(|c| c.0), front_face: self.cull.map_or(FrontFace::Ccw, |c| c.1), ..Default::default() },
            depth_stencil: self.depth.map(|(write, cmp)| if self.format.is_none() {
                DepthStencilState { format: TextureFormat::Depth32Float, depth_write_enabled: Some(write), depth_compare: Some(cmp), stencil: Default::default(), bias: DepthBiasState { constant: 2, slope_scale: 2.5, clamp: 0.0 } }
            } else {
                DepthStencilState { format: DEPTH, depth_write_enabled: Some(write), depth_compare: Some(cmp), stencil: StencilState { front: st, back: st, read_mask: 255, write_mask: if matches!(self.mask, Mask::Enter | Mask::Leave) { 255 } else { 0 } }, bias: Default::default() }
            }),
            multisample: MultisampleState { count: self.samples, mask: !0, alpha_to_coverage_enabled: self.cover && self.samples > 1 },
            multiview_mask: None, cache: None,
        })
    }
}
/// A vertex buffer layout from a list of formats, packed in order.
pub fn vertex(attrs: &'static [VertexAttribute], stride: usize, instance: bool) -> Option<VertexBufferLayout<'static>> {
    Some(VertexBufferLayout { array_stride: stride as u64, step_mode: if instance { VertexStepMode::Instance } else { VertexStepMode::Vertex }, attributes: attrs })
}
/// Starts a pass that draws over a whole colour target.
pub fn pass<'e>(e: &'e mut CommandEncoder, name: &str, view: &TextureView, load: LoadOp<Color>) -> RenderPass<'e> {
    e.begin_render_pass(&RenderPassDescriptor { label: Some(name), color_attachments: &[Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: Operations { load, store: StoreOp::Store } })], ..Default::default() })
}
