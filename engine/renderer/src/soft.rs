//! CPU presentation for browsers without a graphics adapter. Colour is
//! straight sRGB at the canvas boundary. Depth is reciprocal camera distance.
//! No drawing operation changes simulation state.
use crate::ui::Rgba;
pub const EDGE: usize = 2048;

#[derive(Default)]
pub(crate) struct Buffer {
    pub width: usize,
    pub height: usize,
    pub ink: Vec<[u8; 4]>,
    pub depth: Vec<f32>,
}

#[inline]
pub(crate) fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
#[inline]
pub(crate) fn len(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

impl Buffer {
    pub(crate) fn size(&mut self, w: usize, h: usize) {
        let w = w.clamp(1, EDGE);
        let h = h.clamp(1, EDGE);
        self.width = w;
        self.height = h;
        self.ink.resize(w * h, [0, 0, 0, 255]);
        self.depth.resize(w * h, 0.);
    }

    pub(crate) fn clear(&mut self, color: [u8; 3]) {
        let [r, g, b] = color;
        self.ink.fill([r, g, b, 255]);
        self.depth.fill(0.);
    }

    pub(crate) fn sample(&self, u: f32, v: f32) -> [f32; 3] {
        if self.width == 0 || self.height == 0 {
            return [0.; 3];
        }
        let x = ((u * self.width as f32) as usize).min(self.width - 1);
        let y = ((v * self.height as f32) as usize).min(self.height - 1);
        let [r, g, b, _] = self.ink[y * self.width + x];
        [r as f32, g as f32, b as f32]
    }

    #[inline]
    pub(crate) fn blend(dst: &mut [u8; 4], color: Rgba) {
        let a = color[3].min(1.);
        if a <= 0. {
            return;
        }
        for i in 0..3 {
            dst[i] = (mix(dst[i] as f32, color[i], a) + 0.5) as u8;
        }
    }
}

pub(crate) struct Mask<'a> {
    pub data: &'a [u8],
    pub side: usize,
}
impl Mask<'_> {
    pub fn at(&self, u: f32, v: f32) -> u8 {
        let x = (u * self.side as f32) as usize;
        let y = (v * self.side as f32) as usize;
        if x >= self.side || y >= self.side {
            return 0;
        }
        self.data[y * self.side + x]
    }
}
mod matter;
mod scene;
mod sky;
mod solid;
mod surface;
use crate::chamber::paper as room;
pub(crate) mod raster;
use crate::{
    Frame, Layer, Quality, Ui,
    land::Land,
    recent::Recent,
    space::{CHART, CHARTS},
    text::Text,
};
use inf_core::{V3, mesh::Mesh};
use inf_universe::{
    galaxy::{Galaxy, Mote},
    web::Web,
};
use std::collections::HashMap;

pub(crate) struct StarField {
    shape: Galaxy,
    motes: Vec<Mote>,
    light: Vec<[f32; 3]>,
}
#[derive(Clone, Copy)]
struct Sky {
    g: u64,
    eye: V3,
    time: f64,
    band: f32,
}
#[derive(Default)]
struct Map {
    w: u32,
    h: u32,
    rgba: Vec<[u8; 4]>,
}
#[derive(Default)]
struct Lens {
    image: Vec<[u8; 4]>,
    size: (u32, u32),
    idle: u8,
}

pub(crate) struct Paper {
    pub canvas: Buffer,
    pub text: Text,
    pub ui: Ui,
    pub quality: Quality,
    pub presented: u64,
    pub window: [f32; 4],
    pub land: Land,
    pub meshes: HashMap<u64, (Mesh, f64)>,
    pub webs: Recent<Web, 3>,
    pub galaxies: Recent<StarField, 4>,
    pub epoch: u64,
    pub stats: (usize, u32),
    scene: Buffer,
    lens: Lens,
    charts: HashMap<u32, Vec<[u8; 4]>>,
    sky: Option<Sky>,
    life: Map,
    slices: room::Slices,
}

impl Paper {
    pub fn new(w: u32, h: u32, font: &[u8], q: Quality) -> Result<Self, String> {
        let mut r = Self {
            canvas: Buffer::default(),
            scene: Buffer::default(),
            text: Text::memory(font)?,
            ui: Ui::new(),
            quality: q,
            window: [0., 0., 1., 1.],
            presented: 0,
            land: Land::new(),
            meshes: HashMap::new(),
            webs: Recent::new(),
            galaxies: Recent::new(),
            epoch: 0,
            stats: (0, 0),
            lens: Lens::default(),
            charts: HashMap::new(),
            sky: None,
            life: Map::default(),
            slices: Default::default(),
        };
        r.resize(w, h);
        r.set_quality(q);
        Ok(r)
    }
    pub fn name(&self) -> &'static str {
        "CPU · 纸上星海"
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        if (w as usize, h as usize) != (self.canvas.width, self.canvas.height) {
            self.canvas.size(w as usize, h as usize);
            self.lens = Lens::default();
        }
    }
    pub fn set_quality(&mut self, q: Quality) {
        self.quality = Quality {
            pixels: 480,
            scale: q.scale.clamp(0.4, 1.),
            msaa: false,
            ao: false,
            bloom: false,
            smooth: false,
            shadow: 0,
            depth: q.depth.min(3),
            views: q.views.min(6),
            detail: q.detail.min(0.45),
        };
    }
    pub fn scene_size(&self) -> (u32, u32) {
        let w = self.canvas.width as f32;
        let h = self.canvas.height as f32;
        let k = self.quality.scale
            * (self.quality.pixels as f32 / w.max(h))
                .min(1.)
                .min((132_000. / (w * h)).sqrt());
        let [_, _, a, b] = self.window;
        (((w * k * a) as u32).max(8), ((h * k * b) as u32).max(8))
    }
    pub fn trim(&mut self) {
        self.webs.clear();
        self.galaxies.clear();
        if !self.charts.is_empty() || self.sky.is_some() {
            self.epoch = self.epoch.wrapping_add(1);
            self.charts.clear();
            self.sky = None;
        }
        self.land.trim(0);
        self.lens = Lens::default();
        self.slices = Default::default();
    }
    pub fn atlas_size(&self) -> (u32, u32) {
        (0, self.charts.len() as u32)
    }
    pub fn lens_copy(&self) -> (u64, u8) {
        (self.lens.image.len() as u64 * 4, self.lens.idle)
    }
    pub fn lens_size(&self) -> (u32, u32) {
        self.lens.size
    }

    pub fn add_web(&mut self, k: u64, w: &Web) {
        self.webs.insert(k, || {
            let stride = w.parcels.len().div_ceil(inf_universe::web::infall::PAPER_LIMIT).max(1);
            Web {
                knots: w.knots.clone(),
                parcels: w.parcels.iter().step_by(stride).copied().collect(),
                now: w.now,
            }
        })
    }
    pub fn add_galaxy(&mut self, k: u64, g: &Galaxy, stars: usize) {
        self.galaxies.insert(k, || {
            let motes = g.motes(stars.min(18_000)).0;
            let light = motes
                .iter()
                .map(|m| {
                    if m.temp < 0. {
                        [1., 0.2, 0.5]
                    } else {
                        inf_universe::blackbody(m.temp as f64).map(f32::sqrt)
                    }
                })
                .collect();
            StarField {
                shape: g.clone(),
                motes,
                light,
            }
        })
    }
    /// Instead of pre-baking a cube texture, reproject the current
    /// galaxy at the recorded eye for each sky rotation.
    pub fn sky(&mut self, g: u64, eye: V3, time: f64, band: f32) -> bool {
        if !self.galaxies.contains_key(&g) {
            return false;
        }
        self.sky = Some(Sky { g, eye, time, band });
        true
    }
    pub fn add_chart(&mut self, i: u32, c: &[[u8; 4]]) {
        if i < CHARTS && c.len() == CHART * CHART / 2 {
            self.charts.insert(i, c.to_vec());
        }
    }
    pub fn set_life(&mut self, w: u32, h: u32, map: &[[u8; 4]]) {
        if w > 0 && h > 0 && u64::from(w) * u64::from(h) == map.len() as u64 {
            self.life = Map {
                w,
                h,
                rgba: map.to_vec(),
            };
        }
    }
    pub fn render(&mut self, f: &Frame) -> bool {
        let (w, h) = self.scene_size();
        self.scene.size(w as usize, h as usize);
        self.scene.clear([4, 6, 13]);
        self.land.submitted = (0, 0);
        self.land.quarters = (0, 0);
        self.stats = (0, 0);
        if !self.lens.image.is_empty() {
            self.lens.idle += 1;
            if self.lens.idle > 12 {
                self.lens = Lens::default()
            }
        }
        for layer in f.layers {
            self.scene.depth.fill(0.);
            match layer {
                Layer::Web(v) => {
                    if let Some(web) = self.webs.touch(&v.key) {
                        sky::web(&mut self.scene, v, web)
                    }
                }
                Layer::Galaxy(v) => {
                    if let Some(g) = self.galaxies.touch(&v.key) {
                        sky::galaxy(&mut self.scene, v, g)
                    }
                }
                Layer::Isles(v) => sky::isles(&mut self.scene, v),
                Layer::Space(v) => self.space(v),
                Layer::Land(v) => self.surface(v),
                Layer::Room(room, over) => {
                    self.stats = self
                        .slices
                        .paint(&mut self.scene, room, self.quality, *over)
                }
                Layer::Crystal(v) => matter::crystal(&mut self.scene, v),
                Layer::Beads(v) => matter::beads(&mut self.scene, v),
                Layer::Cloud(v) => matter::cloud(&mut self.scene, v),
            }
        }
        if !f.layers.is_empty() {
            self.scene.grade(&f.look);
        }
        self.canvas
            .expand(&self.scene, self.window, f.look.warp, f.look.fringe);
        if let Some(mask) = self.text.mask() {
            crate::ui::soft::draw(&mut self.canvas, &self.ui, mask, &self.scene)
        }
        self.slices.mirror(f.mirror.then_some(&self.scene));
        self.presented = self.presented.wrapping_add(1);
        true
    }
}

#[cfg(test)]
mod tests;
