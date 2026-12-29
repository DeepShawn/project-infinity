//! One visit to a chamber: its history, and travelling in it.

use crate::{chamber::*, level::*};
use inf_core::{Codec, DecodeError, Reader, Writer, save::{Kind, Save}};
use inf_physics::rigid::Rigid;
use inf_spacetime::{Timeline, World, time::Log};
use std::sync::Arc;

pub mod reel;
use reel::Recording;

/// Someone who has stepped out of time and watches it from outside.
#[derive(Clone)]
pub struct Outside { /** The moment that was left. */ pub from: u64, pub actor: Actor, pub cargo: Option<(Rigid, Tag)>, branch: Option<Arc<Branch>> }

pub struct Session {
    pub tl: Timeline<Chamber>,
    pub outside: Option<Outside>,
    recording: Option<Recording>,
    /// The tick before the present one, for drawing between ticks.
    pub before: Option<Chamber>,
}
const EVERY: u32 = 45;
const BUDGET: usize = 6 << 20;

impl Session {
    pub fn new(level: Level) -> Session { Session { tl: Timeline::new(Chamber::new(Arc::new(level)), EVERY, BUDGET), outside: None, before: None, recording: Some(Recording::new()) } }
    pub fn now(&self) -> &Chamber { &self.tl.now }
    pub fn level(&self) -> &Level { &self.tl.now.level }
    /// The one through whose eyes the room is seen.
    pub fn me(&self) -> Option<&Actor> { self.outside.as_ref().map(|o| &o.actor).or_else(|| self.tl.now.me()) }
    pub fn step(&mut self, i: Input) {
        if self.recording.as_mut().is_some_and(|r| !r.step(self.tl.tick, &i)) {
            self.recording = None;
        }
        self.outside = None;
        self.before = Some(self.tl.now.clone());
        self.tl.step(i);
    }
    /// Steps out of time.
    pub fn leave(&mut self, fork: bool) -> bool {
        if self.outside.is_some() { return true }
        let c = &self.tl.now;
        if c.level.powers & power::REWIND == 0 || c.lives.len() >= c.level.lives as usize { return false }
        let Some(a) = c.me().cloned() else { return false };
        let cargo = a.held.filter(|_| c.level.powers & power::CARRY != 0).and_then(|h| c.bodies.iter().position(|b| b.id == h)).map(|k| (c.bodies[k].clone(), c.tags[k]));
        let branch = (fork && c.level.powers & power::FORK != 0).then(|| Arc::new(c.branch(c.sheet_of(a.space))));
        self.outside = Some(Outside { from: self.tl.tick, actor: a, cargo, branch });
        self.before = None;
        true
    }
    /// Looks at another moment without changing anything.
    pub fn watch(&mut self, t: u64) {
        let Some(o) = &self.outside else { return };
        let t = t.min(o.from);
        let lives = self.tl.now.lives.clone();
        self.tl.seek(t);
        self.tl.now.lives = lives;
        self.tl.now.events.clear();
    }
    /// Returns to the moment that was left.
    pub fn give_up(&mut self) {
        let Some(o) = &self.outside else { return };
        let t = o.from;
        self.watch(t);
        self.outside = None;
        self.tl.settle();
    }
    /// Steps back into time at the moment being watched. Who one was goes on as an echo.
    pub fn arrive(&mut self) -> bool {
        let Some(o) = self.outside.take() else { return false };
        let t = self.tl.tick;
        if t >= o.from { return false }
        let id = o.actor.life as usize;
        let mut lives = (*self.tl.now.lives).clone();
        let start = lives[id].start;
        // A fork takes the place of the past self; otherwise that self goes on as an echo.
        let end = if o.branch.is_some() { t.max(start) } else { o.from };
        if self.recording.as_mut().is_some_and(|r| !r.arrive(t, o.branch.is_some())) {
            self.recording = None;
        }
        let mut log = Log::new(start);
        for i in self.tl.track(start..end) { log.push(i) }
        lives[id].track = Some(Arc::new(log));
        lives[id].took = o.cargo.is_some() && o.branch.is_none();
        let mut actor = Actor { held: None, thread: None, reach: inf_core::Sim4::ID, ..o.actor };
        let n = self.tl.now.places() as u16;
        // An echo can arrive before the parallel sheet it stepped from
        // existed. Its feet, safe point and cargo need a real destination.
        let destination = |sp: u16| if o.branch.is_some() || self.tl.now.sheet_of(sp) >= self.tl.now.sheets.len() { sp % n } else { sp };
        actor.space = destination(actor.space);
        actor.safe.space = destination(actor.safe.space);
        let cargo = o.cargo.map(|(b, tag)| (Rigid { space: destination(b.space), ..b }, Tag { debt: o.branch.is_none().then_some(id as u32), ..tag }));
        lives.push(Life { start: t, actor, cargo, branch: o.branch, track: None, took: false });
        self.tl.settle();
        self.tl.now.lives = Arc::new(lives);
        true
    }
    /// Seconds one can go back.
    pub fn depth(&self) -> f64 { self.tl.tick as f64 * DT }

    // ---- keeping a visit ---------------------------------------------------------------------------

    /// Everything needed to go on later: the level, all lives, and the present.
    pub fn store(&self) -> Save {
        self.encode_visit(&self.tl.now, self.tl.tick, self.outside.is_none())
    }

    /// A suspended visit resumes at the last committed tick. The player
    /// browsing its past must keep the same preview, cargo and fork choice.
    pub fn bookmark(&self) -> Save {
        let Some(o) = &self.outside else { return self.store() };
        let mut at = None;
        self.tl.follow(&mut at, o.from);
        let (tick, mut anchor) = at.expect("an existing departure on this timeline");
        anchor.lives = self.tl.now.lives.clone();
        anchor.events.clear();
        self.encode_visit(&anchor, tick, true)
    }

    fn encode_visit(&self, c: &Chamber, tick: u64, record: bool) -> Save {
        let mut s = Save::new(Kind::Replay);
        s.put(b"LEVL", &*c.level);
        let mut w = Writer::new();
        w.uint(c.lives.len() as u64);
        for l in c.lives.iter() {
            l.start.enc(&mut w);
            l.actor.enc(&mut w);
            l.cargo.enc(&mut w);
            l.branch.as_deref().cloned().enc(&mut w);
            l.took.enc(&mut w);
            w.bool(l.track.is_some());
            let t = match &l.track { Some(t) => (**t).clone(), None => { let mut g = Log::new(l.start); for i in self.tl.track(l.start..tick) { g.push(i) } g } };
            let r = t.range();
            w.uint(r.end);
            w.uint(t.runs() as u64);
            let mut k = r.start;
            while k < r.end { let x = t.at(k).unwrap(); let mut n = 1; while k + n < r.end && t.at(k + n) == Some(x) { n += 1 } w.uint(n); x.enc(&mut w); k += n }
        }
        s.chunks.push((inf_core::save::tag(b"LIVE"), w.buf));
        let mut w = Writer::new();
        c.save(&mut w);
        s.chunks.push((inf_core::save::tag(b"NOW_"), w.buf));
        if record && let Some(raw) = self.recording.as_ref().and_then(Recording::store) {
            s.chunks.push((inf_core::save::tag(b"TAKE"), raw));
        }
        s
    }
    pub fn restore(s: &Save) -> Result<Session, DecodeError> {
        let bad = |m| DecodeError::BadValue(m);
        if s.kind != Kind::Replay { return Err(bad("记录")) }
        let level: Level = s.get(b"LEVL")?.ok_or(bad("关卡"))?;
        if let Some(f) = level.fault() { return Err(bad(f)) }
        let mut first = Chamber::new(Arc::new(level));
        let mut r = Reader::new(s.raw(b"LIVE").ok_or(bad("经历"))?);
        let n = r.len(8)?;
        if n == 0 || n > first.level.lives as usize { return Err(bad("人数")) }
        let mut lives = vec![];
        let mut last = Log::new(0);
        let mut total = 0;
        for index in 0..n {
            let (start, actor, cargo) = (u64::dec(&mut r)?, Actor::dec(&mut r)?, Option::<(Rigid, Tag)>::dec(&mut r)?);
            let (branch, took, over, end, runs) = (Option::<Branch>::dec(&mut r)?.map(Arc::new), r.bool()?, r.bool()?, r.uint()?, r.len(4)?);
            if branch.as_ref().is_some_and(|b| !first.built.chime.sane(&b.sheet, first.level.lasers.len())) {
                return Err(bad("分支时钟"))
            }
            const LIMIT: u64 = 60 * 60 * 60 * 12;
            if end < start || end > LIMIT || over != (index + 1 < n) || (index == 0 && start != 0)
                || actor.life as usize > index || runs as u64 > end - start {
                return Err(bad("时刻"))
            }
            total += end - start;
            if total > LIMIT { return Err(bad("过长")) }
            let mut t = Log::new(start);
            for _ in 0..runs {
                let k = r.uint()?;
                if k == 0 || k > end - t.range().end { return Err(bad("时刻")) }
                let x = Input::dec(&mut r)?;
                if x.cmds.len() > 128 { return Err(bad("指令")) }
                for _ in 0..k { t.push(x.clone()) }
            }
            if t.range().end != end { return Err(bad("时刻")) }
            if !over { last = t.clone() }
            lives.push(Life { start, actor, cargo, branch, track: over.then(|| Arc::new(t)), took });
        }
        if r.left() != 0 { return Err(bad("经历")) }
        first.lives = Arc::new(lives);
        let mut state = Reader::new(s.raw(b"NOW_").ok_or(bad("现在"))?);
        let now = first.load(&mut state)?;
        if state.left() != 0 { return Err(bad("现在")) }
        let recording = s.raw(b"TAKE").and_then(|raw| Recording::read(raw, &first.level, now.tick));
        let r = last.range();
        if r.end != now.tick { return Err(bad("时刻")) }
        let inputs = (0..r.start).map(|_| Input::default()).chain(r.map(|t| last.at(t).unwrap().clone()));
        let tl = Timeline::resume(first, inputs, now, EVERY, BUDGET);
        Ok(Session { tl, outside: None, before: None, recording })
    }
}
