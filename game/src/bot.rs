//! A player made of code. It moves with the same inputs as a finger, so a level that it finishes
//! is proven to be possible; its recordings are also the hints that a future self can give.

use crate::{chamber::*, level::*, session::Session};
use inf_core::{V4, m};

/// One thing a player does: an input for a tick, or a journey into the past.
#[derive(Clone, Debug)]
pub enum Deed { Tick(Input), Back(u64, bool) }
pub struct Bot { pub s: Session, /** Everything done so far, for replaying it as a hint. */ pub log: Vec<Deed>, pub limit: u32 }
type Try = Result<(), String>;

/// Run a fresh solution using the public stage and the actual room simulator.
/// Only its input recording crosses the worker boundary.
pub fn record_lesson(i: usize) -> Option<Vec<u8>> {
    use crate::{levels, session::reel::{Reel, Source}};
    let stage = levels::STAGES.get(i)?;
    let mut bot = Bot::new(levels::build(stage));
    (stage.solve)(&mut bot).ok()?;
    if !bot.s.now().done { return None }
    // A solver may finish an ongoing walk or turn after crossing the
    // goal. Reapply its inputs independently up to the first winning tick.
    // This also rejects any solution that depended on unrecorded state.
    let source = Source::stage(i, None)?;
    let mut s = Session::new(source.level()?);
    drop(bot.s);
    for action in bot.log {
        match action {
            Deed::Tick(input) => s.step(input),
            Deed::Back(n, fork) => {
                let t = s.now().tick.checked_sub(n)?;
                if !s.leave(fork) { return None }
                s.watch(t);
                if !s.arrive() { return None }
            }
        }
        if s.now().done { return Reel::capture(&s, source)?.encode() }
    }
    None
}

/// Just behind an opening, which happens only when it leads straight on.
fn near2(g: &inf_spacetime::Gate, a: &Actor) -> bool { let l = g.local(a.eye()); l.z < -0.3 * a.size && l.z > -1.2 * a.size && g.inside(l, 0.0) }
fn unit(v: f64) -> i8 { (v.clamp(-1.0, 1.0) * 127.0).round() as i8 }

impl Bot {
    pub fn new(l: Level) -> Bot { Bot { s: Session::new(l), log: vec![], limit: 60 * 40 } }
    pub fn me(&self) -> &Actor { self.s.me().expect("somebody is here") }
    pub fn go(&mut self, i: Input) {
        self.log.push(Deed::Tick(i.clone()));
        self.s.step(i);
        #[cfg(test)]
        if std::env::var("TRACE").is_ok() {
            let c = self.s.now();
            for e in &c.events { if e.kind != What2::Step { println!("{:5} {:?} {} {:.2?}", c.tick, e.kind, e.space, e.pos.arr()) } }
            if c.tick % 60 == 0 { let a = self.me(); println!("{:5} me {} {:.2?} held {:?} bodies {:.2?}", c.tick, a.space, a.feet.arr(), a.held, c.bodies.iter().take(3).map(|b| (b.space, b.pos.arr())).collect::<Vec<_>>()) }
        }
    }
    pub fn wait(&mut self, ticks: u32) { for _ in 0..ticks { self.go(Input::default()) } }
    pub fn act(&mut self, a: Act) { self.go(Input { act: a, ..Input::default() }) }
    /// Angles from the present view to a point: right, up.
    fn bearing(&self, p: V4) -> (f64, f64) {
        let a = self.me();
        let l = a.frame.tmul_v(p - a.eye());
        (m::atan2(l.x, -l.z), m::atan2(l.y, (l.x * l.x + l.z * l.z).sqrt()) - a.pitch)
    }
    /// Turns the head towards a point.
    pub fn face(&mut self, p: V4) {
        for _ in 0..90 {
            let (y, u) = self.bearing(p);
            if y.abs() < 0.002 && u.abs() < 0.002 { return }
            let q = |v: f64| (v.clamp(-0.12, 0.12) / ANGLE).round() as i16;
            self.go(Input { look: [q(y), q(u)], ..Input::default() });
        }
    }
    /// Walks until `done` holds, steering by `to` every tick.
    fn steer(&mut self, what: &str, mut to: impl FnMut(&Actor) -> V4, mut done: impl FnMut(&Bot) -> bool) -> Try {
        for _ in 0..self.limit {
            if done(self) { return Ok(()) }
            let a = self.me();
            let d = to(a) - a.feet;
            let flat = d - a.up() * d.dot(a.up());
            let (x, z) = (flat.dot(a.frame.c[0]), -flat.dot(a.frame.c[2]));
            let l = (x * x + z * z).sqrt().max(1e-9);
            // Slow down close to the target, so that it is not overshot.
            let k = (l / (0.35 * a.size)).min(1.0);
            let yaw = m::atan2(x, z);
            let turn = if l > 0.5 * a.size { (yaw.clamp(-0.10, 0.10) / ANGLE).round() as i16 } else { 0 };
            let up = (-a.pitch).clamp(-0.05, 0.05);
            self.go(Input { walk: [unit(x / l * k), unit(z / l * k)], look: [turn, (up / ANGLE).round() as i16], ..Input::default() });
        }
        let a = self.me();
        Err(format!("{what}: still in space {} at {:?} after {} ticks", a.space, a.feet, self.limit))
    }
    /// Walks to a place in the present space.
    pub fn walk(&mut self, x: f64, z: f64) -> Try { self.walk4(x, z, 0.0) }
    pub fn walk4(&mut self, x: f64, z: f64, w: f64) -> Try {
        let sp = self.me().space;
        self.steer(&format!("walk to {x} {z} {w}"), |a| V4 { x, y: a.feet.y, z, w }, |b| { let a = b.me(); let d = V4 { x, y: a.feet.y, z, w } - a.feet; let l = a.frame.tmul_v(d); a.space != sp || (l.x * l.x + l.z * l.z).sqrt() < 0.09 * a.size.max(0.5) })?;
        if self.me().space != sp { return Err(format!("walk to {x} {z}: went through a gate into space {}", self.me().space)) }
        Ok(())
    }
    /// Walks into gate `g` and out of the other side.
    pub fn enter(&mut self, g: u16) -> Try {
        let gate = self.s.now().ar.net.gates[g as usize];
        if gate.link.is_none() { return Err(format!("gate {g} is closed")) }
        let from = (self.me().space, self.me().feet);
        if from.0 != gate.space { return Err(format!("gate {g} is in space {}, not {}", gate.space, from.0)) }
        let size = self.me().size;
        let mut near = false;
        let mut gone = false;
        let mut last = self.me().eye();
        self.steer(&format!("enter gate {g}"), |a| {
            let l = gate.local(a.feet + a.up() * a.size);
            if l.z < 1.6 * size && l.x.abs() < 0.12 * size && l.w.abs() < 0.12 * size { near = true }
            // Line up first, then walk straight in.
            let mut t = gate.pos + gate.out() * if near { -1.5 * size } else { 1.2 * size };
            if gate.half.z > 10.0 { t += gate.rot.c[3] * gate.rot.c[3].dot(a.feet - gate.pos) }
            t
        }, |b| { let a = b.me(); if a.space != from.0 || (a.eye() - last).len() > 0.6 * size || (a.size - size).abs() > 1e-6 || (near2(&gate, a) && b.s.now().local(from.0) == gate.space as usize) { gone = true } last = a.eye(); gone })
    }
    /// Taps on a point in the present space.
    pub fn tap(&mut self, p: V4) -> Try {
        self.face(p);
        let t = tap_at(self.me(), p).ok_or("the point is behind")?;
        self.go(Input { act: Act::Tap, tap: t, ..Input::default() });
        Ok(())
    }
    /// Takes a thing, walking up to it if needed.
    pub fn take(&mut self, id: u16) -> Try {
        let b = self.s.now().body(id).ok_or("no such thing")?.clone();
        if b.space != self.me().space { return Err(format!("thing {id} is in space {}", b.space)) }
        let r = b.shape.bound();
        let near = |bot: &Bot| { let a = bot.me(); (b.pos - a.feet - a.up() * (b.pos - a.feet).dot(a.up())).len() < 1.0 * a.size + r };
        self.steer(&format!("reach thing {id}"), |_| b.pos, near)?;
        let p = self.s.now().body(id).unwrap().pos;
        self.tap(p)?;
        if self.me().held != Some(id) { return Err(format!("could not take thing {id}")) }
        self.wait(20);
        Ok(())
    }
    /// Puts what is held down at a place on the floor.
    pub fn put(&mut self, p: V4) -> Try {
        let id = self.me().held.ok_or("nothing in hand")?;
        let s = self.me().size;
        let back = { let a = self.me(); let d = a.feet - p; let d = d - a.up() * d.dot(a.up()); d.norm() * (1.35 * s) };
        let t = p + back;
        self.steer("put down", |_| t, |b| { let a = b.me(); let d = t - a.feet; (d - a.up() * d.dot(a.up())).len() < 0.12 * a.size })?;
        self.face(p + self.me().up() * (0.35 * s));
        for _ in 0..90 {
            let b = self.s.now().body(id).ok_or("it is gone")?;
            let d = b.pos - p;
            let d = d - self.me().up() * d.dot(self.me().up());
            if d.len() < 0.25 * s { break }
            // Lean towards the spot until the thing is above it.
            let a = self.me();
            let l = a.frame.tmul_v(d * -1.0);
            self.go(Input { walk: [unit(l.x * 0.9 / s), unit(-l.z * 0.9 / s)], ..Input::default() });
        }
        self.act(Act::Drop);
        self.wait(45);
        Ok(())
    }
    /// Turns the slice until the unseen direction is `ana` or its opposite.
    pub fn turn(&mut self, ana: V4) -> Try {
        let a = self.me();
        let hid = a.frame.c[3];
        if hid.dot(ana).abs() > 1.0 - 1e-9 { return Ok(()) }
        // Look along the axis that stays visible either way.
        let f = [V4::X, V4::Z, V4::W].into_iter().find(|v| v.dot(ana).abs() < 0.5 && v.dot(hid).abs() < 0.5).ok_or("no axis to look along")?;
        let f = if f.dot(a.frame.c[2]) > 0.0 { f * -1.0 } else { f };
        let e = a.eye();
        self.face(e + f);
        let q = if self.me().frame.c[0].dot(ana) > 0.0 { -1.0 } else { 1.0 };
        for _ in 0..200 {
            if self.me().frame.c[3].dot(ana).abs() > 0.99 { break }
            self.go(Input { turn: (q * 0.05 / ANGLE) as i16, ..Input::default() });
        }
        self.wait(30);
        let c = self.me().frame.c[3].dot(ana).abs();
        if c > 1.0 - 1e-9 { Ok(()) } else { Err(format!("turned only to {c}")) }
    }
    /// Goes back in time by some ticks and arrives there.
    pub fn back(&mut self, ticks: u64, fork: bool) -> Try {
        let t = self.s.tl.tick.checked_sub(ticks).ok_or("before the beginning")?;
        if !self.s.leave(fork) { return Err("cannot leave".into()) }
        self.s.watch(t);
        if !self.s.arrive() { return Err("cannot arrive".into()) }
        self.log.push(Deed::Back(ticks, fork));
        self.go(Input::default());
        Ok(())
    }
    /// Waits until a signal is on or off.
    pub fn until(&mut self, what: &str, mut f: impl FnMut(&Chamber) -> bool) -> Try {
        for _ in 0..self.limit { if f(self.s.now()) { return Ok(()) } self.go(Input::default()) }
        Err(format!("waited in vain for {what}"))
    }
    pub fn finish(&mut self) -> Try {
        let g = self.s.level().goal;
        if self.s.now().local(self.me().space) != g.space as usize { return Err(format!("the goal is in space {}, not {}", g.space, self.me().space)) }
        self.steer("reach the goal", |_| g.pos, |b| b.s.now().done)
    }
}
