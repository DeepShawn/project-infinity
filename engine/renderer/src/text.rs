//! Text: glyphs are rasterised when first needed and kept in one atlas texture.

use crate::gpu::Gpu;
use std::collections::HashMap;
use wgpu::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct Glyph { pub uv: [f32; 4], /** Offset of the bitmap's top left from the pen, y down. */ pub off: [f32; 2], pub size: [f32; 2], pub adv: f32 }
/// A coverage bitmap made elsewhere, for characters the built-in font lacks.
pub struct Raster { pub w: u32, pub h: u32, pub left: f32, /** Distance from the baseline up to the top row. */ pub top: f32, pub adv: f32, pub data: Vec<u8> }
pub type Fallback = Box<dyn FnMut(char, f32) -> Option<Raster>>;

/// The width and height of a little screen, whose dots lie above the letters in the same picture.
pub const DOTS: u32 = 128;
const FIRST: u32 = DOTS + 3;

pub struct Text {
    font: fontdue::Font,
    pub fallback: Option<Fallback>,
    map: HashMap<(char, u16), Glyph>,
    tex: Texture, pub view: TextureView, size: u32,
    shelves: Vec<(u32, u32, u32)>, top: u32,
    /// Changes whenever the atlas was emptied; cached layouts must then be rebuilt.
    pub epoch: u32,
}
impl Text {
    pub fn new(g: &Gpu, font: &[u8]) -> Result<Text, String> {
        let font = fontdue::Font::from_bytes(font, fontdue::FontSettings { scale: 40.0, ..Default::default() })?;
        let size = 2048.min(g.caps.max_texture);
        let tex = g.texture("glyphs", (size, size, 1), TextureDimension::D2, TextureFormat::R8Unorm, TextureUsages::COPY_DST);
        Ok(Text { font, fallback: None, map: HashMap::new(), view: tex.create_view(&Default::default()), tex, size, shelves: vec![], top: FIRST, epoch: 0 })
    }
    /// Uploads a screen of 16 colours, one number for each dot. Returns where it lies.
    pub fn dots(&mut self, g: &Gpu, slot: u32, colours: &[u8]) -> [f32; 4] {
        let slot = slot % (self.size / (DOTS + 1));
        let (x, y, s) = (1 + slot * (DOTS + 1), 1, self.size as f32);
        if colours.len() == (DOTS * DOTS) as usize { g.upload(&self.tex, (x, y, 0), (DOTS, DOTS, 1), 1, &colours.iter().map(|c| c * 16 + 8).collect::<Vec<_>>()) }
        [x as f32 / s, y as f32 / s, (x + DOTS) as f32 / s, (y + DOTS) as f32 / s]
    }
    pub fn has(&self, c: char) -> bool { self.font.lookup_glyph_index(c) != 0 }
    fn place(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        let (w, h) = (w + 1, h + 1);
        // The lowest shelf that fits without wasting more than a third of its height.
        if let Some(s) = self.shelves.iter_mut().filter(|s| s.1 >= h && s.1 * 2 <= h * 3 && s.2 + w <= self.size).min_by_key(|s| s.1) { let p = (s.2, s.0); s.2 += w; return Some(p) }
        let sh = h.next_multiple_of(4);
        if self.top + sh > self.size || w > self.size { return None }
        self.shelves.push((self.top, sh, 1 + w));
        self.top += sh;
        Some((1, self.top - sh))
    }
    pub fn glyph(&mut self, g: &Gpu, c: char, px: u16) -> Glyph {
        if let Some(v) = self.map.get(&(c, px)) { return *v }
        let mut r = None;
        if !self.has(c) && !c.is_whitespace() && let Some(f) = &mut self.fallback { r = f(c, px as f32) }
        let r = r.unwrap_or_else(|| { let (m, d) = self.font.rasterize(c, px as f32); Raster { w: m.width as u32, h: m.height as u32, left: m.xmin as f32, top: (m.ymin + m.height as i32) as f32, adv: m.advance_width, data: d } });
        let mut v = Glyph { adv: r.adv, off: [r.left, -r.top], size: [r.w as f32, r.h as f32], uv: [0.0; 4] };
        if r.w > 0 && r.h > 0 {
            let at = self.place(r.w, r.h).or_else(|| { self.map.clear(); self.shelves.clear(); self.top = FIRST; self.epoch += 1; self.place(r.w, r.h) });
            if let Some((x, y)) = at {
                g.upload(&self.tex, (x, y, 0), (r.w, r.h, 1), 1, &r.data);
                let s = self.size as f32;
                v.uv = [x as f32 / s, y as f32 / s, (x + r.w) as f32 / s, (y + r.h) as f32 / s];
            }
        }
        self.map.insert((c, px), v);
        v
    }
    /// Advance width without touching the atlas.
    pub fn advance(&self, c: char, px: f32) -> f32 { if self.has(c) || c.is_whitespace() { self.font.metrics(c, px).advance_width } else { px } }
    pub fn width(&self, s: &str, px: f32) -> f32 { s.chars().map(|c| self.advance(c, px)).sum() }
    /// Breaks text into lines no wider than `max`. Chinese may break anywhere except before
    /// closing punctuation; words of Latin letters stay whole.
    pub fn wrap<'s>(&self, s: &'s str, px: f32, max: f32) -> Vec<&'s str> {
        let mut out = vec![];
        for para in s.split('\n') {
            let (mut start, mut w, mut brk, mut wb) = (0, 0.0, 0, 0.0);
            let mut prev = ' ';
            for (i, c) in para.char_indices() {
                let latin = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '\'');
                let glued = "，。、；：！？）》」』”’…—%".contains(c) || (latin(prev) && latin(c)) || "（《「『“‘".contains(prev);
                if !glued && i > start { brk = i; wb = w }
                let a = self.advance(c, px);
                if w + a > max && brk > start { out.push(para[start..brk].trim_end()); start = brk; w -= wb; wb = 0.0; if c == ' ' && start == i { start += 1; prev = c; w = 0.0; continue } }
                w += a;
                prev = c;
            }
            out.push(&para[start..]);
        }
        out
    }
}
