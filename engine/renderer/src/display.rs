//! A scene, its cache and the display that owns them. The simulation only
//! submits meshes, frames and text. No device or web API is required to
//! create the software variant.
use crate::{Frame, Gpu, Quality, Renderer, Ui, land::Land, soft::Paper, spectrum, text::Text};
use Backend::{Device, Local};
use inf_core::{
    V3,
    mesh::{Mesh, Prop},
};
use inf_universe::{
    galaxy::Galaxy,
    planet::{Tile, TileId},
    web::Web,
};

enum Backend {
    Device(Box<Renderer>),
    Local(Box<Paper>),
}
pub struct Display(Backend);

// The two renderers share the public frame protocol and no writable
// resources. Pick the branch *before* borrowing any of its caches.
macro_rules! choose {
    ($this:ident, $r:ident, $gpu:expr, $cpu:expr) => {
        match $this {
            Display(Device($r)) => $gpu,
            Display(Local($r)) => $cpu,
        }
    };
}
impl Display {
    pub fn new(gpu: Gpu, font: &[u8], q: Quality) -> Result<Self, String> {
        Renderer::new(gpu, font, q).map(|r| Self(Device(Box::new(r))))
    }
    pub fn paper(w: u32, h: u32, font: &[u8], q: Quality) -> Result<Self, String> {
        Paper::new(w, h, font, q).map(|p| Self(Local(Box::new(p))))
    }
    pub fn hardware(&self) -> Option<&Renderer> {
        if let Device(r) = &self.0 {
            Some(r)
        } else {
            None
        }
    }
    pub fn hardware_mut(&mut self) -> Option<&mut Renderer> {
        if let Device(r) = &mut self.0 {
            Some(r)
        } else {
            None
        }
    }
    pub fn names(&self) -> (&str, &str) {
        choose!(
            self,
            r,
            (&r.gpu.caps.backend, &r.gpu.caps.name),
            (if cfg!(target_arch = "wasm32") { "Canvas2D" } else { "softbuffer" }, r.name())
        )
    }
    pub fn pixels(&self) -> Option<&[u8]> {
        if let Local(r) = &self.0 {
            Some(bytemuck::cast_slice(&r.canvas.ink))
        } else {
            None
        }
    }
    pub fn extent(&self) -> (u32, u32) {
        choose!(
            self,
            r,
            (r.gpu.config.width, r.gpu.config.height),
            (r.canvas.width as u32, r.canvas.height as u32)
        )
    }
    pub fn presented(&self) -> u64 {
        choose!(self, r, r.presented, r.presented)
    }
    pub fn lost(&self) -> bool {
        self.hardware().is_some_and(|r| r.gpu.lost())
    }
    pub fn behind(&self) -> bool {
        self.hardware().is_some_and(|r| r.gpu.behind())
    }
    pub fn tools(&mut self) -> (&mut Ui, &mut Text) {
        choose!(self, r, (&mut r.ui, &mut r.text), (&mut r.ui, &mut r.text))
    }
    pub fn ui(&mut self) -> &mut Ui {
        self.tools().0
    }
    pub fn text(&self) -> &Text {
        choose!(self, r, &r.text, &r.text)
    }
    pub fn window(&mut self, rect: [f32; 4]) {
        choose!(self, r, r.window = rect, r.window = rect)
    }
    pub fn trim(&mut self) {
        choose!(self, r, r.trim(), r.trim())
    }
    pub fn resize(&mut self, w: u32, h: u32) {
        choose!(self, r, r.resize(w, h), r.resize(w, h))
    }
    pub fn set_quality(&mut self, q: Quality) {
        choose!(self, r, r.set_quality(q), r.set_quality(q))
    }
    pub fn quality(&self) -> Quality {
        choose!(self, r, r.quality(), r.quality)
    }
    pub fn scene_size(&self) -> (u32, u32) {
        choose!(self, r, r.scene_size(), r.scene_size())
    }
    pub fn lens_size(&self) -> (u32, u32) {
        choose!(self, r, r.lens_size(), r.lens_size())
    }
    pub fn lens_copy(&self) -> (u64, u8) {
        choose!(self, r, r.lens_copy(), r.lens_copy())
    }
    pub fn room_stats(&self) -> (usize, u32) {
        choose!(self, r, r.room_stats(), r.stats)
    }
    pub fn render(&mut self, f: &Frame) -> bool {
        choose!(self, r, r.render(f), r.render(f))
    }
    pub fn velocity_spectrum(&mut self, p: spectrum::Problem<'_>) -> Option<(u32, u32)> {
        self.hardware_mut()?.velocity_spectrum(p)
    }
    pub fn cached(&self) -> (usize, usize) {
        choose!(self, r, r.deep.cached(), (r.webs.len(), r.galaxies.len()))
    }
    pub fn add_web(&mut self, key: u64, w: &Web) {
        choose!(self, r, r.deep.add_web(&r.gpu, key, w), r.add_web(key, w))
    }
    pub fn has_web(&self, key: u64) -> bool {
        choose!(self, r, r.deep.has_web(key), r.webs.contains_key(&key))
    }
    pub fn knots(&self, key: u64) -> Option<&[V3]> {
        choose!(
            self,
            r,
            r.deep.knots(key),
            r.webs.get(&key).map(|w| w.knots.as_slice())
        )
    }
    /// Use the cached positions of this exact web, including its original
    /// particle count. The active quality may have changed since generation.
    pub fn infall(&self, key: u64, slot: usize) -> Option<inf_universe::web::infall::Infall> {
        use inf_universe::web::infall::{Infall, sample};
        choose!(self, r, r.deep.infall(key, slot), {
            let web = r.webs.get(&key)?;
            Infall::find(&sample(&web.parcels), *web.knots.get(slot)?)
        })
    }
    pub fn add_galaxy(&mut self, key: u64, g: &Galaxy, stars: usize) {
        choose!(
            self,
            r,
            r.deep.add_galaxy(&r.gpu, key, g, stars),
            r.add_galaxy(key, g, stars)
        )
    }
    pub fn has_galaxy(&self, key: u64) -> bool {
        choose!(
            self,
            r,
            r.deep.has_galaxy(key),
            r.galaxies.contains_key(&key)
        )
    }
    pub fn forget_galaxies(&mut self) {
        choose!(self, r, r.deep.forget_galaxies(), r.galaxies.clear())
    }
    pub fn atlas_size(&self) -> (u32, u32) {
        choose!(self, r, r.space.atlas_size(), r.atlas_size())
    }
    pub fn atlas_epoch(&self) -> u64 {
        choose!(self, r, r.space.atlas_epoch(), r.epoch)
    }
    pub fn add_chart(&mut self, i: u32, chart: &[[u8; 4]]) {
        choose!(
            self,
            r,
            r.space.add_chart(&r.gpu, &mut r.shared, i, chart),
            r.add_chart(i, chart)
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn paint_sky(
        &mut self,
        key: u64,
        g: u64,
        eye: V3,
        time: f64,
        band: f32,
        size: u32,
        squares: u32,
    ) -> bool {
        choose!(
            self,
            r,
            r.space.paint_sky(
                &r.gpu,
                &mut r.shared,
                &mut r.deep,
                key,
                g,
                eye,
                time,
                band,
                size,
                squares
            ),
            r.sky(g, eye, time, band)
        )
    }
    pub fn land(&self) -> &Land {
        choose!(self, r, &r.land, &r.land)
    }
    pub fn land_mut(&mut self) -> &mut Land {
        choose!(self, r, &mut r.land, &mut r.land)
    }
    pub fn clear_land(&mut self) {
        self.land_mut().clear();
        self.clear_meshes()
    }
    pub fn add_tile(&mut self, p: u64, t: &Tile) {
        choose!(self, r, r.land.add(&r.gpu, p, t), r.land.add_local(p, t))
    }
    pub fn sow(&mut self, p: u64, id: TileId, v: &[Prop]) {
        choose!(
            self,
            r,
            r.land.wild.sow(&r.gpu, p, id, v),
            r.land.sow_local(p, id, v)
        )
    }
    pub fn set_life(&mut self, w: u32, h: u32, l: &[[u8; 4]]) {
        choose!(
            self,
            r,
            r.land.set_life(&r.gpu, &mut r.shared, w, h, l),
            r.set_life(w, h, l)
        )
    }
    pub fn add_mesh(&mut self, key: u64, m: &Mesh) {
        choose!(self, r, r.land.wild.add(&r.gpu, key, m), {
            r.meshes.insert(key, (m.clone(), m.reach()));
        })
    }
    pub fn has_mesh(&self, key: u64) -> bool {
        choose!(self, r, r.land.wild.has(key), r.meshes.contains_key(&key))
    }
    pub fn clear_meshes(&mut self) {
        choose!(self, r, r.land.wild.clear(), r.meshes.clear())
    }
}
