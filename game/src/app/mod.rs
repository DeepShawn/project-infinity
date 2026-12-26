//! The game as an application: screens, touch, memory, and what is asked of a platform.
//!
//! A platform shell creates an [`App`], hands it [`Event`]s, and calls [`App::frame`] once per
//! picture. Everything it has to provide is in [`Host`].

pub mod annals;
pub mod ask;
pub mod atlas;
pub mod beast;
pub mod ride;
pub mod explore;
pub mod home;
mod inbox;
mod letter;
pub mod pen;
pub mod play;
pub mod sandbox;
pub mod scribe;
pub mod profile;
pub mod settings;
pub mod studio;
pub mod touch;
mod town;
pub mod work;

pub use profile::Profile;
pub use touch::{Event, Key, Touch};
use inf_audio::{Cmd, Hit, Kind};
use inf_core::{clock::FrameStats, save::{Kind as Kind2, Save}};
use inf_renderer::{Frame, Gpu, Layer, Look, Quality, Renderer, wgpu};
use pen::*;
use work::{Done, Task};

/// What a device can do besides drawing.
#[derive(Clone, Debug, Default)]
pub struct Caps { /** Whether there is a precise pointer. */ pub mouse: bool, pub phone: bool, pub motion: bool, pub threads: usize, /** Gigabytes, 0 if unknown. */ pub memory: f32, /** Whether there is a laboratory page to go to. */ pub lab: bool, pub platform: String }

/// Everything the game asks of the world outside.
pub trait Host {
    fn caps(&self) -> &Caps;
    fn load(&self, key: &str) -> Option<Vec<u8>>;
    /// Keeps something under a name, or forgets it.
    fn save(&mut self, key: &str, data: Option<&[u8]>);
    fn sound(&mut self, cmds: Vec<Cmd>);
    fn buzz(&mut self, _ms: u32) {}
    /// Puts text where other programs can paste it.
    fn copy(&mut self, _text: &str) -> bool { false }
    /// Hands text to the system's sharing sheet.
    fn share(&mut self, _title: &str, text: &str) -> bool { self.copy(text) }
    /// An address that opens the game with this code.
    fn link(&self, code: &str) -> String { code.into() }
    /// Asks for a line of text, or for a `long` one; the answer comes as [`Event::Text`].
    fn ask(&mut self, _title: &str, _text: &str, _long: bool) {}
    /// A question that this system cannot put by itself; the game does it then.
    fn asked(&mut self) -> Option<ask::Question> { None }
    /// Text that another program has copied.
    fn paste(&mut self) -> Option<String> { None }
    fn export(&mut self, _name: &str, _data: &[u8]) -> bool { false }
    /// Keeps the picture of the frame that has just been drawn, if this system can look at its own
    /// window. Otherwise the game hands over the picture itself.
    fn photo(&mut self, _name: &str) -> bool { false }
    fn picture(&mut self, _name: &str, _w: u32, _h: u32, _rgba: Vec<u8>) {}
    /// Lets the player choose a file, which comes as [`Event::File`].
    fn import(&mut self) {}
    /// Asks for permission to feel how the device is held.
    fn want_motion(&mut self) {}
    fn fullscreen(&mut self) {}
    /// Leaves for the laboratory (see [`Caps::lab`]).
    fn lab(&mut self) {}
    fn submit(&mut self, id: u64, t: Task);
    fn poll(&mut self) -> Option<(u64, Done)>;
    /// Seconds since some moment, to measure how long things take.
    fn clock(&self) -> f64 { 0.0 }
}

pub enum Reply { Left, Solved }
/// Where to go after this frame.
pub enum Go { Stay, Push(Box<dyn Screen>), Swap(Box<dyn Screen>), Pop(Reply), /** All the way back to the first screen. */ Home }
pub trait Screen {
    fn name(&self) -> &'static str;
    /// What can be restored after a graphics reset. A transient overlay may
    /// defer to the document immediately under it.
    fn checkpoint(&self) -> Option<&'static str> { Some(self.name()) }
    fn frame(&mut self, cx: &mut Cx) -> Go;
    /// What is going on, as JSON, for tests.
    fn peek(&self) -> String { "{}".into() }
    /// Answers to questions, and files.
    fn event(&mut self, _cx: &mut Cx, _e: &Event) {}
    /// Work that was submitted is done. Returns whether it was meant for this screen.
    fn done(&mut self, _cx: &mut Cx, _id: u64, _d: &mut Done) -> bool { false }
    /// Something that would take a hand much patience, for tests. Returns whether it could be done.
    fn probe(&mut self, _cx: &mut Cx, _what: &str) -> bool { false }
    /// The game may be gone after this: keep what matters.
    fn hide(&mut self, _cx: &mut Cx) {}
    /// Whether someone is writing, and a keyboard should offer all it can.
    fn writing(&self) -> bool { false }
    /// Another screen that lay on top has closed.
    fn back(&mut self, _cx: &mut Cx, _r: &Reply) {}
}

/// What a screen works with during a frame.
pub struct Cx<'a> {
    pub r: &'a mut Renderer, pub touch: &'a mut Touch, pub sound: &'a mut Vec<Cmd>, pub host: &'a mut dyn Host, pub profile: &'a mut Profile,
    pub dt: f32, pub time: f64, pub w: f32, pub h: f32, pub safe: [f32; 4], pub u: f32, /** 0 clear … 1 covered, between screens. */ pub veil: f32, pub gov: &'a mut Governor,
    draw: bool, out: Option<&'a wgpu::TextureView>, next_task: &'a mut u64, dirty: &'a mut bool, shown: bool, ask: Option<ask::Ask>, film: Option<String>,
}
impl Cx<'_> {
    pub fn pen(&mut self) -> Pen<'_> { Pen { ui: &mut self.r.ui, gpu: &self.r.gpu, glyphs: &mut self.r.text, touch: self.touch, sound: self.sound, dt: self.dt, time: self.time, w: self.w, h: self.h, safe: self.safe, u: self.u } }
    pub fn play(&mut self, kind: Kind, gain: f32, pitch: f32) { self.sound.push(Cmd::Hit(Hit { kind, gain, pan: 0.0, pitch })) }
    pub fn submit(&mut self, t: Task) -> u64 { *self.next_task += 1; self.host.submit(*self.next_task, t); *self.next_task }
    /// Remember the profile soon.
    pub fn keep(&mut self) { *self.dirty = true }
    /// Keeps the next picture that is shown.
    pub fn photo(&mut self, name: String) { self.film = Some(name) }
    /// Draws the frame: a world, and the interface on top.
    pub fn show(&mut self, layers: &[Layer], look: Look, mirror: bool) {
        self.shown = true;
        if let Some(mut a) = self.ask.take() { a.draw(&mut self.pen()); self.ask = Some(a) }
        if !self.draw { return }
        if self.veil > 0.0 { let (w, h) = (self.w, self.h); self.r.ui.alpha = 1.0; self.r.ui.rect(-2.0, -2.0, w + 4.0, h + 4.0, 0.0, of(INK, self.veil)) }
        let f = Frame { layers, look, mirror };
        match self.out { Some(v) => self.r.render_to(&f, v), None => { self.r.render(&f); } }
        if let Some(n) = self.film.take() && !self.host.photo(&n) {
            #[cfg(not(target_arch = "wasm32"))]
            { let t = self.r.gpu.canvas(); self.r.render_to(&f, &t.create_view(&Default::default())); let px = self.r.gpu.read(&t); self.host.picture(&n, t.width(), t.height(), px) }
        }
    }
}

/// A letter of the little screen, enlarged to `px`.
fn dotted(c: char, px: f32) -> inf_renderer::text::Raster {
    let (wide, rows) = inf_script::font::glyph(c);
    let n = px.round().max(6.0) as u32;
    let side = 0.5 * (16.0 - wide as f32);
    let on = |x: f32, y: f32| { let (x, y) = ((x - side).floor() as i32, y.floor() as i32); (0..wide).contains(&x) && (0..16).contains(&y) && rows[y as usize] >> (15 - x) & 1 == 1 };
    let data = (0..n * n).map(|i| { let mut s = 0; for k in 0..16 { let (x, y) = ((i % n) as f32 + (k % 4) as f32 * 0.25 + 0.125, (i / n) as f32 + (k / 4) as f32 * 0.25 + 0.125); s += on(x * 16.0 / n as f32, y * 16.0 / n as f32) as u32 } (s * 255 / 16) as u8 }).collect();
    inf_renderer::text::Raster { w: n, h: n, left: 0.0, top: (px * 0.86).round(), adv: px, data }
}
/// Keeps the picture smooth by drawing fewer pixels, and on weak devices fewer things.
pub struct Governor { stats: FrameStats, wait: f32, pub tier: usize, pub auto: bool, scale: f32, good: f32, patience: f32, /** Milliseconds a frame may take. */ pub budget: f32, pub ms: f32, /** Very long frames in a row. */ late: u32 }
pub const TIERS: [Quality; 4] = [Quality::LOW, Quality::NORMAL, Quality::ULTRA, Quality::EXTREME];
pub const TIER_NAMES: [&str; 4] = ["省电", "标准", "精致", "极限"];
impl Governor {
    pub fn new(choice: u8, caps: &Caps, gpu: &Gpu) -> Governor {
        let guess = if gpu.caps.name.to_lowercase().contains("swiftshader") || gpu.caps.name.contains("llvmpipe") { 0 } else if caps.phone { if gpu.caps.gl || (caps.memory > 0.0 && caps.memory < 4.0) { 0 } else { 1 } } else if gpu.caps.gl { 1 } else { 2 };
        Governor { stats: FrameStats::default(), wait: 2.0, tier: if choice < 4 { choice as usize } else { guess }, auto: choice >= 4, scale: 1.0, good: 0.0, patience: 5.0, budget: 17.5, ms: 0.0, late: 0 }
    }
    pub fn quality(&self) -> Quality { Quality { scale: self.scale, ..TIERS[self.tier] } }
    pub fn choose(&mut self, choice: u8) { if choice < 4 { self.tier = choice as usize; self.auto = false } else { self.auto = true } self.scale = 1.0; self.reset() }
    /// Forgets the past after something that takes long once.
    pub fn reset(&mut self) { self.stats.clear(); self.wait = 1.2 }
    /// Takes the time since the last frame. Returns true when the quality should change.
    pub fn frame(&mut self, dt: f32) -> bool {
        if dt <= 0.0 { return false }
        // One very long frame is an interruption. Several in a row are a device out of breath, and
        // it should not have to wait for forty of them.
        if dt > 0.4 { self.late += 1; if self.late < 5 { return false } self.late = 0; self.ms = dt * 1000.0; return self.lower(0.62) }
        self.late = 0;
        self.wait -= dt;
        if self.wait > 0.0 { return false }
        self.stats.push(dt * 1000.0);
        if self.stats.len() < 40 { return false }
        let ms = self.stats.quantile(0.6);
        self.ms = ms;
        let limit = if self.tier == 0 { self.budget.max(34.0) } else { self.budget };
        if ms > limit * 1.18 {
            // Pixels cost about in proportion to their number.
            return self.lower((limit / ms).sqrt().clamp(0.8, 0.97));
        } else if ms < limit * 1.05 && self.scale < 1.0 {
            self.good += dt;
            if self.good > self.patience { self.good = 0.0; self.scale = (self.scale * 1.08).min(1.0); self.stats.clear(); return true }
        }
        false
    }
    fn lower(&mut self, by: f32) -> bool {
        self.good = 0.0;
        if self.scale > 0.52 { self.scale = (self.scale * by).max(0.5); self.patience = (self.patience * 1.6).min(60.0); self.reset(); self.wait = 0.3; return true }
        if self.auto && self.tier > 0 { self.tier -= 1; self.scale = 0.85; self.reset(); return true }
        false
    }
}

pub struct App {
    pub r: Renderer, pub host: Box<dyn Host>, pub touch: Touch, pub profile: Profile, sound: Vec<Cmd>,
    stack: Vec<Box<dyn Screen>>, next: Option<Go>, veil: f32,
    time: f64, size: [f32; 3], safe: [f32; 4], pub gov: Governor, task: u64, dirty: bool, kept: f32, answers: Vec<Event>, started: bool, hidden: bool,
    /// Draws into this instead of the window.
    pub out: Option<wgpu::TextureView>,
    ask: Option<ask::Ask>, /** The name of the photo that the next picture will be. */ film: Option<String>,
    /** Seconds since the last picture was begun, and since the world was moved last. */ debt: f32, unseen: f32, /** How long the last three took. */ pace: [f32; 3], /** Processor seconds for one step without a picture. */ cost: f32,
}
impl App {
    pub fn new(gpu: Gpu, font: &[u8], host: Box<dyn Host>) -> Result<App, String> {
        let profile = host.load("profile").and_then(|b| Profile::load(&b)).unwrap_or_default();
        let gov = Governor::new(profile.quality, host.caps(), &gpu);
        let mut r = Renderer::new(gpu, font, gov.quality())?;
        // The font holds what the game itself says. Whatever players write beyond that is set in dots.
        r.text.fallback = Some(Box::new(|c, px| Some(dotted(c, px))));
        let (w, h) = (r.gpu.config.width as f32, r.gpu.config.height as f32);
        let home = home::Home::new(profile.seed);
        Ok(App { r, host, touch: Touch::default(), profile, sound: vec![], stack: vec![Box::new(home)], next: None, veil: 1.0, time: 0.0, size: [w, h, 1.0], safe: [0.0; 4], gov, task: 0, dirty: false, kept: 0.0, answers: vec![], started: false, hidden: false, out: None, ask: None, film: None, debt: 0.0, unseen: 0.0, pace: [0.0; 3], cost: 0.0 })
    }
    /// The window changed: size in points, pixels per point, and what is covered at its edges.
    pub fn resize(&mut self, w: f32, h: f32, dpr: f32, safe: [f32; 4]) {
        self.size = [w.max(1.0), h.max(1.0), dpr];
        self.safe = safe;
        self.r.resize((w * dpr).round() as u32, (h * dpr).round() as u32);
        self.gov.reset();
    }
    pub fn event(&mut self, e: Event) { let now = self.host.clock(); self.event_at(e, now) }
    /// The same for systems that know when it happened.
    pub fn event_at(&mut self, e: Event, at: f64) {
        // Nobody shall swipe in vain because the last picture took so long.
        self.touch.now = at;
        if let Event::Up { id, x, y } = e { self.touch.event(&Event::Move { id, x, y }); if self.touch.unseen(id) { self.run(0.0, false); self.touch.now = at } }
        self.touch.event(&e);
        match e {
            Event::Hide => { self.hidden = true; self.each(|s, cx| s.hide(cx)); self.remember(); self.host.sound(vec![Cmd::Level(0.0, 0.0)]) }
            Event::Show => { self.hidden = false; self.gov.reset(); self.volume() }
            Event::Text(_) | Event::File { .. } => self.answers.push(e),
            _ => {}
        }
    }
    pub fn volume(&mut self) { self.sound.push(Cmd::Level(self.profile.sound, self.profile.music)) }
    fn remember(&mut self) { self.host.save("profile", Some(&self.profile.store())); self.dirty = false }
    /// Where a control is on the screen: `name`, or `name:3` for one of a row.
    pub fn spot(&self, name: &str) -> Option<[f32; 4]> { let (n, i) = name.split_once(':').map_or((name, None), |(n, i)| (n, i.parse().ok())); self.touch.find(i.map_or(touch::id(n), |i| touch::nth(touch::id(n), i))) }
    pub fn probe(&mut self, what: &str) -> bool { let mut done = false; self.each(|s, cx| done |= s.probe(cx, what)); done }
    pub fn peek(&self) -> String { self.stack.last().map_or("{}".into(), |s| s.peek()) }
    pub fn screen(&self) -> &'static str { self.stack.last().map_or("", |s| s.name()) }
    pub fn checkpoint(&self) -> &'static str { self.stack.iter().rev().find_map(|s| s.checkpoint()).unwrap_or("home") }
    /// Opens what someone has shared.
    pub fn link(&mut self, code: &str) -> bool {
        let Some(s) = inbox::letter(code, self.gov.tier) else { return false };
        self.open(s);
        true
    }
    /// Whether someone is writing.
    pub fn writing(&self) -> bool { self.ask.is_some() || self.stack.last().is_some_and(|s| s.writing()) }
    /// The device may have been lost while exploring or editing a world. Never
    /// replace that world with a chamber left in the save slot on a previous day.
    pub fn resume_at(&mut self, screen: &str) {
        let entry: Box<dyn Screen> = match screen {
            "letter" => Box::<letter::Post>::default(),
            "explore" => Box::new(explore::Explore::new(self.profile.seed, self.host.load("explore"))),
            "parcel" => {
                let Some(p) = sandbox::Sandbox::parcel(self.host.as_ref(), self.gov.tier) else { return };
                Box::new(p)
            }
            "sandbox" => Box::new(sandbox::Sandbox::open(self.host.load("sandbox"), self.profile.seed, self.gov.tier)),
            "atlas" => Box::new(atlas::Atlas::new(&self.profile)),
            "studio" | "received" => Box::new(studio::Studio::resume(self.host.as_ref(), screen == "received")),
            "chamber" => {
                let Some(p) = self.host.load("visit").and_then(|b| play::resume(&b)) else { return };
                Box::new(p)
            }
            _ => return,
        };
        self.open(entry);
    }
    pub fn resume(&mut self) { self.resume_at("chamber") }
    /// Opens something on top of what is shown.
    pub fn open(&mut self, s: Box<dyn Screen>) { self.next = Some(Go::Push(s)) }
    /// Closes everything that is open.
    pub fn home(&mut self) { self.next = Some(Go::Home) }
    fn each(&mut self, mut f: impl FnMut(&mut Box<dyn Screen>, &mut Cx)) {
        let mut stack = std::mem::take(&mut self.stack);
        if let Some(s) = stack.last_mut() { let mut cx = self.cx(0.0, false); f(s, &mut cx) }
        self.stack = stack;
    }
    fn cx(&mut self, dt: f32, draw: bool) -> Cx<'_> {
        let [w, h, _] = self.size;
        let u = (w.min(h) / 390.0).clamp(0.82, 1.45);
        Cx { r: &mut self.r, touch: &mut self.touch, sound: &mut self.sound, host: self.host.as_mut(), profile: &mut self.profile, dt, time: self.time, w, h, safe: self.safe, u, veil: self.veil, gov: &mut self.gov, draw, out: self.out.as_ref(), next_task: &mut self.task, dirty: &mut self.dirty, shown: false, ask: None, film: None }
    }
    /// Reacts to touches right away, without drawing: some things a browser allows only while it
    /// is handling a touch.
    pub fn react(&mut self) { self.run(0.0, false) }
    /// Goes on for a while without drawing, for tests and pictures.
    pub fn live(&mut self, dt: f32) { self.run(dt, false) }
    /// One picture. `dt` is the time since the last one, in seconds.
    pub fn frame(&mut self, dt: f32) {
        if self.hidden { return }
        // While the device still works at the last pictures, time goes on without a new one.
        // But the world goes on, and fingers are heard.
        self.debt += dt;
        self.unseen += dt;
        if self.r.gpu.behind() && self.debt < 3.0 { if self.unseen > 0.03 { let dt = std::mem::take(&mut self.unseen); self.step(dt.min(0.1)) } return }
        let dt = std::mem::take(&mut self.debt);
        if self.gov.frame(dt) { let q = self.gov.quality(); self.r.set_quality(q) }
        // Where a picture takes half a second, nobody shall live in slow motion: what was not seen
        // happens all the same, as long as the processor has time for it. One hiccup is forgiven.
        let past = std::mem::take(&mut self.unseen);
        self.pace = [self.pace[1], self.pace[2], past];
        let mut owed = self.pace.into_iter().fold(0.7, f32::min) - 0.1;
        while owed > 0.02 && self.cost < 0.04 { self.step(owed.min(0.1)); owed -= 0.1 }
        self.cost *= 0.98;
        self.run(past.clamp(0.0, 0.1), true);
        self.kept += dt;
        self.profile.played += dt as f64;
        if self.kept > if self.dirty { 1.0 } else { 45.0 } { self.kept = 0.0; self.remember() }
    }
    /// Lives on for a moment that nobody sees, and notes what that costs.
    fn step(&mut self, dt: f32) {
        let t = self.host.clock();
        self.run(dt, false);
        self.cost += ((self.host.clock() - t) as f32 - self.cost) * 0.3;
    }
    /// Seconds the game has lived.
    pub fn time(&self) -> f64 { self.time }
    /// Draws the present moment once more, into a picture of its own.
    pub fn picture(&mut self) -> wgpu::Texture {
        let t = self.r.gpu.canvas();
        let old = self.out.replace(t.create_view(&Default::default()));
        self.run(0.0, true);
        self.out = old;
        t
    }
    fn run(&mut self, dt: f32, draw: bool) {
        if !self.started { self.started = true; self.volume() }
        self.time += dt as f64;
        self.touch.now = self.host.clock();
        self.touch.begin(dt);
        // Between screens the picture goes dark for a moment.
        let to = if self.next.is_some() { 1.0 } else { 0.0 };
        self.veil += (to - self.veil).clamp(-dt / 0.55, dt / 0.28);
        let [w, h, dpr] = self.size;
        self.r.ui.begin(w, h, dpr);
        self.r.window = [0.0, 0.0, 1.0, 1.0];
        if self.next.is_some() && self.veil >= 1.0 {
            self.touch.list.iter_mut().for_each(|p| { p.owner = touch::id("nobody") });
            match self.next.take() {
                Some(Go::Push(s)) => self.stack.push(s),
                Some(Go::Swap(s)) => { self.stack.pop(); self.stack.push(s) }
                Some(Go::Home) => { self.stack.truncate(1); self.each(|s, cx| s.back(cx, &Reply::Left)) }
                Some(Go::Pop(r)) => { if self.stack.len() > 1 { self.stack.pop(); } self.each(|s, cx| s.back(cx, &r)) }
                _ => {}
            }
            self.gov.reset();
            self.dirty = true;
        }
        if self.ask.is_none() { self.ask = self.host.asked().map(|q| ask::Ask::new(q, true)) }
        if let Some(a) = &mut self.ask { a.listen(&mut self.touch) }
        let mut stack = std::mem::take(&mut self.stack);
        let answers = std::mem::take(&mut self.answers);
        let mut done = vec![];
        for _ in 0..4 { let Some(d) = self.host.poll() else { break }; done.push(d) }
        let busy = self.next.is_some();
        let (ask, film) = (self.ask.take(), self.film.take());
        let mut cx = self.cx(dt, draw);
        (cx.ask, cx.film) = (ask, film);
        for (id, mut d) in done { for s in stack.iter_mut().rev() { if s.done(&mut cx, id, &mut d) { break } } }
        let s = stack.last_mut().expect("there is always a screen");
        for e in &answers { s.event(&mut cx, e) }
        let go = s.frame(&mut cx);
        if !cx.shown { cx.show(&[], Look::default(), false) }
        (self.ask, self.film) = (cx.ask.take(), cx.film.take());
        self.stack = stack;
        if let Some(a) = &mut self.ask {
            if std::mem::take(&mut a.wants_paste) && let Some(t) = self.host.paste() { a.write(&t) }
            if let Some(t) = a.answer() { self.ask = None; self.answers.push(Event::Text(t)) }
        }
        if !busy && !matches!(go, Go::Stay) { self.next = Some(go) }
        self.touch.end();
        let cmds = std::mem::take(&mut self.sound);
        if !cmds.is_empty() { self.host.sound(cmds) }
    }
}

/// A host that keeps everything in memory, for tests and pictures.
#[derive(Default)]
pub struct Quiet { pub caps: Caps, pub kept: std::collections::HashMap<String, Vec<u8>>, pub work: work::Inline, pub heard: usize, pub copied: Vec<String> }
impl Host for Quiet {
    fn caps(&self) -> &Caps { &self.caps }
    fn load(&self, key: &str) -> Option<Vec<u8>> { self.kept.get(key).cloned() }
    fn save(&mut self, key: &str, data: Option<&[u8]>) { match data { Some(d) => { self.kept.insert(key.into(), d.to_vec()); } None => { self.kept.remove(key); } } }
    fn sound(&mut self, cmds: Vec<Cmd>) { self.heard += cmds.len() }
    fn copy(&mut self, text: &str) -> bool { self.copied.push(text.into()); true }
    fn submit(&mut self, id: u64, t: Task) { self.work.submit(id, t) }
    fn poll(&mut self) -> Option<(u64, Done)> { self.work.poll() }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn governor(tier: usize, auto: bool) -> Governor { Governor { stats: FrameStats::default(), wait: 0.0, tier, auto, scale: 1.0, good: 0.0, patience: 5.0, budget: 17.5, ms: 0.0, late: 0 } }
    #[test] fn a_device_out_of_breath_gets_help() {
        // So slow that every frame could be an interruption.
        let mut g = governor(1, true);
        let changes = (0..40).filter(|_| g.frame(0.9)).count();
        assert!(changes >= 3 && g.tier == 0 && g.scale <= 0.86, "{changes} {} {}", g.tier, g.scale);
        // A real interruption changes nothing.
        let mut g = governor(1, true);
        for k in 0..30 { assert!(!g.frame(if k % 7 == 0 { 3.0 } else { 0.0166 })) }
        assert_eq!((g.tier, g.scale), (1, 1.0));
    }
    #[test] fn quality_follows_the_time_a_frame_takes() {
        let mut g = governor(2, false);
        for _ in 0..4000 { g.frame(0.040); }
        assert!(g.tier == 2 && g.scale < 0.55, "who chose a level keeps it, with fewer pixels: {}", g.scale);
        for _ in 0..40000 { g.frame(0.0166); }
        assert_eq!(g.scale, 1.0, "and gets them back");
    }
}
