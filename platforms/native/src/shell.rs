//! The window: brings what the system reports to the game, and calls it once per picture.

mod survey;
mod panel;
#[cfg(any(test, target_os = "android"))]
mod surface_clock;

use crate::{files::Files, host::{self, Local, Mail, Wishes, post}, os, voice::Voice};
use inf_game::app::{App, Event, Key, Power};
use inf_renderer::{Gpu, wgpu::{Backends, Instance, InstanceDescriptor}};
use std::{cell::RefCell, collections::HashSet, path::PathBuf, rc::Rc, sync::Arc, time::{Duration, Instant}};
use winit::{
    application::ApplicationHandler, dpi::LogicalSize, event::{ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent}, event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, ModifiersState, NamedKey, PhysicalKey}, window::{Fullscreen, Theme, Window, WindowId},
};

pub const FONT: &[u8] = include_bytes!("../../../assets/fonts/infinity.otf");
const TITLE: &str = "掌中无限 · PROJECT ∞";
/// A name, and what draws under it.
pub type Kind = (&'static str, Backends);
/// The kinds of graphics this system may have, the best one first. `INFINITY_GPU` names another.
pub fn kinds() -> Vec<Kind> {
    let all: &[Kind] = if cfg!(windows) { &[("dx12", Backends::DX12), ("vulkan", Backends::VULKAN), ("gl", Backends::GL)] } else if cfg!(target_vendor = "apple") { &[("metal", Backends::METAL)] } else { &[("vulkan", Backends::VULKAN), ("gl", Backends::GL)] };
    let want = std::env::var("INFINITY_GPU").unwrap_or_default();
    let v: Vec<Kind> = all.iter().filter(|k| k.0 == want).copied().collect();
    if v.is_empty() { all.to_vec() } else { v }
}

/// Some drivers take the whole program down with them. So every attempt is written down before it
/// is made and struck out when pictures come; what failed twice is not tried again.
pub struct Trust { tried: Vec<(String, u8)>, version: &'static str, pending: Option<(&'static str, u8)> }
impl Trust {
    pub fn read(b: Option<Vec<u8>>) -> Trust {
        let version = env!("CARGO_PKG_VERSION");
        let s = b.and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
        let mut l = s.lines();
        // Another version may do better.
        let tried = if l.next() == Some(version) { l.filter_map(|l| l.split_once(' ')).filter_map(|(n, k)| Some((n.to_string(), k.parse().ok()?))).collect() } else { vec![] };
        Trust { tried, version, pending: None }
    }
    pub fn write(&self) -> Vec<u8> { let mut s = format!("{}\n", self.version); for (n, k) in &self.tried { s += &format!("{n} {k}\n") } s.into_bytes() }
    pub fn failures(&self, name: &str) -> u8 { self.tried.iter().find(|t| t.0 == name).map_or(0, |t| t.1) }
    pub fn note(&mut self, name: &str, failures: u8) { self.tried.retain(|t| t.0 != name); if failures > 0 { self.tried.push((name.into(), failures)) } }
    /// Keep an interrupted launch on disk, never a clean close or suspension.
    /// In memory the old count belongs to exactly this one attempt.
    fn begin(&mut self, name: &'static str) {
        let old = self.failures(name);
        debug_assert!(self.pending.is_none());
        self.pending = Some((name, old));
        self.note(name, old.saturating_add(1));
    }
    fn cancel(&mut self) -> bool {
        let Some((name, old)) = self.pending.take() else { return false };
        self.note(name, old);
        true
    }
    fn stable(&mut self, name: &'static str) {
        self.pending = None;
        self.note(name, 0);
    }
    /// A driver that closed the process twice should not prevent a
    /// launch. A new version resets the record. Desktop users can retry
    /// a selected backend explicitly, without erasing a game.
    fn candidates(&self, all: &[Kind], requested: &str, losses: u8) -> Vec<Kind> {
        if requested == "paper" || losses >= 3 {
            return Vec::new();
        }
        all.iter().filter(|k| self.failures(k.0) < 2 || requested == k.0).copied().collect()
    }
}

/// What to do besides playing, for tests.
#[derive(Clone, Debug, Default)]
pub struct Plan { pub paper: bool, /** Closes the window after so many seconds. */ pub stop: Option<f32>, /** Where to put a picture of the last moment. */ pub out: Option<PathBuf>, /** Something to open. */ pub open: Option<String> }

pub struct Shell {
    survey: Option<survey::Survey>,
    panel: Option<panel::Screen>,
    surface_errors: u8,
    #[cfg(target_os = "android")]
    surface_clock: surface_clock::SurfaceClock,
    losses: u8,
    power: Power,
    files: Rc<RefCell<Files>>, voice: Rc<RefCell<Voice>>, wishes: Rc<RefCell<Wishes>>, trust: Trust,
    window: Option<Arc<Window>>, instance: Option<Instance>, app: Option<App>, kind: &'static str,
    last: Option<Instant>, submitted: Option<Instant>, from: Instant, frames: u64, slow: f32, mouse: [f32; 2], buttons: u8, keys: HashSet<Key>, mods: ModifiersState,
    awake: bool, /** The graphics device was lost: go on where the game was. */ again: Option<&'static str>, safe: [f32; 4], writes: bool, deaf: f32, plan: Plan, pub failed: Option<String>,
}
impl Shell {
    pub fn new(dir: PathBuf, plan: Plan) -> Shell {
        let files = Files::new(dir);
        let trust = Trust::read(files.load("graphics"));
        if let Some(t) = plan.open.clone() { post(Mail::Open(t)) }
        Shell {
            survey: survey::Survey::open(&plan),
            panel: None, surface_errors: 0, losses: 0,
            #[cfg(target_os = "android")]
            surface_clock: Default::default(),
            power: Power::Normal,
            files: Rc::new(RefCell::new(files)), voice: Rc::default(), wishes: Rc::default(), trust, window: None, instance: None, app: None, kind: "", last: None, submitted: None, from: Instant::now(), frames: 0, slow: 0.0, mouse: [0.0; 2], buttons: 0,
            keys: HashSet::new(), mods: ModifiersState::empty(), awake: false, again: None, safe: [0.0; 4], writes: false, deaf: 0.0, plan, failed: None,
        }
    }
    /// The whole of the window in pixels. On iOS `inner_size` leaves out what lies under the notch.
    fn size(w: &Window) -> (u32, u32) { let s = if cfg!(target_os = "ios") { w.outer_size() } else { w.inner_size() }; (s.width, s.height) }
    fn covered(&self, w: &Window) -> [f32; 4] {
        if !cfg!(target_os = "ios") { return self.safe }
        let (Ok(a), Ok(b)) = (w.inner_position(), w.outer_position()) else { return self.safe };
        let (i, o, k) = (w.inner_size(), w.outer_size(), w.scale_factor() as f32);
        let (l, t) = ((a.x - b.x) as f32, (a.y - b.y) as f32);
        [l, t, o.width as f32 - i.width as f32 - l, o.height as f32 - i.height as f32 - t].map(|v| (v / k).max(0.0))
    }
    fn fit(&mut self) {
        let Some(w) = &self.window else { return };
        let ((pw, ph), k) = (Self::size(w), w.scale_factor() as f32);
        let safe = self.covered(w);
        if pw > 0 && ph > 0 && let Some(a) = &mut self.app {
            let density = if a.gov.is_paper() { panel::density((pw, ph), k) } else { k };
            a.resize(pw as f32 / k, ph as f32 / k, density, safe)
        }
    }
    /// Finds graphics that work, and starts the game on them.
    fn build(&mut self, el: &ActiveEventLoop) {
        let Some(window) = self.window.clone() else { return };
        let (w, h) = Self::size(&window);
        let mut why = String::new();
        let request = if self.plan.paper { "paper".to_owned() } else { std::env::var("INFINITY_GPU").unwrap_or_default() };
        for (name, backends) in self.trust.candidates(&kinds(), &request, self.losses) {
            let mut d = InstanceDescriptor::new_with_display_handle(Box::new(el.owned_display_handle()));
            d.backends = backends;
            self.trust.begin(name);
            { let f = &mut *self.files.borrow_mut(); f.save("graphics", Some(&self.trust.write())); f.flush() }
            let made = Instance::new(d);
            let gpu = made.create_surface(window.clone()).map_err(|e| e.to_string()).and_then(|s| pollster::block_on(Gpu::new(&made, Some(s), w, h)));
            let host = Local::new(self.files.clone(), self.voice.clone(), self.wishes.clone());
            match gpu.and_then(|g| App::new(g, FONT, Box::new(host))) {
                Ok(mut a) => {
                    a.thermal(self.power);
                    if let Some(screen) = self.again.take() { a.resume_at(screen) }
                    (self.app, self.instance, self.kind) = (Some(a), Some(made), name);
                    self.fit();
                    return;
                }
                // An honest refusal is no crash.
                Err(e) => {
                    self.trust.cancel();
                    self.files.borrow_mut().save("graphics", Some(&self.trust.write()));
                    log::warn!("{name} 不能用：{e}"); why += &format!("{name}：{e}\n")
                }
            }
        }
        // The first frame will create a presentation surface while the
        // window is live and sized. It is not part of the saved game.
        let host = Local::new(self.files.clone(), self.voice.clone(), self.wishes.clone());
        match App::paper(1, 1, FONT, Box::new(host)) {
            Ok(mut a) => {
                a.thermal(self.power);
                if let Some(screen) = self.again.take() { a.resume_at(screen) }
                (self.app, self.instance, self.kind) = (Some(a), None, "paper");
                self.fit();
                log::info!("纸上星海 · 本地绘制");
                return;
            }
            Err(e) => why += &format!("纸上星海：{e}\n"),
        }
        log::error!("这台设备上没有可用的图形接口\n{why}");
        self.failed = Some(why);
        el.exit();
    }
    fn clear_attempt(&mut self) {
        if self.trust.cancel() {
            self.files.borrow_mut().save("graphics", Some(&self.trust.write()));
        }
    }
    fn wake(&mut self, on: bool) {
        if !on { self.clear_attempt() }
        if on == self.awake { return }
        if let Some(s) = &mut self.survey { s.wake(on) }
        self.awake = on;
        self.last = None;
        self.submitted = None;
        let e = if on { Event::Show } else { Event::Hide };
        if let Some(a) = &mut self.app { a.event(e) }
        if on { self.voice.borrow_mut().wake() } else { self.release(); self.voice.borrow_mut().rest(); self.files.borrow().flush() }
    }
    /// Lets go of every key, because their release will be told to another window.
    fn release(&mut self) { for key in std::mem::take(&mut self.keys) { if let Some(a) = &mut self.app { a.event(Event::Key { key, down: false }) } } }
    fn letters(&mut self, t: &str) { if let Some(a) = &mut self.app { for c in t.chars() { a.event(Event::Char(if c == '\r' { '\n' } else { c })) } } }
    fn key(&mut self, el: &ActiveEventLoop, e: winit::event::KeyEvent) {
        let down = e.state == ElementState::Pressed;
        let back = matches!(e.logical_key.as_ref(), winit::keyboard::Key::Named(NamedKey::BrowserBack | NamedKey::GoBack));
        if back { if down && !e.repeat { self.back(el) } return }
        let PhysicalKey::Code(code) = e.physical_key else { return };
        let with = self.mods.control_key() || self.mods.super_key();
        if down && !e.repeat && (code == KeyCode::F11 || code == KeyCode::Enter && self.mods.alt_key()) { self.wishes.borrow_mut().full ^= true; return }
        if down && with {
            if code == KeyCode::KeyV && let Some(t) = os::paste() { if self.app.as_ref().is_some_and(|a| a.writing()) { self.letters(&t.replace("\r\n", "\n")) } else { post(Mail::Open(t)) } }
            return;
        }
        if let Some(key) = Key::named(&format!("{code:?}")) {
            if down { self.keys.insert(key); } else { self.keys.remove(&key); }
            if let Some(a) = &mut self.app { a.event(Event::Key { key, down }) }
        }
        if down && !self.mods.alt_key() && let Some(t) = &e.text { let t: String = t.chars().filter(|c| !c.is_control()).collect(); self.letters(&t) }
    }
    /// The way out of whatever is open, and in the end out of the game.
    fn back(&mut self, el: &ActiveEventLoop) { match &mut self.app { Some(a) if a.handles_back() => a.event(Event::Back), _ => el.exit() } }
    fn pointer(&mut self, e: Event) {
        let Some(a) = &mut self.app else { return };
        let up = matches!(e, Event::Up { .. });
        a.event(e);
        if up { a.react() }
    }
    /// Never create a surface outside the lifetime of ANativeWindow. On
    /// some devices a usable size arrives after the first redraw request.
    #[cfg(target_os = "android")]
    fn prepare_android(&mut self, el: &ActiveEventLoop) -> bool {
        use surface_clock::Next;
        let Some(w) = &self.window else { return false };
        let size = Self::size(w);
        let was_empty = self.surface_clock.retry_at().is_some();
        match self.surface_clock.check(size, Instant::now()) {
            Next::Ignore => false,
            Next::CheckAt(t) => {
                if !was_empty { log::info!("等待安卓窗口获得尺寸：{size:?}"); }
                self.wake(false);
                el.set_control_flow(ControlFlow::WaitUntil(t));
                false
            }
            Next::Activate => {
                log::info!("安卓窗口已就绪：{size:?}");
                self.start_surface(el);
                false
            }
            Next::Draw => true,
        }
    }
    fn start_surface(&mut self, el: &ActiveEventLoop) {
        let window = self.window.clone().expect("a window");
        let (w, h) = Self::size(&window);
        if let (Some(a), Some(i)) = (&mut self.app, &self.instance) && let Some(r) = a.r.hardware_mut() && r.gpu.surface.is_none() && let Err(e) = i.create_surface(window.clone()).map_err(|e| e.to_string()).and_then(|s| r.gpu.attach(s, w, h)) {
            log::warn!("旧的图形设备不能用于新的窗口：{e}");
            self.again = Some(a.checkpoint());
            self.app = None;
        }
        if self.app.is_none() { self.build(el) }
        self.fit();
        self.wake(true);
        el.set_control_flow(ControlFlow::Poll);
        window.request_redraw();
    }
    fn draw(&mut self, el: &ActiveEventLoop) {
        let Some(window) = self.window.clone() else { return };
        let (w, h) = Self::size(&window);
        // Nothing can be seen of a window without size.
        self.wake(w > 0 && h > 0);
        if !self.awake { return }
        for m in host::mail() {
            match m {
                Mail::Selection(ticket, name, data) => {
                    if ticket.finish() && let Some(a) = &mut self.app { a.event(Event::File { name, data }) }
                }
                Mail::Game(Event::Back) => self.back(el),
                Mail::Game(e) => if let Some(a) = &mut self.app { a.event(e) },
                Mail::Open(t) => if let Some(a) = &mut self.app { let ok = host::code(&t).is_some_and(|c| a.link(c)); if !ok { log::info!("这不是一个世界的地址") } },
                Mail::Safe(s) => { self.safe = s; self.fit() }
                #[cfg(any(target_os = "android", target_os = "ios"))]
                Mail::Power(level) => {
                    if self.power != level { log::info!("系统功耗限制 {level:?}") }
                    self.power = level;
                    if let Some(a) = &mut self.app { a.thermal(level) }
                }
                #[cfg(any(target_os = "android", target_os = "ios"))]
                Mail::Memory => self.memory_warning(el),
            }
        }
        let now = Instant::now();
        let dt = self.last.map_or(1.0 / 60.0, |l| (now - l).as_secs_f32());
        self.last = Some(now);
        let Some(a) = &mut self.app else { return };
        let previous = a.r.presented();
        a.frame(dt.min(2.0));
        // A wake-up or a lost surface need not produce a picture.
        if a.r.presented() != previous {
            if a.gov.is_paper() {
                let attempt = (|| -> Result<(),String> {
                    if self.panel.is_none() { self.panel = Some(panel::Screen::open(window.clone())?); }
                    let measure = self.survey.is_some() && a.interface_time() >= 1.75 && !a.transitioning();
                    self.panel.as_mut().unwrap().show(&a.r, (w, h), measure)
                })();
                if let Err(e) = attempt {
                    // An obsolete window on the way into the background
                    // can refuse the last frame. Release its native handle.
                    self.panel = None;
                    self.surface_errors += 1;
                    log::warn!("无法提交本地画面：{e}");
                    if self.surface_errors >= 3 {
                        self.wake(false);
                        self.failed = Some(e);
                        el.exit();
                    }
                    return;
                }
                self.surface_errors = 0;
            }
            if let Some(s) = &mut self.survey { s.observe(a, (w, h), window.scale_factor() as f32) }
            self.frames += 1;
            if self.frames <= 3000 && self.frames.is_power_of_two() { log::info!("第 {} 帧，{:.1} 秒", self.frames, self.from.elapsed().as_secs_f32()) }
            let at = Instant::now();
            if let Some(last) = self.submitted.replace(at) { self.slow = self.slow.max((at - last).as_secs_f32()) }
            if a.r.presented() == 120 && self.trust.failures(self.kind) > 0 { self.trust.stable(self.kind); self.files.borrow_mut().save("graphics", Some(&self.trust.write())) }
        }
        let writes = a.writing() && !cfg!(any(target_os = "android", target_os = "ios"));
        if writes != self.writes { self.writes = writes; window.set_ime_allowed(writes) }
        if std::mem::take(&mut self.wishes.borrow_mut().full) { window.set_fullscreen(if window.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) }) }
        // The loudspeaker may come back, or another one.
        self.deaf += dt;
        if self.deaf > 2.0 { self.deaf = 0.0; if self.voice.borrow().lost() { self.voice.borrow_mut().wake() } }
        if a.r.lost() { self.losses = self.losses.saturating_add(1); log::warn!("图形设备丢失，重新开始"); a.event(Event::Hide); self.again = Some(a.checkpoint()); self.app = None; self.instance = None; self.clear_attempt(); self.build(el); self.awake = false; self.wake(true) }
        if self.plan.stop.is_some_and(|s| self.from.elapsed().as_secs_f32() > s) { self.finish(); el.exit() }
    }
    /// The end of a test: how it went, and a picture.
    fn finish(&mut self) {
        let Some(a) = &mut self.app else { return };
        let s = self.from.elapsed().as_secs_f32();
        log::info!("窗口：{} 帧，{:.1} 秒，平均每秒 {:.1} 帧，最长 {:.0} 毫秒，{} / {}，声音「{}」", self.frames, s, self.frames as f32 / s, self.slow * 1000.0, a.r.names().0, a.r.names().1, self.voice.borrow().name);
        if let Some(dir) = self.plan.out.take() {
            let ((width, height), px) = if let Some(rgba) = a.r.pixels() {
                (a.r.extent(), rgba.to_vec())
            } else if let Some(t) = a.picture() {
                ((t.width(), t.height()), a.r.hardware().expect("native device").gpu.read(&t))
            } else { return };
            let p = dir.join("window.png");
            match host::png(width, height, &px).map_err(|e| e.to_string()).and_then(|d| std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&p, d)).map_err(|e| e.to_string())) { Ok(()) => log::info!("写入 {}", p.display()), Err(e) => log::warn!("没有写成 {}：{e}", p.display()) }
        }
    }
}
fn icon() -> Option<winit::window::Icon> {
    let mut r = png::Decoder::new(std::io::Cursor::new(&include_bytes!("../../../assets/icon/icon-128.png")[..])).read_info().ok()?;
    let mut px = vec![0; r.output_buffer_size()?];
    let i = r.next_frame(&mut px).ok()?;
    winit::window::Icon::from_rgba(px, i.width, i.height).ok()
}

impl ApplicationHandler for Shell {
    /// There is something to draw into: at the start, and on phones whenever the game comes back.
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_none() {
            let mut a = Window::default_attributes().with_title(TITLE).with_theme(Some(Theme::Dark));
            if cfg!(not(any(target_os = "android", target_os = "ios"))) { a = a.with_inner_size(LogicalSize::new(1200.0, 760.0)).with_min_inner_size(LogicalSize::new(320.0, 320.0)).with_window_icon(icon()) }
            #[cfg(target_os = "ios")]
            { use winit::platform::ios::{ScreenEdge, WindowAttributesExtIOS}; a = a.with_prefers_status_bar_hidden(true).with_prefers_home_indicator_hidden(true).with_preferred_screen_edges_deferring_system_gestures(ScreenEdge::ALL) }
            match el.create_window(a) { Ok(w) => self.window = Some(Arc::new(w)), Err(e) => { self.failed = Some(e.to_string()); el.exit(); return } }
        }
        #[cfg(target_os = "android")]
        {
            self.surface_clock.resume();
            self.prepare_android(el);
        }
        #[cfg(not(target_os = "android"))]
        self.start_surface(el);
    }
    fn suspended(&mut self, el: &ActiveEventLoop) {
        #[cfg(target_os = "android")]
        {
            self.surface_clock.suspend();
            log::info!("安卓窗口开始释放");
        }
        self.wake(false);
        if cfg!(target_os = "android") {
            self.panel = None;
            self.surface_errors = 0;
            if let Some(r) = self.app.as_mut().and_then(|a| a.r.hardware_mut()) { r.gpu.detach() }
            log::info!("安卓窗口已释放");
        }
        el.set_control_flow(ControlFlow::Wait);
    }
    fn exiting(&mut self, _: &ActiveEventLoop) { self.wake(false); self.files.borrow().flush() }
    fn memory_warning(&mut self, _: &ActiveEventLoop) { log::warn!("系统内存不足"); if let Some(a) = &mut self.app { a.memory_warning() } }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.failed.is_some() { return }
        #[cfg(target_os = "android")]
        if let Some(t) = self.surface_clock.retry_at() {
            if Instant::now() >= t { self.prepare_android(el); }
            else { el.set_control_flow(ControlFlow::WaitUntil(t)); }
            return;
        }
        if self.awake {
            // Sleep the event loop, not the renderer thread. Actual input
            // still wakes it between pictures, even on a hot phone.
            let fps = self.power.fps().or_else(|| (self.kind == "paper").then_some(30));
            #[cfg(all(target_os = "ios", target_abi = "sim"))]
            let fps = if crate::simulator::capturing() { Some(2) } else { fps };
            if let (Some(last), Some(fps)) = (self.last, fps) {
                let next = last + Duration::from_secs_f64(1.0 / fps as f64);
                if next > Instant::now() {
                    el.set_control_flow(ControlFlow::WaitUntil(next));
                    return;
                }
            }
            if let Some(w) = &self.window { w.request_redraw() }
        } else if self.window.is_some() && cfg!(not(any(target_os = "android", target_os = "ios"))) { el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(200))); if let Some(w) = &self.window { w.request_redraw() } }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        let k = self.window.as_ref().map_or(1.0, |w| w.scale_factor()) as f32;
        let at = |p: winit::dpi::PhysicalPosition<f64>| [p.x as f32 / k, p.y as f32 / k];
        match e {
            WindowEvent::RedrawRequested => {
                #[cfg(target_os = "android")]
                if !self.prepare_android(el) { return }
                if self.awake { el.set_control_flow(ControlFlow::Poll) }
                self.draw(el)
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                #[cfg(target_os = "android")]
                if !self.prepare_android(el) { return }
                self.fit();
            }
            WindowEvent::CloseRequested | WindowEvent::Destroyed => el.exit(),
            WindowEvent::Focused(false) => self.release(),
            WindowEvent::Occluded(hidden) if cfg!(target_os = "ios") => self.wake(!hidden),
            WindowEvent::DroppedFile(p) => { #[cfg(any(windows, target_os = "macos", target_os = "linux"))] os::dropped(p); #[cfg(any(target_os = "android", target_os = "ios"))] let _ = p; }
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => if !(is_synthetic && event.state == ElementState::Pressed) { self.key(el, event) },
            WindowEvent::Ime(Ime::Commit(t)) => self.letters(&t),
            WindowEvent::CursorMoved { position, .. } => { self.mouse = at(position); let [x, y] = self.mouse; self.pointer(Event::Move { id: -1, x, y }) }
            WindowEvent::MouseInput { state, button, .. } => {
                let [x, y] = self.mouse;
                let b = match button { MouseButton::Left => 0, MouseButton::Middle => 1, MouseButton::Right => 2, MouseButton::Back => { if state == ElementState::Pressed { self.pointer(Event::Back) } return } _ => return };
                // Buttons pressed on top of another one belong to the same touch, as in browsers.
                if state == ElementState::Pressed { if self.buttons == 0 { self.pointer(Event::Down { id: -1, x, y, mouse: true, button: b }) } self.buttons |= 1 << b } else { self.buttons &= !(1 << b); if self.buttons == 0 { self.pointer(Event::Up { id: -1, x, y }) } }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let by = match delta { MouseScrollDelta::LineDelta(x, y) => [-x * 100.0, -y * 100.0], MouseScrollDelta::PixelDelta(p) => at(p).map(|v| -v) };
                let ([x, y], pinch) = (self.mouse, self.mods.control_key());
                self.pointer(Event::Wheel { x, y, by, pinch })
            }
            WindowEvent::PinchGesture { delta, .. } => { let [x, y] = self.mouse; self.pointer(Event::Wheel { x, y, by: [0.0, -100.0 * delta as f32], pinch: true }) }
            WindowEvent::Touch(t) => {
                let ([x, y], id) = (at(t.location), (t.id & i64::MAX as u64) as i64);
                self.pointer(match t.phase { TouchPhase::Started => Event::Down { id, x, y, mouse: false, button: 0 }, TouchPhase::Moved => Event::Move { id, x, y }, TouchPhase::Ended => Event::Up { id, x, y }, TouchPhase::Cancelled => Event::Cancel { id } })
            }
            _ => {}
        }
    }
}

/// Runs the game until it is closed. Returns what went wrong, if anything did.
pub fn run(el: EventLoop<()>, dir: PathBuf, plan: Plan) -> Result<(), String> {
    let mut s = Shell::new(dir, plan);
    el.run_app(&mut s).map_err(|e| e.to_string())?;
    s.files.borrow().flush();
    match s.failed { Some(e) => Err(e), None => Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn graphics_that_crashed_twice_are_left_alone() {
        let all: Vec<Kind> = vec![("dx12", Backends::DX12), ("vulkan", Backends::VULKAN)];
        let mut t = Trust::read(None);
        for n in 1..=2 { assert_eq!(t.candidates(&all, "", 0)[0].0, "dx12"); t.note("dx12", n); t = Trust::read(Some(t.write())) }
        assert_eq!(t.candidates(&all, "", 0).iter().map(|k| k.0).collect::<Vec<_>>(), ["vulkan"]);
        t.note("vulkan", 1);
        t.note("vulkan", 0);
        assert_eq!((t.failures("vulkan"), t.failures("dx12")), (0, 2));
        t.note("vulkan", 2);
        assert!(t.candidates(&all, "", 0).is_empty());
        assert_eq!(t.candidates(&all, "vulkan", 0).len(), 1);
        assert!(t.candidates(&all, "vulkan", 3).is_empty());
        assert!(Trust::read(None).candidates(&all, "paper", 0).is_empty());
        assert_eq!(Trust::read(Some(b"0.0.0\ndx12 2\n".to_vec())).failures("dx12"), 0);
    }
    #[test]
    fn a_quick_quit_or_a_suspend_is_not_a_driver_crash() {
        let mut t = Trust::read(None);
        for _ in 0..6 {
            t.begin("vulkan");
            let mut interrupted = Trust::read(Some(t.write()));
            assert_eq!(interrupted.failures("vulkan"), 1);
            assert!(!interrupted.cancel());
            assert!(t.cancel());
            assert!(!t.cancel());
            t = Trust::read(Some(t.write()));
            assert_eq!(t.failures("vulkan"), 0);
        }
        t.begin("vulkan");
        let mut after_crash = Trust::read(Some(t.write()));
        after_crash.begin("vulkan");
        after_crash.cancel();
        assert_eq!(after_crash.failures("vulkan"), 1);
        after_crash.begin("vulkan");
        let mut after_two = Trust::read(Some(after_crash.write()));
        assert_eq!(after_two.failures("vulkan"), 2);
        after_two.begin("vulkan");
        after_two.stable("vulkan");
        assert!(!after_two.cancel());
        assert_eq!(Trust::read(Some(after_two.write())).failures("vulkan"), 0);
    }
    #[test] fn keys_have_the_names_that_browsers_give_them() {
        for (c, k) in [(KeyCode::KeyW, Key::W), (KeyCode::Digit7, Key::Digit(7)), (KeyCode::ArrowLeft, Key::Left), (KeyCode::NumpadEnter, Key::Enter), (KeyCode::ShiftRight, Key::Shift), (KeyCode::Space, Key::Space), (KeyCode::Escape, Key::Escape), (KeyCode::Backspace, Key::Backspace), (KeyCode::NumpadSubtract, Key::Minus)] { assert_eq!(Key::named(&format!("{c:?}")), Some(k)) }
    }
}
