//! Interface drawing: every mark is one instanced quad whose shape is a signed distance.

use crate::{gpu::*, text::Text};
use bytemuck::{Pod, Zeroable};
use wgpu::*;

pub type Rgba = [f32; 4];
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Quad { /** Centre, then half axes, in device pixels. */ pos: [f32; 2], ax: [f32; 2], ay: [f32; 2], /** Shape parameters; the last one selects the shape. */ p: [f32; 4], uv: [f32; 4], c0: [u8; 4], c1: [u8; 4], clip: [f32; 4] }

const BOX: f32 = 0.0;
const GLYPH: f32 = 1.0;
const ARC: f32 = 2.0;
const SCREEN: f32 = 3.0;
const GLOW: f32 = 4.0;
const DOTS: f32 = 5.0;
const ECLIPSE: f32 = 6.0;
const FACET: f32 = 7.0;
const RIPPLE: f32 = 8.0;
const SPECTRUM: f32 = 9.0;
const JACOBI: f32 = 10.0;
const CLOCKS: f32 = 11.0;
const LENS: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align { Left, Center, Right }

/// Collects marks. Coordinates are in points (CSS pixels); `dpr` converts to device pixels.
pub struct Ui { pub quads: Vec<Quad>, pub dpr: f32, /** Size in points. */ pub w: f32, pub h: f32, pub clip: [f32; 4], pub alpha: f32, /** Offset and scale applied to everything, for transitions. */ pub shift: [f32; 2], pub zoom: f32 }
impl Ui {
    pub fn new() -> Ui { Ui { quads: vec![], dpr: 1.0, w: 1.0, h: 1.0, clip: [-1e6, -1e6, 1e6, 1e6], alpha: 1.0, shift: [0.0; 2], zoom: 1.0 } }
    pub fn begin(&mut self, w: f32, h: f32, dpr: f32) { self.quads.clear(); *self = Ui { quads: std::mem::take(&mut self.quads), dpr, w, h, ..Ui::new() } }
    fn col(&self, c: Rgba) -> [u8; 4] { let a = (c[3] * self.alpha).clamp(0.0, 1.0); [c[0], c[1], c[2], a].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8) }
    fn pt(&self, x: f32, y: f32) -> [f32; 2] { let (cx, cy) = (self.w * 0.5, self.h * 0.5); [((x - cx) * self.zoom + cx + self.shift[0]) * self.dpr, ((y - cy) * self.zoom + cy + self.shift[1]) * self.dpr] }
    fn put(&mut self, x: f32, y: f32, ax: [f32; 2], ay: [f32; 2], p: [f32; 4], uv: [f32; 4], c0: Rgba, c1: Rgba) {
        if c0[3] * self.alpha <= 0.002 && c1[3] * self.alpha <= 0.002 { return }
        let k = self.dpr * self.zoom;
        let clip = self.clip.map(|v| v * self.dpr);
        self.quads.push(Quad { pos: self.pt(x, y), ax: ax.map(|v| v * k), ay: ay.map(|v| v * k), p, uv, c0: self.col(c0), c1: self.col(c1), clip });
    }
    fn k(&self) -> f32 { self.dpr * self.zoom }
    /// Forgets everything drawn so far in this picture.
    pub fn clear(&mut self) { self.quads.clear() }
    /// A velocity field. The first and last sample sit at the centres of
    /// the first and last selectable cells, including on high-density displays.
    pub fn spectrum(&mut self, x: f32, y: f32, w: f32, h: f32, side: usize) {
        let span = side.max(2) as f32 / (side.max(2) - 1) as f32;
        self.put(x + w*0.5, y + h*0.5, [w*0.5,0.], [0.,h*0.5],
            [span, 0., 0., SPECTRUM], [0., 1., 1., 0.], [1.;4], [1.;4]);
    }
    /// A thin binary lens in the plane of the sky, Y up. The two
    /// deflectors lie on the horizontal diameter, in Einstein units.
    pub fn lens(&mut self, center:[f32;2], radius:f32, extent:f32, source:[f32;2], lenses:[f32;2], mu:f32) {
        self.put(center[0], center[1], [radius,0.], [0.,radius],
            [mu,0.,extent,LENS], [source[0],source[1],lenses[0],lenses[1]], [1.;4], [1.;4]);
    }
    /// Two simultaneous proper ages. Negative age suppresses that clock.
    /// Positions are in units of dial radius, positive Y points up.
    pub fn clocks(&mut self, center:[f32;2], radius:f32, age:[f32;2], position:[[f32;2];2]) {
        let [[x,y],[u,v]] = position;
        self.put(center[0], center[1], [radius,0.], [0.,radius],
            [age[0],age[1],0.,CLOCKS], [x,y,u,v], [1.;4], [1.;4]);
    }
    /// Zero-velocity surface in the plane of a circular binary. Axis is
    /// the inertial displacement of the secondary relative to the primary
    /// in units of their separation. It is [1,0] on a co-rotating chart.
    pub fn jacobi(&mut self, center:[f32;2], radius:f32, extent:f32,
                  level:f32, mu:f32, axis:[f32;2], radii:[f32;2]) {
        self.put(center[0], center[1], [radius,0.], [0.,radius],
            [level,mu,extent,JACOBI], [axis[0],axis[1],radii[0],radii[1]], [1.;4], [1.;4]);
    }
    /// One cell of a signed wave surface. Heights are in row-major
    /// order. Adjacent cells share the exact samples on their boundary.
    pub fn ripple(&mut self, x: f32, y: f32, w: f32, h: f32, corners: [f32;4]) {
        // put() applies both display density and transition zoom once.
        self.put(x + w*0.5, y + h*0.5, [w*0.5,0.], [0.,h*0.5],
            [0.,0.,0.,RIPPLE], corners, [1.;4], [1.;4]);
    }
    /// The same vertex samples with a darker range for a dense, reflected
    /// field. p.x chooses the map. No scene or wall time enters the shader.
    pub fn sounding(&mut self, x: f32, y: f32, w: f32, h: f32, corners: [f32;4]) {
        self.put(x + w*0.5, y + h*0.5, [w*0.5,0.], [0.,h*0.5],
            [1.,0.,0.,RIPPLE], corners, [1.;4], [1.;4]);
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) { self.grad(x, y, w, h, r, c, c) }
    /// Filled box whose colour changes from top to bottom.
    pub fn grad(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, top: Rgba, bottom: Rgba) { let k = self.k(); self.put(x + w * 0.5, y + h * 0.5, [w * 0.5, 0.0], [0.0, h * 0.5], [r * k, 0.0, 0.0, BOX], [0.0; 4], top, bottom) }
    pub fn stroke(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, c: Rgba) { let k = self.k(); self.put(x + w * 0.5, y + h * 0.5, [w * 0.5, 0.0], [0.0, h * 0.5], [r * k, width * k, 0.0, BOX], [0.0; 4], c, c) }
    /// A box with blurred edges.
    pub fn shade(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, soft: f32, c: Rgba) { let k = self.k(); self.put(x + w * 0.5, y + h * 0.5, [w * 0.5, 0.0], [0.0, h * 0.5], [r * k, 0.0, soft * k, BOX], [0.0; 4], c, c) }
    /// An actual projected triangle sharing the instanced UI batch. The
    /// second triangle of the strip collapses onto the first one's edge.
    pub fn facet(&mut self, a: [f32;2], b: [f32;2], c: [f32;2], base: Rgba, tip: Rgba) {
        let ax = [(b[0]-a[0])*0.5,(b[1]-a[1])*0.5];
        let ay = [(c[0]-a[0])*0.5,(c[1]-a[1])*0.5];
        if (ax[0]*ay[1] - ax[1]*ay[0]).abs() < 0.00001 { return }
        self.put((b[0]+c[0])*0.5, (b[1]+c[1])*0.5, ax, ay, [0.,0.,0.,FACET], [0.;4], base, tip);
    }
    pub fn disc(&mut self, x: f32, y: f32, r: f32, c: Rgba) { self.rect(x - r, y - r, 2.0 * r, 2.0 * r, r, c) }
    /// Circular eyepiece centred on the star. One angular solar radius
    /// spans 64% of the field radius. North is supplied by the observer.
    pub fn eclipse(&mut self, x: f32, y: f32, r: f32, view: inf_universe::eclipse::View, opacity: f32) {
        let c = [1., 1., 1., opacity];
        let data = [view.centre[0] as f32, -view.centre[1] as f32, view.radius as f32, view.covered as f32];
        self.put(x, y, [r, 0.], [0., r], [0., 0., 0., ECLIPSE], data, c, c)
    }
    pub fn ring(&mut self, x: f32, y: f32, r: f32, width: f32, c: Rgba) { self.stroke(x - r, y - r, 2.0 * r, 2.0 * r, r, width, c) }
    pub fn glow(&mut self, x: f32, y: f32, r: f32, c: Rgba) { self.put(x, y, [r, 0.0], [0.0, r], [0.0, 0.0, 0.0, GLOW], [0.0; 4], c, c) }
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Rgba) { self.line2(x0, y0, x1, y1, width, c, c) }
    pub fn line2(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c0: Rgba, c1: Rgba) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let l = (dx * dx + dy * dy).sqrt();
        if l < 1e-4 { return }
        let (ux, uy) = (dx / l, dy / l);
        let (hl, hw) = (l * 0.5 + width * 0.5, width * 0.5);
        let k = self.k();
        // The long axis is "down", so that the gradient runs along the line.
        self.put((x0 + x1) * 0.5, (y0 + y1) * 0.5, [-uy * hw, ux * hw], [ux * hl, uy * hl], [hw * k, 0.0, 0.0, BOX], [0.0; 4], c0, c1);
    }
    /// Part of a circle with round ends. Angles in radians, clockwise from the right.
    pub fn arc(&mut self, x: f32, y: f32, r: f32, width: f32, a0: f32, a1: f32, c: Rgba) { self.arc_tilt(x, y, r, width, a0, a1, 1.0, 0.0, c) }
    /// An arc of a circle seen at an angle: squashed by `flat` along an axis turned by `turn`.
    pub fn arc_tilt(&mut self, x: f32, y: f32, r: f32, width: f32, a0: f32, a1: f32, flat: f32, turn: f32, c: Rgba) {
        let q = r + width * 0.5 + 1.0;
        let (s, co) = turn.sin_cos();
        let k = self.k();
        self.put(x, y, [q * co, q * s], [-q * flat * s, q * flat * co], [r * k, width * 0.5 * k, 0.5 * (a0 + a1), ARC], [0.5 * (a1 - a0).abs(), q * k, flat, 0.0], c, c)
    }
    /// Shows the previous frame of the game.
    pub fn screen(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, tint: Rgba) { let k = self.k(); self.put(x + w * 0.5, y + h * 0.5, [w * 0.5, 0.0], [0.0, h * 0.5], [r * k, 0.0, 0.0, SCREEN], [0.0, 0.0, 1.0, 1.0], tint, tint) }
    /// A little screen made of dots, uploaded with [`Text::dots`].
    pub fn dots(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, uv: [f32; 4], tint: Rgba) { let k = self.k(); self.put(x + w * 0.5, y + h * 0.5, [w * 0.5, 0.0], [0.0, h * 0.5], [r * k, 0.0, 0.0, DOTS], uv, tint, tint) }
    /// Draws one line of text with its baseline at `y`. Returns the width.
    pub fn text(&mut self, g: &Gpu, t: &mut Text, x: f32, y: f32, px: f32, s: &str, align: Align, c: Rgba) -> f32 { self.spaced(g, t, x, y, px, 0.0, s, align, c) }
    /// The same with extra space between letters, as a fraction of the size.
    pub fn spaced(&mut self, g: &Gpu, t: &mut Text, x: f32, y: f32, px: f32, track: f32, s: &str, align: Align, c: Rgba) -> f32 {
        let k = self.k();
        let dev = (px * k).round().clamp(6.0, 400.0);
        let back = 1.0 / k;
        let n = s.chars().count() as f32;
        let w = if align == Align::Left { 0.0 } else { t.width(s, dev) * back + track * px * (n - 1.0).max(0.0) };
        let mut pen = match align { Align::Left => x, Align::Center => x - w * 0.5, Align::Right => x - w };
        let start = pen;
        for ch in s.chars() {
            let q = t.glyph(g, ch, dev as u16);
            if q.size[0] > 0.0 {
                // Snap to device pixels: small text is sharper and never shimmers.
                let p = self.pt(pen, y);
                let (l, tp) = ((p[0] + q.off[0]).round(), (p[1] + q.off[1]).round());
                let h = [q.size[0] * 0.5, q.size[1] * 0.5];
                let clip = self.clip.map(|v| v * self.dpr);
                let col = self.col(c);
                if col[3] > 0 { self.quads.push(Quad { pos: [l + h[0], tp + h[1]], ax: [h[0], 0.0], ay: [0.0, h[1]], p: [0.0, 0.0, 0.0, GLYPH], uv: q.uv, c0: col, c1: col, clip }) }
            }
            pen += q.adv * back + track * px;
        }
        pen - start - track * px
    }
    /// Wrapped text, `y` is the first baseline. Returns the height used.
    pub fn para(&mut self, g: &Gpu, t: &mut Text, x: f32, y: f32, max: f32, px: f32, lead: f32, s: &str, align: Align, c: Rgba) -> f32 {
        let k = self.k();
        let dev = (px * k).round().max(6.0);
        let lines: Vec<String> = t.wrap(s, dev, max * k).into_iter().map(String::from).collect();
        for (i, l) in lines.iter().enumerate() { self.text(g, t, x, y + i as f32 * px * lead, px, l, align, c); }
        lines.len() as f32 * px * lead
    }
}
impl Default for Ui { fn default() -> Self { Ui::new() } }

static ATTR: [VertexAttribute; 8] = vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x4, 4 => Float32x4, 5 => Unorm8x4, 6 => Unorm8x4, 7 => Float32x4];
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U { size: [f32; 2], pad: [f32; 2] }
pub struct UiPass { pipe: RenderPipeline, bind: Option<BindGroup>, key: (u32, u64), range: (u32, u32, u32) }
impl UiPass {
    pub(crate) fn forget_targets(&mut self) { self.bind = None }
    pub fn new(g: &Gpu, s: &Shared) -> UiPass {
        let m = g.module("ui", include_str!("../../../shaders/ui.wgsl"));
        let b = [vertex(&ATTR, size_of::<Quad>(), true)];
        UiPass { pipe: Pipe { buffers: &b, format: Some(g.config.format), blend: Blend::Over, strip: true, ..Pipe::new("ui", &m, "vs", "fs") }.build(g, s), bind: None, key: (u32::MAX, 0), range: (0, 0, 0) }
    }
    pub fn prepare(&mut self, s: &mut Shared, ui: &Ui, size: (u32, u32)) {
        self.range = (s.uniform(&U { size: [size.0 as f32, size.1 as f32], pad: [0.0; 2] }), s.stream.push(&ui.quads), ui.quads.len() as u32);
    }
    /// `epoch` changes when the shared bind group was rebuilt.
    pub fn draw(&mut self, g: &Gpu, s: &Shared, glyphs: &TextureView, screen: &TextureView, epoch: u64, image: (u32, Option<&TextureView>), p: &mut RenderPass) {
        if self.bind.is_none() || self.key != (image.0, epoch) {
            self.bind = Some(s.custom(g, screen, glyphs, image.1));
            self.key = (image.0, epoch);
        }
        p.set_pipeline(&self.pipe);
        p.set_bind_group(0, self.bind.as_ref().unwrap(), &[self.range.0]);
        p.set_vertex_buffer(0, s.stream.at(self.range.1));
        p.draw(0..4, 0..self.range.2);
    }
}
