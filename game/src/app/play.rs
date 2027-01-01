//! Being in a chamber: walking, looking, folding, turning, and stepping out of time.

use super::{Cx, Go, Reply, Screen, pen::*, touch::*, work::{Done, Task}};
use crate::{bot::Deed, chamber::*, level::*, levels, session::Session, view};
use crate::{draft::Plan, session::reel::{self, Reel, Source}};
use super::relay::Relay;
use inf_audio::{Cmd as Snd, Hit, Kind};
use inf_core::{M4, V4, clock::FixedClock, m};
use inf_renderer::{Align, Layer, Look, chamber::Figure};
use std::collections::VecDeque;

/// Where a chamber comes from, which decides what happens after it.
#[derive(Clone, Debug, PartialEq)]
pub enum Origin { Stage(usize), /** Guards a law of the universe. */ Law { law: usize, stage: usize }, Maze { seed: u64, run: u32 }, /** Found in the world, or sent by someone. */ Other(String), /** Being built. */ Draft, /** Returning a city imprint. */ Courier, Foldway(crate::foldway::Route), Weft { card: levels::loom::Card, guest: bool } }
impl Origin { /** The built-in chamber this is, if it is one. */ pub fn stage(&self) -> Option<usize> { match self { Origin::Stage(i) | Origin::Law { stage: i, .. } => Some(*i), _ => None } } }
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sheet { None, Menu, Laws, Meter, Chimes }
mod meter;
mod freight;
mod practice;
use practice::Practice;
pub(super) use practice::mark_tap;
pub(crate) mod sound;
mod chimes;
/// A future self that shows the way.
struct Guide { s: Session, deeds: VecDeque<Deed>, acc: f32, start: Level, all: Vec<Deed> }

pub struct Play {
    pub s: Session, scene: view::Scene, clock: FixedClock, pub origin: Origin,
    source: Option<Source>, visitor: bool, station: bool, practice: Practice,
    stride: crate::foldway::Stride,
    stick: Option<(i64, [f32; 2])>, look: [f64; 2], turn: f64, acts: VecDeque<(Act, [i16; 2])>, cmds: Vec<Cmd>,
    sheet: Sheet, meter: meter::Meter, chimes: chimes::Console, fork: bool, back_for: f32, drag: bool,
    tilt: [f32; 2], sensor: bool, basis: u32, zero: Option<[f32; 2]>, twist: bool,
    age: f32, over: Option<f32>, said: Option<(usize, f32)>, hint_at: f32, guide: Option<Guide>, asked: Option<u64>,
    flash: f32, shake: f32, laws: Laws, moved: bool, first: bool, still: f32,
}
const LOOK: f64 = 0.0052;
fn small(v: f32) -> i8 { (v.clamp(-1.0, 1.0) * 127.0).round() as i8 }

/// Root and scale of the music in each kind of place.
pub fn tune(md: Mood) -> (f32, u8, f32) { match md { Mood::Day => (65.4, 0, 0.55), Mood::Night => (49.0, 1, 0.30), Mood::Dusk => (55.0, 5, 0.42), Mood::Dawn => (73.4, 0, 0.50), Mood::Void => (41.2, 4, 0.35), Mood::Deep => (46.2, 2, 0.28), Mood::Mist => (61.7, 2, 0.45), Mood::Ember => (43.7, 3, 0.30) } }
/// The field of view: tangents of half the angles.
pub fn lens(w: f32, h: f32) -> [f64; 2] { let a = (w / h) as f64; let ty = (0.50 / a).clamp(0.62, 1.02); [ty * a, ty] }
/// Where a point of the current space lies on the screen, and how far away it is.
fn on_screen(e: &(u16, V4, M4, f64), tan: [f64; 2], w: f32, h: f32, p: V4) -> Option<([f32; 2], f64)> {
    let l = e.2.tmul_v(p - e.1);
    if l.z > -0.05 || l.w.abs() > 1.0 { return None }
    let (x, y) = (l.x / -l.z / tan[0], l.y / -l.z / tan[1]);
    (x.abs() < 1.0 && y.abs() < 1.0).then_some(([(x as f32 * 0.5 + 0.5) * w, (0.5 - y as f32 * 0.5) * h], -l.z))
}

/// A burst of input can turn the dial by a whole quadrant between two
/// pictures. Consume it in ordinary physics steps, never discard that turn.
fn take_turn(want: &mut f64) -> i16 {
    let quarter = std::f64::consts::FRAC_PI_2;
    *want = want.clamp(-2.0 * quarter, 2.0 * quarter);
    let units = (want.clamp(-0.12, 0.12) / ANGLE).round();
    *want -= units * ANGLE;
    units as i16
}

impl Play {
    pub fn new(level: Level, origin: Origin) -> Play { Play::of(Session::new(level), origin) }
    pub fn of(s: Session, origin: Origin) -> Play {
        let laws = s.now().laws;
        let source = match &origin {
            Origin::Stage(i) => Source::stage(*i, None),
            Origin::Law { law, stage } => Source::stage(*stage, u8::try_from(*law).ok()),
            Origin::Maze { seed, run } => Some(Source::Maze { seed: *seed, run: *run }),
            _ => None,
        };
        Play { s, source, practice: Practice::Idle, visitor: false, station: false, scene: Default::default(), clock: FixedClock::new(60.0), origin, stride: Default::default(), stick: None, look: [0.0; 2], turn: 0.0, acts: VecDeque::new(), cmds: vec![], sheet: Sheet::None, meter: meter::Meter::default(), chimes: chimes::Console::default(), fork: false, back_for: 0.0, drag: false, tilt: [0.0; 2], sensor: false, basis: 0, zero: None, twist: false, age: 0.0, over: None, said: None, hint_at: 0.0, guide: None, asked: None, flash: 0.0, shake: 0.0, laws, moved: false, first: true, still: 0.0 }
    }
    pub(super) fn station(i: usize) -> Play {
        let mut p = Self::stage(i);
        p.station = true;
        p
    }
    pub fn stage(i: usize) -> Play { Play::new(levels::build(&levels::STAGES[i]), Origin::Stage(i)) }
    pub fn maze(seed: u64, run: u32) -> Play {
        Play::new(reel::maze(seed, run), Origin::Maze { seed, run })
    }
    pub(super) fn drawing(mut self, plan: Plan) -> Self {
        self.source = Some(Source::Drawing(Box::new(plan)));
        self
    }
    fn restart(&mut self) {
        let mut fresh = Self::new(self.s.level().clone(), self.origin.clone());
        fresh.source = self.source.take();
        fresh.visitor = self.visitor;
        if self.practising() { fresh.try_step(None) }
        *self = fresh;
    }
    fn relay(&self) -> Go {
        let Some(reel) = self.source.as_ref().and_then(|src| Reel::capture(&self.s, src.clone())) else { return Go::Stay };
        Relay::local(reel).map_or(Go::Stay, |r| Go::Push(Box::new(r)))
    }
    fn resumed(s: Session, origin: Origin) -> Self {
        let mut p = Self::of(s, origin);
        p.age = 10.0;
        p.moved = true;
        p
    }
    pub(super) fn takeover(s: Session, source: Source, resume: bool) -> Self {
        // A file preview never grants progress. Only a fully reconstructed
        // interrupted game in a separate journey can restore its own origin.
        let own = resume.then(|| match source {
            Source::Stage { law, .. } => source.number().map(|stage| match law {
                Some(l) => Origin::Law { stage, law: l as usize },
                None => Origin::Stage(stage),
            }),
            Source::Maze { seed, run } => Some(Origin::Maze { seed, run }),
            Source::Drawing(_) => None,
        }).flatten();
        let guest = own.is_none();
        let mut p = Self::resumed(s, own.unwrap_or_else(|| Origin::Other("你写下了另一种结局".into())));
        p.sheet = Sheet::Menu;
        p.source = Some(source);
        p.visitor = guest;
        p
    }
    fn allowed(&self, p: u32) -> bool { self.s.level().powers & p != 0 }

    /// The direction through a point of the screen, as an input.
    fn through(tan: [f64; 2], w: f32, h: f32, p: [f32; 2]) -> [i16; 2] {
        let x = (p[0] / w * 2.0 - 1.0) as f64 * tan[0];
        let y = (1.0 - p[1] / h * 2.0) as f64 * tan[1];
        [(x * TAP).clamp(-32000.0, 32000.0) as i16, (y * TAP).clamp(-32000.0, 32000.0) as i16]
    }
    /// Fingers are blunt: looks around the touched point for something that can be touched.
    fn aim(&self, tan: [f64; 2], w: f32, h: f32, p: [f32; 2], blunt: f32) -> [i16; 2] {
        let exact = Self::through(tan, w, h, p);
        let Some(a) = self.s.now().me() else { return exact };
        let v = a.view();
        let hits = |t: [i16; 2]| self.s.now().target(a, (v.c[0] * (t[0] as f64 / TAP) + v.c[1] * (t[1] as f64 / TAP) - v.c[2]).norm()).is_some();
        if hits(exact) || a.held.is_some() { return exact }
        for r in [0.5, 1.0] {
            for k in 0..8 { let q = (k as f32 * 0.785).sin_cos(); let t = Self::through(tan, w, h, [p[0] + q.1 * r * blunt, p[1] + q.0 * r * blunt]); if hits(t) { return t } }
        }
        exact
    }
    // Both ordinary walks and picture mazes hear the same chamber events.
    pub(crate) fn listen_to(s:&Session, cx: &mut Cx, budget:&mut usize, shake:&mut f32, flash:&mut f32) {
        use inf_physics::rigid::acoustics::{Point,listen};
        let c = s.now();
        let Some(a) = s.me() else { return };
        let (e, right, sp) = (a.eye(), a.frame.c[0], a.space);
        let mut buzz = 0;
        for ev in &c.events {
            let f = ev.force as f32;
            let own = ev.space==sp && (ev.pos-e).len() < 2.2*a.size;
            let (kind, g, p) = match ev.kind {
                What2::Step => (Kind::Step, 0.30, 1.0 / (f.max(0.05)).sqrt()),
                What2::Land => { *shake = (f * 0.012).min(0.25); (Kind::Land, (f * 0.12).clamp(0.2, 1.0), 1.0) }
                What2::Grab => { buzz = buzz.max(12); (Kind::Grab, 0.8, 1.0) }
                What2::Drop => (Kind::Drop, 0.8, 1.0),
                What2::Throw => (Kind::Throw, 0.8, 1.0),
                What2::Hit => (Kind::Stone, (0.25 + f).min(1.0), 1.0),
                What2::Press => { buzz = buzz.max(20); (Kind::Plate, 0.8, 1.0) }
                What2::Release => (Kind::Release, 0.7, 1.0),
                What2::Door => (Kind::Door, 0.9, if f > 0.5 { 1.0 } else { 0.85 }),
                What2::Lever => { buzz = buzz.max(18); (Kind::Lever, 0.9, 1.0) }
                What2::Sew => { buzz = buzz.max(24); (Kind::Sew, 0.7, 1.0) }
                What2::Unsew => (Kind::Unsew, 0.7, 1.0),
                What2::Cross => { if own { *flash = 0.35 } (Kind::Cross, if own { 0.6 } else { 0.25 }, 1.0 / (f.max(0.05)).sqrt()) }
                What2::Break => { buzz = buzz.max(30); (Kind::Shatter, 0.9, 1.0) }
                What2::Arrive => (Kind::Arrive, 0.7, 1.0),
                What2::Vanish => (Kind::Vanish, 0.7, 1.0),
                What2::Paradox => { *flash = 1.0; buzz = 60; (Kind::Paradox, 0.9, 1.0) }
                What2::Fall => { *flash = 0.8; (Kind::Fall, 0.7, 1.0) }
                What2::Goal => { buzz = 40; (Kind::Goal, 0.9, 1.0) }
                What2::Deny => { *shake = 0.10; (Kind::Deny, 0.8, 1.0) }
                What2::Pick => { buzz = buzz.max(10); (Kind::Choose, 0.8, 1.0) }
                What2::Hop => { *flash = 0.6; (Kind::Turn, 0.8, 1.4) }
            };
            if matches!(ev.kind, What2::Goal | What2::Paradox | What2::Fall | What2::Sew | What2::Pick | What2::Hop | What2::Deny) {
                // Feedback for the player is immediate, even in a disconnected sheet.
                cx.sound.push(Snd::Hit(Hit { kind, gain: g, pan:0., pitch: p }));
            } else if *budget>0 {
                *budget-=1;
                let paths=listen(&c.ar,Point{space:sp,pos:e},Point{space:ev.space,pos:ev.pos});
                if let Some(sound)=sound::strike(&paths,right,a.size,kind,g,p,1.) {
                    cx.sound.push(sound)
                }
            }
        }
        if buzz > 0 && cx.profile.buzz { cx.host.buzz(buzz) }
    }

    // ---- the instruments -------------------------------------------------------------------------

    fn controls(&mut self, cx: &mut Cx, tan: [f64; 2]) -> [f32; 2] {
        let (sense, flip) = (cx.profile.sense as f64 * LOOK, if cx.profile.flip { -1.0 } else { 1.0 });
        let calm = cx.profile.calm;
        let mouse = cx.host.caps().mouse;
        let four = self.allowed(power::TURN);
        let held = self.s.now().me().is_some_and(|a| a.held.is_some());
        let thread = self.s.now().me().and_then(|a| a.thread);
        let lives = (self.s.now().lives.len(), self.s.level().lives as usize);
        let sheets = self.s.now().sheets.len();
        let mut p = cx.pen();
        let (w, h, u) = (p.w, p.h, p.u);
        let [sl, _, sr, sb] = p.safe;
        let tall = p.portrait();
        let r = 25.0 * u;
        let (right, low) = (w - sr - r - 14.0 * u, h - sb - r - 18.0 * u);
        let gap = 2.0 * r + 14.0 * u;

        // What lies in the hand.
        if held {
            if p.orb(id("drop"), right, low, r, Icon::Down, 1.0).clicked { self.acts.push_back((Act::Drop, [0; 2])) }
            if p.orb(id("throw"), right - gap, low, r, Icon::Throw, 0.0).clicked { self.acts.push_back((Act::Throw, [0; 2])) }
        }
        // The hourglass: hold it, and the world runs backwards.
        let mut row = low - gap;
        if self.allowed(power::REWIND) {
            let full = lives.0 >= lives.1;
            let q = p.orb(id("glass"), right, row, r, Icon::Hourglass, if full { 0.0 } else { 0.6 });
            // A short tap can start and finish before the device draws
            // another frame. Long presses still enter exactly once.
            if (q.fresh && (q.down || q.clicked)) || p.touch.struck(Key::R) {
                if full { p.play(Kind::Deny, 1.0, 1.0); self.hint("已经没有多余的人生了。重来一次吧。") }
                else if self.s.leave(self.fork) { self.back_for = 0.0; self.sheet = Sheet::None; p.play(Kind::Turn, 0.8, 0.7) }
            }
            for i in 0..lives.1.min(8) { let a = -2.2 + i as f32 * 0.30; p.ui.disc(right + (r + 8.0) * a.cos(), row + (r + 8.0) * a.sin(), 1.9, of(if i < lives.0 { BLUE } else { IVORY }, if i < lives.0 { 0.95 } else { 0.28 })) }
            row -= gap;
        }
        if sheets > 1 && p.orb(id("hop"), right, row, r, Icon::Fork, 0.4).clicked { self.acts.push_back((Act::Hop, [0; 2])) }
        if self.allowed(power::LAWS) && p.orb(id("laws"), right, 0.5 * h - if tall { 0.0 } else { 40.0 * u }, r, Icon::Rings, if self.sheet == Sheet::Laws { 1.0 } else { 0.3 }).clicked { self.sheet = if self.sheet == Sheet::Laws { Sheet::None } else { Sheet::Laws } }

        // The dial of the unseen direction.
        let mid = 0.5 * w + if tall { 0.0 } else { 20.0 * u };
        if four {
            let (dw, dh) = (150.0 * u, 58.0 * u);
            let (dx, dy) = (mid - 0.5 * dw, h - sb - dh - 6.0 * u);
            let q = p.press(id("dial"), dx, dy, dw, dh);
            let hid = self.s.now().me().map_or(V4::W, |a| a.frame.c[3]);
            if q.clicked {
                self.turn += std::f64::consts::FRAC_PI_2;
                p.play(Kind::Turn, 0.72, 1.1)
            }
            if q.down {
                self.turn += (q.by[0] * 0.0125 / u) as f64;
                if q.by[0].abs() > 0.2 && (p.time * 9.0) as i64 != ((p.time - p.dt as f64) * 9.0) as i64 { p.play(Kind::Tick, 0.35, 0.8) }
            }
            // How much of w is in sight: the ring leans as the slice turns.
            let lean = hid.w as f32;
            let (cx0, cy) = (mid, dy + dh * 0.52);
            let warm = if q.down { 1.0 } else { 0.0 };
            p.ui.arc_tilt(cx0, cy, 62.0 * u, 1.2, 0.0, std::f32::consts::TAU, 0.30, 0.0, of(mix(IVORY, BRASS, warm), 0.55));
            let ang = m::atan2(hid.w.abs(), (1.0 - hid.w * hid.w).max(0.0).sqrt()) as f32;
            for (k, name) in ["横", "隐"].iter().enumerate() {
                let t = ang + k as f32 * std::f32::consts::FRAC_PI_2;
                for s in [0.0, std::f32::consts::PI] {
                    let (x, y) = (cx0 + (t + s).cos() * 62.0 * u, cy + (t + s).sin() * 62.0 * u * 0.30);
                    let near = 0.5 + 0.5 * (t + s).sin();
                    p.ui.disc(x, y, (2.0 + 2.5 * near) * u, of(if k == 0 { IVORY } else { BRASS }, 0.35 + 0.6 * near));
                    if s == 0.0 { p.text(x, y - 8.0 * u, 10.5 * u, name, Align::Center, of(if k == 0 { IVORY } else { BRASS }, 0.3 + 0.6 * near)); }
                }
            }
            let _ = lean;
            p.icon(Icon::Turn, cx0, cy, 11.0 * u, of(BRASS, 0.9));
            if matches!(self.origin, Origin::Draft | Origin::Courier)
                && let Some(a) = self.s.now().me()
            {
                let page = (a.feet.w / crate::draft::CELL).round().clamp(-1.0, 1.0) as i32;
                let face = match page { -1 => "W−", 1 => "W+", _ => "W0" };
                let arrow = if a.frame.c[0].w > 0.92 { "  →" } else if a.frame.c[0].w < -0.92 { "  ←" } else { "" };
                p.text(cx0, dy - 5.0*u, 12.0*u, &format!("{face}{arrow}"), Align::Center, of(IVORY,0.97));
            }
            if self.twist { p.ui.arc(cx0, cy, 17.0 * u, 1.2, 0.0, std::f32::consts::TAU, of(BRASS, 0.8)) }
        }
        // The bubble level: gravity in the hand.
        if self.allowed(power::TILT) {
            let rr = 46.0 * u;
            let (x, y) = (if tall { mid } else { right - gap - rr }, h - sb - rr - 14.0 * u);
            let q = p.press(id("level"), x - rr, y - rr, 2.0 * rr, 2.0 * rr);
            if q.down { self.sensor = false; self.tilt = [((q.at[0] - x) / rr).clamp(-1.0, 1.0), ((y - q.at[1]) / rr).clamp(-1.0, 1.0)]; let l = self.tilt[0].hypot(self.tilt[1]); if l > 1.0 { self.tilt = self.tilt.map(|v| v / l) } }
            else if !self.sensor { for v in &mut self.tilt { *v *= (-6.0 * p.dt).exp(); if v.abs() < 0.01 { *v = 0.0 } } }
            p.ui.disc(x, y, rr, of(INK, 0.45));
            p.ui.ring(x, y, rr, 1.2, of(BRASS, 0.6));
            p.ui.ring(x, y, rr * 0.5, 0.8, of(IVORY, 0.25));
            p.ui.line(x - rr, y, x + rr, y, 0.7, of(IVORY, 0.16));
            p.ui.line(x, y - rr, x, y + rr, 0.7, of(IVORY, 0.16));
            let (bx, by) = (x + self.tilt[0] * rr * 0.86, y - self.tilt[1] * rr * 0.86);
            p.ui.glow(bx, by, 20.0 * u, of(BRASS, 0.55));
            p.ui.disc(bx, by, 7.0 * u, of(BRASS, 1.0));
        }
        if let Origin::Foldway(route) = &self.origin
            && let Some(tap) = freight::controls(&mut p, route, self.s.now(), &mut self.stride) {
            self.acts.push_back((Act::Tap, tap));
        }
        // Free fingers: the left thumb walks, the others look.
        let zone = |q: &Pointer| !q.mouse && q.start[0] < w * if tall { 0.5 } else { 0.42 } && q.start[1] > h * if tall { 0.42 } else { 0.25 };
        let free: Vec<Pointer> = p.touch.free().copied().collect();
        if self.stick.is_some_and(|s| !free.iter().any(|q| q.id == s.0 && !q.up)) { self.stick = None }
        let mut walk = [0.0f32; 2];
        for q in &free {
            if q.fresh && self.stick.is_none() && zone(q) { self.stick = Some((q.id, q.start)) }
            if q.tapped() || (q.up && !q.lost && !q.moved && q.age < 0.8 && q.mouse) { let t = self.aim(tan, w, h, q.pos, if q.mouse { 6.0 } else { 24.0 * u }); self.acts.push_back((Act::Tap, t)); continue }
            if let Some((sid, base)) = &mut self.stick && *sid == q.id {
                let rr = 50.0 * u;
                let mut d = [q.pos[0] - base[0], q.pos[1] - base[1]];
                let l = d[0].hypot(d[1]);
                if l > rr * 1.5 { let k = (l - rr * 1.5) / l; base[0] += d[0] * k; base[1] += d[1] * k; d = [q.pos[0] - base[0], q.pos[1] - base[1]] }
                let l = d[0].hypot(d[1]).max(1e-3);
                let k = ((l / rr - 0.14) / 0.86).clamp(0.0, 1.0);
                walk = [d[0] / l * k, -d[1] / l * k];
                let a = 0.35 + 0.4 * k;
                p.ui.ring(base[0], base[1], rr, 1.0, of(IVORY, 0.28));
                p.ui.disc(base[0] + d[0] / l * l.min(rr), base[1] + d[1] / l * l.min(rr), 17.0 * u, of(BRASS, a * 0.6));
                p.ui.ring(base[0] + d[0] / l * l.min(rr), base[1] + d[1] / l * l.min(rr), 17.0 * u, 1.0, of(IVORY, a));
            } else if q.moved || q.mouse {
                let d = q.by();
                let k = if tall { 390.0 / w } else { 700.0 / w }.clamp(0.4, 1.6) as f64 * if q.mouse { 0.85 } else { 1.0 };
                self.look[0] += d[0] as f64 * sense * k * flip;
                self.look[1] -= d[1] as f64 * sense * k * flip * 0.9;
                if self.look != [0.0; 2] { self.moved = true }
            }
        }
        // Keys.
        let k = |a: Key, b: Key, t: &Touch| t.key(a) as i32 as f32 - t.key(b) as i32 as f32;
        let t = &p.touch;
        let kw = [k(Key::D, Key::A, t) + k(Key::Right, Key::Left, t), k(Key::W, Key::S, t) + k(Key::Up, Key::Down, t)];
        if kw != [0.0; 2] { let l = kw[0].hypot(kw[1]).max(1.0); walk = [kw[0] / l, kw[1] / l] }
        if walk != [0.0; 2] { self.moved = true }
        if four { self.turn += (k(Key::E, Key::Q, t) * p.dt * 1.7 - t.wheel[1] * 0.0022) as f64; if self.twist && let Some(sp) = t.motion.spin { self.turn += (sp[2] * p.dt) as f64 } }
        if cx.profile.gyro && !calm && let Some(sp) = cx.touch.motion.spin { self.look[0] -= (sp[1] * cx.dt) as f64; self.look[1] += (sp[0] * cx.dt) as f64 }
        if cx.touch.struck(Key::F) && held { self.acts.push_back((Act::Throw, [0; 2])) }
        if cx.touch.struck(Key::X) && sheets > 1 { self.acts.push_back((Act::Hop, [0; 2])) }
        if self.sensor && let Some(g) = cx.touch.motion.tilt {
            // The way the phone is held at first counts as level.
            let zero = *self.zero.get_or_insert([g[0], g[1]]);
            let s = 1.9;
            for i in 0..2 { let v = ((g[i] - zero[i]) * s).clamp(-1.0, 1.0); self.tilt[i] += (v - self.tilt[i]) * (1.0 - (-12.0 * cx.dt).exp()) }
        }
        let _ = (sl, thread, mouse);
        walk
    }

    /// Small rings on what can be touched right now.
    fn marks(&self, cx: &mut Cx, e: &(u16, V4, M4, f64), tan: [f64; 2]) {
        let c = self.s.now();
        let Some(a) = c.me() else { return };
        let mut spots: Vec<(V4, f32, bool)> = vec![];
        if a.held.is_none() {
            for b in &c.bodies {
                if b.space != e.0 || (b.pos - e.1).len() > (REACH + b.shape.bound()) * a.size { continue }
                let d = (b.pos - e.1).norm();
                if matches!(c.target(a, d), Some(Target::Thing(i)) if i == b.id) { spots.push((b.pos, 7.0, false)) }
            }
        }
        for (i, l) in c.level.levers.iter().enumerate() {
            let p = l.center;
            if c.local(e.0) != l.space as usize || (p - e.1).len() > REACH * a.size { continue }
            if matches!(c.target(a, (p + c.up(e.0) * l.half.y * 0.9 - e.1).norm()), Some(Target::Lever(k)) if k == i) { spots.push((p + c.up(e.0) * l.half.y, 7.0, false)) }
        }
        if a.held.is_none() && self.allowed(power::FOLD) {
            for (i, g) in c.ar.net.gates.iter().enumerate() {
                if g.space != e.0 || !c.level.portals[i % c.level.portals.len()].free { continue }
                let picked = a.thread == Some(i as u16);
                if picked || c.gate_at(a, (g.pos - e.1).norm()) == Some(i as u16) { spots.push((g.pos, if picked { 15.0 } else { 9.0 }, picked)) }
            }
        }
        let time = cx.time as f32;
        let p = cx.pen();
        for (q, r, hot) in spots {
            let Some((s, _)) = on_screen(e, tan, p.w, p.h, q) else { continue };
            let r = r * p.u;
            p.ui.ring(s[0], s[1], r, 1.0, of(BRASS, if hot { 0.95 } else { 0.5 }));
            p.ui.disc(s[0], s[1], 1.6 * p.u, of(IVORY, 0.8));
            if hot { p.ui.arc(s[0], s[1], r + 5.0, 1.4, time * 2.0, time * 2.0 + 1.6, of(BRASS, 0.95)); p.ui.arc(s[0], s[1], r + 5.0, 1.4, time * 2.0 + std::f32::consts::PI, time * 2.0 + std::f32::consts::PI + 1.6, of(BRASS, 0.95)) }
        }
    }

    /// The loom of lives: every thread is one life, laid along the same time.
    fn loom(&mut self, cx: &mut Cx) {
        let Some(o) = self.s.outside.as_ref() else { return };
        let (from, now) = (o.from, self.s.tl.tick);
        let c = self.s.now();
        let lives: Vec<(u64, u64)> = c.lives.iter().map(|l| (l.start, l.track.as_ref().map_or(from, |t| t.range().end))).collect();
        let forks = self.allowed(power::FORK);
        let mut p = cx.pen();
        let (w, h, u) = (p.w, p.h, p.u);
        let [sl, _, sr, sb] = p.safe;
        let tall = (118.0 + 13.0 * lives.len() as f32) * u;
        let top = h - sb - tall;
        p.block(id("outside"));
        p.ui.grad(0.0, top - 60.0 * u, w, tall + sb + 60.0 * u, 0.0, of(INK, 0.0), of(INK, 0.92));
        let (x0, x1) = (sl + 26.0 * u, w - sr - 26.0 * u);
        let q = p.press(id("loom"), x0 - 16.0 * u, top, x1 - x0 + 32.0 * u, tall - 62.0 * u);
        let at = |t: u64| x0 + (x1 - x0) * t as f32 / from.max(1) as f32;
        // Holding the hourglass runs the world backwards, ever faster.
        let glass = p.touch.held(id("glass")) || p.touch.key(Key::R);
        let mut to = now;
        if glass { self.back_for += p.dt; let v = (1.2 + self.back_for * 1.5).min(14.0); to = now.saturating_sub((v * p.dt * 60.0).ceil() as u64) }
        if q.down || q.clicked { self.drag = true; to = ((q.at[0] - x0) / (x1 - x0) * from as f32).clamp(0.0, from as f32) as u64 }
        let step = (p.touch.wheel[1] * 0.2) as i64 + if p.touch.key(Key::Left) || p.touch.key(Key::A) { -2 } else if p.touch.key(Key::Right) || p.touch.key(Key::D) { 2 } else { 0 };
        if step != 0 { to = (now as i64 + step).clamp(0, from as i64) as u64 }
        for (i, (a, b)) in lives.iter().enumerate() {
            let y = top + (24.0 + 13.0 * i as f32) * u;
            let mine = i + 1 == lives.len();
            let col = if mine { BRASS } else { BLUE };
            p.ui.line(at(*a), y, at(*b), y, 2.0, of(col, 0.85));
            p.ui.disc(at(*a), y, 3.0 * u, of(col, 1.0));
            // Where a life went: back to the start of the next one.
            if let Some(n) = lives.get(i + 1) { p.ui.line2(at(*b), y, at(n.0), y + 13.0 * u, 0.8, of(BLUE, 0.6), of(if i + 2 == lives.len() { BRASS } else { BLUE }, 0.6)) }
        }
        let low = top + (30.0 + 13.0 * lives.len() as f32) * u;
        for s in 0..=(from / 60) { let long = s % 5 == 0; p.ui.line(at(s * 60), low, at(s * 60), low + if long { 6.0 } else { 3.0 } * u, 0.8, of(IVORY, if long { 0.45 } else { 0.22 })) }
        let x = at(now);
        p.ui.line(x, top + 8.0 * u, x, low + 6.0 * u, 1.4, of(IVORY, 0.95));
        p.ui.glow(x, top + 8.0 * u, 16.0 * u, of(BRASS, 0.7));
        p.ui.disc(x, top + 8.0 * u, 4.5 * u, of(IVORY, 1.0));
        let back = (from - now) as f64 * DT;
        p.text(x.clamp(x0 + 24.0 * u, x1 - 24.0 * u), top - 4.0 * u, 13.0 * u, &if now == from { "此刻".into() } else { format!("−{back:.1} 秒") }, Align::Center, of(IVORY, 0.95));
        let by = h - sb - 48.0 * u;
        let bh = 36.0 * u;
        let bw = ((x1 - x0 - 10.0 * u) / 2.0).min(180.0 * u);
        let bx = 0.5 * (x0 + x1);
        let stay = p.pill(id("stay"), bx - bw - 5.0 * u, by, bw, bh, "回到现在", false) || p.touch.struck(Key::Escape) || p.touch.back;
        let into = p.pill(id("into"), bx + 5.0 * u, by, bw, bh, "从此刻重活", true) || p.touch.struck(Key::Enter) || p.touch.struck(Key::Space);
        if forks {
            let on = self.fork;
            if p.pill(id("fork"), x1 - 130.0 * u, top - 46.0 * u, 130.0 * u, 30.0 * u, if on { "留下这条线：是" } else { "留下这条线：否" }, on) {
                self.fork = !on;
                // The choice is made when leaving: leave again.
                self.s.give_up();
                self.s.leave(self.fork);
                to = now;
            }
        }
        if to != self.s.tl.tick { self.s.watch(to); self.drag = false }
        let running = glass && to > 0;
        cx.sound.push(Snd::Back(if running { 1.0 } else { 0.0 }));
        if stay { self.s.give_up(); cx.play(Kind::Vanish, 0.5, 1.2) }
        else if into && !glass {
            if self.s.arrive() { self.flash = 0.7; self.acts.clear(); self.look = [0.0; 2] } else { cx.play(Kind::Deny, 1.0, 1.0); self.hint("先把时间拨回过去。") }
        }
    }
    fn hint(&mut self, _s: &str) { self.hint_at = 3.0 }

    fn laws_sheet(&mut self, cx: &mut Cx) {
        let mut p = cx.pen();
        let (w, h, u) = (p.w, p.h, p.u);
        let [_, st, sr, _] = p.safe;
        let (pw, row) = (258.0 * u, 41.0 * u);
        let ph = row * LAWS.len() as f32 + 58.0 * u;
        let (x, y) = (w - sr - pw - 12.0 * u, (0.5 * (h - ph) - 30.0 * u).max(st + 8.0 * u));
        p.touch.area(id("lawsheet"), x, y, pw, ph);
        p.panel(x, y, pw, ph);
        p.spaced(x + 0.5 * pw, y + 27.0 * u, 15.0 * u, 0.4, "律", Align::Center, of(BRASS, 1.0));
        for (k, (name, lo, hi)) in LAWS.iter().enumerate() {
            let yy = y + 54.0 * u + row * k as f32;
            let mut v = law(&self.laws, k as u8);
            let rest = law(&Laws::default(), k as u8);
            p.text(x + 18.0 * u, yy + 5.0 * u, 13.0 * u, name, Align::Left, of(IVORY, 0.9));
            if p.slider(nth(id("law"), k), x + 62.0 * u, yy, pw - 130.0 * u, &mut v, *lo, *hi, Some(rest)) {
                match k { 0 => self.laws.g = v, 1 => self.laws.grip = v, 2 => self.laws.air = v, 3 => self.laws.light = v, 4 => self.laws.pace = v, _ => self.laws.bounce = v }
                self.cmds.retain(|c| !matches!(c, Cmd::Law(i, _) if *i == k as u8));
                self.cmds.push(Cmd::Law(k as u8, v));
            }
            let s = match k { 3 if v <= 0.0 => "∞".into(), 3 => format!("{v:.0} m/s"), _ => format!("{v:.2}") };
            p.text(x + pw - 14.0 * u, yy + 5.0 * u, 12.0 * u, &s, Align::Right, of(BRASS, 0.95));
        }
        if p.orb(id("lawx"), x + pw - 20.0 * u, y + 21.0 * u, 13.0 * u, Icon::Close, 0.0).clicked { self.sheet = Sheet::None }
    }

    fn channels(&self) -> u8 {
        use super::motion::{SPIN,TILT};
        (u8::from(self.sensor) * TILT) | (u8::from(self.twist) * SPIN)
    }
    pub(super) fn article(&self) -> String {
        // A relay attempt intentionally has no progress-bearing Origin. Its
        // validated source can still select the same public instructions.
        if self.visitor {
            if let Some(i) = self.source.as_ref().and_then(Source::number) {
                return format!("room-{}", levels::STAGES[i].id);
            }
            if matches!(self.source, Some(Source::Maze { .. })) {
                return "maze".into();
            }
        }
        match &self.origin {
            Origin::Stage(i) | Origin::Law { stage: i, .. } => format!("room-{}", levels::STAGES[*i].id),
            Origin::Maze { .. } => "maze".into(),
            Origin::Weft { .. } => "loom".into(),
            Origin::Courier => "letter".into(),
            Origin::Foldway(_) => "foldway".into(),
            Origin::Draft | Origin::Other(_) => "paper".into(),
        }
    }
    fn menu(&mut self, cx: &mut Cx) -> Go {
        let mut go = Go::Stay;
        let name = self.s.level().name.clone();
        let stage = self.origin.stage();
        if let Some(i) = stage && let Some(go) = self.practice.panel(cx,i) { return go }
        let ask = stage.is_some() && self.asked.is_none();
        let guiding = self.guide.is_some();
        let wiki = cx.host.caps().wiki;
        let tilts = self.allowed(power::TILT) || self.allowed(power::TURN);
        let mut p = cx.pen();
        let [l, top, r, b] = p.safe;
        let (w, h, u) = (p.w - l - r, p.h - top - b, p.u);
        p.dim(id("menu"), 0.72);
        let relay = self.source.is_some() && self.s.outside.is_none();
        let rows = 3.0 + stage.is_some() as u8 as f32 + wiki as u8 as f32 + (ask || guiding) as u8 as f32 + tilts as u8 as f32 + relay as u8 as f32;
        let side = w > 475.0 * u && h < 480.0 * u;
        let compact = !side && h < (152.0 + rows * 46.0) * u;
        let hx = l + w * if side { 0.25 } else { 0.5 };
        let x = l + w * if side { 0.72 } else { 0.5 };
        let head = if side { 0.0 } else if compact { 56.0 * u } else { 146.0 * u };
        let step = ((h - head - 4.0 * u) / rows).min(48.0 * u);
        let y0 = top + (h - step * rows - head) * 0.5;
        let title = if side { top + h * 0.5 + 56.0 * u }
            else if compact { y0 + 32.0 * u } else { y0 + 114.0 * u };
        let t = p.time as f32 * 0.4;
        if !compact { p.sphere(hx, title - 73.0 * u, 38.0 * u, 0.8, t) }
        let width = if side { 0.41 * w } else { 0.88 * w };
        let px = (22.0 * u).min(width / (name.chars().count().max(1) as f32 * 1.23));
        p.spaced(hx, title, px, 0.22, &name, Align::Center, of(IVORY, 1.0));
        if self.visitor { p.text(hx, title + 19.0 * u, 12.0 * u, if self.practising() { "练习 · 不影响进度" } else { "接力 · 独立尝试" }, Align::Center, of(BRASS, 0.98)); }
        let mut y = y0 + head + 0.5 * step + 5.0 * u;
        let label = (17.0 * u).max(17.0).min(0.49 * step).min(width / 10.2);
        let mut item = |p: &mut Pen, k: &str, s: &str| {
            let color = if k == "lesson" { BLUE } else if matches!(k, "relay" | "room-wiki") { BRASS } else { IVORY };
            let r = p.word(id(k), x, y, label, 0.22, s, of(color, 0.96)); y += step; r
        };
        if item(&mut p, "m0", "继续") || p.touch.struck(Key::Escape) || p.touch.back { self.sheet = Sheet::None }
        if wiki && (item(&mut p, "room-wiki", "本关攻略") || p.touch.struck(Key::H)) {
            return super::handbook(cx.host, &self.article());
        }
        if let Some(i) = stage && item(&mut p,"lesson","分步练习") {
            // A page may go away without enough time for a write in
            // pagehide. Commit the paused owner while the solver is busy.
            self.hide(cx);
            self.practice = Practice::Thinking(cx.submit(Task::Lesson { stage: i as u32 }));
            return Go::Stay
        }
        if item(&mut p, "m1", "重新开始") { self.restart(); return Go::Stay }
        if (ask || guiding) && item(&mut p, "m2", if guiding { "送走先知" } else { "请先知带路" }) {
            self.sheet = Sheet::None;
            if guiding {
                self.guide = None;
            } else if let Some(i) = self.origin.stage() {
                self.asked = Some(cx.submit(Task::Solve { stage: i as u32 }));
            }
            return Go::Stay
        }
        if tilts { let on = self.sensor || self.twist; if item(&mut p, "m3", if on { "不再用手机的转动" } else { "用手机的转动操控" }) {
            self.sheet = Sheet::None;
            if on { self.sensor = false; self.twist = false; self.tilt = [0.0; 2] }
            else { self.sensor = self.allowed(power::TILT); self.twist = self.allowed(power::TURN); self.zero = None;
                cx.touch.motion.request(self.channels()) }
            return Go::Stay;
        } }
        if relay {
            if Reel::available(&self.s) {
                if item(&mut p, "relay", "房间接力") { return self.relay() }
            } else {
                let hint = if self.s.now().tick == 0 { "走一步再接力" } else { "记录不完整 · 重新开始可接力" };
                p.text(x, y, 12.0 * u, hint, Align::Center, of(BRASS, 0.8));
                y += step;
            }
        }
        if p.word(id("m4"), x, y, label, 0.22, if self.practising() { "回到原局" } else { "离开" }, of(IVORY, 0.92)) { go = Go::Pop(Reply::Left) }
        go
    }

    fn ending(&mut self, cx: &mut Cx) -> Go {
        let Some(t) = &mut self.over else { return Go::Stay };
        *t += cx.dt;
        let t = *t;
        let k = smooth((t - 1.4) / 1.2);
        if k <= 0.0 { return Go::Stay }
        let c = self.s.now();
        let (ticks, lives) = (c.tick, c.lives.len());
        let line = format!("{:.1} 秒 · {} 次人生", ticks as f64 * DT, lives);
        let origin = self.origin.clone();
        let level = self.s.level().clone();
        let cx_solved: Vec<String> = cx.profile.solved.iter().map(|s| s.id.clone()).collect();
        let mut p = cx.pen();
        let [sl, top, sr, bot] = p.safe;
        let (w, h, u) = (p.w - sl - sr, p.h - top - bot, p.u);
        let x = sl + 0.5 * w;
        p.dim(id("over"), 0.55 * k);
        p.ui.alpha = k;
        let offer = self.source.is_some() && Reel::available(&self.s);
        let short = h < (if offer { 436.0 } else { 390.0 }) * u;
        let y = top + if short { 0.5 * h - if offer { 119.0 } else { 98.0 } * u } else { 0.5 * h - if offer { 66.0 } else { 42.0 } * u };
        let turn = p.time as f32 * 0.6;
        if !short { p.sphere(x, y - 68.0 * u, 51.0 * u, 0.95, turn) }
        let (title, sub, next) = match &origin {
            Origin::Stage(i) => (levels::STAGES[*i].name.to_string(), format!("你领会了「{}」", levels::STAGES[*i].about), if self.station { "回到星路" } else if i + 1 < levels::STAGES.len() { "下一间" } else { "回到宇宙" }),
            Origin::Law { law, .. } => { let l = &crate::explore::quest::LAWS[*law]; let left = l.rooms.iter().filter(|r| cx_solved.iter().all(|s| s != levels::STAGES[**r].id)).count(); if left > 0 { (level.name.clone(), format!("{}之核还有 {left} 道门", l.name), "下一道门") } else { (format!("你领会了{}", l.name), format!("从此你可以{}", l.gift), "回到宇宙") } }
            Origin::Maze { run, .. } => ("迷宫".into(), format!("已连破 {} 座四维迷宫", run + 1), "下一座"),
            Origin::Other(_) if self.practising() => (level.name.clone(), "练习成功 · 试试自己走一遍".into(), "回到原局"),
            Origin::Other(s) => (level.name.clone(), s.clone(), "离开"),
            Origin::Foldway(r) => (level.name.clone(), format!("{}签收了方印 · 跨过 {} 千米", r.names[1],r.km), "回到听站"),
            Origin::Courier => (level.name.clone(), "希安收到了你的回信".into(), "收下回信章"),
            Origin::Weft { guest, .. } => (level.name.clone(), "三座长廊，共用一个尽头".into(), if *guest { "收下题笺" } else { "继续创作" }),
            Origin::Draft => (level.name.clone(), "它可以被解开".into(), "继续创作"),
        };
        let solved = || match &origin { Origin::Weft { card, .. } => Reply::Weft(*card), _ => Reply::Solved };
        let size = (26.0 * u).min(w * 0.89 / (1.35 * title.chars().count().max(1) as f32));
        p.spaced(x, y + 22.0 * u, size, 0.35, &title, Align::Center, of(IVORY, 1.0));
        p.text(x, y + 54.0 * u, 14.5 * u, &sub, Align::Center, of(BRASS, 0.95));
        p.text(x, y + 82.0 * u, 13.0 * u, &line, Align::Center, of(IVORY, 0.75));
        let mut go = Go::Stay;
        if t > 1.9 {
            let action = y + if short { 129.0 } else { 144.0 } * u;
            if p.word(id("next"), x, action, 20.0 * u, 0.3, next, of(IVORY, 1.0)) || p.touch.struck(Key::Enter) {
                go = match &origin {
                    Origin::Stage(i) if !self.station && i + 1 < levels::STAGES.len() => Go::Swap(Box::new(Play::stage(i + 1))),
                    Origin::Law { law, .. } if let Some(i) = crate::explore::quest::LAWS[*law].rooms.iter().copied().find(|r| cx_solved.iter().all(|s| s != levels::STAGES[*r].id)) => Go::Swap(Box::new(Play::new(levels::build(&levels::STAGES[i]), Origin::Law { law: *law, stage: i }))),
                    Origin::Maze { seed, run } => Go::Swap(Box::new(Play::maze(inf_core::hash::seed(*seed, *run as u64 + 1), run + 1))),
                    _ => Go::Pop(solved()),
                };
            }
            if p.word(id("again"), x - 62.0 * u, action + 48.0 * u, 14.0 * u, 0.2, "再来一次", of(IVORY, 0.75)) { self.restart(); return Go::Stay }
            if p.word(id("leave"), x + 62.0 * u, action + 48.0 * u, 14.0 * u, 0.2, "离开", of(IVORY, 0.75)) { go = Go::Pop(solved()) }
            if offer && p.word(id("relay"), x, action + 94.0 * u, 15.0 * u, 0.18, "房间接力", of(BRASS, 0.98)) { return self.relay() }
        }
        go
    }
    fn words(&mut self, cx: &mut Cx) {
        let c = self.s.now();
        let near = c.me().and_then(|a| c.level.notes.iter().position(|n| n.space as usize == c.local(a.space) && (n.pos - a.feet).len() < n.reach.max(0.1)));
        let dt = cx.dt;
        match (&mut self.said, near) {
            (Some((i, t)), Some(j)) if *i == j => *t = (*t + dt * 2.2).min(1.0),
            (Some((_, t)), _) => { *t -= dt * 3.0; if *t <= 0.0 { self.said = None } }
            (None, Some(j)) if self.age > 3.8 => self.said = Some((j, 0.0)),
            _ => {}
        }
        let said = self.said.map(|(i, t)| (c.level.notes[i].text.clone(), smooth(t)));
        let (name, intro) = (c.level.name.clone(), c.level.intro.clone());
        let (age, first) = (self.age, self.origin.stage() == Some(0) && !self.moved);
        self.hint_at -= dt;
        let warn = self.hint_at;
        let mut p = cx.pen();
        let (w, h, u) = (p.w, p.h, p.u);
        let a = swell(age - 0.5, 0.9, 2.6, 0.9);
        if a > 0.0 {
            p.ui.shade(-40.0, 0.24 * h, w + 80.0, 0.30 * h, 0.0, 60.0 * u, of(INK, 0.72 * a));
            p.spaced(0.5 * w, 0.35 * h, 28.0 * u, 0.42, &name, Align::Center, of(IVORY, a));
            p.ui.line(0.5 * w - 34.0 * u * a, 0.35 * h + 16.0 * u, 0.5 * w + 34.0 * u * a, 0.35 * h + 16.0 * u, 1.0, of(BRASS, a));
            p.para(0.5 * w, 0.35 * h + 46.0 * u, w - 60.0 * u, 14.5 * u, 1.75, &intro, Align::Center, of(IVORY, 0.85 * a));
        } else {
            let base = if p.portrait() { 0.70 * h } else { 0.78 * h };
            if let Origin::Foldway(route) = &self.origin { freight::hint(&mut p,route,c,self.stride); }
            else if let Some((s, k)) = said { p.caption(0.5 * w, base, 15.0 * u, (w - 70.0 * u).min(460.0 * u), &s, k); }
            if first { let k = swell(age - 5.0, 0.8, 9.0, 1.0); p.caption(0.5 * w, 0.24 * h, 14.0 * u, w - 60.0 * u, "左侧拖动：行走\n右侧拖动：环视\n轻点：触碰", k); }
        }
        if warn > 0.0 { p.caption(0.5 * w, 0.30 * h, 14.0 * u, w - 80.0 * u, if self.s.now().lives.len() >= self.s.level().lives as usize { "已经没有多余的人生了。重来一次吧。" } else { "先把时间拨回过去。" }, smooth(warn)); }
    }
    fn guide(&mut self, dt: f32) {
        let Some(g) = &mut self.guide else { return };
        g.acc += dt * 60.0 * 1.35;
        while g.acc >= 1.0 {
            g.acc -= 1.0;
            match g.deeds.pop_front() {
                Some(Deed::Tick(i)) => g.s.step(i),
                Some(Deed::Back(n, fork)) => { let t = g.s.tl.tick.saturating_sub(n); g.s.leave(fork); g.s.watch(t); g.s.arrive(); }
                None => { if g.acc < 0.0 { break } g.s = Session::new(g.start.clone()); g.deeds = g.all.iter().cloned().collect(); break }
            }
        }
        let c = g.s.now();
        if let Some(a) = c.me() {
            self.scene.figures.push(Figure { space: a.space, feet: a.feet, up: a.up(), facing: a.frame.c[2] * -1.0, size: a.size, echo: 1.0, color: [1.0, 0.82, 0.46, 1.0], me: false });
            if let Some(b) = a.held.and_then(|h| c.body(h)) { self.scene.motes.push(inf_renderer::chamber::Mote { space: b.space, pos: b.pos, size: 0.12, color: [1.0, 0.85, 0.5, 1.0] }) }
            self.scene.lamps.push(inf_renderer::chamber::Lamp { space: a.space, pos: a.eye(), reach: 5.0, color: [0.9, 0.62, 0.26] });
        }
    }
    /// Draws the room without anyone being able to touch it, for the chart of chambers.
    pub fn preview(&mut self, cx: &mut Cx, look: Look) {
        self.preview_at(cx, [0.; 2], look)
    }
    /// Place the centre of the viewed doorway in the uncovered part of a
    /// full-bleed preview. Moving the camera frame also moves nested views.
    pub(super) fn preview_at(&mut self, cx: &mut Cx, focus: [f64; 2], look: Look) {
        let tan = lens(cx.w, cx.h);
        let t = cx.time;
        if self.s.now().tick < 40 { self.s.step(Input::default()); }
        self.scene.update(&self.s, 1.0, t);
        let mut e = view::eye(&self.s, 1.0);
        let sway = if cx.profile.calm { 0. } else if focus==[0.;2]{0.16}else{0.037};
        let (sy, cy) = m::sincos(m::atan2(focus[1]*tan[1],1.));
        let pan = m::atan2(-focus[0]*tan[0]*cy,1.) + sway*m::sin(t*0.17);
        let (s, c) = m::sincos(pan);
        let (r, up, b) = (e.2.c[0], e.2.c[1], e.2.c[2]);
        let back=b*c-r*s;
        e.2.c[0] = r*c+b*s;
        e.2.c[1] = up*cy-back*sy;
        e.2.c[2] = back*cy+up*sy;
        let room = self.scene.room(self.s.now(), e, tan, t);
        cx.show(&[Layer::Room(room, false)], Look { ao: 0.9, tan: tan.map(|v| v as f32), ..look }, false);
    }
}

impl Screen for Play {
    fn name(&self) -> &'static str { "chamber" }
    fn chapter(&self) -> String {
        match self.sheet {
            Sheet::Meter => self.meter.chapter().into(),
            Sheet::Chimes => "bell".into(),
            _ => self.article(),
        }
    }
    fn guest_attempt(&self) -> bool { self.visitor }
    fn freight_measure(&self) -> Option<String> {
        use crate::foldway::Stride;
        let Origin::Foldway(route) = &self.origin else { return None };
        let c = self.s.now();
        let a = c.me()?;
        let b = c.bodies.first()?;
        let weighed = c.sheets[0].kept & 1 != 0;
        let braking = self.stride == Stride::Braking;
        // A walking carrier is still between stops. A released parcel
        // needs time to fall before the scale can issue a receipt.
        if (!c.done && matches!(self.stride, Stride::Walking | Stride::Leaving))
            || (a.held.is_none() && a.space == 1 && !weighed) {
            return None;
        }
        Some(format!(
            r#"{{"street":{},"scale":{},"cargo":{},"mass":{},"limit":{},"held":{},"brake":{},"overPan":{},"weighed":{},"done":{}}}"#,
            a.space,a.size,b.space,b.mass,route.limit,a.held.is_some(),braking,Stride::over(c,1.1),weighed,c.done))
    }
    fn acoustic_measure(&self) -> Option<String> {
        (self.sheet == Sheet::Meter).then(|| {
            let c = self.s.now();
            format!(r#"{{"tick":{},"hash":"{:016x}","meter":{}}}"#,c.tick,inf_spacetime::World::hash(c),self.meter.peek(&self.s))
        })
    }
    fn handoff_measure(&self) -> Option<String> {
        if matches!(self.origin, Origin::Weft { .. }) {
            return (self.sheet == Sheet::Meter).then(|| self.meter.peek(&self.s))
        }
        Some(super::relay::measure(&self.s, self.visitor, self.sheet==Sheet::Menu, false))
    }
    fn checkpoint(&self) -> Option<&'static str> { (!self.visitor && !matches!(self.origin, Origin::Draft | Origin::Courier | Origin::Foldway(_) | Origin::Weft { .. })).then_some(self.name()) }
    fn peek(&self) -> String {
        let c = self.s.now();
        let (p, w, held) = self.s.me().map_or((V4::ZERO, 0.0, false), |a| (a.feet, a.frame.c[3].w, a.held.is_some()));
        let cargo = if let Origin::Foldway(r) = &self.origin { freight::peek(r, c, self.stride) } else { String::new() };
        format!("{{{cargo}\"level\":{},\"guide\":{},\"guideTick\":{},\"tick\":{},\"x\":{:.4},\"y\":{:.4},\"z\":{:.4},\"w\":{:.4},\"hidden\":{:.4},\"held\":{},\"lives\":{},\"done\":{},\"outside\":{},\"guest\":{},\"paused\":{},\"meter\":{},\"chime\":{},\"hash\":\"{:016x}\"}}", inf_core::codec::quoted(&c.level.name), self.guide.is_some(), self.guide.as_ref().map_or(0, |g| g.s.now().tick), c.tick, p.x, p.y, p.z, p.w, w, held, c.lives.len(), c.done, self.s.outside.is_some(), self.visitor, matches!(self.sheet, Sheet::Menu | Sheet::Meter | Sheet::Chimes), if self.sheet == Sheet::Meter { self.meter.peek(&self.s) } else { "null".into() }, self.chimes.peek(&self.s,self.sheet==Sheet::Chimes), inf_spacetime::World::hash(c))
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        use super::motion::SPIN;
        let local = self.channels();
        if local != 0 && cx.touch.motion.watch(local).failed() {
            self.sensor = false;
            self.twist = false;
            self.tilt = [0.;2];
        }
        if self.basis != cx.touch.motion.basis || cx.touch.motion.tilt.is_none() {
            self.basis = cx.touch.motion.basis;
            self.zero = None;
            if self.sensor { self.tilt = [0.;2]; }
        }
        if cx.profile.gyro && !cx.profile.calm && cx.host.caps().motion {
            cx.touch.motion.watch(SPIN);
        }
        let tan = lens(cx.w, cx.h);
        self.age += cx.dt;
        if self.first {
            self.first = false;
            let (root, scale, bright) = tune(self.s.level().places[self.s.level().start.space as usize].mood);
            cx.sound.push(Snd::Pad { root, scale, bright, gain: 0.5 });
            cx.sound.push(Snd::Dive { at: 0.0, gain: 0.0 });
            cx.sound.push(Snd::Choir(vec![]));
            cx.sound.push(Snd::Space(0.55));
        }
        let mut go = Go::Stay;
        let outside = self.s.outside.is_some();
        let mut walk = [0.0; 2];
        let over = self.over.is_some();
        let e = view::eye(&self.s, self.clock.alpha());
        let meter_open = self.sheet == Sheet::Meter;
        let clock_open = self.sheet == Sheet::Chimes;
        if clock_open {
            if self.chimes.frame(cx, &mut self.s, &mut self.cmds) {
                self.sheet = Sheet::None;
            }
        } else if meter_open {
            if self.meter.frame(cx, &self.s, tan, &mut self.cmds) {
                self.sheet = Sheet::None;
            } else if self.meter.take_sonar() {
                go = Go::Push(Box::new(super::sonar::Bank::open(cx.host)));
            }
        } else if self.sheet != Sheet::Menu {
            if outside { self.loom(cx) } else if !over {
                self.marks(cx, &e, tan);
                walk = self.controls(cx, tan);
                self.draw_pointer(cx,walk);
                if self.s.outside.is_some() { walk = [0.0; 2] }
                if self.sheet == Sheet::Laws { self.laws_sheet(cx) }
            }
            self.words(cx);
        }
        {
            let mut p = cx.pen();
            let [sl, st, _, _] = p.safe;
            let u = p.u;
            if !meter_open && !clock_open && !over && !outside && self.sheet == Sheet::None {
                let n = self.s.now().built.stations.len();
                let x = p.w - p.safe[2] - 86. * u;
                let has_chime = self.s.now().built.chime.active();
                if has_chime && p.pill(id("chime"), x-82.*u, st+13.*u, 73.*u, 34.*u, "时钟", true) {
                    self.chimes.open();
                    self.sheet = Sheet::Chimes;
                    self.stick = None;
                    self.look = [0.;2];
                    self.turn = 0.;
                    self.acts.clear();
                }
                if p.pill(id("ruler"), x, st+13.*u, 73.*u, 34.*u, "量尺", n > 0) {
                    self.meter.open(&self.s);
                    self.sheet = Sheet::Meter;
                    self.stick = None;
                    self.look = [0.;2];
                    self.turn = 0.;
                    self.acts.clear();
                }
            }
            if !meter_open && !clock_open && !over && !matches!(self.sheet,Sheet::Menu|Sheet::Meter|Sheet::Chimes) && (p.orb(id("pause"), sl + 30.0 * u, st + 30.0 * u, 18.0 * u, Icon::Pause, 0.0).clicked || (!outside && (p.touch.struck(Key::Escape) || p.touch.back))) { self.sheet = Sheet::Menu; p.touch.struck.clear(); p.touch.back = false }
        }
        if self.sheet == Sheet::Menu { go = self.menu(cx) }
        if !matches!(go, Go::Stay) { return go }
        // Time goes on only for someone who is in it.
        // The completion screen is an exact handoff point. A slow frame
        // or time spent reading the title must not change the finish time.
        // Observation is read-only. A splice or a stamp commits exactly
        // one ordinary recorded input; no wall time accumulates while reading.
        let measuring = meter_open || self.sheet == Sheet::Meter;
        let timing = clock_open || self.sheet == Sheet::Chimes;
        let paused = over || timing || self.sheet == Sheet::Menu || self.s.outside.is_some() || cx.dt == 0.0 || measuring;
        if !paused || (measuring && !over && !self.cmds.is_empty()) || (timing && !over && self.chimes.busy() && cx.dt > 0.) {
            let steps = if timing { self.chimes.take_ticks() } else if measuring {1} else {self.clock.advance(cx.dt as f64)};
            let mut acoustic_budget = 8;
            for _ in 0..steps {
                let q = |v: &mut f64, lim: f64| { let k = (v.clamp(-lim, lim) / ANGLE).round(); *v -= k * ANGLE; if v.abs() > 0.5 { *v = 0.0 } k as i16 };
                let look = [q(&mut self.look[0], 0.35), q(&mut self.look[1], 0.35)];
                let mut turn = take_turn(&mut self.turn);
                // A dial that is held keeps the slice from settling.
                if turn == 0 && cx.touch.held(id("dial")) { turn = if self.s.now().tick & 1 == 0 { 1 } else { -1 } }
                let (act, tap) = if over { (Act::None, [0; 2]) } else { self.acts.pop_front().unwrap_or((Act::None, [0; 2])) };
                let mut input = if over { [0; 2] } else { walk.map(small) };
                if !over && self.sheet == Sheet::None && matches!(self.origin, Origin::Foldway(_)) {
                    input = self.stride.next_input(self.s.now(), input);
                }
                let i = Input { walk: input, look, turn, tilt: self.tilt.map(small), act, tap, cmds: std::mem::take(&mut self.cmds) };
                if self.s.now().tick % 60 == 0 { self.still = 0.0 }
                self.s.step(i);
                Self::listen_to(&self.s, cx, &mut acoustic_budget, &mut self.shake, &mut self.flash);
                if self.s.now().done { break }
            }
            if self.s.now().done && self.over.is_none() {
                if matches!(self.sheet,Sheet::Meter|Sheet::Chimes) { self.sheet = Sheet::None }
                self.over = Some(0.0);
                let (t, l) = (self.s.now().tick, self.s.now().lives.len() as u8);
                match &self.origin { Origin::Stage(i) | Origin::Law { stage: i, .. } => { cx.profile.solve(levels::STAGES[*i].id, t, l); } Origin::Maze { run, .. } => cx.profile.mazes = cx.profile.mazes.max(run + 1), _ => {} }
                cx.keep();
            }
        }
        let k = if paused { 1.0 } else { self.clock.alpha() };
        self.scene.update(&self.s, k, cx.time);
        self.guide(if paused { 0.0 } else { cx.dt });
        let mut e = view::eye(&self.s, k);
        self.shake *= (-9.0 * cx.dt).exp();
        self.flash *= (-4.5 * cx.dt).exp();
        if self.shake > 0.001 && !cx.profile.calm { let t = cx.time * 47.0; e.1 += e.2.c[0] * (m::sin(t) * self.shake as f64 * 0.12 * e.3) + e.2.c[1] * (m::sin(t * 1.31) * self.shake as f64 * 0.12 * e.3) }
        if self.sheet == Sheet::Meter { e = self.meter.eye(&self.s) }
        let go = self.ending(cx);
        let out = self.s.outside.is_some();
        let past = cx.touch.ease(id("past"), if out { 1.0 } else { 0.0 }, 7.0, cx.dt);
        let glow = self.over.map_or(0.0, |t| smooth(t / 1.6));
        let twist = cx.touch.ease(id("twisting"), if cx.touch.held(id("dial")) { 1.0 } else { 0.0 }, 9.0, cx.dt);
        let time = cx.time;
        let look = Look {
            ao: 0.9, tan: tan.map(|v| v as f32), time: time as f32,
            fringe: 0.9 * past + 1.4 * self.flash * if cx.profile.calm { 0.3 } else { 1.0 } + 0.5 * twist,
            color: 1.0 - 0.72 * past, contrast: 1.0 + 0.10 * past, warp: -0.10 * self.flash * if cx.profile.calm { 0.0 } else { 1.0 } + 0.02 * twist,
            grain: 0.012 + 0.03 * past, exposure: 1.0 + 0.25 * glow, bloom: 0.06 + 0.10 * glow,
            tint: [1.0 - 0.12 * past, 1.0 - 0.03 * past, 1.0 + 0.08 * past],
            ..Look::default()
        };
        let mirror = self.scene.mirror;
        let room = self.scene.room(self.s.now(), e, tan, time);
        cx.show(&[Layer::Room(room, false)], look, mirror);
        go
    }
    fn done(&mut self, _cx: &mut Cx, id: u64, d: &mut Done) -> bool {
        if self.practice.receive(id, d) { return true }
        if !super::work::claim(&mut self.asked, id) { return false }
        if let Some(i) = self.origin.stage() && let Done::Solve(log) = d && !log.is_empty() {
            let level = levels::build(&levels::STAGES[i]);
            let all = std::mem::take(log);
            self.guide = Some(Guide { s: Session::new(level.clone()), deeds: all.iter().cloned().collect(), acc: 0.0, start: level, all });
        }
        true
    }
    fn hide(&mut self, cx: &mut Cx) {
        let last = self.s.outside.as_ref().map_or(self.s.now().tick, |o| o.from);
        if self.checkpoint().is_some() && self.over.is_none() && last > 120 {
            let mut s = self.s.bookmark();
            let o = match &self.origin { Origin::Stage(i) => (0u8, *i as u64, String::new()), Origin::Law { law, stage } => (4, *stage as u64, law.to_string()), Origin::Maze { seed, run } => (1, *seed, run.to_string()), Origin::Other(t) => (2, 0, t.clone()), Origin::Draft | Origin::Courier | Origin::Foldway(_) | Origin::Weft { .. } => (3, 0, String::new()) };
            s.put(b"FROM", &o);
            cx.host.save("visit", Some(&s.encode()));
        }
    }
}
/// Goes on with a visit that was interrupted by the system.
pub fn resume(b: &[u8]) -> Option<Play> {
    let s = inf_core::save::Save::decode(b, &[]).ok()?;
    if s.kind != inf_core::save::Kind::Replay || s.raw(b"REEL").is_some() { return None }
    let (k, n, t): (u8, u64, String) = s.get(b"FROM").ok()??;
    let o = match k { 0 if (n as usize) < levels::STAGES.len() => Origin::Stage(n as usize), 1 => Origin::Maze { seed: n, run: t.parse().ok()? }, 2 => Origin::Other(t), 4 if (n as usize) < levels::STAGES.len() => Origin::Law { law: t.parse().ok().filter(|l| *l < 7)?, stage: n as usize }, _ => return None };
    Some(Play::resumed(Session::restore(&s).ok()?, o))
}

/// Only locally stored visits may use the fast full-state loader. A
/// portable one has to rebuild its actual history before it can continue.
pub(super) fn interrupted(b: &[u8]) -> Option<Box<dyn Screen>> {
    if let Some(r) = Relay::resume(b) { return Some(Box::new(r)) }
    Some(Box::new(resume(b)?))
}

/// The caller is our local exporter, never an external document reader.
pub(super) fn portable_visit(b: &[u8]) -> Option<Vec<u8>> {
    if let Some(r) = Reel::read(b) {
        return (!r.claimed_win() && !matches!(r.source(), Source::Drawing(_))).then(|| b.to_vec())
    }
    let game = resume(b)?;
    if game.s.now().done { return None }
    Reel::capture(&game.s, game.source?)?.encode()
}

#[cfg(test)]
mod article_tests {
    use super::*;

    #[test]
    fn guests_can_see_directions_without_owning_the_stage() {
        let check = |source: Source, expected: &str| {
            let s = Session::new(source.level().unwrap());
            let p = Play::takeover(s, source, false);
            assert_eq!(p.article(), expected);
            assert!(p.guest_attempt());
            assert_eq!(p.checkpoint(), None);
            assert_eq!(p.origin.stage(), None);
        };
        for (i, stage) in levels::STAGES.iter().enumerate() {
            check(Source::stage(i, None).unwrap(), &format!("room-{}", stage.id));
        }
        check(Source::Maze { seed: 3, run: 2 }, "maze");
        check(Source::Drawing(Box::new(crate::draft::Plan::example(1))), "paper");
    }
}

#[cfg(test)]
mod dial_tests {
    use super::*;
    #[test]
    fn a_quick_quarter_turn_reaches_the_other_axis_before_settling() {
        for sign in [-1.0, 1.0] {
            let mut s = Session::new(crate::draft::Plan::example(1).level().unwrap());
            let mut debt = sign * std::f64::consts::FRAC_PI_2;
            for _ in 0..42 {
                let input = Input { turn: take_turn(&mut debt), ..Default::default() };
                s.step(input);
            }
            assert!(debt.abs() < ANGLE);
            let a = s.me().unwrap();
            assert!(a.frame.c[0].w*sign > 0.999999);
            assert!(a.frame.c[3].w.abs() < 1e-6);
        }
    }
}
