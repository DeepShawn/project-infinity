//! The ground of the planet in focus: streamed tiles, sky, sea and clouds.

use crate::{deep::{Cam, Camera}, gpu::*, wild::{self, Place, Wild, WildView}};
use bytemuck::{Pod, Zeroable};
use inf_core::{Quat, V3, mesh::Prop};
use inf_universe::planet::{Tile, TileId, Vert};
use std::collections::HashMap;
use wgpu::*;

mod visibility;
pub(crate) mod quarters;
#[cfg(test)]
pub(crate) mod suncheck;
use visibility::{Bounds, Frustum};

#[derive(Clone, Copy, Debug)]
pub struct LandView<'a> {
    /// Metres from the planet's centre, in the frame that turns with it.
    pub planet: u64, pub cam: Camera, pub radius: f64,
    pub tiles: &'a [TileId], /** Opacity of the ground: below 1 the disc drawn by the space layer shows through. */ pub fade: f32,
    pub sun: V3, pub sun_color: [f32; 3], pub bright: f32,
    /// True angular sizes for an observer in the rotating surface frame.
    pub solar: Option<inf_universe::eclipse::Sunlight>,
    pub filtered: bool,
    /// Scattering colour times density, height over which air thins.
    pub air: [f32; 3], pub scale: f64, pub cloud: f32, pub cloud_tint: [f32; 3], pub cloud_height: f64,
    pub seed: f32, /** 0 none, 1 water, 2 lava. */ pub sea: u8, pub plant: [f32; 3], /** Whether the life map belongs to this planet. */ pub living: bool, /** How strongly the lands of its nations are coloured. */ pub realm: f32,
    pub sky: f32, pub sky_turn: Quat,
    /// Body-fixed equilibrium sea, enabled for coastal expeditions.
    pub tide: inf_universe::tide::Field,
    /// What stands on it.
    pub wild: Option<WildView<'a>>,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U { c: Cam, beta: [f32; 4], size: [f32; 4], sun: [f32; 4], color: [f32; 4], up: [f32; 4], cloud: [f32; 4], look: [f32; 4], sky: [f32; 4], plant: [f32; 4], more: [f32; 4], shift: [f32; 4], base: [f32; 4], wind: [f32; 4], casts: [f32; 4], herd: [f32; 4], open: [f32; 4], streets: [[f32; 4]; 3], tide: [[f32; 4]; 2], disc: [f32; 4], moon: [f32; 4], cast: [[[f32; 4]; 4]; 3] }
static VERT: [VertexAttribute; 4] = vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Snorm8x4, 3 => Unorm8x4];
static TILE: [VertexAttribute; 2] = vertex_attr_array![4 => Float32x4, 5 => Float32x4];

enum Geometry { Device(Buffer), Memory { verts: Box<[Vert]>, grass: Box<[Prop]> } }
struct Mesh { buf: Geometry, center: V3, bounds: Bounds, quarters: quarters::Quarters, used: std::cell::Cell<u64> }
struct Pipes { land: RenderPipeline, sky: RenderPipeline, cloud: RenderPipeline, clear: RenderPipeline, samples: u32 }
pub struct Land {
    /// Loaded patches considered and actually submitted during the last render.
    pub(crate) submitted: (usize, usize),
    pub(crate) ground_indices: u32,
    /// Kept/considered quarters of the tiles that pass the coarse cull.
    pub(crate) quarters: (u32,u32),
    module: Option<ShaderModule>, pipes: Option<Pipes>, index: Option<Buffer>, tiles: HashMap<(u64, TileId), Mesh>, frame: u64, life: Option<(Texture, (u32, u32))>, pub wild: Wild }
struct Draw { key:(u64, TileId), base:u32, distance:f64, mask:u8 }
pub struct Ready { off: u32, tiles: Vec<Draw>, cloud: bool, sky: bool, wild: Option<wild::Ready> }

impl Land {
    pub fn terrain_counts(&self) -> (usize, usize) { self.submitted }
    /// Number of hardware triangle indices issued for the ground in this frame.
    pub fn indices_submitted(&self) -> u32 { self.ground_indices }
    pub fn quarter_counts(&self) -> (u32,u32) { self.quarters }
    pub fn new() -> Land { Land { submitted: (0,0), ground_indices:0, quarters:(0,0), module: None, pipes: None, index: None, tiles: HashMap::new(), frame: 0, life: None, wild: Wild::default() } }
    /// Whether a tile is loaded. Asking keeps it: pieces that wait for their neighbours, or that
    /// have been split further, are needed as much as those that are drawn.
    pub fn has(&self, planet: u64, id: TileId) -> bool { self.tiles.get(&(planet, id)).is_some_and(|t| { t.used.set(self.frame); true }) }
    /// Starts a new round of asking.
    pub fn begin(&mut self) { self.frame += 1 }
    pub fn count(&self) -> usize { self.tiles.len() }
    pub fn add(&mut self, g: &Gpu, planet: u64, t: &Tile) {
        self.install(planet, t, Geometry::Device(g.buffer("tile", bytemuck::cast_slice::<Vert, u8>(&t.verts), BufferUsages::VERTEX)))
    }
    fn install(&mut self, planet: u64, t: &Tile, buf: Geometry) {
        self.tiles.insert((planet, t.id), Mesh { buf, center: t.center, bounds: Bounds::new(t), quarters: quarters::Quarters::new(t), used: std::cell::Cell::new(self.frame) });
    }
    pub(crate) fn add_local(&mut self, planet: u64, t: &Tile) {
        self.install(planet, t, Geometry::Memory { verts: t.verts.clone().into_boxed_slice(), grass: Box::default() })
    }
    pub(crate) fn sow_local(&mut self, planet: u64, id: TileId, plants: &[Prop]) {
        if let Some(m) = self.tiles.get_mut(&(planet, id)) && let Geometry::Memory { grass, .. } = &mut m.buf { *grass = plants.into() }
    }
    /// The same conservative tile bounds and maximum tide displacement
    /// as the hardware path. Looking up a tile keeps it resident.
    pub(crate) fn visible_local(&mut self, v: &LandView, size: (u32, u32), near: f64) -> Vec<(TileId, u8)> {
        let c = v.cam.gpu(size, 1.0, near, 4.0 * v.radius);
        let frustum = Frustum::new(&c).displaced(v.tide.bound());
        let mut tiles = Vec::with_capacity(v.tiles.len());
        for id in v.tiles {
            let Some(t) = self.tiles.get(&(v.planet, *id)) else { continue };
            t.used.set(self.frame);
            self.submitted.0 += 1;
            let offset = t.center - v.cam.eye;
            let [x,y,z] = offset.f32();
            let o = [x,y,z,1.0];
            if !frustum.misses(&t.bounds, o) {
                // Keep the old list for vegetation, including patches with
                // no visible ground and a crown still in the picture.
                let mask = t.quarters.mask(&frustum, o);
                self.quarters.0 += mask.count_ones();
                self.quarters.1 += 4;
                tiles.push((*id, mask));
                self.submitted.1 += usize::from(mask != 0);
            }
        }
        tiles
    }
    pub(crate) fn local(&self, planet: u64, id: TileId) -> Option<(V3, &[Vert], &[Prop])> {
        let t = self.tiles.get(&(planet, id))?;
        let Geometry::Memory { verts, grass } = &t.buf else { return None };
        t.used.set(self.frame);
        Some((t.center, verts, grass))
    }
    /// Forgets everything: the worlds have changed.
    pub fn clear(&mut self) { self.tiles.clear(); self.wild.clear(); self.wild.mow(|_| false) }
    /// A building site has been prepared. Keep the rest of the planet, including the
    /// coarse tiles that cover this spot until the new ground is ready.
    pub fn regrade(&mut self, planet: u64, dir: V3, radius: f64, reach: f64) {
        self.tiles.retain(|(p, t), _| {
            let width = t.span() * radius;
            *p != planet || width > 16.0 * reach || (t.dir(0.5, 0.5) - dir).len() * radius > reach + width
        });
        self.wild.mow(|k| self.tiles.contains_key(k));
    }
    /// Forgets the tiles that were not needed for longest.
    pub fn trim(&mut self, keep: usize) {
        if self.tiles.len() <= keep { return }
        let mut age: Vec<_> = self.tiles.iter().map(|(k, t)| (t.used.get(), *k)).filter(|k| k.0 + 2 < self.frame).collect();
        age.sort_unstable();
        let many = (self.tiles.len() - keep).min(age.len());
        for (_, k) in &age[..many] { self.tiles.remove(k); }
        self.wild.mow(|k| self.tiles.contains_key(k));
    }
    /// The map of living things: plants, lamps, fields and herds in the four channels.
    pub fn set_life(&mut self, g: &Gpu, s: &mut Shared, w: u32, h: u32, map: &[[u8; 4]]) {
        if self.life.as_ref().is_none_or(|l| l.1 != (w, h)) {
            let t = g.texture("life", (w, h, 1), TextureDimension::D2, TextureFormat::Rgba8Unorm, TextureUsages::COPY_DST);
            s.views.life = t.create_view(&Default::default());
            s.rebind(g);
            self.life = Some((t, (w, h)));
        }
        g.upload(&self.life.as_ref().unwrap().0, (0, 0, 0), (w, h, 1), 4, bytemuck::cast_slice(map));
    }
    fn pipes(&mut self, g: &Gpu, s: &Shared, samples: u32) {
        if self.pipes.as_ref().is_some_and(|p| p.samples == samples) { return }
        let m = self.module.get_or_insert_with(|| g.modules("land", &[include_str!("../../../shaders/air.wgsl"), include_str!("../../../shaders/ground.wgsl"), include_str!("../../../shaders/land.wgsl")]));
        let b = [vertex(&VERT, size_of::<Vert>(), false), vertex(&TILE, 32, true)];
        let le = CompareFunction::LessEqual;
        let f = Some(g.caps.hdr);
        self.index.get_or_insert_with(|| g.buffer("tile quarters", bytemuck::cast_slice(&quarters::indices()), BufferUsages::INDEX));
        self.pipes = Some(Pipes {
            land: Pipe { buffers: &b, format: f, samples, blend: Blend::Over, depth: Some((true, CompareFunction::Less)), ..Pipe::new("land", m, "vs", "fs_land") }.build(g, s),
            sky: Pipe { format: f, samples, depth: Some((false, le)), ..Pipe::new("land sky", m, "vs_full", "fs_sky") }.build(g, s),
            cloud: Pipe { format: f, samples, blend: Blend::Over, depth: Some((false, le)), ..Pipe::new("clouds", m, "vs_full", "fs_cloud") }.build(g, s),
            clear: Pipe { format: f, samples, blend: Blend::Hidden, depth: Some((true, CompareFunction::Always)), ..Pipe::new("clear", m, "vs_full", "fs_clear") }.build(g, s),
            samples,
        });
    }
    pub fn prepare(&mut self, g: &Gpu, s: &mut Shared, v: &LandView, size: (u32, u32), samples: u32, steps: u32) -> Ready {
        self.pipes(g, s, samples);
        let r = v.cam.eye.len();
        let h = r - v.radius;
        let up = v.cam.eye / r;
        let f = |v: V3, w: f32| [v.x as f32, v.y as f32, v.z as f32, w];
        let c = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
        let haze = 0.06 * (v.air[0] * 0.2 + v.air[1] * 0.7 + v.air[2] * 0.1);
        let near = (h.abs() * 0.02).clamp(0.05, 1000.0);
        // Shadows, seen from wherever the things of a pass are placed.
        let w = v.wild.filter(|_| v.fade >= 1.0);
        let maps = w.filter(|w| w.side > 0).map_or(0, |w| w.casts.iter().flatten().count());
        let moving = w.filter(|w| w.side > 0).and_then(|w| w.herd).and_then(|h| h.cast);
        let cast = |origin: V3| core::array::from_fn(|i| if i < wild::CASTS { w.and_then(|w| w.casts[i]) } else { moving }.map_or([[0.0; 4]; 4], |c| wild::matrix(c.at, c.sun, c.range, origin)));
        let texel = |i: usize| w.and_then(|w| w.casts[i].map(|c| (2.0 * c.range / w.side.max(1) as f64) as f32)).unwrap_or(1.0);
        let wrap = |p: V3| f(V3 { x: p.x.rem_euclid(512.0), y: p.y.rem_euclid(512.0), z: p.z.rem_euclid(512.0) }, 0.0);
        let [diag, mixed] = v.tide.coefficients();
        let (edge, shadow, moon) = v.solar.map_or((0.0052, V3::ZERO, 0.), |s| s.chords());
        let px = 2. * v.cam.tan[0] / size.0.max(1) as f64;
        let u = U {
            tide: [c(diag, v.tide.bound() as f32), c(mixed, 0.)],
            disc: [edge as f32, px as f32, v.filtered as u8 as f32, 0.],
            moon: f(shadow, moon as f32),
            streets: w.and_then(|w| w.streets).map_or([[0.0; 4]; 3], |t| [
                f(t.centre - v.cam.eye, t.radius as f32), f(t.x, t.first as f32), f(t.z, t.pitch as f32),
            ]),
            c: v.cam.gpu(size, 1.0, near, 4.0 * v.radius), beta: c(v.air.map(|a| a * 0.27), haze), size: [v.radius as f32, v.scale as f32, (7.0 * v.scale) as f32, 11.0 * v.bright],
            sun: f(v.sun, 1.0), color: c(v.sun_color, steps as f32 * 0.7), up: f(up, h as f32), cloud: c(v.cloud_tint, v.cloud), look: [v.seed, v.sea as f32, v.cloud_height as f32, v.fade],
            sky: [v.sky_turn.x as f32, v.sky_turn.y as f32, v.sky_turn.z as f32, v.sky_turn.w as f32], plant: c(v.plant, if v.living { 1.0 + v.realm } else { 0.0 }), more: [v.sky, steps as f32, 0.0, w.and_then(|w| w.streets).map_or(0.0, |t| t.age as f32)],
            shift: [0.0, 0.0, 0.0, w.map_or(0.0, |w| w.storm)], base: { let mut b = wrap(v.cam.eye); b[3] = (samples > 1) as u8 as f32; b }, wind: f(w.map_or(V3::X, |w| w.wind), 1.0), casts: [maps as f32, texel(0), texel(1), w.map_or(1.0, |w| w.side as f32)], herd: [w.zip(moving).map_or(0.0, |(w, c)| (2.0 * c.range / w.side as f64) as f32), 0.0, 0.0, 0.0], open: w.and_then(|w| w.open).map_or([0.0; 4], |(c, r)| f(c, r as f32)), cast: cast(v.cam.eye),
        };
        let off = s.uniform(&u);
        let frustum = Frustum::new(&u.c).displaced(v.tide.bound());
        let mut tiles = Vec::with_capacity(v.tiles.len());
        for id in v.tiles {
            let k = (v.planet, *id);
            let Some(m) = self.tiles.get_mut(&k) else { continue };
            m.used.set(self.frame);
            self.submitted.0 += 1;
            let relative = m.center - v.cam.eye;
            let o = f(relative, 1.0);
            if frustum.misses(&m.bounds, o) { continue }
            let mask = m.quarters.mask(&frustum, o);
            self.quarters.0 += mask.count_ones();
            self.quarters.1 += 4;
            if mask == 0 { continue }
            self.ground_indices += quarters::range(mask).len() as u32;
            // The finest detail noise repeats every 8192 m.
            let b = |x: f64| x.rem_euclid(8192.0);
            let base = s.stream.push(&[[o, [b(m.center.x) as f32, b(m.center.y) as f32, b(m.center.z) as f32, id.level as f32]]]);
            tiles.push(Draw { key: k, base, distance: relative.len2(), mask });
        }
        // Near things first, so that hidden ones cost nothing.
        tiles.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        self.submitted.1 += tiles.len();
        let wild = w.map(|w| self.wild.prepare(g, s, v.planet, &w, samples, off, &|t| t.dir(0.5, 0.5).dot(v.cam.eye.norm()) > 1.0 - 0.5 * (7.0 / v.radius + 0.62 * t.span()).powi(2), &mut |s, p| s.uniform(&match p {
            Place::Eye => u,
            Place::Tile(id) => { let c = id.dir(0.5, 0.5) * v.radius; let c = self.tiles.get(&(v.planet, id)).map_or(c, |t| t.center); U { shift: f(c - v.cam.eye, w.storm), base: { let mut b = wrap(c); b[3] = u.base[3]; b }, more: [v.sky, steps as f32, w.far, 0.0], ..u } }
            // A map knows only itself, and nothing in it moves.
            Place::Cast(i) => if i < wild::CASTS { w.casts[i] } else { moving }.map_or(u, |c| { let k = wild::matrix(c.at, c.sun, c.range, c.at); U { shift: [0.0; 4], base: wrap(c.at), cast: [k; 3], ..u } }),
        })));
        Ready { off, tiles, cloud: v.cloud > 0.02 && v.cloud_height > 0.0, sky: v.fade >= 1.0, wild }
    }
    /// Renders what has to be there before the picture is begun.
    pub fn shadows(&self, s: &Shared, e: &mut CommandEncoder, r: &Ready) { if let Some(w) = &r.wild { self.wild.shadows(s, e, w) } }
    pub fn draw(&self, s: &Shared, p: &mut RenderPass, r: &Ready) {
        let (Some(pp), Some(ib)) = (&self.pipes, &self.index) else { return };
        p.set_bind_group(0, &s.main, &[r.off]);
        p.set_pipeline(&pp.clear);
        p.draw(0..3, 0..1);
        p.set_pipeline(&pp.land);
        p.set_index_buffer(ib.slice(..), IndexFormat::Uint16);
        for t in &r.tiles {
            let Geometry::Device(buf) = &self.tiles[&t.key].buf else { continue };
            p.set_vertex_buffer(0, buf.slice(..));
            p.set_vertex_buffer(1, s.stream.at(t.base));
            p.draw_indexed(quarters::range(t.mask), 0, 0..1);
        }
        if let Some(w) = &r.wild { self.wild.draw(s, p, w); p.set_bind_group(0, &s.main, &[r.off]) }
        if r.sky { p.set_pipeline(&pp.sky); p.draw(0..3, 0..1) }
        if r.cloud { p.set_pipeline(&pp.cloud); p.draw(0..3, 0..1) }
    }
}
impl Default for Land { fn default() -> Self { Land::new() } }
