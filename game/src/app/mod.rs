//! The game as an application: screens, touch, memory, and what is asked of a platform.
//!
//! A platform shell creates an [`App`], hands it [`Event`]s, and calls [`App::frame`] once per
//! picture. Everything it has to provide is in [`Host`].

pub mod annals;
pub mod ask;
pub mod atlas;
mod beacon;
pub mod motion;
mod observatory;
mod kin;
mod imprint;
mod axiom;
mod braid;
mod armillary;
mod twins;
mod righting;
mod fix;
mod seal;
mod windpost;
mod dark_star;
mod narrows;
mod panel;
mod returning;
mod caustic;
mod meridian;
mod ripple;
mod reef;
mod sling;
mod bezel;
mod sonar;
mod undertow;
pub mod beast;
pub mod ride;
pub mod explore;
mod governor;
mod rates;
mod field;
#[cfg(not(target_arch = "wasm32"))]
mod guide;
mod harbor;
pub mod home;
mod inbox;
mod loom;
mod strand;
mod letter;
pub mod offline;
pub mod pen;
pub mod play;
pub mod sandbox;
pub mod scribe;
pub mod profile;
pub mod journey;
mod relay;
pub mod settings;
pub mod studio;
pub mod touch;
mod town;
pub mod work;

pub use governor::{Governor, Power, TIERS, TIER_NAMES};
pub use profile::Profile;
pub use touch::{Event, Key, Touch};
use inf_audio::{Cmd, Hit, Kind};
use inf_core::save::{Kind as Kind2, Save};
use inf_renderer::{Frame, Gpu, Layer, Look, Display, wgpu};
use pen::*;
use work::{Done, Task};

/// What a device can do besides drawing.
#[derive(Clone, Debug, Default)]
pub struct Caps { /** Whether there is a precise pointer. */ pub mouse: bool, pub phone: bool, pub motion: bool, pub threads: usize, /** Gigabytes, 0 if unknown. */ pub memory: f32, /** Whether there is a laboratory page to go to. */ pub lab: bool, /** A local player handbook can be opened. */ pub wiki: bool, pub platform: String }

/// Everything the game asks of the world outside.
pub trait Host {
    fn caps(&self) -> &Caps;
    fn read_disk(&self, key: &str) -> Option<Vec<u8>>;
    fn write_disk(&mut self, key: &str, data: Option<&[u8]>);
    fn cabin(&self) -> &journey::Cabin;
    fn cabin_mut(&mut self) -> &mut journey::Cabin;
    fn load(&self, key: &str) -> Option<Vec<u8>> { journey::load(self, key) }
    /// Keeps something under a name, or forgets it.
    fn save(&mut self, key: &str, data: Option<&[u8]>) { journey::save(self, key, data) }
    fn sound(&mut self, cmds: Vec<Cmd>);
    /// Hold the host's audio cursor while a reference is on the native stack.
    fn reading(&mut self, _active: bool) {}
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
    /// The picker and any ongoing reads belong to the visit that opened them.
    fn cancel_import(&mut self) {}
    /// Bytes actually received and optional expected length. None while idle.
    fn import_progress(&self) -> Option<(usize, Option<usize>)> { None }
    /// Asks for permission to feel how the device is held.
    /// Returns true when the platform will answer asynchronously.
    fn want_motion(&mut self, _interactive: bool) -> bool { false }
    fn end_motion(&mut self) {}
    fn fullscreen(&mut self) {}
    /// Leaves for the laboratory (see [`Caps::lab`]).
    fn lab(&mut self) {}
    /// The key selects a published article. An empty key selects the front page.
    fn wiki(&mut self, _key: &str) {}
    /// Platforms that can manage an offline copy may expose it here.
    fn edition(&self) -> Option<offline::Edition> { None }
    fn update_pending(&self) -> bool { false }
    fn install(&mut self, _action: &str) {}
    fn submit(&mut self, id: u64, t: Task);
    fn poll(&mut self) -> Option<(u64, Done)>;
    /// Seconds since some moment, to measure how long things take.
    fn clock(&self) -> f64 { 0.0 }
}

pub enum Reply { Left, Sun(crate::umbra::dayfall::Shot), Solved, Ancestor(Box<kin::Return>), Weft(crate::levels::loom::Card) }
/// Open either reader at the same published article.
pub(super) fn handbook(host: &mut dyn Host, key: &str) -> Go {
    #[cfg(target_arch = "wasm32")]
    {
        host.wiki(key);
        Go::Stay
    }
    #[cfg(not(target_arch = "wasm32"))]
    Go::Push(Box::new(guide::Reader::open(host, key)))
}

/// Where to go after this frame.
pub enum Go { Stay, Push(Box<dyn Screen>), Swap(Box<dyn Screen>), /** Transfer the selected simulation once covered. */ HandOff, Pop(Reply), /** All the way back to the first screen. */ Home }
pub trait Screen {
    fn name(&self) -> &'static str;
    /// Called only when a player asks for help. Never infer a chapter from saved text.
    fn chapter(&self) -> String { field::article(self.name()) }
    /// An in-place reference must not reset its owner on dismissal.
    fn reference(&self) -> bool { false }
    /// What can be restored after a graphics reset. A transient overlay may
    /// defer to the document immediately under it.
    fn checkpoint(&self) -> Option<&'static str> { Some(self.name()) }
    fn frame(&mut self, cx: &mut Cx) -> Go;
    /// Move a running simulation without cloning its entire timeline.
    fn hand_off(&mut self, _host: &mut dyn Host) -> Option<Box<dyn Screen>> { None }
    /// Guest-on-guest handoffs replace the previous attempt. This also
    /// applies if a new file arrived from the operating system mid-game.
    fn guest_attempt(&self) -> bool { false }
    /// What is going on, as JSON, for tests.
    fn peek(&self) -> String { "{}".into() }
    /// Numeric observations for cross-device testing; never include a
    /// room name, a player-authored title or any contents of a file.
    fn handoff_measure(&self) -> Option<String> { None }
    /// A paused optical reading without world or script text.
    fn optics_measure(&self) -> Option<String> { None }
    /// Numeric meter data only, for an opt-in native run.
    fn acoustic_measure(&self) -> Option<String> { None }
    /// Stable physical readout at a scale stop in a timed window test.
    fn freight_measure(&self) -> Option<String> { None }
    /// For drawing tools that need every sample, including corners and
    /// separate strokes that happen between two rendered frames.
    fn pointer(&mut self, _touch: &Touch, _e: &Event) {}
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
    /// An overlay at home can consume a system back action.
    fn handles_back(&self) -> bool { self.name() != "home" }
    /// Another screen that lay on top has closed.
    fn back(&mut self, _cx: &mut Cx, _r: &Reply) {}
}

/// What a screen works with during a frame.
pub struct Cx<'a> {
    pub r: &'a mut Display, pub touch: &'a mut Touch, pub sound: &'a mut Vec<Cmd>, pub host: &'a mut dyn Host, pub profile: &'a mut Profile,
    pub dt: f32, pub time: f64, pub w: f32, pub h: f32, pub safe: [f32; 4], pub u: f32, /** 0 clear … 1 covered, between screens. */ pub veil: f32, pub gov: &'a mut Governor, meter: &'a mut rates::Diary,
    field: bool, draw: bool, out: Option<&'a wgpu::TextureView>, next_task: &'a mut u64, dirty: &'a mut bool, shown: bool, ask: Option<ask::Ask>, film: Option<String>,
}
impl Cx<'_> {
    pub fn pen(&mut self) -> Pen<'_> { let (ui, glyphs) = self.r.tools(); Pen { ui, glyphs, touch: self.touch, sound: self.sound, dt: self.dt, time: self.time, w: self.w, h: self.h, safe: self.safe, u: self.u } }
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
        if self.field { field::draw(&mut self.pen()) }
        if self.veil > 0.0 { let (w, h) = (self.w, self.h); let ui = self.r.ui(); ui.alpha = 1.0; ui.rect(-2.0, -2.0, w + 4.0, h + 4.0, 0.0, of(INK, self.veil)) }
        let f = Frame { layers, look, mirror };
        if let Some(v) = self.out && let Some(r) = self.r.hardware_mut() { r.render_to(&f, v) } else { self.r.render(&f); }
        if let Some(n) = self.film.take() && !self.host.photo(&n) {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(r) = self.r.hardware_mut() {
                let t = r.gpu.canvas();
                r.render_to(&f, &t.create_view(&Default::default()));
                self.host.picture(&n, t.width(), t.height(), r.gpu.read(&t))
            } else if let Some(bytes) = self.r.pixels() {
                let (w, h) = self.r.extent();
                self.host.picture(&n, w, h, bytes.to_vec())
            }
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
pub struct App {
    pub r: Display, pub host: Box<dyn Host>, pub touch: Touch, pub profile: Profile, sound: Vec<Cmd>,
    stack: Vec<Box<dyn Screen>>, next: Option<Go>, veil: f32,
    #[cfg(not(target_arch = "wasm32"))]
    interface_seconds: f64,
    time: f64, size: [f32; 3], safe: [f32; 4], pub gov: Governor, meter: rates::Diary, task: u64, dirty: bool, kept: f32, answers: Vec<Event>, started: bool, hidden: bool,
    /// A file sent by another app may arrive during a fade. Keep just the
    /// latest preview until the active screen has settled.
    incoming: Option<Box<dyn Screen>>,
    /// Draws into this instead of the window.
    pub out: Option<wgpu::TextureView>,
    ask: Option<ask::Ask>, /** The name of the photo that the next picture will be. */ film: Option<String>,
    /** Seconds since the last picture was begun, and since the world was moved last. */ debt: f32, unseen: f32, /** How long the last three took. */ pace: [f32; 3], /** Processor seconds for one step without a picture. */ cost: f32,
}
impl App {
    pub fn new(gpu: Gpu, font: &[u8], host: Box<dyn Host>) -> Result<App, String> {
        Self::start(host, |choice, caps| {
            let gov = Governor::new(choice, caps, &gpu);
            let r = Display::new(gpu, font, gov.quality())?;
            Ok((gov, r))
        })
    }
    /// Identical game and host, drawing into a memory surface.
    pub fn paper(w: u32, h: u32, font: &[u8], host: Box<dyn Host>) -> Result<App, String> {
        Self::start(host, |choice, _| {
            let gov = Governor::paper(choice);
            let r = Display::paper(w, h, font, gov.quality())?;
            Ok((gov, r))
        })
    }
    fn start(mut host: Box<dyn Host>, open: impl FnOnce(u8, &Caps) -> Result<(Governor, Display), String>) -> Result<App, String> {
        journey::mount(host.as_mut());
        let profile = host.load("profile").and_then(|b| Profile::load(&b)).unwrap_or_default();
        let (gov, mut r) = open(profile.quality, host.caps())?;
        // The font holds what the game itself says. Whatever players write beyond that is set in dots.
        r.tools().1.fallback = Some(Box::new(|c, px| Some(dotted(c, px))));
        let (w, h) = r.extent();
        let home = home::Home::new(profile.seed);
        Ok(App { r, host, meter: rates::Diary::default(), touch: Touch::default(), profile, sound: vec![], stack: vec![Box::new(home)], next: None, veil: 1.0, time: 0.0,
            #[cfg(not(target_arch = "wasm32"))]
            interface_seconds: 0.,
            size: [w as f32, h as f32, 1.0], safe: [0.0; 4], gov, task: 0, dirty: false, kept: 0.0, answers: vec![], incoming: None, started: false, hidden: false, out: None, ask: None, film: None, debt: 0.0, unseen: 0.0, pace: [0.0; 3], cost: 0.0 })
    }
    /// The window changed: size in points, pixels per point, and what is covered at its edges.
    pub fn resize(&mut self, w: f32, h: f32, dpr: f32, safe: [f32; 4]) {
        let size = [w.max(1.0), h.max(1.0), dpr];
        if self.size[..2] != size[..2] || self.safe != safe { self.touch.viewport_changed() }
        self.size = size;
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
        if matches!(e, Event::Down { .. } | Event::Move { .. } | Event::Up { .. } | Event::Cancel { .. })
            && !self.hidden && self.next.is_none() && self.ask.is_none()
            && let Some(screen) = self.stack.last_mut()
        {
            screen.pointer(&self.touch, &e)
        }
        match e {
            Event::Hide => { self.hidden = true; self.listen_motion(); self.preserve(); self.host.sound(vec![Cmd::Level(0.0, 0.0)]) }
            Event::Show => {
                self.hidden = false;
                self.debt = 0.0;
                self.unseen = 0.0;
                self.pace = [0.0; 3];
                self.gov.reset();
                self.volume()
            }
            Event::File { ref data, .. } if (self.screen() != "home" || self.next.is_some()) && inbox::is_preview(data) => {
                if let Some(p) = inbox::preview(data) {
                    self.incoming = Some(p)
                } else {
                    self.answers.push(e)
                }
            }
            Event::Text(_) | Event::File { .. } => self.answers.push(e),
            _ => {}
        }
    }
    /// The system needs memory now. Immutable skies can be regenerated
    /// from the seed. Never touch the user's save or a running timeline.
    pub fn memory_warning(&mut self) {
        self.host.cancel_import();
        self.gov.memory_warning();
        self.meter.warning();
        self.r.trim();
        self.r.set_quality(self.gov.quality());
    }

    /// React to thermal and power-saving signals without persisting them.
    pub fn thermal(&mut self, power: Power) {
        let old = self.gov.tier;
        self.gov.thermal(power);
        if self.gov.tier < old { self.r.trim() }
        self.r.set_quality(self.gov.quality());
    }

    pub fn volume(&mut self) { self.sound.push(Cmd::Level(self.profile.sound, self.profile.music)) }
    fn remember(&mut self) { self.host.save("profile", Some(&self.profile.store())); self.dirty = false }
    /// A relay can be laid over a paused room, drawing or universe. Save
    /// the owner of the document, never a playback position in its place.
    /// A journey preview already saved its previous owner on entry.
    fn preserve(&mut self) {
        self.meter.suspend(self.host.as_mut());
        let mut stack = std::mem::take(&mut self.stack);
        let mut cx = self.cx(0.0, false);
        for s in stack.iter_mut().rev() {
            s.hide(&mut cx);
            if !matches!(s.name(), "relay" | "guide") && !s.guest_attempt() { break }
        }
        self.stack = stack;
        self.remember();
    }
    /// Where a control is on the screen: `name`, or `name:3` for one of a row.
    pub fn spot(&self, name: &str) -> Option<[f32; 4]> { let (n, i) = name.split_once(':').map_or((name, None), |(n, i)| (n, i.parse().ok())); self.touch.find(i.map_or(touch::id(n), |i| touch::nth(touch::id(n), i))) }
    pub fn probe(&mut self, what: &str) -> bool { let mut done = false; self.each(|s, cx| done |= s.probe(cx, what)); done }
    pub fn peek(&self) -> String { self.stack.last().map_or("{}".into(), |s| s.peek()) }
    pub fn handoff_measure(&self) -> Option<String> { self.stack.last()?.handoff_measure() }
    pub fn optics_measure(&self) -> Option<String> { self.stack.last()?.optics_measure() }
    pub fn acoustic_measure(&self) -> Option<String> { self.stack.last()?.acoustic_measure() }
    pub fn freight_measure(&self) -> Option<String> { self.stack.last()?.freight_measure() }
    pub fn screen(&self) -> &'static str { self.stack.last().map_or("", |s| s.name()) }
    pub fn checkpoint(&self) -> &'static str { self.stack.iter().rev().find_map(|s| s.checkpoint()).unwrap_or("home") }
    /// Opens what someone has shared.
    pub fn link(&mut self, code: &str) -> bool {
        let Some(s) = inbox::letter(code, self.gov.tier) else { return false };
        self.open(s);
        true
    }
    pub fn handles_back(&self) -> bool {
        self.writing() || self.stack.last().is_some_and(|s| s.handles_back())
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
            "braid" => Box::<braid::Voyage>::default(),
            crate::ripple::SLOT => Box::new(ripple::Coast::open(self.host.as_ref())),
            crate::sonar::SLOT => Box::new(sonar::Bank::open(self.host.as_ref())),
            crate::undertow::SLOT => Box::new(undertow::Harbour::open(self.host.as_ref(), self.profile.seed)),
            crate::armillary::detour::VISIT => {
                let Some(c)=armillary::Chart::restore_post(self.host.as_ref()) else {return};
                Box::new(c)
            }
            crate::armillary::SLOT | "star-loop" | "star-light" | crate::armillary::detour::SLOT => Box::new(armillary::Chart::open(self.host.as_ref(), screen)),
            crate::narrows::SLOT => Box::new(narrows::Port::open(self.host.as_ref())),
            crate::returning::SLOT => Box::new(returning::Port::open(self.host.as_ref())),
            crate::caustic::SLOT => Box::new(caustic::Camera::open(self.host.as_ref())),
            crate::dark_star::SLOT => Box::new(dark_star::Watch::open(self.host.as_ref())),
            crate::meridian::SLOT => Box::new(meridian::Bridge::new(self.profile.seed, self.host.as_ref())),
            crate::sling::SLOT => Box::new(sling::Range::open(self.host.as_ref())),
            crate::reef::SLOT => Box::new(reef::Artist::new(self.host.as_ref())),
            crate::reef::INCOMING => {
                let Some(a) = reef::Artist::resume(self.host.as_ref()) else { return };
                Box::new(a)
            }
            crate::braid::exposure::SLOT => Box::new(braid::Voyage::resume()),
            "beacon" => {let Some(t)=beacon::Beacon::open(self.host.as_ref()) else {return}; Box::new(t)},
            "umbra" => Box::new(observatory::Desk::open(self.host.as_ref())),
            "axiom" => Box::new(axiom::Desk::open(self.host.as_ref())),
            crate::axiom::book::INCOMING => {
                let Some(reader) = axiom::Desk::resume(self.host.as_ref()) else { return };
                Box::new(reader)
            }
            "imprint" => Box::new(imprint::Desk::open(self.host.as_ref())),
            imprint::INCOMING => {
                let Some(guest) = imprint::Desk::resume(self.host.as_ref()) else { return };
                Box::new(guest)
            }
            "loom" => Box::new(loom::Desk::author(self.host.as_ref())),
            "weft" => {
                let Some(guest) = loom::Desk::resume(self.host.as_ref()) else { return };
                Box::new(guest)
            }
            "studio" | "received" => Box::new(studio::Studio::resume(self.host.as_ref(), screen == "received")),
            "chamber" => {
                let Some(p) = self.host.load("visit").and_then(|b| play::interrupted(&b)) else { return };
                p
            }
            _ => return,
        };
        self.open(entry);
    }
    pub fn resume(&mut self) { self.resume_at("chamber") }
    fn navigate(&mut self, go: Go) {
        self.host.cancel_import();
        self.next = Some(go);
    }
    /// Opens something on top of what is shown.
    pub fn open(&mut self, s: Box<dyn Screen>) { self.navigate(Go::Push(s)) }
    /// Closes everything that is open.
    pub fn home(&mut self) { self.navigate(Go::Home) }
    fn each(&mut self, mut f: impl FnMut(&mut Box<dyn Screen>, &mut Cx)) {
        let mut stack = std::mem::take(&mut self.stack);
        if let Some(s) = stack.last_mut() { let mut cx = self.cx(0.0, false); f(s, &mut cx) }
        self.stack = stack;
    }
    fn cx(&mut self, dt: f32, draw: bool) -> Cx<'_> {
        let [w, h, _] = self.size;
        let u = (w.min(h) / 390.0).clamp(0.82, 1.45);
        Cx { r: &mut self.r, touch: &mut self.touch, sound: &mut self.sound, host: self.host.as_mut(), profile: &mut self.profile, dt, time: self.time, w, h, safe: self.safe, u, veil: self.veil, gov: &mut self.gov, meter: &mut self.meter, field: false, draw, out: self.out.as_ref(), next_task: &mut self.task, dirty: &mut self.dirty, shown: false, ask: None, film: None }
    }
    /// Reacts to touches right away, without drawing: some things a browser allows only while it
    /// is handling a touch.
    pub fn react(&mut self) { self.run(0.0, false) }
    /// Goes on for a while without drawing, for tests and pictures.
    pub fn live(&mut self, dt: f32) { self.run(dt, false) }
    /// One picture. `dt` is the time since the last one, in seconds.
    pub fn frame(&mut self, dt: f32) {
        if self.hidden || !dt.is_finite() || dt < 0.0 { return }
        // While the device still works at the last pictures, time goes on without a new one.
        // But the world goes on, and fingers are heard.
        let reading = self.reading();
        self.debt += dt;
        self.unseen += dt;
        if self.r.behind() && self.debt < 3.0 { if self.unseen > 0.03 { let dt = std::mem::take(&mut self.unseen); self.step(dt.min(0.1)) } return }
        let dt = std::mem::take(&mut self.debt);
        let tier = self.gov.tier;
        if self.gov.frame(dt) {
            if self.gov.tier < tier { self.r.trim() }
            self.r.set_quality(self.gov.quality());
        }
        // Where a picture takes half a second, nobody shall live in slow motion: what was not seen
        // happens all the same, as long as the processor has time for it. One hiccup is forgiven.
        let past = std::mem::take(&mut self.unseen);
        self.pace = [self.pace[1], self.pace[2], past];
        let mut owed = self.pace.into_iter().fold(0.7, f32::min) - 0.1;
        while owed > 0.02 && self.cost < 0.04 { self.step(owed.min(0.1)); owed -= 0.1 }
        self.cost *= 0.98;
        let before = self.meter.active().then(|| self.r.presented());
        self.run(past.clamp(0.0, 0.1), true);
        if let Some(n) = before {
            let screen = self.screen();
            self.meter.finish(self.host.as_mut(), &self.r, &self.gov, screen, n)
        }
        self.kept += dt;
        if !reading { self.profile.played += dt as f64; }
        if self.kept > if self.dirty { 1.0 } else { 45.0 } { self.kept = 0.0; self.remember() }
    }
    /// Lives on for a moment that nobody sees, and notes what that costs.
    fn step(&mut self, dt: f32) {
        let t = self.host.clock();
        self.run(dt, false);
        self.cost += ((self.host.clock() - t) as f32 - self.cost) * 0.3;
    }
    fn reading(&self) -> bool {
        cfg!(not(target_arch = "wasm32")) && self.stack.last().is_some_and(|s| s.reference())
    }
    /// Time at the interface, including reading. The same capped steps as
    /// the activity clock, so a single slow frame cannot settle a control.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn interface_time(&self) -> f64 { self.interface_seconds }
    /// Seconds the game has lived.
    pub fn time(&self) -> f64 { self.time }
    /// True until the destination frame is completely uncovered.
    pub fn transitioning(&self) -> bool { self.veil > 0. || self.next.is_some() }
    /// Draws the present moment once more, into a picture of its own.
    pub fn picture(&mut self) -> Option<wgpu::Texture> {
        let t = self.r.hardware()?.gpu.canvas();
        let old = self.out.replace(t.create_view(&Default::default()));
        self.run(0.0, true);
        self.out = old;
        Some(t)
    }
    fn listen_motion(&mut self) {
        let now = self.touch.now;
        match self.touch.motion.decide(now, self.hidden) {
            motion::Action::Start(prompt) => {
                if !self.host.want_motion(prompt) {
                    self.touch.motion.permission(now, true);
                }
            }
            motion::Action::Stop => self.host.end_motion(),
            motion::Action::None => {}
        }
    }
    fn run(&mut self, dt: f32, draw: bool) {
        if !self.started { self.started = true; self.volume() }
        // Keep pointer and page-turn timing live in the book without
        // spending an owner's echo, activity clock or journey play time.
        let was_reading = self.reading();
        #[cfg(not(target_arch = "wasm32"))]
        { self.interface_seconds += dt as f64; }
        if !was_reading { self.time += dt as f64; }
        self.touch.now = self.host.clock();
        self.touch.motion.expire(self.touch.now);
        self.touch.begin(dt);
        if self.next.is_none() && self.ask.is_none() && let Some(preview) = self.incoming.take() {
            self.navigate(if matches!(self.screen(), "journey" | "relay") { Go::Swap(preview) } else { Go::Push(preview) });
        }
        // Between screens the picture goes dark for a moment.
        let to = if self.next.is_some() { 1.0 } else { 0.0 };
        self.veil += (to - self.veil).clamp(-dt / 0.55, dt / 0.28);
        let [w, h, dpr] = self.size;
        self.r.ui().begin(w, h, dpr);
        self.r.window([0.0, 0.0, 1.0, 1.0]);
        if self.next.is_some() && self.veil >= 1.0 {
            if self.screen() == "chamber" { self.sound.push(Cmd::CancelPending); }
            self.touch.list.iter_mut().for_each(|p| { p.owner = touch::id("nobody") });
            match self.next.take() {
                Some(Go::Push(s)) => {
                    // Preserve the active world at the last step before a
                    // system file preview or an instrument that suspends it.
                    if matches!(s.name(), "journey" | "bezel" | "sonar" | "undertow") && self.screen() != "home" {
                        self.preserve();
                    }
                    // A reef letter owns a complete wave history. Reading
                    // successive links must not accumulate histories under
                    // the current card or displace an author's open canvas.
                    if s.checkpoint() == Some(crate::reef::INCOMING) {
                        if self.stack.last().and_then(|top| top.checkpoint()) == Some(crate::reef::INCOMING) {
                            self.stack.pop();
                        } else if self.screen() != "home" {
                            self.preserve();
                        }
                    }
                    self.stack.push(s)
                }
                Some(Go::Swap(s)) => {
                    if s.name() == "journey" && self.screen() == "relay" {
                        self.preserve();
                    }
                    self.stack.pop(); self.stack.push(s)
                }
                Some(Go::HandOff) => {
                    if let Some(s) = self.stack.last_mut().and_then(|p| p.hand_off(self.host.as_mut())) {
                        self.stack.pop();
                        if self.stack.last().is_some_and(|previous| previous.guest_attempt()) { self.stack.pop(); }
                        self.stack.push(s)
                    }
                }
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
        cx.field = !busy && cx.ask.is_none() && !s.writing() && cx.host.caps().wiki
            && !matches!(s.name(), "guide" | "home");
        let reading = if cx.field { field::Request::listen(cx.touch) } else { field::Request::None };
        let go = s.frame(&mut cx);
        if !cx.shown { cx.show(&[], Look::default(), false) }
        let consult = if reading.accepted(cx.touch) && matches!(go, Go::Stay)
            && !cx.touch.back && !cx.touch.struck(touch::Key::Escape) && !s.writing() {
            s.chapter()
        } else { String::new() };
        let closing = !busy && s.reference() && matches!(go, Go::Pop(_));
        (self.ask, self.film) = (cx.ask.take(), cx.film.take());
        self.stack = stack;
        if let Some(a) = &mut self.ask {
            if std::mem::take(&mut a.wants_paste) && let Some(t) = self.host.paste() { a.write(&t) }
            if let Some(t) = a.answer() { self.ask = None; self.answers.push(Event::Text(t)) }
        }
        self.touch.end();
        // A reference is a pause. Do not run the owner's simulation through
        // a fade, re-enter its controller, or replay a touch on the next page.
        if closing {
            if self.stack.len() > 1 { self.stack.pop(); }
            self.touch.viewport_changed();
        } else if !consult.is_empty() {
            if let Go::Push(s) = handbook(self.host.as_mut(), &consult) {
                self.stack.push(s);
                self.touch.viewport_changed();
            }
        } else if !busy && !matches!(go, Go::Stay) {
            self.navigate(go)
        }
        self.listen_motion();
        let cmds = std::mem::take(&mut self.sound);
        if !cmds.is_empty() { self.host.sound(cmds) }
        let reading = self.reading();
        if was_reading != reading { self.host.reading(reading) }
    }
}

/// A host that keeps everything in memory, for tests and pictures.
#[derive(Default)]
pub struct Quiet { pub cabin: journey::Cabin, pub caps: Caps, pub kept: std::collections::HashMap<String, Vec<u8>>, pub work: work::Inline, pub heard: usize, pub copied: Vec<String> }
impl Host for Quiet {
    fn caps(&self) -> &Caps { &self.caps }
    fn cabin(&self) -> &journey::Cabin { &self.cabin }
    fn cabin_mut(&mut self) -> &mut journey::Cabin { &mut self.cabin }
    fn read_disk(&self, key: &str) -> Option<Vec<u8>> { self.kept.get(key).cloned() }
    fn write_disk(&mut self, key: &str, data: Option<&[u8]>) { match data { Some(d) => { self.kept.insert(key.into(), d.to_vec()); } None => { self.kept.remove(key); } } }
    fn sound(&mut self, cmds: Vec<Cmd>) { self.heard += cmds.len() }
    fn copy(&mut self, text: &str) -> bool { self.copied.push(text.into()); true }
    fn submit(&mut self, id: u64, t: Task) { self.work.submit(id, t) }
    fn poll(&mut self) -> Option<(u64, Done)> { self.work.poll() }
}
