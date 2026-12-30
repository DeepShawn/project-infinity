//! Fingers, mice and keys. A pointer belongs to whatever it came down on until it leaves, so a
//! thumb that slides off a dial still turns the dial.

use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key { W, A, S, D, Q, E, R, F, G, H, C, X, Z, T, Digit(u8), Space, Enter, Escape, Shift, Tab, Left, Right, Up, Down, Minus, Equal, Backspace, Help }
impl Key {
    /// From the names that browsers and winit give to physical keys.
    pub fn named(code: &str) -> Option<Key> {
        Some(match code {
            "F1" => Key::Help, "KeyW" => Key::W, "KeyA" => Key::A, "KeyS" => Key::S, "KeyD" => Key::D, "KeyQ" => Key::Q, "KeyE" => Key::E, "KeyR" => Key::R, "KeyF" => Key::F, "KeyG" => Key::G, "KeyH" => Key::H,
            "KeyC" => Key::C, "KeyX" => Key::X, "KeyZ" => Key::Z, "KeyT" => Key::T, "Space" => Key::Space, "Enter" | "NumpadEnter" => Key::Enter, "Escape" => Key::Escape, "ShiftLeft" | "ShiftRight" => Key::Shift, "Tab" => Key::Tab,
            "ArrowLeft" => Key::Left, "ArrowRight" => Key::Right, "ArrowUp" => Key::Up, "ArrowDown" => Key::Down, "Minus" | "NumpadSubtract" => Key::Minus, "Equal" | "NumpadAdd" => Key::Equal, "Backspace" => Key::Backspace,
            _ => return code.strip_prefix("Digit").or(code.strip_prefix("Numpad")).and_then(|d| d.parse().ok()).filter(|d| *d < 10).map(Key::Digit),
        })
    }
    /// The sign by which this key stands among typed letters, so that both stay in order.
    pub const fn sign(self) -> Option<char> { Some(match self { Key::Backspace => '\u{8}', Key::Enter => '\n', Key::Tab => '\t', Key::Left => '\u{11}', Key::Right => '\u{12}', Key::Up => '\u{13}', Key::Down => '\u{14}', _ => return None }) }
}

/// What the platform reports. Positions are in points, from the top left.
#[derive(Clone, Debug)]
pub enum Event {
    Down { id: i64, x: f32, y: f32, mouse: bool, button: u8 }, Move { id: i64, x: f32, y: f32 }, Up { id: i64, x: f32, y: f32 }, Cancel { id: i64 },
    Wheel { x: f32, y: f32, by: [f32; 2], pinch: bool },
    Key { key: Key, down: bool },
    /// Gravity as the device feels it: right, up, out of the screen, in units of g.
    Tilt([f32; 3]),
    /// How fast the device turns about its right, up and outward axes, radians per second.
    Spin([f32; 3]),
    MotionPermission(bool),
    /// A character from a keyboard, for those who write programs.
    Char(char),
    /// The answer to a question put with [`super::Host::ask`].
    Text(Option<String>),
    File { name: String, data: Vec<u8> },
    /// The system's way of saying "back".
    Back,
    Hide, Show,
}

pub const WORLD: u64 = 0;
/// A name for something that can be touched.
pub const fn id(s: &str) -> u64 { let b = s.as_bytes(); let mut h = 0xcbf2_9ce4_8422_2325u64; let mut i = 0; while i < b.len() { h = (h ^ b[i] as u64).wrapping_mul(0x100_0000_01b3); i += 1 } h }
pub const fn nth(h: u64, i: usize) -> u64 { (h ^ (i as u64 + 1)).wrapping_mul(0x100_0000_01b3) }

#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub id: i64, pub owner: u64, pub start: [f32; 2], pub pos: [f32; 2], pub old: [f32; 2], pub age: f32, /** When it came down, on the host's clock. */ born: f64,
    pub mouse: bool, pub button: u8,
    /// Came down since the last frame; has left; was taken away by the system.
    pub fresh: bool, pub up: bool, pub lost: bool,
    /// Has been farther from its start than a tap may be.
    pub moved: bool,
    /// Another finger was down at the same time, even between frames.
    pub(super) joined: bool,
}
impl Pointer {
    pub fn by(&self) -> [f32; 2] { if self.fresh { [self.pos[0] - self.start[0], self.pos[1] - self.start[1]] } else { [self.pos[0] - self.old[0], self.pos[1] - self.old[1]] } }
    pub fn tapped(&self) -> bool { self.up && !self.lost && !self.moved && self.age < 0.45 }
}
#[derive(Clone, Copy, Debug)]
struct Area { id: u64, x: f32, y: f32, w: f32, h: f32 }
/// What two fingers (or one, or a wheel) did to the world since the last frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gesture { pub n: usize, pub pan: [f32; 2], /** Logarithm of how far the fingers spread. */ pub zoom: f32, /** Radians, clockwise. */ pub twist: f32, pub at: [f32; 2] }

#[derive(Default)]
pub struct Touch {
    pub list: Vec<Pointer>, areas: Vec<Area>, last: Vec<Area>,
    awaiting_layout: bool,
    pub wheel: [f32; 2], pub pinch: f32, pub mouse: Option<[f32; 2]>,
    pub keys: HashSet<Key>, pub struck: Vec<Key>, pub typed: Vec<char>, pub back: bool,
    pub motion: super::motion::Motion,
    /// Slowly moving values of widgets.
    ease: HashMap<u64, (f32, f32)>,
    /// Seconds since anything was touched.
    pub idle: f32,
    /// The host's clock at the last event or frame; 0 where there is none, and frames are counted instead.
    pub now: f64,
}
impl Touch {
    /// The last frame is in a different coordinate system. Retire its
    /// hit areas and touches together. A tap before the new layout is
    /// committed must not become a click or a free gesture in the world.
    pub fn viewport_changed(&mut self) {
        self.motion.clear();
        self.last.clear();
        self.areas.clear();
        self.list.clear();
        self.mouse = None;
        self.wheel = [0.; 2];
        self.pinch = 0.;
        self.awaiting_layout = true;
    }
    pub fn event(&mut self, e: &Event) {
        match *e {
            Event::Down { .. } if self.awaiting_layout => {}
            Event::Down { id, x, y, mouse, button } => {
                self.list.retain(|p| p.id != id);
                let mut joined = false;
                for p in self.list.iter_mut().filter(|p| !p.up) { p.joined = true; joined = true }
                let owner = self.last.iter().rev().find(|a| x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h).map_or(WORLD, |a| a.id);
                self.list.push(Pointer { id, owner, start: [x, y], pos: [x, y], old: [x, y], age: 0.0, born: self.now, mouse, button, joined, fresh: true, up: false, lost: false, moved: false });
                if mouse { self.mouse = Some([x, y]) }
                self.idle = 0.0;
            }
            Event::Move { id, x, y } => {
                if let Some(p) = self.list.iter_mut().find(|p| p.id == id && !p.up) { p.pos = [x, y]; if (x - p.start[0]).hypot(y - p.start[1]) > if p.mouse { 5.0 } else { 11.0 } { p.moved = true } self.idle = 0.0 }
                else if id < 0 { self.mouse = Some([x, y]) }
                if self.list.iter().any(|p| p.id == id && p.mouse) { self.mouse = Some([x, y]) }
            }
            Event::Up { id, x, y } => { let now = self.now; if let Some(p) = self.list.iter_mut().find(|p| p.id == id) { p.pos = [x, y]; p.up = true; if now > 0.0 { p.age = (now - p.born) as f32 } } }
            Event::Cancel { id } => if let Some(p) = self.list.iter_mut().find(|p| p.id == id) { p.up = true; p.lost = true },
            Event::Wheel { by, pinch, .. } => { if pinch { self.pinch -= by[1] * 0.01 } else { self.wheel[0] += by[0]; self.wheel[1] += by[1] } self.idle = 0.0 }
            Event::Key { key, down } => { self.idle = 0.0; if down { self.typed.extend(key.sign()); if self.keys.insert(key) { self.struck.push(key) } } else { self.keys.remove(&key); } }
            Event::Char(c) => { self.idle = 0.0; self.typed.push(c) }
            Event::Tilt(g) => self.motion.sample(self.now, super::motion::TILT, g),
            Event::Spin(w) => self.motion.sample(self.now, super::motion::SPIN, w),
            Event::MotionPermission(ok) => self.motion.permission(self.now, ok),
            Event::Back => self.back = true,
            Event::Hide => { for p in &mut self.list { p.up = true; p.lost = true } self.keys.clear() }
            Event::Text(_) | Event::File { .. } | Event::Show => {}
        }
    }
    /// Fingers grow older by the clock and not by frames: where a picture takes half a second, a
    /// tap is still a tap.
    pub fn begin(&mut self, dt: f32) { self.idle += dt; for p in self.list.iter_mut().filter(|p| !p.up) { if self.now > 0.0 { p.age = (self.now - p.born) as f32 } else { p.age += dt } } }
    /// Whether a finger has gone a way that no frame has seen yet.
    pub fn unseen(&self, id: i64) -> bool { self.list.iter().any(|p| p.id == id && !p.up && if p.fresh { p.moved } else { p.pos != p.old }) }
    /// Forgets what has been dealt with.
    pub fn end(&mut self) {
        self.list.retain(|p| !p.up);
        for p in &mut self.list { p.old = p.pos; p.fresh = false }
        std::mem::swap(&mut self.last, &mut self.areas);
        self.awaiting_layout = false;
        self.areas.clear();
        self.wheel = [0.0; 2];
        self.pinch = 0.0;
        self.struck.clear();
        self.typed.clear();
        self.back = false;
        if self.ease.len() > 400 { self.ease.clear() }
    }
    /// Claims a rectangle. What is claimed later lies on top.
    pub fn area(&mut self, id: u64, x: f32, y: f32, w: f32, h: f32) { self.areas.push(Area { id, x, y, w, h }) }
    /// Top hit in the picture being prepared, not the one touched initially.
    pub(super) fn current(&self, [x,y]: [f32;2]) -> Option<u64> {
        self.areas.iter().rev().find(|a| x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h).map(|a| a.id)
    }
    /// Where something lay in the last picture. Tests use it to find things by name.
    pub fn find(&self, id: u64) -> Option<[f32; 4]> { self.last.iter().rev().find(|a| a.id == id).map(|a| [a.x, a.y, a.w, a.h]) }
    pub fn on(&self, id: u64) -> Option<&Pointer> { self.list.iter().find(|p| p.owner == id) }
    pub fn held(&self, id: u64) -> bool { self.list.iter().any(|p| p.owner == id && !p.up) }
    pub fn hover(&self, x: f32, y: f32, w: f32, h: f32) -> bool { self.mouse.is_some_and(|m| m[0] >= x && m[0] < x + w && m[1] >= y && m[1] < y + h) }
    /// Whether something was pressed and let go on the same thing.
    pub fn clicked(&self, id: u64) -> bool { self.list.iter().any(|p| p.owner == id && p.up && !p.lost && self.last.iter().rev().find(|a| a.id == id).is_none_or(|a| p.pos[0] > a.x - 14.0 && p.pos[0] < a.x + a.w + 14.0 && p.pos[1] > a.y - 14.0 && p.pos[1] < a.y + a.h + 14.0)) }
    pub fn struck(&self, k: Key) -> bool { self.struck.contains(&k) }
    pub fn key(&self, k: Key) -> bool { self.keys.contains(&k) }
    /// Moves a remembered value towards `to`; `rate` is per second.
    pub fn ease(&mut self, id: u64, to: f32, rate: f32, dt: f32) -> f32 { let e = self.ease.entry(id).or_insert((to, 0.0)); e.0 += (to - e.0) * (1.0 - (-rate * dt).exp()); if (e.0 - to).abs() < 1e-4 { e.0 = to } e.0 }
    /// The same, starting from a given value.
    pub fn ease_from(&mut self, id: u64, from: f32, to: f32, rate: f32, dt: f32) -> f32 { self.ease.entry(id).or_insert((from, 0.0)); self.ease(id, to, rate, dt) }
    pub fn forget(&mut self, id: u64) { self.ease.remove(&id); }
    pub fn free(&self) -> impl Iterator<Item = &Pointer> { self.list.iter().filter(|p| p.owner == WORLD) }
    /// Everything that free fingers and the wheel say about the camera.
    pub fn gesture(&self) -> Gesture {
        let f: Vec<&Pointer> = self.free().collect();
        let mut g = Gesture { n: f.len(), zoom: self.pinch - self.wheel[1] * 0.0022, ..Gesture::default() };
        if let Some(m) = self.mouse { g.at = m }
        if f.is_empty() { return g }
        let k = f.len().min(2) as f32;
        for p in f.iter().take(2) { let d = p.by(); g.pan[0] += d[0] / k; g.pan[1] += d[1] / k }
        g.at = f[0].pos;
        if f.len() >= 2 {
            let v = |a: [f32; 2], b: [f32; 2]| [b[0] - a[0], b[1] - a[1]];
            let was = |p: &Pointer| if p.fresh { p.start } else { p.old };
            let (n, o) = (v(f[0].pos, f[1].pos), v(was(f[0]), was(f[1])));
            let (ln, lo) = (n[0].hypot(n[1]).max(8.0), o[0].hypot(o[1]).max(8.0));
            g.zoom += (ln / lo).ln();
            g.twist = (o[0] * n[1] - o[1] * n[0]).atan2(o[0] * n[0] + o[1] * n[1]);
            g.at = [0.5 * (f[0].pos[0] + f[1].pos[0]), 0.5 * (f[0].pos[1] + f[1].pos[1])];
        }
        g
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn down(t: &mut Touch, id: i64, x: f32, y: f32) { t.event(&Event::Down { id, x, y, mouse: false, button: 0 }) }
    #[test] fn a_finger_keeps_its_owner_and_taps_are_short() {
        let mut t = Touch::default();
        t.area(7, 0.0, 0.0, 50.0, 50.0);
        t.area(8, 40.0, 0.0, 50.0, 50.0);
        t.end();
        down(&mut t, 1, 45.0, 10.0);
        down(&mut t, 2, 10.0, 10.0);
        down(&mut t, 3, 200.0, 10.0);
        assert_eq!(t.list.iter().map(|p| p.owner).collect::<Vec<_>>(), [8, 7, WORLD]);
        t.event(&Event::Move { id: 1, x: 300.0, y: 10.0 });
        t.event(&Event::Up { id: 1, x: 300.0, y: 10.0 });
        t.event(&Event::Up { id: 2, x: 12.0, y: 10.0 });
        assert!(!t.clicked(8) && t.clicked(7));
        assert!(t.on(7).unwrap().tapped() && !t.on(8).unwrap().tapped());
        t.end();
        assert_eq!(t.list.len(), 1);
    }
    #[test] fn slow_pictures_do_not_turn_a_tap_into_a_press() {
        let mut t = Touch { now: 10.0, ..Touch::default() };
        let end = |t: &mut Touch| { t.area(7, 0.0, 0.0, 50.0, 50.0); t.end() };
        end(&mut t);
        down(&mut t, 1, 10.0, 10.0);
        // One picture that takes a second, and the finger was gone after a tenth of it.
        t.now = 10.02;
        t.begin(0.6);
        end(&mut t);
        t.now = 10.1;
        t.event(&Event::Up { id: 1, x: 10.0, y: 10.0 });
        t.now = 11.0;
        t.begin(0.6);
        assert!(t.clicked(7) && t.list[0].tapped());
        end(&mut t);
        // Whoever really holds on is not tapping.
        down(&mut t, 2, 10.0, 10.0);
        t.now = 11.9;
        t.event(&Event::Up { id: 2, x: 10.0, y: 10.0 });
        assert!(t.clicked(7) && t.list.iter().all(|p| !p.tapped()));
        end(&mut t);
        // A swipe that is over before anybody has looked.
        down(&mut t, 3, 10.0, 10.0);
        t.event(&Event::Move { id: 3, x: 40.0, y: 10.0 });
        assert!(t.unseen(3));
        end(&mut t);
        assert!(!t.unseen(3));
        t.event(&Event::Move { id: 3, x: 44.0, y: 10.0 });
        assert!(t.unseen(3));
    }
    #[test] fn rotation_retires_the_previous_hit_map_until_a_new_layout_is_ready() {
        let mut t = Touch::default();
        let wipe = id("wipe");
        t.area(wipe, 360., 246., 65., 42.);
        t.end();
        down(&mut t, 1, 381., 265.);
        assert!(t.held(wipe));
        t.viewport_changed();
        assert!(t.find(wipe).is_none());
        assert!(!t.held(wipe));
        t.event(&Event::Up { id: 1, x: 381., y: 265. });
        down(&mut t, 2, 23., 31.);
        assert!(!t.clicked(wipe));
        assert!(t.free().next().is_none());
        t.area(wipe, 165., 341., 65., 42.);
        t.end();
        down(&mut t, 3, 178., 352.);
        t.event(&Event::Up { id: 3, x: 178., y: 352. });
        assert!(t.clicked(wipe));
        assert_eq!(t.find(wipe), Some([165., 341., 65., 42.]));
    }
    #[test] fn two_fingers_spread_and_twist() {
        let mut t = Touch::default();
        down(&mut t, 1, 0.0, 0.0);
        down(&mut t, 2, 100.0, 0.0);
        t.end();
        t.event(&Event::Move { id: 2, x: 0.0, y: 200.0 });
        let g = t.gesture();
        assert!((g.zoom - 2f32.ln()).abs() < 1e-5 && (g.twist - std::f32::consts::FRAC_PI_2).abs() < 1e-5 && g.n == 2);
        t.end();
        assert_eq!(t.gesture().zoom, 0.0);
    }
    #[test] fn keys_have_names() { assert_eq!(Key::named("KeyQ"), Some(Key::Q)); assert_eq!(Key::named("Digit3"), Some(Key::Digit(3))); assert_eq!(Key::named("F5"), None) }
}
