//! Turns a description of a frame into pictures, on whatever graphics API there is.
//!
//! The game never touches the GPU. It fills in a [`Frame`]; [`Renderer::render`] decides what is
//! affordable. The game's rules never read anything back from here.

pub mod chamber;
pub mod gpu;
pub mod post;
pub mod text;
pub mod ui;

pub use gpu::Gpu;
pub use post::Look;
pub use ui::{Align, Ui};
use post::{Post, Steps, Targets};
use wgpu::*;

/// What the device can afford. See docs/architecture/performance.md.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// Largest side of the scene in pixels, and the share of it currently used.
    pub pixels: u32, pub scale: f32,
    pub msaa: bool, pub ao: bool, pub bloom: bool, pub smooth: bool,
    pub shadow: u32, pub depth: u32, pub views: usize,
    /// Multiplies particle counts and ray-marching steps.
    pub detail: f32,
}
impl Quality {
    pub const LOW: Quality = Quality { pixels: 960, scale: 1.0, msaa: false, ao: false, bloom: true, smooth: false, shadow: 768, depth: 2, views: 5, detail: 0.45 };
    pub const NORMAL: Quality = Quality { pixels: 1500, scale: 1.0, msaa: false, ao: true, bloom: true, smooth: true, shadow: 1536, depth: 4, views: 10, detail: 0.75 };
    pub const ULTRA: Quality = Quality { pixels: 2400, scale: 1.0, msaa: true, ao: true, bloom: true, smooth: true, shadow: 2048, depth: 6, views: 18, detail: 1.0 };
    pub const EXTREME: Quality = Quality { pixels: 4096, scale: 1.0, msaa: true, ao: true, bloom: true, smooth: true, shadow: 4096, depth: 12, views: 40, detail: 1.6 };
}

pub enum Scene<'a> { Empty, Room(chamber::Room<'a>) }
pub struct Frame<'a> { pub scene: Scene<'a>, pub look: Look, /** Whether anything in the picture shows the picture. */ pub mirror: bool }

pub struct Renderer {
    pub gpu: Gpu, pub shared: gpu::Shared, pub text: text::Text, pub ui: Ui,
    post: Post, ui_pass: ui::UiPass, chamber: chamber::Chamber,
    targets: Targets, quality: Quality, epoch: u64,
}
impl Renderer {
    pub fn new(gpu: Gpu, font: &[u8], quality: Quality) -> Result<Renderer, String> {
        let shared = gpu::Shared::new(&gpu);
        let text = text::Text::new(&gpu, font)?;
        let targets = Self::targets(&gpu, &quality);
        Ok(Renderer { post: Post::new(&gpu), ui_pass: ui::UiPass::new(&gpu, &shared), chamber: chamber::Chamber::new(&gpu), text, ui: Ui::new(), targets, quality, epoch: 1, shared, gpu })
    }
    fn targets(g: &Gpu, q: &Quality) -> Targets {
        let (w, h) = (g.config.width, g.config.height);
        let k = (q.pixels as f32 / w.max(h) as f32).min(1.0);
        Targets::new(g, ((w as f32 * k) as u32).max(8), ((h as f32 * k) as u32).max(8), if q.msaa && g.caps.msaa { 4 } else { 1 })
    }
    pub fn quality(&self) -> Quality { self.quality }
    pub fn set_quality(&mut self, q: Quality) {
        let same = (q.pixels, q.msaa) == (self.quality.pixels, self.quality.msaa);
        self.quality = q;
        if !same { self.targets = Self::targets(&self.gpu, &q); self.epoch += 1 }
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        if (w, h) == (self.gpu.config.width, self.gpu.config.height) || w == 0 || h == 0 { return }
        self.gpu.resize(w, h);
        self.targets = Self::targets(&self.gpu, &self.quality);
        self.epoch += 1;
    }
    /// Pixels of the scene that will be drawn.
    pub fn scene_size(&self) -> (u32, u32) { let k = self.quality.scale.clamp(0.3, 1.0); (((self.targets.w as f32 * k) as u32).max(8), ((self.targets.h as f32 * k) as u32).max(8)) }
    /// Spaces and triangles of the last room that was drawn.
    pub fn room_stats(&self) -> (usize, u32) { self.chamber.stats }

    /// Draws a frame to the window. Returns false when the window has nothing to draw on just now.
    pub fn render(&mut self, f: &Frame) -> bool {
        let Some(s) = &self.gpu.surface else { return false };
        let t = match s.get_current_texture() {
            CurrentSurfaceTexture::Success(t) => t,
            CurrentSurfaceTexture::Suboptimal(t) => t,
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => { s.configure(&self.gpu.device, &self.gpu.config); return false }
            _ => return false,
        };
        let v = t.texture.create_view(&TextureViewDescriptor { format: Some(self.gpu.config.format), ..Default::default() });
        self.render_to(f, &v);
        self.gpu.queue.present(t);
        true
    }
    pub fn render_to(&mut self, f: &Frame, out: &TextureView) {
        let used = self.scene_size();
        let q = self.quality;
        let g = &self.gpu;
        let s = &mut self.shared;
        let samples = self.targets.samples;
        let steps = Steps { bloom: q.bloom && f.look.bloom > 0.0, ao: q.ao && f.look.ao > 0.0 && g.caps.hdr == TextureFormat::Rgba16Float, smooth: q.smooth && samples == 1, shot: f.mirror };
        if let Scene::Room(r) = &f.scene { self.chamber.prepare(g, s, r, chamber::Limits { depth: q.depth, views: q.views, shadow: q.shadow }, used, samples) }
        let off = self.post.prepare(s, &self.targets, used, &f.look, steps);
        self.ui_pass.prepare(s, &self.ui, (g.config.width, g.config.height));
        if s.uni.cpu.len() + 1024 > s.uni.capacity() { self.epoch += 1 }
        s.flush(g);
        let mut e = g.device.create_command_encoder(&Default::default());
        if let Scene::Room(_) = f.scene { self.chamber.shadows(s, &mut e) }
        {
            let mut p = self.targets.scene(&mut e, true);
            p.set_viewport(0.0, 0.0, used.0 as f32, used.1 as f32, 0.0, 1.0);
            if let Scene::Room(_) = f.scene { self.chamber.draw(s, &mut p) }
        }
        {
            let mut p = self.post.run(g, s, &self.targets, used, steps, &off, self.epoch, &mut e, out);
            self.ui_pass.draw(g, s, &self.text.view, &self.targets.shot, self.epoch, &mut p);
        }
        g.queue.submit([e.finish()]);
    }
}
