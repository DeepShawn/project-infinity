//! A universe to play with: matter, laws, and time that can be turned back.
//!
//! Nothing here knows about touch or pictures. A [`World`] is a bundle of parallel histories of one
//! [`Cosmos`]; everything that is done to it goes through [`World::act`] and is written down, which
//! is why it can be undone by turning time back, and why a whole history fits into a link.
//! Whoever acts in the past does not overwrite the future but grows a new one beside it.

pub mod book;
mod clock;
pub use clock::Clock;
mod flow;
pub mod flutter;
pub mod realm;
pub mod scenes;
pub mod scope;
pub mod view;
mod validation;

use inf_core::{Codec, DecodeError, Quat, Reader, V3, V4, Writer, codec_struct, damp, m, save::{Kind, Save}, v3};
use inf_physics::cosmos::*;
use inf_script::Fault;
use inf_spacetime::{Multiverse, Timeline, time::Log};
use realm::{Finger, Law, Mind, Realm, Scroll, Turn};
use scenes::{Recipe, Unit};

/// A door between two histories: whatever flies into it leaves the one and enters the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate { pub pos: V4, pub radius: f64, pub to: u32 }
codec_struct!(Gate { pos, radius, to });

/// Ticks between snapshots, and the bytes a history may keep.
const EVERY: u32 = 30;
const BUDGET: [usize; 4] = [20 << 20, 36 << 20, 72 << 20, 160 << 20];
/// Milliseconds that a tick may cost.
const COST: [f64; 4] = [6.0, 6.0, 7.0, 10.0];
/// Particles in a scene.
pub const GRAINS: [u32; 4] = [4000, 14_000, 32_000, 80_000];
/// Where on the lever time runs as it does by itself.
pub const DETENT: f64 = 1.0 / 3.0;
/// How many times faster than its own pace time runs, negative when backwards.
pub fn speed(lever: f64) -> f64 { let a = lever.abs(); if a < 0.05 { 0.0 } else { lever.signum() * m::pow(4.0, (a - DETENT) / DETENT) } }

/// The last moment of a history as its sender has seen it. Whoever receives it lives through
/// everything again; if one bit is different in the end, this tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seal { pub tick: u64, pub hash: u64, pub holds: Option<bool> }

#[derive(Debug, PartialEq, Eq)]
pub enum Acted { Done, /** History has split; the old future is still there. */ Forked, /** Too many histories. */ Full }

pub struct World {
    pub recipe: Recipe, pub many: Multiverse<Realm>, pub unit: Unit, /** Units of time per second at the pace of the scene. */ pub rate: f64,
    pub lever: f64, pub gate: Option<Gate>,
    /// The history that is shown beside the one we are in.
    pub twin: Option<usize>, shadow: Option<(u64, Realm)>,
    /// What happened during the last call of `live`, and whether time ran slower than asked.
    pub happened: Vec<Event>, pub crossed: Vec<Body>, pub limited: bool,
    /// The moment we are travelling to.
    pub goal: Option<u64>,
    /// Whether the first history begins with the recipe, so that a link can tell it.
    pub pure: bool,
    pub tier: usize, due: f64, inside: Vec<u32>, tilt: V3,
    /// How a history that came with a link has to end, and whether it did so here.
    pub seal: Option<Seal>,
    /// What the hand did since the last tick, for a program that listens.
    fingers: Vec<Finger>, lean: Option<V3>,
}
fn price(c: &Cosmos) -> f64 {
    let (n, d) = (c.bodies.len() as f64, c.dust.len() as f64);
    // Work estimate in budget units. Physical-device calibration is still outstanding.
    let pairs = if n <= DIRECT as f64 { n * n * 0.5 } else { n * 130.0 };
    0.004 + pairs * 14e-6 + d * n.min(12.0) * 5e-6
}
impl World {
    pub fn new(recipe: Recipe, tier: usize) -> World {
        let s = recipe.scene();
        World { many: Multiverse::new(Timeline::new(recipe.realm(), EVERY, BUDGET[tier.min(3)])), recipe, unit: s.unit, rate: s.rate, lever: DETENT, gate: None, twin: None, shadow: None, happened: vec![], crossed: vec![], limited: false, goal: None, pure: true, tier: tier.min(3), due: 0.0, inside: vec![], tilt: V3::ZERO, fingers: vec![], lean: None, seal: None }
    }
    pub fn now(&self) -> &Cosmos { &self.many.cur().now.cosmos }
    /// The program that rules here, if there is one.
    pub fn mind(&self) -> Option<&Mind> { self.many.cur().now.mind.as_ref() }
    pub fn tick(&self) -> u64 { self.many.cur().tick }
    /// Whether what follows has already been lived through once.
    pub fn past(&self) -> bool { let t = self.many.cur(); t.tick < t.end() }
    /// The state of the twin at the same moment.
    pub fn ghost(&self) -> Option<&Cosmos> {
        let (i, t) = (self.twin?, self.tick());
        let l = &self.many.lines.get(i)?.time;
        if l.tick == t { return Some(&l.now.cosmos) }
        self.shadow.as_ref().filter(|s| s.0 == t).map(|s| &s.1.cosmos)
    }

    // ---- doing ---------------------------------------------------------------------------------------
    /// Does something to the universe at this moment. In the past this begins another history.
    pub fn act(&mut self, cmd: Cmd) -> Acted { self.turn(Turn::of(cmd)) }
    fn turn(&mut self, t: Turn) -> Acted {
        self.goal = None;
        // Running on backwards would undo it at once.
        if self.lever < 0.0 { self.lever = DETENT }
        let forked = self.past();
        if forked && !self.split() { return Acted::Full }
        self.many.cur_mut().settle();
        self.many.cur_mut().step(t);
        self.happened.extend(self.many.cur().now.events.iter().cloned());
        self.keep_twin(1);
        if forked { Acted::Forked } else { Acted::Done }
    }
    /// Gives the universe a program of its own, or takes it away. `go_on` keeps what the one before
    /// remembers, if it has the same names.
    pub fn teach(&mut self, text: &str, go_on: bool) -> Result<Acted, Fault> {
        if !text.trim().is_empty() { Law::read(text)?; }
        self.fingers.clear();
        // In the past the old program may be another one than now, but it is the one that counts.
        let s = Scroll::new(self.text(), text, go_on);
        Ok(self.turn(Turn { law: Some(s), ..Turn::default() }))
    }
    /// Whether the moment before the program began is still known.
    fn begun(&self) -> bool {
        self.mind().is_some_and(|m| self.holder(m.since).input_at(m.since).is_some_and(|i| i.law.is_some()))
    }
    /// The program that rules now, as it was written.
    pub fn text(&self) -> &str { self.mind().map_or("", |m| &m.law.program.source) }
    /// Changes the program from its very beginning: all that was done since is lived through again
    /// under the new law, in the same history.
    pub fn revise(&mut self, text: &str) -> Result<Acted, Fault> {
        Law::read(text)?;
        let Some(t) = self.mind().map(|m| m.since) else { return self.teach(text, false) };
        if !self.begun() { return self.teach(text, true) }
        let (a, now) = (self.many.active, self.goal.unwrap_or(self.tick()));
        self.fingers.clear();
        if self.many.cur().start() > t || self.many.lines.iter().any(|l| l.parent == Some(a) && l.born > t) {
            if !self.many.restart(t) { return Ok(Acted::Full) }
            return self.teach(text, false);
        }
        let line = self.many.cur_mut();
        line.seek(t);
        let s = Scroll::new(line.now.mind.as_ref().map_or("", |m| &m.law.program.source), text, false);
        // Later changes of the old text mean nothing in the new one, which contains them.
        line.rewrite(t, |k, i| Turn { law: (k == t).then(|| s.clone()), ..i.clone() });
        self.shadow = None;
        if self.lever < 0.0 { self.lever = DETENT }
        self.look_at(now.max(t + 1));
        Ok(Acted::Done)
    }
    /// About how long that would take, in milliseconds.
    pub fn toil(&self) -> f64 { self.mind().map_or(0.0, |m| self.tick().saturating_sub(m.since) as f64 * (price(self.now()) * self.now().substeps.max(1) as f64 + self.thought())) }
    /// What a program needs in a tick, about 25 nanoseconds a step on a telephone.
    fn thought(&self) -> f64 { self.mind().map_or(0.0, |m| (inf_script::RATION - m.machine.gas) as f64 * 25e-6) }
    #[cfg(test)]
    fn seek_for_tests(&mut self, t: u64) { self.many.cur_mut().seek(t) }
    /// Begins with a program at the moment at which the one before it began, or now if there was none.
    pub fn start(&mut self, text: &str) -> Result<Acted, Fault> {
        Law::read(text)?;
        if let Some(t) = self.mind().map(|m| m.since) {
            if !self.many.restart(t) { return Ok(Acted::Full) }
            self.twin = self.twin.filter(|t| *t != self.many.active);
            (self.goal, self.shadow) = (None, None);
            self.inside = self.within();
        }
        self.lever = DETENT;
        self.teach(text, false)
    }
    /// Back to the moment at which the program began, as if nothing had been done since.
    pub fn again(&mut self) -> bool {
        // The tick that began it stays. A universe that was sent in the middle of it begins there.
        let Some(t) = self.mind().map(|m| m.since + self.begun() as u64) else { return false };
        if !self.many.restart(t) { return false }
        self.twin = self.twin.filter(|t| *t != self.many.active);
        (self.goal, self.lever, self.shadow) = (None, DETENT, None);
        self.fingers.clear();
        self.inside = self.within();
        true
    }
    /// Tells the program about a finger. In the past this begins another history.
    pub fn touch(&mut self, f: Finger) -> Acted {
        if speed(self.lever) == 0.0 { return Acted::Done }
        let forked = self.past();
        if self.lever < 0.0 { self.lever = DETENT }
        self.goal = None;
        if forked && !self.split() { return Acted::Full }
        // Holding still is said once a tick.
        if f.what == 1 { self.fingers.retain(|g| g.what != 1) }
        if self.fingers.len() < 12 { self.fingers.push(f) }
        if forked { Acted::Forked } else { Acted::Done }
    }
    /// Tells the program how the device is held, one for upright.
    pub fn held(&mut self, down: V3) {
        let q = (down * 24.0).arr().map(|v| v.round() / 24.0);
        let v = v3(q[0], q[1], q[2]);
        if v != self.tilt && !self.past() { self.tilt = v; self.lean = Some(v) }
    }
    /// Leaves the known future behind and begins another one.
    fn split(&mut self) -> bool {
        let old = self.many.active;
        let Some(i) = self.many.fork() else { return false };
        self.many.lines[old].time.settle();
        self.many.switch(i);
        self.twin = Some(old);
        self.shadow = None;
        if let Some(g) = &mut self.gate && g.to as usize == i { self.gate = None }
        true
    }
    /// Steps into another history at the same moment, or at its end if it has not come that far.
    pub fn enter(&mut self, i: usize) {
        if i >= self.many.lines.len() || i == self.many.active { return }
        let (t, old) = (self.tick(), self.many.active);
        self.many.lines[old].time.settle();
        self.many.switch(i);
        self.many.cur_mut().seek(t);
        self.twin = Some(old);
        self.shadow = None;
        self.goal = None;
        self.inside.clear();
        if let Some(g) = &mut self.gate { g.to = old as u32 }
    }
    /// Forgets a history.
    pub fn drop_line(&mut self, i: usize) -> bool {
        if !self.many.prune(i) { return false }
        let fix = |k: usize| if k == i { None } else { Some(k - (k > i) as usize) };
        self.twin = self.twin.and_then(fix);
        self.gate = self.gate.and_then(|g| fix(g.to as usize).map(|k| Gate { to: k as u32, ..g }));
        self.shadow = None;
        true
    }
    /// Opens a door to another history, which is made if there is none.
    pub fn open_gate(&mut self, pos: V4, radius: f64) -> bool {
        let me = self.many.active;
        let to = match self.twin.filter(|t| *t != me) { Some(t) => t, None => match self.many.fork() { Some(t) => t, None => return false } };
        self.twin = Some(to);
        self.shadow = None;
        self.gate = Some(Gate { pos, radius, to: to as u32 });
        self.inside = self.within();
        true
    }
    fn within(&self) -> Vec<u32> { let Some(g) = self.gate else { return vec![] }; let c = self.now(); c.bodies.iter().filter(|b| c.laws.shape.nearest(b.pos - g.pos).len() < g.radius).map(|b| b.id).collect() }
    /// Sends bodies over to the twin, at the same place, the same moment and the same speed.
    pub fn send(&mut self, ids: &[u32]) -> bool {
        let Some(mut to) = self.twin.filter(|t| *t != self.many.active) else { return false };
        let bodies: Vec<Body> = self.now().bodies.iter().filter(|b| ids.contains(&b.id)).cloned().collect();
        if bodies.is_empty() || self.past() && !self.split() { return false }
        self.twin = Some(to);
        let t = self.tick();
        self.catch_up(to, u64::MAX);
        let l = &mut self.many.lines[to].time;
        if l.end() > t {
            // It has a future of its own already. What arrives makes another one.
            l.seek(t);
            let Some(n) = self.many.fork_from(to) else { return false };
            to = n;
            self.twin = Some(to);
            if let Some(g) = &mut self.gate { g.to = to as u32 }
        }
        self.shadow = None;
        self.many.lines[to].time.step(Turn::of(Cmd::Many(bodies.clone())));
        let me = self.many.cur_mut();
        me.settle();
        me.step(Turn { matter: Input { dt: 0.0, cmds: bodies.iter().map(|b| Cmd::Remove(b.id)).collect() }, ..Turn::default() });
        self.crossed.extend(bodies);
        true
    }
    /// Lets another history live up to our moment, at our pace. Returns whether it has arrived.
    fn catch_up(&mut self, i: usize, most: u64) -> bool {
        let (me, t) = (self.many.active, self.tick());
        if i == me { return true }
        let end = self.many.lines[i].time.end();
        if end >= t { return true }
        self.many.lines[i].time.seek(end);
        for k in end..t.min(end.saturating_add(most)) {
            let dt = self.many.lines[me].time.input_at(k).map_or(0.0, |i| i.matter.dt);
            self.many.lines[i].time.step(Turn { matter: Input { dt, cmds: vec![] }, ..Turn::default() });
        }
        self.many.lines[i].time.end() >= t
    }
    fn keep_twin(&mut self, ticks: u64) {
        let Some(i) = self.twin.filter(|t| *t < self.many.lines.len() && *t != self.many.active) else { self.twin = None; self.shadow = None; return };
        let t = self.tick();
        if !self.catch_up(i, ticks + 6) { return }
        let l = &self.many.lines[i].time;
        if l.tick == t { self.shadow = None } else if t >= l.start() { l.follow(&mut self.shadow, t) } else { self.shadow = None }
    }

    // ---- time ----------------------------------------------------------------------------------------
    /// One explicit step for a replay, experiment or script. Display refreshes
    /// use Clock::advance, which may group several such steps or none at all.
    pub fn live(&mut self, dt: f64) {
        self.clear_events();
        if self.goal.is_some() || (dt.is_finite() && dt > 0.0) { self.on(dt) }
        self.compare()
    }
    fn compare(&mut self) {
        let t = &self.many.lines[0].time;
        if let Some(s) = &mut self.seal && s.holds.is_none() && t.tick == s.tick { s.holds = Some(inf_spacetime::World::hash(&t.now) == s.hash) }
    }
    fn clear_events(&mut self) {
        self.happened.clear();
        self.crossed.clear();
        self.limited = false;
    }
    fn on(&mut self, dt: f64) {
        if let Some(g) = self.goal { return self.travel(g) }
        let v = speed(self.lever);
        if v == 0.0 { self.keep_twin(1); return }
        if v < 0.0 || self.past() {
            self.due += v.abs() * dt * 60.0;
            let k = self.due.floor();
            self.due -= k;
            let line = self.many.cur_mut();
            if v < 0.0 {
                let to = line.tick.saturating_sub(k as u64).max(line.start());
                line.seek(to);
                line.look_back(k as u32 + 1);
            } else {
                for _ in 0..(k as u64).min(40) { if !line.relive() { break } self.happened.extend(line.now.events.iter().cloned()) }
            }
            self.inside = self.within();
            self.keep_twin(k as u64);
            return;
        }
        // The present. A fixed input step and a stationary lever write the
        // same line repeatedly. Previously recorded variable steps still replay.
        let c = self.now();
        let beat = (dt * 240.0).round().clamp(1.0, 24.0) / 240.0;
        let want = self.rate * v * beat;
        // What a program needs comes on top.
        let n = ((COST[self.tier] - self.thought()).max(1.0) / price(c)).clamp(4.0, c.max_sub as f64) as u32;
        let can = if c.bodies.is_empty() { want } else { c.reach(n) };
        let step = if can < want { self.limited = true; m::pow(2.0, (m::log2(can) * 4.0).floor() / 4.0) } else { want };
        let line = self.many.cur_mut();
        line.settle();
        line.step(Turn { matter: Input { dt: step, cmds: vec![] }, fingers: std::mem::take(&mut self.fingers), law: None, lean: self.lean.take() });
        self.happened.extend(line.now.events.iter().cloned());
        if self.gate.is_some_and(|g| g.to as usize != self.many.active && (g.to as usize) < self.many.lines.len()) {
            let here = self.within();
            let new: Vec<u32> = here.iter().copied().filter(|i| !self.inside.contains(i)).collect();
            if new.is_empty() { self.inside = here } else {
                self.twin = self.gate.map(|g| g.to as usize);
                self.send(&new);
                self.inside = self.within();
            }
        }
        self.keep_twin(1);
    }
    /// A few ticks towards a moment that is far away.
    fn travel(&mut self, to: u64) {
        let most = (14.0 / (price(self.now()) * self.now().substeps.max(1) as f64 + self.thought())).clamp(4.0, 600.0) as u64;
        let line = self.many.cur_mut();
        let to = to.clamp(line.start(), line.end());
        if to <= line.tick { line.seek(to); line.look_back(8) } else { for _ in 0..most { if line.tick >= to || !line.relive() { break } } }
        if line.tick == to { self.goal = None }
        self.inside = self.within();
        self.keep_twin(most);
    }
    /// Shows another moment of this history. Near ones appear at once, far ones after a short flight.
    pub fn look_at(&mut self, t: u64) { self.goal = Some(t); self.live(0.0) }
    /// How far a flight through time has come.
    pub fn progress(&self) -> Option<f64> { let l = self.many.cur(); self.goal.filter(|g| *g > l.tick + 60).map(|g| l.tick as f64 / g.max(1) as f64) }

    // ---- laws ----------------------------------------------------------------------------------------
    pub fn set_laws(&mut self, l: Laws) -> Acted { if l == self.now().laws { return Acted::Done } self.act(Cmd::Laws(l)) }
    /// Gravity follows the way the device is held; `down` is its direction, one for upright.
    pub fn lean(&mut self, down: V3) {
        let q = (down * 12.0).arr().map(|v| v.round() / 12.0);
        let v = v3(q[0], q[1], q[2]);
        // Compare against the authoritative law in set_laws. After a
        // reset or a rewind a cached direction can describe a prior branch.
        if self.past() { return }
        // Strong enough to cross the picture in about two seconds.
        let k = self.recipe.scene().far / (self.rate * self.rate) * 0.35;
        let l = Laws { pull: (v * k).ext(0.0), ..self.now().laws.clone() };
        self.set_laws(l);
    }

    // ---- keeping and sending -------------------------------------------------------------------------
    pub fn save(&self, eye: &Eye) -> Vec<u8> {
        let mut w = Writer::new();
        self.recipe.enc(&mut w); self.unit.enc(&mut w); self.rate.enc(&mut w); self.gate.enc(&mut w); self.twin.map(|t| t as u32).enc(&mut w); self.pure.enc(&mut w); eye.enc(&mut w);
        self.many.store(&mut w);
        let mut s = Save::new(Kind::World);
        s.put(b"MANY", &w.buf);
        s.encode()
    }
    pub fn load(b: &[u8], tier: usize) -> Result<(World, Eye), DecodeError> {
        Self::restore(&Save::decode(b, &[])?, tier)
    }
    pub(crate) fn restore(s: &Save, tier: usize) -> Result<(World, Eye), DecodeError> {
        if s.kind != Kind::World { return Err(DecodeError::BadValue("宇宙")) }
        let b: Vec<u8> = s.get(b"MANY")?.ok_or(DecodeError::BadValue("宇宙"))?;
        let r = &mut Reader::new(&b);
        let recipe = Recipe::dec(r)?;
        if !recipe.sane() { return Err(DecodeError::BadValue("场景")) }
        let (unit, rate) = (Unit::dec(r)?, r.finite()?);
        let (gate, twin, pure): (Option<Gate>, Option<u32>, bool) = (Codec::dec(r)?, Codec::dec(r)?, Codec::dec(r)?);
        let eye = Eye::dec(r)?;
        if !validation::camera(&eye) || !validation::scale(unit,rate) || gate.is_some_and(|g|!g.pos.is_finite() || !g.radius.is_finite() || g.radius<=0.0) {
            return Err(DecodeError::BadValue("沙盒坐标"))
        }
        let far = recipe.scene().far;
        let many = Multiverse::fetch_checked(&Realm::new(Cosmos::new(0), far, rate, unit), r, EVERY, BUDGET[tier.min(3)], validation::state)?;
        let n = many.lines.len();
        if n > many.max || many.lines.iter().any(|l|!validation::history(l.time.log())) { return Err(DecodeError::BadValue("时间线")) }
        let mut w = World { many, unit, rate, gate: gate.filter(|g| (g.to as usize) < n), twin: twin.map(|t| t as usize).filter(|t| *t < n), pure, lever: 0.0, ..World::new(Recipe { grains: 0, ..recipe }, tier) };
        w.recipe = recipe;
        w.inside = w.within();
        Ok((w, eye))
    }
    /// The universe as a short text. Up to `most` characters its history is told from the
    /// beginning; longer ones keep only their present, without the particles.
    pub fn code(&self, eye: &Eye, most: usize) -> (String, bool) { self.code_at(self.tick(), None, eye, most) }
    /// The same at the moment at which its program begins: a game that someone else can play.
    pub fn game(&self, eye: &Eye, most: usize) -> (String, bool) { match self.mind().filter(|_| self.begun()) { Some(m) => self.code_at(m.since, Some(&m.law.program.source), eye, most), None => self.code(eye, most) } }
    fn code_at(&self, t: u64, text: Option<&str>, eye: &Eye, most: usize) -> (String, bool) {
        if self.pure {
            let mut s = Save::new(Kind::World);
            let mut log = self.many.whole();
            log.truncate(t);
            // The newest text, not the one it began with.
            if let Some(x) = text { let mut at = None; self.holder(t).follow(&mut at, t); log.push(Turn { law: Some(Scroll::new(at.as_ref().and_then(|a| a.1.mind.as_ref()).map_or("", |m| &m.law.program.source), x, false)), ..Turn::default() }) }
            if text.is_none() && t == self.tick() { s.put(b"SEAL", &(t, inf_spacetime::World::hash(&self.many.cur().now))) }
            s.put(b"TALE", &Tale { recipe: self.recipe, rate: self.rate, log, eye: *eye });
            let c = s.to_code();
            if c.len() <= most { return (c, true) }
        }
        let mut at = None;
        if t != self.tick() { self.holder(t).follow(&mut at, t) }
        let mut c = at.map_or_else(|| self.many.cur().now.clone(), |a| a.1);
        c.cosmos.dust.clear();
        // Its beginning is now.
        c.age = 0;
        if text.is_some() { c.mind = None } else if let Some(m) = &mut c.mind { m.since = 0 }
        let mut w = Writer::new();
        inf_spacetime::World::save(&c, &mut w);
        let mut s = Save::new(Kind::World);
        s.put(b"STIL", &(Recipe { grains: self.recipe.grains.min(20_000), ..self.recipe }, w.buf));
        s.put(b"SEEN", &(self.unit, self.rate, *eye));
        if let Some(x) = text { s.put(b"LAWS", &x.to_string()) }
        (s.to_code(), false)
    }
    /// The history that holds a moment of ours: the active one, or one that it grew from.
    fn holder(&self, t: u64) -> &Timeline<Realm> {
        let mut i = self.many.active;
        while self.many.lines[i].time.start() > t { match self.many.lines[i].parent { Some(p) => i = p, None => break } }
        &self.many.lines[i].time
    }
    pub fn from_save(s: &Save, tier: usize) -> Option<(World, Eye)> {
        if let Ok(Some(t)) = s.get::<Tale>(b"TALE") {
            if !t.recipe.sane() || !(1e-12..1e12).contains(&t.rate) || !validation::camera(&t.eye) || !validation::history(&t.log) || t.log.range().start != 0 { return None }
            let mut w = World::new(t.recipe, tier);
            w.rate = t.rate;
            w.many = Multiverse::new(Timeline::awaiting(t.recipe.realm(), t.log, EVERY, BUDGET[tier.min(3)]));
            w.seal = s.get::<(u64, u64)>(b"SEAL").ok().flatten().map(|(tick, hash)| Seal { tick, hash, holds: None });
            return Some((w, t.eye));
        }
        let (recipe, b) = s.get::<(Recipe, Vec<u8>)>(b"STIL").ok()??;
        let (unit, rate, eye) = s.get::<(Unit, f64, Eye)>(b"SEEN").ok()??;
        if !recipe.sane() || !(1e-12..1e12).contains(&rate) || !validation::camera(&eye) || !validation::scale(unit,rate) { return None }
        let c = <Realm as inf_spacetime::World>::load(&Realm::new(Cosmos::new(0), recipe.scene().far, rate, unit), &mut Reader::new(&b)).ok()?;
        if c.bodies.len() > 2000 || !validation::state(&c) { return None }
        let mut w = World::new(Recipe { grains: 0, ..recipe }, tier);
        (w.recipe, w.unit, w.rate, w.pure) = (recipe, unit, rate, false);
        w.many = Multiverse::new(Timeline::new(c, EVERY, BUDGET[tier.min(3)]));
        if let Ok(Some(x)) = s.get::<String>(b"LAWS") { w.teach(&x, false).ok()?; }
        Some((w, eye))
    }
}
struct Tale { recipe: Recipe, rate: f64, log: Log<Turn>, eye: Eye }
codec_struct!(Tale { recipe, rate, log, eye });

/// Where one looks from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub rot: Quat, /** Logarithm of the distance. */ pub lg: f64, /** The body that stays in the middle. */ pub focus: Option<u32>, /** The middle, or what is added to the body. */ pub at: V3, /** Position along the fourth axis. */ pub w: f64,
    /// What is left of the way after the middle has jumped.
    pub slide: V3, pub to: Option<f64>,
}
codec_struct!(Eye { rot, lg, focus, at, w, slide, to });
impl Eye {
    fn begin(r: &Recipe) -> Quat { Quat::axis_angle(V3::Y, 0.5) * Quat::axis_angle(V3::X, -r.scene().tilt) }
    /// Right, up and back of the view in which a scene opens.
    pub fn first(r: &Recipe) -> [V3; 3] { let q = Eye::begin(r); [q.rot(V3::X), q.rot(V3::Y), q.rot(V3::Z)] }
    pub fn new(r: &Recipe, c: &Cosmos) -> Eye {
        let s = r.scene();
        Eye { rot: Eye::begin(r), lg: m::log10(s.far), focus: s.watch.and_then(|i| c.bodies.get(i)).map(|b| b.id), at: V3::ZERO, w: 0.0, slide: V3::ZERO, to: None }
    }
    pub fn d(&self) -> f64 { m::pow(10.0, self.lg) }
    pub fn axes(&self) -> [V3; 3] { [self.rot.rot(V3::X), self.rot.rot(V3::Y), self.rot.rot(V3::Z)] }
    pub fn middle(&self, c: &Cosmos) -> V3 { self.focus.and_then(|i| c.get(i)).map_or(V3::ZERO, |b| b.pos.xyz()) + self.at + self.slide }
    pub fn eye(&self, c: &Cosmos) -> V3 { self.middle(c) + self.axes()[2] * self.d() }
    /// Puts something else into the middle, without a jump.
    pub fn follow(&mut self, id: Option<u32>, c: &Cosmos) {
        let old = self.middle(c);
        self.focus = id;
        self.at = if id.is_some() { V3::ZERO } else { old };
        self.slide = V3::ZERO;
        self.slide = old - self.middle(c);
    }
    pub fn turn(&mut self, x: f64, y: f64, z: f64) { self.rot = (self.rot * Quat::from_rotvec(v3(-y, -x, z))).norm() }
    /// `before` is where the middle was before time went on: when the body in focus is gone, one stays.
    pub fn settle(&mut self, c: &Cosmos, before: V3, dt: f64) {
        if let Some(i) = self.focus && c.get(i).is_none() {
            // Whatever swallowed it is close by.
            let near = c.bodies.iter().map(|b| ((b.pos.xyz() - before).len(), b.radius, b.id)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|n| n.0 < n.1 * 4.0 + self.d() * 0.2);
            self.focus = near.map(|n| n.2);
            self.at = if self.focus.is_some() { V3::ZERO } else { before };
            self.slide = V3::ZERO;
            self.slide = before - self.middle(c);
        }
        self.slide = self.slide * (1.0 - damp(5.0, dt));
        if let Some(t) = self.to { self.lg += (t - self.lg) * damp(4.5, dt); if (t - self.lg).abs() < 1e-3 { self.to = None } }
        self.lg = self.lg.clamp(-9.0, 5.5);
    }
    /// Where a point lies in the picture, in tangents of the angle, and how deep.
    pub fn see(&self, c: &Cosmos, p: V3) -> V3 { let v = p - self.eye(c); let [r, u, b] = self.axes(); let z = -v.dot(b); v3(v.dot(r) / z, v.dot(u) / z, z) }
    /// The point of the plane of the world under a place in the picture. Seen edge on, the plane
    /// facing the eye is used instead.
    pub fn point(&self, c: &Cosmos, at: [f64; 2]) -> V3 {
        let [r, u, b] = self.axes();
        let (eye, mid) = (self.eye(c), self.middle(c));
        let v = (r * at[0] + u * at[1] - b).norm();
        let flat = if v.y.abs() > 0.12 { (mid.y - eye.y) / v.y } else { -1.0 };
        if flat > 0.0 && flat < self.d() * 7.0 { let p = eye + v * flat; return v3(p.x, mid.y, p.z) }
        eye + v * (self.d() / v.dot(b * -1.0).max(1e-6))
    }
}

/// The pieces a hand can put into space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool { Make(BodyKind), Ring, Cloud, Galaxy, Stretch, Gate }
pub const TOOLS: [Tool; 11] = [Tool::Make(BodyKind::Star), Tool::Make(BodyKind::Gas), Tool::Make(BodyKind::Ocean), Tool::Make(BodyKind::Rock), Tool::Make(BodyKind::Ice), Tool::Make(BodyKind::Hole), Tool::Make(BodyKind::Neutron), Tool::Cloud, Tool::Galaxy, Tool::Stretch, Tool::Gate];
impl Tool {
    pub fn name(self) -> &'static str {
        match self { Tool::Make(k) => kind_name(k), Tool::Ring => "尘环", Tool::Cloud => "尘云", Tool::Galaxy => "星系", Tool::Stretch => "拉伸", Tool::Gate => "时间之门" }
    }
    /// The smallest, usual and largest size: suns, or units of length for what has no mass.
    pub fn range(self, far: f64, unit: &Unit) -> (f64, f64, f64) {
        let suns = |a: f64, b: f64, c: f64| (a / unit.sun, b / unit.sun, c / unit.sun);
        match self {
            Tool::Make(BodyKind::Star) => suns(0.09, 1.0, 60.0), Tool::Make(BodyKind::Gas) => suns(4e-5, 9.5e-4, 0.07), Tool::Make(BodyKind::Ocean) => suns(1e-7, 3e-6, 3e-5), Tool::Make(BodyKind::Rock) => suns(1e-9, 1e-6, 3e-5), Tool::Make(BodyKind::Ice) => suns(1e-9, 8e-6, 3e-5),
            Tool::Make(BodyKind::Neutron) => suns(1.1, 1.4, 2.2), Tool::Make(_) => if unit.sun > 1e6 { (0.001, 0.1, 10.0) } else { (3.0, 60.0, 2e5) },
            Tool::Cloud => (far * 0.03, far * 0.16, far * 0.5), Tool::Galaxy => (far * 0.05, far * 0.18, far * 0.5), Tool::Gate => (far * 0.03, far * 0.09, far * 0.3), _ => (0.5, 1.0, 2.0),
        }
    }
}
pub fn kind_name(k: BodyKind) -> &'static str { match k { BodyKind::Fragment => "碎块", BodyKind::Rock => "岩石行星", BodyKind::Ocean => "海洋行星", BodyKind::Ice => "冰冻行星", BodyKind::Gas => "气态巨星", BodyKind::Star => "恒星", BodyKind::Neutron => "中子星", BodyKind::Hole => "黑洞", BodyKind::Core => "星系之心" } }

/// What putting a thing at `p` and pulling the hand on to `q` does. A mere touch sends it round
/// whatever is heaviest there; a pull throws it.
pub fn make(w: &World, eye: &Eye, tool: Tool, size: f64, p: V3, pull: V3, seed: u32) -> Option<Cmd> {
    let c = w.now();
    let far = eye.d();
    let four = c.laws.dim == 4;
    let pos = p.ext(if four { eye.w } else { 0.0 });
    let base = c.dominant(pos, None).map_or(V4::ZERO, |b| b.vel);
    let thrown = pull.len() > far * 0.03;
    let vel = if thrown { base + (pull / (w.rate * 2.0)).ext(0.0) } else if c.bodies.is_empty() { V4::ZERO } else { c.circular(pos, if matches!(tool, Tool::Make(_)) { size } else { 0.0 }) };
    let vel = if vel.is_finite() { vel } else { base };
    Some(match tool {
        Tool::Make(k) => {
            // In the realm of galaxies a planet would be lost; there one sows hearts of galaxies.
            let mut b = Body::new(k, size, c.scale.max(1.0)).at(pos, vel);
            if k == BodyKind::Hole { b.radius = c.laws.schwarzschild(size) }
            if k == BodyKind::Star && c.scale > 20.0 { b.radius *= 0.3 }
            b.look = seed | 1;
            b.spin = m::TAU / (w.rate * 9.0);
            Cmd::Add(b)
        }
        Tool::Cloud => Cmd::Cloud { pos, vel, radius: size, spin: V4::Y * (0.35 * (c.field(pos, None).len() / size).sqrt()), count: GRAINS[w.tier] / 6, tint: [0x01C0_A890, 0x0190_B0E0, 0x01E0_9080, 0x01A0_D0B0][seed as usize % 4], seed: seed as u64 },
        Tool::Galaxy => {
            let up = eye.rot.rot(v3(0.25, 0.75, 0.55)).norm();
            Cmd::Galaxy { pos, vel, mass: size * 2.0 * if w.unit.sun > 1e6 { 1.0 } else { far * far / (w.rate * w.rate * 39.5) * 0.004 }, radius: size, axis: up.ext(0.0), count: GRAINS[w.tier] / 3, tint: [0x01A8_C4FF, 0x01FF_D9B0, 0x01C8_B0FF][seed as usize % 3], seed: seed as u64 }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::v4;
    use inf_spacetime::World as _;

    fn world(id: &str) -> World { World::new(Recipe::new(scenes::find(id).unwrap(), 3, 400), 0) }
    fn go(w: &mut World, n: usize) { for _ in 0..n { w.live(1.0 / 60.0) } }

    #[test]
    fn the_gravity_compass_replays_quantised_laws_without_sensor_packets() {
        let mut a = world("eight");
        let mut b = world("eight");
        let eye = Eye::new(&a.recipe, a.now());
        let mut base = a.now().laws.clone();
        base.pull = V4::ZERO;
        for (i, d) in [V3::X, -V3::Z, V3::Y, V3::ZERO, V3::Y].into_iter().enumerate() {
            // The pad and a slightly noisy reading lie in the same bin.
            a.lean(d);
            b.lean(d + V3::Z * 0.004);
            let size = a.save(&eye).len();
            for _ in 0..20 { a.lean(d); }
            assert_eq!(a.save(&eye).len(), size);
            go(&mut a, 12);
            go(&mut b, 12);
            assert_eq!(a.now().hash(), b.now().hash(), "pulse {i}");
        }
        let top = a.tick();
        let end = a.now().hash();
        let (mut loaded, _) = World::load(&a.save(&eye), 0).unwrap();
        loaded.look_at(14);
        let old = loaded.now().hash();
        loaded.lean(-V3::X);
        assert_eq!(loaded.now().hash(), old);
        assert_eq!(loaded.many.lines.len(), 1);
        loaded.look_at(top);
        assert_eq!(loaded.now().hash(), end);
        let last = a.now().laws.pull;
        a.set_laws(base);
        assert_eq!(a.now().laws.pull, V4::ZERO);
        a.lean(V3::Y);
        assert_eq!(a.now().laws.pull, last, "reapply after resetting laws");
    }
    #[test] fn time_runs_back_to_the_very_beginning() {
        let mut w = world("feast");
        let first = w.now().hash();
        let mut seen = vec![first];
        for _ in 0..300 { go(&mut w, 1); seen.push(w.now().hash()) }
        w.lever = -DETENT;
        for k in (0..300).rev() { go(&mut w, 1); assert_eq!((w.tick(), w.now().hash()), (k as u64, seen[k]), "{k}") }
        go(&mut w, 5);
        assert_eq!(w.now().hash(), first);
        // And forward again through the same moments, into the unknown.
        w.lever = DETENT;
        for k in 1..=300 { go(&mut w, 1); assert_eq!(w.now().hash(), seen[k]) }
        assert!(!w.past());
        go(&mut w, 10);
        assert_eq!(w.tick(), 310);
    }
    #[test] fn acting_in_the_past_keeps_the_old_future() {
        let mut w = world("eight");
        go(&mut w, 200);
        let end = w.now().hash();
        w.look_at(80);
        w.lever = -1.0;
        assert_eq!(w.act(Cmd::Add(Body::new(BodyKind::Star, 0.5, 5.0).at(V4::X * 4.0, V4::Z * -3.0))), Acted::Forked);
        assert_eq!((w.many.lines.len(), w.many.active, w.twin, w.lever), (2, 1, Some(0), DETENT));
        go(&mut w, 119);
        assert_eq!((w.tick(), w.now().bodies.len()), (200, 4));
        // The twin has been walking beside us, unchanged.
        assert_eq!(w.ghost().unwrap().hash(), end);
        // Beyond its recorded end it lives on.
        go(&mut w, 50);
        assert_eq!(w.ghost().unwrap().bodies.len(), 3);
        assert_eq!(w.many.lines[0].time.end(), 250);
        w.enter(0);
        assert_eq!((w.now().bodies.len(), w.tick(), w.twin), (3, 250, Some(1)));
        w.look_at(200);
        assert_eq!(w.now().hash(), end);
    }
    #[test] fn a_planet_flies_into_another_history() {
        let mut w = world("void");
        w.act(Cmd::Add(Body::new(BodyKind::Star, 1.0, 8.0)));
        w.act(Cmd::Add(Body::new(BodyKind::Gas, 1e-3, 8.0).at(V4::X, V4::Z * -m::TAU)));
        // A quarter of an orbit ahead of it.
        assert!(w.open_gate(v4(0.0, 0.0, -1.0, 0.0), 0.15));
        assert_eq!((w.many.lines.len(), w.gate.unwrap().to), (2, 1));
        // Over there the planet's place is empty, or it would run into itself.
        w.enter(1);
        assert_eq!(w.gate.unwrap().to, 0);
        w.act(Cmd::Remove(2));
        w.enter(0);
        let mut at = None;
        for _ in 0..200 { go(&mut w, 1); if at.is_none() && !w.crossed.is_empty() { at = Some((w.tick(), w.crossed[0].clone())) } }
        let (t, b) = at.expect("it went through");
        let other = &w.many.lines[1].time;
        assert_eq!((w.now().bodies.len(), other.now.bodies.len(), other.tick), (1, 2, w.tick()));
        assert_eq!((b.kind, b.mass), (BodyKind::Gas, 1e-3));
        assert!((b.pos - v4(0.0, 0.0, -1.0, 0.0)).len() < 0.16);
        // Both histories stand up to being lived through again.
        assert!(w.many.lines.iter().all(|l| l.time.verify()));
        // Going back to before the crossing, the planet is here again.
        w.look_at(t - 5);
        assert_eq!((w.now().bodies.len(), w.ghost().unwrap().bodies.len()), (2, 1));
        // Sending something into a moment that already has a future makes a third history.
        let star = w.now().bodies[0].id;
        assert!(w.send(&[star]));
        assert_eq!(w.many.lines.len(), 4);
        assert_eq!((w.now().bodies.len(), w.ghost().unwrap().bodies.len()), (1, 2));
    }
    #[test] fn a_history_travels_as_a_link() {
        let mut w = world("feast");
        let eye = Eye::new(&w.recipe, w.now());
        go(&mut w, 60);
        w.act(Cmd::Add(Body::new(BodyKind::Star, 3.0, 5.0).at(V4::Z * 2.0, V4::X * 30.0)));
        go(&mut w, 40);
        w.look_at(80);
        w.act(Cmd::Stretch { about: V4::ZERO, by: 1.2 });
        go(&mut w, 30);
        let (code, told) = w.code(&eye, 8000);
        assert!(told && code.len() < 1500, "{}", code.len());
        let (mut v, e) = World::from_save(&Save::from_code(&code, &[]).unwrap(), 0).unwrap();
        assert_eq!((e, v.tick(), v.many.cur().end()), (eye, 0, w.tick()));
        v.lever = 0.0;
        v.goal = Some(u64::MAX);
        for _ in 0..200 { v.live(0.02) }
        assert_eq!((v.tick(), v.now().hash()), (w.tick(), w.now().hash()));
        // The receiver's machine compares the end with what the sender has seen.
        assert_eq!(v.seal.unwrap().holds, Some(true));
        let (mut v, _) = World::from_save(&Save::from_code(&code, &[]).unwrap(), 0).unwrap();
        v.seal.as_mut().unwrap().hash ^= 1;
        for _ in 0..200 { v.live(0.02); if v.tick() < w.tick() { assert_eq!(v.seal.unwrap().holds, None) } }
        assert_eq!(v.seal.unwrap().holds, Some(false));
        // If there is no room for the tale, the present alone is sent.
        let (code, told) = w.code(&eye, 10);
        let (v, _) = World::from_save(&Save::from_code(&code, &[]).unwrap(), 0).unwrap();
        assert!(!told && v.now().dust.is_empty() && v.now().bodies == w.now().bodies);
    }
    #[test] fn everything_is_there_after_a_pause() {
        let mut w = world("eight");
        let eye = Eye::new(&w.recipe, w.now());
        go(&mut w, 100);
        w.look_at(50);
        w.act(Cmd::Burst(1));
        go(&mut w, 30);
        let b = w.save(&eye);
        let (mut v, e) = World::load(&b, 0).unwrap();
        assert_eq!((e, v.tick(), v.now().hash(), v.many.lines.len(), v.twin), (eye, w.tick(), w.now().hash(), 2, Some(0)));
        v.look_at(20);
        v.lever = DETENT;
        assert!(World::load(&b[..b.len() / 2], 0).is_err());
        v.enter(0);
        v.look_at(100);
        assert!(v.many.lines.iter().all(|l| l.time.verify()));
    }
    #[test] fn a_touch_sends_things_round_and_a_pull_throws_them() {
        let w = world("system");
        let eye = Eye::new(&w.recipe, w.now());
        let p = v3(2.0, 0.0, 0.0);
        let Some(Cmd::Add(b)) = make(&w, &eye, Tool::Make(BodyKind::Rock), 1e-6, p, V3::ZERO, 1) else { panic!() };
        let sun = &w.now().bodies[0];
        let (r, v) = ((b.pos - sun.pos).len(), (b.vel - sun.vel).len());
        assert!((v * v * r / (w.now().laws.big_g() * sun.mass) - 1.0).abs() < 0.05);
        // Something heavier than the sun makes the sun go round it.
        let Some(Cmd::Add(b)) = make(&w, &eye, Tool::Make(BodyKind::Hole), 60.0, p, V3::ZERO, 1) else { panic!() };
        let v = (b.vel - sun.vel).len();
        assert!((v * v * r / (w.now().laws.big_g() * (sun.mass + 60.0)) - 1.0).abs() < 0.05);
        let Some(Cmd::Add(b)) = make(&w, &eye, Tool::Make(BodyKind::Rock), 1e-6, p, V3::X, 1) else { panic!() };
        assert!((b.vel - sun.vel).x > 1.0);
    }
    #[test] fn the_hand_reaches_the_plane_under_it() {
        let w = world("system");
        let e = Eye::new(&w.recipe, w.now());
        for at in [[0.0, 0.0], [0.2, -0.3], [-0.25, 0.1]] {
            let p = e.point(w.now(), at);
            let s = e.see(w.now(), p);
            assert!((s.x - at[0]).abs() < 1e-9 && (s.y - at[1]).abs() < 1e-9 && (p.y - e.middle(w.now()).y).abs() < 1e-9);
        }
    }
}
