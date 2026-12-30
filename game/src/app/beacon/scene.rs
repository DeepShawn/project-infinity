use super::{Beacon, Cx, Done, Frame, Task};
use crate::{
    explore::{port::Port, view::sunlight},
    tide::{
        Coast, LENS,
        chart::{self, CACHE, Coords, SIZE},
        watch::Watch,
    },
};
use inf_core::{Quat, V3};
use inf_renderer::{Layer, Look, deep::Camera, land::LandView};
use inf_universe::planet::TileId;

pub(super) const COUNT: usize = SIZE as usize * SIZE as usize;

#[derive(Default)]
pub(super) struct Survey {
    pending: Vec<(u64, Vec<Coords>)>,
    pub visible: Vec<TileId>,
    port: Port,
}

impl Survey {
    pub fn prepare(&mut self, cx: &mut Cx) {
        if !cx.draw {
            return;
        }
        self.visible.clear();
        let mut missing = Vec::with_capacity(COUNT);
        cx.r.land_mut().begin();
        for i in 0..SIZE * SIZE {
            let cell = (i % SIZE, i / SIZE);
            let key = chart::id(cell);
            if cx.r.land().has(CACHE, key) {
                self.visible.push(key);
            } else if !self.pending.iter().any(|(_, v)| v.contains(&cell)) {
                missing.push(cell);
            }
        }
        // The channel and the landing sites first. At most two batches in
        // flight even when a device discards the entire graphics cache.
        if self.pending.len() < 2 && !missing.is_empty() {
            missing.sort_unstable_by_key(|&(x, y)| {
                let a = (x * 2 + 1).abs_diff(SIZE);
                let b = (y * 2 + 1).abs_diff(SIZE);
                (b, a, x, y)
            });
            for chunk in missing.chunks(chart::BATCH).take(2 - self.pending.len()) {
                let ids = chunk.to_vec();
                let task = cx.submit(Task::Shore { ids: ids.clone() });
                self.pending.push((task, ids));
            }
        }
        cx.r.land_mut().trim(COUNT + 24);
    }
    pub fn accept(&mut self, cx: &mut Cx, id: u64, d: &mut Done) -> bool {
        let Some(i) = self.pending.iter().position(|(k, _)| *k == id) else {
            return false;
        };
        let ids = self.pending.swap_remove(i).1;
        if let Done::Tiles(list) = d
            && list.len() == ids.len()
            && list
                .iter()
                .zip(&ids)
                .all(|((t, _), &k)| t.id == chart::id(k))
        {
            for (t, _) in list {
                cx.r.add_tile(CACHE, t);
            }
        }
        true
    }
}

#[derive(Clone, Copy)]
pub(super) struct View {
    pub rect: [f32; 4],
    pub cam: Camera,
}
impl View {
    pub fn new(c: &Coast, w: Watch, layout: Frame, close: f64, time: f32) -> Self {
        let [_, _, width, height] = layout.rect;
        let s = c.shore;
        let aspect = f64::from(height / width);
        let (sin, cos) = inf_core::m::sincos(0.52 + close * 0.39);
        let right = s.along;
        let back = s.up * cos - s.inland * sin;
        let top = back.cross(right);
        let point = w.position(c).point;
        let focus = w.trip().leg.normal(c, w.step()) * (s.radius + point.top());
        let center = s.up * s.radius;
        let span = 241. - close * 182.;
        let target = center + (focus - center) * close;
        let tan = 0.285;
        let cam = Camera {
            eye: target + back * (span / tan),
            axes: [right, top, back],
            tan: [tan, tan * aspect],
            time,
        };
        Self {
            rect: layout.rect,
            cam,
        }
    }
    pub fn project(&self, n: V3) -> [f32; 2] {
        let [x, y, w, h] = self.rect;
        let v = n - self.cam.eye;
        let [right, top, back] = self.cam.axes;
        let d = -back.dot(v);
        [
            x + w * (0.5 + 0.5 * (right.dot(v) / (d * self.cam.tan[0])) as f32),
            y + h * (0.5 - 0.5 * (top.dot(v) / (d * self.cam.tan[1])) as f32),
        ]
    }
    pub fn point(&self, c: &Coast, w: Watch, i: usize, outside: bool) -> [f32; 2] {
        let n = if outside { c.outer[i] } else { c.normals[i] };
        self.project(n * (c.land.radius + c.on_route(w.now(), i, outside).top()))
    }
}

impl Beacon {
    pub(super) fn show(&mut self, cx: &mut Cx, v: View) {
        let [x, y, w, h] = v.rect;
        cx.r.window([x / cx.w, y / cx.h, w / cx.w, h / cx.h]);
        let sky = self.coast.at(self.watch.now());
        let land = &self.coast.land;
        if cx.draw {
            self.survey
                .port
                .arrange(cx.r, v.cam.eye, &self.coast, self.watch);
        }
        let layer = LandView {
            tide: sky.tide,
            planet: CACHE,
            cam: v.cam,
            radius: land.radius,
            tiles: &self.survey.visible,
            fade: 1.,
            sun: sky.sun,
            sun_color: sunlight(self.coast.sun_temperature),
            bright: 1.,
            solar: None,
            filtered: false,
            air: land.air.blue.map(|v| v * land.air.dense as f32),
            scale: land.air.scale,
            cloud: 0.,
            cloud_tint: land.air.cloud_tint,
            cloud_height: 4200.,
            seed: (land.seed % 997) as f32 / 997.,
            sea: 1,
            plant: land.plant.map(|v| v as f32),
            living: false,
            realm: 0.,
            sky: 0.,
            sky_turn: Quat::ID,
            wild: Some(self.survey.port.view()),
        };
        let day = sky.sun.dot(self.coast.normals[LENS]) as f32;
        cx.show(
            &[Layer::Land(layer)],
            Look {
                bloom: 0.095,
                exposure: 1.15 + (-day * 5. + 0.6).clamp(0., 1.8),
                contrast: 1.1,
                adapt: 0.4,
                vignette: 0.36,
                grain: 0.012,
                ..Look::default()
            },
            false,
        )
    }
}
