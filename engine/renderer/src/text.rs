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

enum Atlas {
    Device { queue: Queue, tex: Texture, view: TextureView },
    Memory(Vec<u8>),
}

pub struct Text {
    font: fontdue::Font,
    letters: Option<fontdue::Font>,
    pub fallback: Option<Fallback>,
    map: HashMap<(char, u16), Glyph>,
    atlas: Atlas, size: u32,
    shelves: Vec<(u32, u32, u32)>, top: u32,
    /// Changes whenever the atlas was emptied; cached layouts must then be rebuilt.
    pub epoch: u32,
}
impl Text {
    pub fn new(g: &Gpu, font: &[u8]) -> Result<Text, String> {
        let size = 2048.min(g.caps.max_texture);
        let tex = g.texture("glyphs", (size, size, 1), TextureDimension::D2, TextureFormat::R8Unorm, TextureUsages::COPY_DST);
        let atlas = Atlas::Device { queue: g.queue.clone(), view: tex.create_view(&Default::default()), tex };
        Self::from_atlas(font, size, atlas)
    }
    pub(crate) fn memory(font: &[u8]) -> Result<Self, String> {
        let size = 2048;
        Self::from_atlas(font, size, Atlas::Memory(vec![0; (size * size) as usize]))
    }
    fn from_atlas(font: &[u8], size: u32, atlas: Atlas) -> Result<Self, String> {
        let font = fontdue::Font::from_bytes(font, fontdue::FontSettings { scale: 40.0, ..Default::default() })?;
        Ok(Text { font, letters: None, fallback: None, map: HashMap::new(), atlas, size, shelves: vec![], top: FIRST, epoch: 0 })
    }
    pub(crate) fn view(&self) -> Option<&TextureView> {
        if let Atlas::Device { view, .. } = &self.atlas { Some(view) } else { None }
    }
    pub(crate) fn mask(&self) -> Option<crate::soft::Mask<'_>> {
        if let Atlas::Memory(data) = &self.atlas { Some(crate::soft::Mask { data, side: self.size as usize }) } else { None }
    }
    fn write(&mut self, x: u32, y: u32, w: u32, h: u32, src: &[u8]) {
        if src.len() != (w * h) as usize || w == 0 || x + w > self.size || y + h > self.size { return }
        match &mut self.atlas {
            Atlas::Device { queue, tex, .. } => crate::gpu::upload(queue, tex, (x, y, 0), (w, h, 1), 1, src),
            Atlas::Memory(data) => {
                let base = (y * self.size + x) as usize;
                for (i, row) in src.chunks_exact(w as usize).enumerate() {
                    let start = base + i * self.size as usize;
                    data[start..start + row.len()].copy_from_slice(row)
                }
            }
        }
    }
    /// Uploads a screen of 16 colours, one number for each dot. Returns where it lies.
    pub fn dots(&mut self, slot: u32, colours: &[u8]) -> [f32; 4] {
        let slot = slot % (self.size / (DOTS + 1));
        let (x, y, s) = (1 + slot * (DOTS + 1), 1, self.size as f32);
        if colours.len() == (DOTS * DOTS) as usize { self.write(x, y, DOTS, DOTS, &colours.iter().map(|c| c * 16 + 8).collect::<Vec<_>>()) }
        [x as f32 / s, y as f32 / s, (x + DOTS) as f32 / s, (y + DOTS) as f32 / s]
    }
    /// A separate face containing the remaining full-width glyphs. On native
    /// platforms the opening font is complete and no second face is needed.
    pub fn extend(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        if self.letters.is_some() { return Err("font already loaded") }
        let face = supplemental(&self.font, bytes)?;
        // Some of these may already have been drawn as dots. Leave the other
        // cached glyphs, their UVs, and the programmable screens alone.
        self.map.retain(|(c, _), _| !face.has_glyph(*c));
        self.letters = Some(face);
        self.epoch = self.epoch.wrapping_add(1);
        Ok(())
    }
    pub fn character_count(&self) -> usize {
        self.font.chars().len() + self.letters.as_ref().map_or(0, |f| f.chars().len())
    }
    fn face(&self, c: char) -> Option<&fontdue::Font> {
        if self.font.has_glyph(c) { Some(&self.font) }
        else { self.letters.as_ref().filter(|f| f.has_glyph(c)) }
    }
    pub fn has(&self, c: char) -> bool { self.face(c).is_some() }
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
    pub fn glyph(&mut self, c: char, px: u16) -> Glyph {
        if let Some(v) = self.map.get(&(c, px)) { return *v }
        let mut r = None;
        if !self.has(c) && !c.is_whitespace() && let Some(f) = &mut self.fallback { r = f(c, px as f32) }
        let r = r.unwrap_or_else(|| { let (m, d) = self.face(c).unwrap_or(&self.font).rasterize(c, px as f32); Raster { w: m.width as u32, h: m.height as u32, left: m.xmin as f32, top: (m.ymin + m.height as i32) as f32, adv: m.advance_width, data: d } });
        let mut v = Glyph { adv: r.adv, off: [r.left, -r.top], size: [r.w as f32, r.h as f32], uv: [0.0; 4] };
        if r.w > 0 && r.h > 0 {
            let at = self.place(r.w, r.h).or_else(|| { self.map.clear(); self.shelves.clear(); self.top = FIRST; self.epoch += 1; self.place(r.w, r.h) });
            if let Some((x, y)) = at {
                self.write(x, y, r.w, r.h, &r.data);
                let s = self.size as f32;
                v.uv = [x as f32 / s, y as f32 / s, (x + r.w) as f32 / s, (y + r.h) as f32 / s];
            }
        }
        self.map.insert((c, px), v);
        v
    }
    /// Advance width without touching the atlas.
    pub fn advance(&self, c: char, px: f32) -> f32 { if let Some(f) = self.face(c) { f.metrics(c, px).advance_width } else if c.is_whitespace() { self.font.metrics(c, px).advance_width } else { px } }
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

fn supplemental(base: &fontdue::Font, data: &[u8]) -> Result<fontdue::Font, &'static str> {
    if data.len() > 1024 * 1024 || data.get(..4) != Some(b"OTTO") {
        return Err("invalid font header");
    }
    let font = fontdue::Font::from_bytes(data, fontdue::FontSettings { scale: 40.0, ..Default::default() })?;
    if font.chars().is_empty() || font.chars().keys().any(|&c| {
        !('\u{4e00}'..='\u{9fff}').contains(&c)
            || base.has_glyph(c)
            || font.metrics(c, 16.).advance_width != 16.
    }) {
        return Err("unexpected glyph metrics");
    }
    Ok(font)
}

#[cfg(test)]
mod tests;
