//! The browser's side of the game. Only translation happens here: DOM events become
//! [`inf_game::app::Event`]s, and [`inf_game::app::Host`] calls become calls to `host.ts`.
#![cfg(target_arch = "wasm32")]

use inf_core::Codec;
use inf_game::app::{App, Caps, Event, Host, Key, work::{self, Done, Task}};
use inf_renderer::{Gpu, wgpu};
use js_sys::Uint8Array;
use std::{cell::{Cell, RefCell}, collections::VecDeque, rc::Rc};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// The services of the page, written in TypeScript.
    pub type Page;
    #[wasm_bindgen(method)] fn load(this: &Page, key: &str) -> Option<Uint8Array>;
    #[wasm_bindgen(method)] fn save(this: &Page, key: &str, data: Option<Uint8Array>);
    #[wasm_bindgen(method)] fn sound(this: &Page, data: Uint8Array, lasting: bool);
    #[wasm_bindgen(method)] fn buzz(this: &Page, ms: u32);
    #[wasm_bindgen(method)] fn copy(this: &Page, text: &str) -> bool;
    #[wasm_bindgen(method)] fn share(this: &Page, title: &str, text: &str) -> bool;
    #[wasm_bindgen(method)] fn link(this: &Page, code: &str) -> String;
    #[wasm_bindgen(method)] fn ask(this: &Page, title: &str, text: &str, long: bool);
    #[wasm_bindgen(method)] fn exports(this: &Page, name: &str, data: Uint8Array) -> bool;
    #[wasm_bindgen(method)] fn photo(this: &Page, name: &str) -> bool;
    #[wasm_bindgen(method)] fn imports(this: &Page);
    #[wasm_bindgen(method)] fn cancel_import(this: &Page);
    #[wasm_bindgen(method, js_name = wantMotion)] fn want_motion(this: &Page, interactive: bool);
    #[wasm_bindgen(method, js_name = endMotion)] fn end_motion(this: &Page);
    #[wasm_bindgen(method)] fn fullscreen(this: &Page);
    #[wasm_bindgen(method)] fn lab(this: &Page);
    #[wasm_bindgen(method)] fn wiki(this: &Page, key: &str);
    #[wasm_bindgen(method)] fn edition(this: &Page) -> Edition;
    #[wasm_bindgen(method, js_name = updatePending)] fn update_pending(this: &Page) -> bool;
    #[wasm_bindgen(method)] fn install(this: &Page, action: &str);
    pub type Edition;
    #[wasm_bindgen(method, getter)] fn build(this: &Edition) -> String;
    #[wasm_bindgen(method, getter)] fn candidate(this: &Edition) -> String;
    #[wasm_bindgen(method, getter)] fn ready(this: &Edition) -> u32;
    #[wasm_bindgen(method, getter)] fn total(this: &Edition) -> u32;
    #[wasm_bindgen(method, getter)] fn phase(this: &Edition) -> String;
    #[wasm_bindgen(method)] fn submit(this: &Page, id: f64, task: Uint8Array) -> bool;
    #[wasm_bindgen(method)] fn clock(this: &Page) -> f64;
}
type Results = Rc<RefCell<VecDeque<(u64, Done)>>>;
type Progress = Rc<Cell<Option<(usize, usize)>>>;
struct Browser { progress: Progress, cabin: inf_game::app::journey::Cabin, page: Page, caps: Caps, done: Results, here: work::Inline }
impl Host for Browser {
    fn caps(&self) -> &Caps { &self.caps }
    fn cabin(&self) -> &inf_game::app::journey::Cabin { &self.cabin }
    fn cabin_mut(&mut self) -> &mut inf_game::app::journey::Cabin { &mut self.cabin }
    fn read_disk(&self, key: &str) -> Option<Vec<u8>> { self.page.load(key).map(|a| a.to_vec()) }
    fn write_disk(&mut self, key: &str, data: Option<&[u8]>) { self.page.save(key, data.map(Uint8Array::from)) }
    fn sound(&mut self, cmds: Vec<inf_audio::Cmd>) {
        // Before the first touch nothing can sound; then only what lasts is worth keeping.
        let (hits, lasting): (Vec<_>, Vec<_>) = cmds.into_iter().partition(inf_audio::Cmd::transient);
        if !lasting.is_empty() { self.page.sound(Uint8Array::from(&lasting.to_bytes()[..]), true) }
        if !hits.is_empty() { self.page.sound(Uint8Array::from(&hits.to_bytes()[..]), false) }
    }
    fn buzz(&mut self, ms: u32) { self.page.buzz(ms) }
    fn copy(&mut self, text: &str) -> bool { self.page.copy(text) }
    fn share(&mut self, title: &str, text: &str) -> bool { self.page.share(title, text) }
    fn link(&self, code: &str) -> String { self.page.link(code) }
    fn ask(&mut self, title: &str, text: &str, long: bool) { self.page.ask(title, text, long) }
    fn export(&mut self, name: &str, data: &[u8]) -> bool { self.page.exports(name, Uint8Array::from(data)) }
    fn photo(&mut self, name: &str) -> bool { self.page.photo(name) }
    fn import(&mut self) { self.page.imports() }
    fn cancel_import(&mut self) { self.page.cancel_import() }
    fn import_progress(&self) -> Option<(usize, Option<usize>)> { self.progress.get().map(|(at, n)| (at, Some(n))) }
    fn want_motion(&mut self, interactive: bool) -> bool { self.page.want_motion(interactive); true }
    fn end_motion(&mut self) { self.page.end_motion() }
    fn fullscreen(&mut self) { self.page.fullscreen() }
    fn lab(&mut self) { self.page.lab() }
    fn wiki(&mut self, key: &str) { self.page.wiki(key) }
    fn update_pending(&self) -> bool { self.page.update_pending() }
    fn edition(&self) -> Option<inf_game::app::offline::Edition> {
        let e = self.page.edition();
        Some(inf_game::app::offline::Edition {
            build: e.build(), candidate: e.candidate(), phase: e.phase(),
            ready: e.ready(), total: e.total(),
        })
    }
    fn install(&mut self, action: &str) { self.page.install(action) }
    fn submit(&mut self, id: u64, t: Task) { if !self.page.submit(id as f64, Uint8Array::from(&t.to_bytes()[..])) { self.here.submit(id, t) } }
    fn poll(&mut self) -> Option<(u64, Done)> { let d = self.done.borrow_mut().pop_front(); d.or_else(|| self.here.poll()) }
    fn clock(&self) -> f64 { self.page.clock() }
}

struct Console;
impl log::Log for Console {
    fn enabled(&self, m: &log::Metadata) -> bool { m.level() <= log::Level::Info && !(m.level() == log::Level::Info && m.target().starts_with("wgpu")) }
    fn log(&self, r: &log::Record) { if self.enabled(r.metadata()) { let s = format!("[{}] {}", r.target(), r.args()).into(); match r.level() { log::Level::Error => web_sys::console::error_1(&s), log::Level::Warn => web_sys::console::warn_1(&s), _ => web_sys::console::log_1(&s) } } }
    fn flush(&self) {}
}
fn prepare() {
    std::panic::set_hook(Box::new(|i| web_sys::console::error_1(&format!("∞ {i}").into())));
    let _ = log::set_logger(&Console).map(|_| log::set_max_level(log::LevelFilter::Info));
}

#[wasm_bindgen]
pub struct Game { progress: Progress, app: App, done: Results, incoming: Option<(usize, Vec<u8>)> }
impl Game {
    fn boot(page: Page, caps: &[f32], platform: String, open: impl FnOnce(Box<Browser>) -> Result<App, String>) -> Result<Self, JsValue> {
        let on = |i: usize| caps.get(i).copied().unwrap_or(0.0);
        let caps = Caps { mouse: on(0) > 0.0, phone: on(1) > 0.0, motion: on(2) > 0.0, threads: on(3) as usize, memory: on(4), lab: true, wiki: true, platform };
        let done = Results::default();
        let progress = Progress::default();
        let host = Browser { progress: progress.clone(), cabin: Default::default(), page, caps, done: done.clone(), here: Default::default() };
        let app = open(Box::new(host)).map_err(|s| JsValue::from_str(&s))?;
        Ok(Game { progress, app, done, incoming: None })
    }
}
#[wasm_bindgen]
impl Game {
    /// `caps`: mouse, phone, motion, threads, memory.
    pub async fn create(canvas: web_sys::HtmlCanvasElement, font: Vec<u8>, page: Page, webgpu: bool, caps: Vec<f32>, platform: String) -> Result<Game, JsValue> {
        prepare();
        let e = |s: String| JsValue::from_str(&s);
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = if webgpu { wgpu::Backends::BROWSER_WEBGPU } else { wgpu::Backends::GL };
        let (w, h) = (canvas.width(), canvas.height());
        let instance = wgpu::Instance::new(d);
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(|x| e(format!("{x}")))?;
        let gpu = Gpu::new(&instance, Some(surface), w, h).await.map_err(e)?;
        Self::boot(page, &caps, platform, |host| App::new(gpu, &font, host))
    }
    pub fn paper(w: u32, h: u32, font: Vec<u8>, page: Page, caps: Vec<f32>, platform: String) -> Result<Game, JsValue> {
        prepare();
        Self::boot(page, &caps, platform, |host| App::paper(w, h, &font, host))
    }
    /// Address is valid only until the next Wasm call. Zero indicates
    /// that the supplied surface is obsolete or uses a GPU instead.
    pub fn raster(&self, w: u32, h: u32) -> usize {
        let r = &self.app.r;
        if (w,h) != r.extent() { return 0 }
        r.pixels().map_or(0, |bytes| bytes.as_ptr() as usize)
    }
    pub fn frame(&mut self, dt: f32) -> bool {
        let before = self.app.r.presented();
        self.app.frame(dt);
        self.app.r.presented() > before
    }
    pub fn letters(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        self.app.r.tools().1.extend(bytes).map_err(JsValue::from_str)
    }
    pub fn memory_warning(&mut self) { self.discard_file(); self.app.memory_warning() }
    /// 0 down, 1 move, 2 up, 3 cancelled.
    #[allow(clippy::too_many_arguments)]
    pub fn pointer(&mut self, kind: u8, id: i32, x: f32, y: f32, mouse: bool, button: u8, at: f64) {
        let id = if mouse { -1 } else { id as i64 };
        self.app.event_at(match kind { 0 => Event::Down { id, x, y, mouse, button }, 1 => Event::Move { id, x, y }, 2 => Event::Up { id, x, y }, _ => Event::Cancel { id } }, at / 1000.0);
        // Some services work only while the browser is handling a touch.
        if kind == 2 { self.app.react() }
    }
    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32, pinch: bool) { self.app.event(Event::Wheel { x, y, by: [dx, dy], pinch }) }
    /// Returns whether the game uses this key.
    pub fn key(&mut self, code: &str, down: bool) -> bool { match Key::named(code) { Some(key) => { self.app.event(Event::Key { key, down }); true } None => false } }
    /// A letter written with a real keyboard.
    pub fn letter(&mut self, t: &str) { for c in t.chars() { self.app.event(Event::Char(c)) } }
    pub fn motion_permission(&mut self, ok: bool) { self.app.event(Event::MotionPermission(ok)) }
    pub fn tilt(&mut self, x: f32, y: f32, z: f32) { self.app.event(Event::Tilt([x, y, z])) }
    pub fn spin(&mut self, x: f32, y: f32, z: f32) { self.app.event(Event::Spin([x, y, z])) }
    pub fn text(&mut self, t: Option<String>) { self.app.event(Event::Text(t)) }
    /// Keep only the game's final allocation and one browser slice.
    pub fn begin_file(&mut self, size: usize) -> bool {
        self.discard_file();
        if size == 0 || size > 64 << 20 { return false }
        let mut data = Vec::new();
        if data.try_reserve_exact(size).is_err() { return false }
        self.progress.set(Some((0, size)));
        self.incoming = Some((size, data));
        true
    }
    pub fn file_part(&mut self, part: &Uint8Array) -> bool {
        let Some((size, data)) = self.incoming.as_mut() else { return false };
        let n = part.length() as usize;
        let at = data.len();
        if n == 0 || n > 256 << 10 || n > *size - at {
            self.discard_file();
            return false
        }
        data.resize(at + n, 0);
        part.copy_to(&mut data[at..]);
        self.progress.set(Some((data.len(), *size)));
        true
    }
    pub fn discard_file(&mut self) { self.incoming = None; self.progress.set(None) }
    pub fn end_file(&mut self, name: String, ok: bool) {
        self.progress.set(None);
        let data = match self.incoming.take() {
            Some((size, data)) if ok && data.len() == size => data,
            _ => Vec::new(),
        };
        self.file(name, data)
    }
    pub fn file(&mut self, name: String, data: Vec<u8>) { self.app.event(Event::File { name, data }) }
    pub fn handles_back(&self) -> bool { self.app.handles_back() }
    pub fn back(&mut self) { self.app.event(Event::Back) }
    pub fn hide(&mut self) { self.app.event(Event::Hide) }
    pub fn show(&mut self) { self.app.event(Event::Show) }
    pub fn resize(&mut self, w: f32, h: f32, dpr: f32, left: f32, top: f32, right: f32, bottom: f32) { self.app.resize(w, h, dpr, [left, top, right, bottom]) }
    /// A worker has finished something.
    pub fn done(&mut self, id: f64, data: &[u8]) { let d = Done::from_bytes(data).unwrap_or(Done::Nothing); self.done.borrow_mut().push_back((id as u64, d)) }
    pub fn open(&mut self, code: &str) -> bool { self.app.link(code) }
    pub fn resume(&mut self, screen: &str) { self.app.resume_at(screen) }
    pub fn home(&mut self) { self.app.home() }
    pub fn lost(&self) -> bool { self.app.r.lost() }
    pub fn screen(&self) -> String { self.app.screen().into() }
    pub fn checkpoint(&self) -> String { self.app.checkpoint().into() }
    pub fn spot(&self, name: &str) -> Option<Vec<f32>> { self.app.spot(name).map(|v| v.to_vec()) }
    pub fn peek(&self) -> String { self.app.peek() }
    /// For tests and the curious: backend, adapter, quality, frame time.
    pub fn stats(&self) -> String {
        use inf_core::codec::quoted;
        let g = &self.app.gov;
        let r = &self.app.r;
        let s = r.scene_size();
        let cached = r.cached();
        let (sky, charts) = r.atlas_size();
        let (candidates, drawn) = r.land().terrain_counts();
        let indices = r.land().indices_submitted();
        let (kept, tested) = r.land().quarter_counts();
        let (lens_bytes, lens_idle) = r.lens_copy();
        let (lens_w, lens_h) = r.lens_size();
        let q = r.quality();
        format!(r#"{{"backend":{},"gpu":{},"tier":{},"choice":{},"scale":{:.3},"depth":{},"views":{},"warnings":{},"limited":{},"webs":{},"galaxies":{},"skySide":{sky},"chartLayers":{charts},"submitted":{},"characters":{},"terrain":{candidates},"terrainDrawn":{drawn},"terrainIndices":{indices},"pieces":{kept},"pieceLimit":{tested},"lensWidth":{lens_w},"lensHeight":{lens_h},"lensBytes":{lens_bytes},"lensIdle":{lens_idle},"ms":{:.2},"time":{:.3},"transitioning":{},"width":{},"height":{}}}"#,
            quoted(r.names().0), quoted(r.names().1),
            g.tier, g.choice(), q.scale, q.depth, q.views,
            g.warnings, g.constrained(), cached.0, cached.1, r.presented(), r.text().character_count(),
            g.ms, self.app.time(), self.app.transitioning(), s.0, s.1)
    }
    /// RGBA at the full canvas extent. The memory surface is already
    /// readable. A device surface needs a separate render and readback.
    pub fn picture(&mut self) -> js_sys::Promise {
        if let Some(bytes) = self.app.r.pixels() {
            return js_sys::Promise::resolve(&JsValue::from(Uint8Array::from(bytes)));
        }
        let Some(t) = self.app.picture() else { return js_sys::Promise::reject(&"no surface".into()) };
        let gpu = &self.app.r.hardware().expect("device texture").gpu;
        js_sys::Promise::new(&mut |yes, _| gpu.read_soon(&t, move |v| { let _ = yes.call1(&JsValue::NULL, &Uint8Array::from(&v[..])); }))
    }
    /// Fixes the quality, for tests.
    pub fn quality(&mut self, q: u8) { self.app.gov.choose(q); let k = self.app.gov.quality(); self.app.r.set_quality(k) }
}
/// What a worker does.
#[wasm_bindgen]
pub fn work(task: &[u8]) -> Vec<u8> { work::run_bytes(task) }

// ---- the laboratory ----------------------------------------------------------------------------------

/// Experiments, measurements and views, as JSON.
#[wasm_bindgen(js_name = labIndex)]
pub fn lab_index() -> String { inf_game::lab::index() }
/// Runs one experiment and tells what came out, as JSON.
#[wasm_bindgen(js_name = labRun)]
pub fn lab_run(id: &str) -> Option<String> { inf_game::lab::run(id) }
/// Work whose speed is measured by the page: it has the clock.
#[wasm_bindgen]
pub struct Measure { work: Box<dyn FnMut() -> f64>, scale: f64 }
#[wasm_bindgen]
impl Measure {
    #[wasm_bindgen(constructor)]
    pub fn new(id: &str) -> Result<Measure, JsValue> { inf_game::lab::BENCHES.iter().find(|b| b.id == id).map(|b| Measure { work: (b.make)(), scale: b.scale }).ok_or_else(|| JsValue::from_str("没有这项测量")) }
    /// Does a piece of it and returns how much that was, in the unit of the measurement.
    pub fn go(&mut self) -> f64 { (self.work)() / self.scale }
}
