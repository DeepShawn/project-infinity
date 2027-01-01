//! Turns a description of a frame into pictures, on whatever graphics API there is.
//!
//! The game never touches the GPU. It fills in a [`Frame`]; [`Renderer::render`] decides what is
//! affordable. The game's rules never read anything back from here.

mod soft;
mod display;
pub use display::Display;

pub mod chamber;
pub mod deep;
pub mod gpu;
pub mod land;
pub mod micro;
pub mod post;
mod recent;
pub mod space;
pub mod spectrum;
pub mod text;
pub mod ui;
pub mod wild;

pub use gpu::Gpu;
pub use wgpu;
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

/// One scale of the world. A frame is a stack of them, the largest scale first; each is placed in
/// its own unit of length, so no coordinate ever has to span more than a few powers of ten.
// A frame has a handful of these; a box for each would cost more than the room it saves.
#[allow(clippy::large_enum_variant)]
pub enum Layer<'a> { Web(deep::WebView), Galaxy(deep::GalaxyView), Isles(deep::IsleView<'a>), Space(space::SpaceView<'a>), Land(land::LandView<'a>), Crystal(micro::CrystalView), Beads(micro::BeadView<'a>), Cloud(micro::CloudView), /** Rooms; `true` keeps what was drawn before as their sky. */ Room(chamber::Room<'a>, bool) }
pub struct Frame<'a> { pub layers: &'a [Layer<'a>], pub look: Look, /** Whether anything in the picture shows the picture. */ pub mirror: bool }
enum Ready { Deep(deep::Ready), Space(space::Ready, Option<deep::Ready>), Land(land::Ready), Micro(micro::Ready), Room }

pub struct Renderer {
    pub gpu: Gpu, pub shared: gpu::Shared, pub text: text::Text, pub ui: Ui,
    post: Post, ui_pass: ui::UiPass, chamber: chamber::Chamber,
    pub deep: deep::Deep, pub space: space::Space, pub land: land::Land, micro: micro::Micro,
    spectrum: spectrum::Spectrum,
    targets: Targets, quality: Quality, epoch: u64, revision: u64, idle_lens: u8,
    /// Surface submissions only. Excludes readbacks and skipped updates.
    pub presented: u64,
    /// The part of the screen through which the world is seen: left, top, width and height, from 0 to 1.
    /// What lies outside is not drawn, for something else covers it.
    pub window: [f32; 4],
}
impl Renderer {
    pub fn new(gpu: Gpu, font: &[u8], quality: Quality) -> Result<Renderer, String> {
        let shared = gpu::Shared::new(&gpu);
        let text = text::Text::new(&gpu, font)?;
        let targets = Self::targets(&gpu, &quality);
        Ok(Renderer { spectrum: Default::default(), post: Post::new(&gpu), ui_pass: ui::UiPass::new(&gpu, &shared), chamber: chamber::Chamber::new(&gpu), deep: Default::default(), space: Default::default(), land: Default::default(), micro: Default::default(), text, ui: Ui::new(), targets, quality, epoch: 1, revision: 0, idle_lens: 0, presented: 0, window: [0.0, 0.0, 1.0, 1.0], shared, gpu })
    }
    fn targets(g: &Gpu, q: &Quality) -> Targets {
        let (w, h) = (g.config.width, g.config.height);
        let k = (q.pixels as f32 / w.max(h) as f32).min(1.0);
        Targets::new(g, ((w as f32 * k) as u32).max(8), ((h as f32 * k) as u32).max(8), if q.msaa && g.caps.msaa { 4 } else { 1 })
    }
    // Bind groups retain views of previous textures, even when the next
    // frame no longer needs that pass. Release them before allocating again.
    fn release_views(&mut self) {
        self.post.forget_targets();
        self.ui_pass.forget_targets();
        self.space.forget_screen();
        self.targets.back = None;
        self.idle_lens = 0;
        self.epoch += 1;
    }
    /// Only drop reproducible resources between frames. Keep the live
    /// terrain and the skeletons of animals in the current world.
    pub fn trim(&mut self) {
        self.release_views();
        self.deep.clear();
        self.spectrum.clear();
        self.land.trim(0);
        self.shared.trim(&self.gpu, self.space.drop_atlas());
    }
    /// Schedule the next eight rows before this frame's UI pass. No GPU
    /// handles cross into game logic, only the number of issued rows.
    pub fn velocity_spectrum(&mut self, problem: spectrum::Problem<'_>) -> Option<(u32, u32)> {
        self.spectrum.request(&self.gpu, self.quality, problem)
    }
    pub fn quality(&self) -> Quality { self.quality }
    pub fn set_quality(&mut self, q: Quality) {
        let same = (q.pixels, q.msaa) == (self.quality.pixels, self.quality.msaa);
        self.quality = q;
        if !same { self.release_views(); self.targets = Self::targets(&self.gpu, &q); }
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        if (w, h) == (self.gpu.config.width, self.gpu.config.height) || w == 0 || h == 0 { return }
        self.release_views();
        self.gpu.resize(w, h);
        self.targets = Self::targets(&self.gpu, &self.quality);
    }
    /// Byte payload of the live single-sample scene copy and consecutive
    /// submitted frames without a lens. Excludes driver allocation overhead.
    pub fn lens_copy(&self) -> (u64, u8) {
        let t = &self.targets;
        let Some(view) = &t.back else { return (0, 0) };
        let image = view.texture();
        let bytes = u64::from(image.format().block_copy_size(None).expect("colour attachment"));
        (u64::from(image.width()) * u64::from(image.height()) * bytes, self.idle_lens)
    }
    /// Allocated extent, including the filtering border and spare tiles.
    pub fn lens_size(&self) -> (u32, u32) {
        self.targets.back.as_ref().map_or((0, 0), |v| (v.texture().width(), v.texture().height()))
    }
    /// Pixels of the scene that will be drawn.
    pub fn scene_size(&self) -> (u32, u32) { let k = self.quality.scale.clamp(0.3, 1.0); let [_, _, w, h] = self.window; (((self.targets.w as f32 * k * w) as u32).max(8), ((self.targets.h as f32 * k * h) as u32).max(8)) }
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
        self.presented += 1;
        true
    }
    pub fn render_to(&mut self, f: &Frame, out: &TextureView) {
        let used = self.scene_size();
        let extent = copy_extent((self.targets.w, self.targets.h), used, self.lens_size());
        self.render_sized(f, out, used, extent)
    }
    fn render_sized(&mut self, f: &Frame, out: &TextureView, used: (u32, u32), extent: (u32, u32)) {
        self.land.submitted = (0, 0);
        self.land.ground_indices = 0;
        self.land.quarters = (0,0);
        let replace_copy = self.lens_size() != extent;
        let q = self.quality;
        let g = &self.gpu;
        let s = &mut self.shared;
        let samples = self.targets.samples;
        let steps = Steps { bloom: q.bloom && f.look.bloom > 0.0, ao: q.ao && f.look.ao > 0.0 && g.caps.hdr == TextureFormat::Rgba16Float, smooth: q.smooth && samples == 1, shot: f.mirror };
        let part = [used.0 as f32 / extent.0 as f32, used.1 as f32 / extent.1 as f32];
        let bend = (150.0 * q.detail).clamp(56.0, 220.0) as u32;
        let air = (18.0 * q.detail).clamp(8.0, 24.0) as u32;
        let mut ready = vec![];
        for l in f.layers {
            ready.push(match l {
                Layer::Web(v) => { let Some(r) = self.deep.prepare_web(g, s, v, used, samples) else { continue }; Ready::Deep(r) }
                Layer::Galaxy(v) => { let Some(r) = self.deep.prepare_galaxy(g, s, v, used, samples) else { continue }; Ready::Deep(r) }
                Layer::Isles(v) => Ready::Deep(self.deep.prepare_isles(g, s, v, used, samples)),
                Layer::Space(v) => { let stars = v.stars.as_ref().and_then(|q| self.deep.prepare_galaxy(g, s, q, used, samples)); Ready::Space(self.space.prepare(g, s, v, used, part, samples, bend), stars) }
                Layer::Land(v) => Ready::Land(self.land.prepare(g, s, v, used, samples, air)),
                Layer::Crystal(v) => Ready::Micro(self.micro.crystal(g, s, v, used, samples, q.detail)),
                Layer::Beads(v) => Ready::Micro(self.micro.beads(g, s, v, used, samples)),
                Layer::Cloud(v) => Ready::Micro(self.micro.cloud(g, s, v, used, samples, q.detail)),
                Layer::Room(r, over) => { self.chamber.prepare(g, s, r, chamber::Limits { depth: q.depth, views: q.views, shadow: q.shadow }, used, samples, *over); Ready::Room }
            });
        }
        let off = self.post.prepare(s, &self.targets, used, &f.look, steps);
        self.ui_pass.prepare(s, &self.ui, (g.config.width, g.config.height));
        s.flush(g);
        // A different pass can swap a buffer or sky before this one starts.
        // React to the actual change, not the estimated size of this upload.
        if self.revision != s.revision {
            self.epoch += 1;
            self.revision = s.revision;
            self.space.forget_screen();
        }
        if self.targets.back.is_some() {
            let lens = ready.iter().any(|r| matches!(r, Ready::Space(q, _) if space::Space::needs_copy(q)));
            if retire_copy(&mut self.idle_lens, lens) || (lens && replace_copy) {
                self.space.forget_screen();
                self.targets.back = None;
            }
        }
        let mut e = g.device.create_command_encoder(&Default::default());
        self.spectrum.encode(g, &mut e);
        if ready.iter().any(|r| matches!(r, Ready::Room)) { self.chamber.shadows(s, &mut e) }
        for r in &ready { if let Ready::Land(l) = r { self.land.shadows(s, &mut e, l) } }
        let mut i = 0;
        let mut first = true;
        // A black hole has to read what lies behind it, which splits the pass in two.
        while first || i < ready.len() {
            let mut lens = None;
            {
                let mut p = self.targets.scene(&mut e, first);
                first = false;
                p.set_viewport(0.0, 0.0, used.0 as f32, used.1 as f32, 0.0, 1.0);
                p.set_scissor_rect(0, 0, used.0, used.1);
                if i > 0 && let Ready::Space(r, _) = &ready[i - 1] && space::Space::needs_copy(r) { self.space.draw_lens(g, s, &self.targets, self.epoch, &mut p, r) }
                while i < ready.len() {
                    i += 1;
                    match &ready[i - 1] {
                        Ready::Deep(r) => self.deep.draw(s, &mut p, r, samples),
                        Ready::Space(r, stars) => { self.space.draw_sky(s, &mut p, r); if let Some(q) = stars { self.deep.draw_stars(s, &s.main, &mut p, q, samples) } self.space.draw(s, &mut p, r); if space::Space::needs_copy(r) { lens = Some(r); break } }
                        Ready::Land(r) => self.land.draw(s, &mut p, r),
                        Ready::Micro(r) => self.micro.draw(s, &mut p, r),
                        Ready::Room => self.chamber.draw(s, &mut p),
                    }
                }
            }
            if let Some(r) = lens {
                let fresh = self.targets.back.is_none();
                self.space.copy(&self.post, g, s, &mut self.targets, &mut e, r, extent);
                if fresh { self.epoch += 1 }
                if i >= ready.len() {
                    let mut p = self.targets.scene(&mut e, false);
                    p.set_viewport(0.0, 0.0, used.0 as f32, used.1 as f32, 0.0, 1.0);
                    self.space.draw_lens(g, s, &self.targets, self.epoch, &mut p, r);
                }
            }
        }
        {
            let (w, h) = (g.config.width as f32, g.config.height as f32);
            let [x, y, a, b] = self.window;
            let mut p = self.post.run(g, s, &self.targets, used, steps, &off, self.epoch, &mut e, out, [x * w, y * h, a * w, b * h]);
            p.set_viewport(0.0, 0.0, w, h, 0.0, 1.0);
            self.ui_pass.draw(g, s, self.text.view().expect("device atlas"), &self.targets.shot, self.epoch, self.spectrum.texture(), &mut p);
        }
        g.hand_over(e.finish());
    }
}

/// Keep the first unused texel for bilinear filtering at the far edge.
/// Round up in tiles and avoid reallocating on a small dip in quality.
/// All dimensions are bounded by the device's 2D texture limit.
fn copy_extent(full: (u32, u32), used: (u32, u32), old: (u32, u32)) -> (u32, u32) {
    let axis = |n: u32, limit| (n + 1).next_multiple_of(16).min(limit);
    let want = (axis(used.0, full.0), axis(used.1, full.1));
    if old.0 >= want.0 && old.1 >= want.1 && old.0 <= full.0 && old.1 <= full.1
        && u64::from(want.0) * u64::from(want.1) * 4 > u64::from(old.0) * u64::from(old.1) * 3 {
        old
    } else {
        want
    }
}

#[test]
fn a_cropped_lens_retains_a_filter_border_without_thrashing() {
    let full = (360, 720);
    let crop = copy_extent(full, (180, 360), full);
    assert_eq!(crop, (192, 368));
    assert_eq!(copy_extent(full, (178, 350), crop), crop);
    assert_eq!(copy_extent(full, (192, 352), crop), (208, 368));
    assert_eq!(copy_extent(full, (252, 720), crop), (256, 720));
    assert_eq!(copy_extent(full, full, crop), full);
    assert_eq!(copy_extent((8, 10), (8, 8), (0, 0)), (8, 10));
    for w in 8..=360 {
        let used = (w, 2 * w);
        let (a, b) = copy_extent(full, used, crop);
        assert!((used.0 + 1).min(full.0) <= a && a <= full.0);
        assert!((used.1 + 1).min(full.1) <= b && b <= full.1);
    }
}

/// Keep the copy through short occlusions. Count submitted frames only.
fn retire_copy(idle: &mut u8, visible: bool) -> bool {
    if visible { *idle = 0; return false }
    *idle += 1;
    if *idle < 120 { return false }
    *idle = 0;
    true
}

#[test]
fn an_occluded_lens_reuses_its_copy_until_the_idle_deadline() {
    let mut n = 0;
    for _ in 0..3 {
        for _ in 0..119 { assert!(!retire_copy(&mut n, false)) }
        assert!(!retire_copy(&mut n, true));
        assert_eq!(n, 0);
    }
    for _ in 0..119 { assert!(!retire_copy(&mut n, false)) }
    assert!(retire_copy(&mut n, false));
    assert_eq!(n, 0);
}
