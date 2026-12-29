//! Portable, replayable journeys through a chamber.
//!
//! A visitor sends a bounded history of their controls. Even the future
//! discarded by a fork is replayed. No imported poses, collisions, links,
//! actor IDs or cached geometry are ever installed in the physics engine.
mod cue;
pub use cue::{Cue, Move};
use super::Session;
use crate::{
    chamber::{Act, Cmd, Input, LAWS},
    draft::Plan,
    explore::quest,
    level::{Level, power},
    levels,
};
use inf_core::{
    Codec, Reader, Writer,
    save::{Kind, Save},
};
use inf_spacetime::{World, time::Log};

const FORMAT: u16 = 1;
const CAP: usize = 1 << 20;
pub const TICKS: u64 = 60 * 60 * 10;
const RUNS: usize = 18_000;
const COMMANDS: u64 = 4096;
const LIVES: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Stage { id: String, law: Option<u8> },
    Maze { seed: u64, run: u32 },
    Drawing(Box<Plan>),
}

pub fn maze(seed: u64, run: u32) -> Level {
    let size = match run {
        0 => [3, 3, 2],
        1 => [4, 3, 2],
        2 => [4, 4, 2],
        3 => [4, 4, 3],
        4 => [5, 4, 3],
        5..8 => [5, 5, 3],
        _ => [6, 6, 4],
    };
    levels::maze_level(seed, size).0
}

impl Source {
    pub fn stage(i: usize, law: Option<u8>) -> Option<Self> {
        let from = levels::STAGES.get(i)?;
        if law.is_some_and(|l| {
            quest::LAWS
                .get(l as usize)
                .is_none_or(|l| !l.rooms.contains(&i))
        }) {
            return None;
        }
        Some(Self::Stage {
            id: from.id.into(),
            law,
        })
    }
    pub fn number(&self) -> Option<usize> {
        let Self::Stage { id, .. } = self else {
            return None;
        };
        levels::STAGES.iter().position(|s| s.id == id)
    }
    pub fn level(&self) -> Option<Level> {
        let l = match self {
            Self::Stage { law, .. } => {
                let i = self.number()?;
                Self::stage(i, *law)?;
                levels::build(&levels::STAGES[i])
            }
            Self::Maze { seed, run } if *run < 1_000_000 => maze(*seed, *run),
            Self::Drawing(p) => p.level().ok()?,
            _ => return None,
        };
        l.fault().is_none().then_some(l)
    }
    fn write(&self, s: &mut Save) {
        match self {
            Self::Stage { id, law } => s.put(b"ROOM", &(id.clone(), *law)),
            Self::Maze { seed, run } => s.put(b"MAZE", &(*seed, *run)),
            Self::Drawing(p) => s.put(b"PLAN", &p.save(false).encode()),
        }
    }
    fn read(s: &Save) -> Option<Self> {
        if let Some(d) = s.raw(b"ROOM") {
            if d.len() > 128 {
                return None;
            }
            let (id, law) = s.get(b"ROOM").ok()??;
            Some(Self::Stage { id, law })
        } else if s.raw(b"MAZE").is_some() {
            let (seed, run) = s.get(b"MAZE").ok()??;
            Some(Self::Maze { seed, run })
        } else if s.raw(b"PLAN")?.len() <= 2048 {
            let drawing: Vec<u8> = s.get(b"PLAN").ok()??;
            Some(Self::Drawing(Box::new(Plan::from_bytes(&drawing)?)))
        } else {
            None
        }
    }
}

/// A single life starts on the local time axis of the room. Each preceding
/// run ends where its player left time, even when the new life is a fork.
#[derive(Clone, Debug)]
struct Segment {
    fork: bool,
    actions: Log<Input>,
}

#[derive(Clone, Debug)]
pub(super) struct Recording {
    segments: Vec<Segment>,
    ticks: u64,
    runs: usize,
    commands: u64,
}

impl Recording {
    pub(super) fn new() -> Self {
        Self {
            segments: vec![Segment {
                fork: false,
                actions: Log::new(0),
            }],
            ticks: 0,
            runs: 0,
            commands: 0,
        }
    }

    pub(super) fn step(&mut self, t: u64, input: &Input) -> bool {
        let current = &mut self.segments.last_mut().unwrap().actions;
        if self.ticks >= TICKS || t != current.range().end || input.cmds.len() > 16 {
            return false;
        }
        self.commands += input.cmds.len() as u64;
        if self.commands > COMMANDS {
            return false;
        }
        self.ticks += 1;
        let before = current.runs();
        current.push(input.clone());
        self.runs += current.runs() - before;
        self.runs <= RUNS
    }

    pub(super) fn arrive(&mut self, t: u64, fork: bool) -> bool {
        if self.segments.len() >= LIVES || t >= self.segments.last().unwrap().actions.range().end {
            return false;
        }
        self.segments.push(Segment {
            fork,
            actions: Log::new(t),
        });
        true
    }

    fn end(&self) -> u64 {
        self.segments.last().unwrap().actions.range().end
    }

    pub(super) fn store(&self) -> Option<Vec<u8>> {
        let mut w = Writer::new();
        w.uint(self.segments.len() as u64);
        for span in &self.segments {
            w.bool(span.fork);
            span.actions.enc(&mut w);
        }
        (w.buf.len() <= CAP).then_some(w.buf)
    }

    pub(super) fn read(raw: &[u8], level: &Level, expected: u64) -> Option<Self> {
        if raw.len() > CAP {
            return None;
        }
        let mut r = Reader::new(raw);
        let n = r.len(4).ok()?;
        if !(1..=LIVES.min(level.lives as usize)).contains(&n) {
            return None;
        }
        let mut recording = Self {
            segments: Vec::with_capacity(n),
            ticks: 0,
            runs: 0,
            commands: 0,
        };
        for i in 0..n {
            let fork = r.bool().ok()?;
            let actions: Log<Input> = Log::dec(&mut r).ok()?;
            let range = actions.range();
            if range.end > TICKS
                || (i == 0 && (range.start != 0 || fork))
                || (i > 0 && (range.start >= recording.end() || level.powers & power::REWIND == 0))
                || (fork && level.powers & power::FORK == 0)
            {
                return None;
            }
            recording.ticks += range.end - range.start;
            recording.runs += actions.runs();
            if recording.ticks > TICKS || recording.runs > RUNS {
                return None;
            }
            {
                let mut runs = actions.iter().peekable();
                while let Some((t, input)) = runs.next() {
                    let until = runs.peek().map_or(range.end, |next| next.0);
                    if input.cmds.len() > 16 || !input.cmds.iter().all(|cmd| legal(level, cmd)) {
                        return None;
                    }
                    recording.commands += (until - t) * input.cmds.len() as u64;
                    if recording.commands > COMMANDS {
                        return None;
                    }
                }
            }
            recording.segments.push(Segment { fork, actions });
        }
        (r.left() == 0 && recording.end() == expected).then_some(recording)
    }
}

fn legal(l: &Level, cmd: &Cmd) -> bool {
    let gate =
        |i: u16| l.powers & power::FOLD != 0 && l.portals.get(i as usize).is_some_and(|g| g.free);
    match *cmd {
        Cmd::Law(k, v) => {
            l.powers & power::LAWS != 0
                && LAWS
                    .get(k as usize)
                    .is_some_and(|&(_, a, b)| (a..=b).contains(&v))
        }
        Cmd::Sew(a, b) => a != b && gate(a) && gate(b),
        Cmd::Unsew(a) => gate(a),
        Cmd::Strike(i) => crate::chime::Score::parse(l).is_some_and(|s| s.accepts(i)),
        Cmd::Survey(i) => crate::survey::stations(l).is_some_and(|s| (i as usize) < s.len()),
    }
}

#[derive(Clone, Debug)]
pub struct Reel {
    source: Source,
    recording: Recording,
    tick: u64,
    hash: u64,
    won: bool,
}

impl Reel {
    /// A small time ruler drawn from the actual controls. A band contains
    /// the strongest motion in it, a dimension turn and a single action bit.
    pub fn marks(&self) -> [(u8, bool, bool); 96] {
        let mut bands = [(0u8, false, false); 96];
        let index = |t: u64| (t * 96 / self.ticks().max(1)).min(95) as usize;
        let mut start = 0;
        for segment in &self.recording.segments {
            let span = segment.actions.range();
            let mut runs = segment.actions.iter().peekable();
            while let Some((t, input)) = runs.next() {
                let end = runs.peek().map_or(span.end, |s| s.0);
                let first = index(start + *t - span.start);
                let last = index(start + end - span.start - 1);
                let strength = input
                    .walk
                    .iter()
                    .chain(&input.tilt)
                    .map(|v| v.unsigned_abs())
                    .max()
                    .unwrap_or(0);
                let turn = input
                    .look
                    .iter()
                    .map(|v| (v.unsigned_abs() / 18).min(127) as u8)
                    .max()
                    .unwrap_or(0);
                for band in &mut bands[first..=last] {
                    band.0 = band.0.max(strength).max(turn);
                    band.1 |= input.turn != 0;
                    band.2 |= input.act != Act::None || !input.cmds.is_empty();
                }
            }
            start += span.end - span.start;
        }
        bands
    }
    pub fn available(s: &Session) -> bool {
        s.outside.is_none()
            && s.recording
                .as_ref()
                .is_some_and(|r| r.ticks > 0 && r.end() == s.tl.tick)
    }
    /// Elapsed inputs before each change of life, distinct from the local room clock.
    pub fn cuts(&self) -> impl Iterator<Item = (u64, bool)> + '_ {
        self.recording.segments.windows(2).scan(0, |elapsed, pair| {
            let span = pair[0].actions.range();
            *elapsed += span.end - span.start;
            Some((*elapsed, pair[1].fork))
        })
    }
    pub fn capture(s: &Session, source: Source) -> Option<Self> {
        let r = s.recording.as_ref()?;
        if !Self::available(s) || source.level()?.ne(s.level()) {
            return None;
        }
        Some(Self {
            source,
            recording: r.clone(),
            tick: s.tl.tick,
            hash: s.now().hash(),
            won: s.now().done,
        })
    }

    pub fn source(&self) -> &Source {
        &self.source
    }
    pub fn ticks(&self) -> u64 {
        self.recording.ticks
    }
    pub fn moment(&self) -> u64 {
        self.tick
    }
    pub fn turns(&self) -> usize {
        self.recording.segments.len() - 1
    }
    pub fn forks(&self) -> usize {
        self.recording.segments.iter().filter(|s| s.fork).count()
    }
    pub fn claimed_win(&self) -> bool {
        self.won
    }
    pub fn encode(&self) -> Option<Vec<u8>> {
        let mut s = Save::new(Kind::Replay);
        s.put(b"REEL", &FORMAT);
        self.source.write(&mut s);
        s.put(b"STOP", &(self.tick, self.hash, self.won));
        s.chunks
            .push((inf_core::save::tag(b"TAKE"), self.recording.store()?));
        let bytes = s.encode();
        (bytes.len() <= CAP && Self::read(&bytes).is_some()).then_some(bytes)
    }

    /// Validate every action and bound the work before any simulation.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > CAP {
            return None;
        }
        let s = Save::bounded(bytes, &[], CAP).ok()?;
        if s.kind != Kind::Replay || s.chunks.len() != 4 || s.get::<u16>(b"REEL").ok()?? != FORMAT {
            return None;
        }
        let source = Source::read(&s)?;
        let level = source.level()?;
        let (tick, hash, won) = s.get(b"STOP").ok()??;
        let recording = Recording::read(s.raw(b"TAKE")?, &level, tick)?;
        if recording.ticks == 0 {
            return None;
        }
        Some(Self {
            source,
            recording,
            tick,
            hash,
            won,
        })
    }
    pub fn start(self) -> Option<Projection> {
        let session = Session::new(self.source.level()?);
        Some(Projection {
            reel: self,
            session,
            segment: 0,
            elapsed: 0,
            verified: false,
        })
    }
}

pub struct Projection {
    reel: Reel,
    session: Session,
    segment: usize,
    elapsed: u64,
    verified: bool,
}

impl Projection {
    pub fn segment(&self) -> usize {
        self.segment
    }
    pub fn reel(&self) -> &Reel {
        &self.reel
    }
    pub fn session(&self) -> &Session {
        &self.session
    }
    pub fn elapsed(&self) -> u64 {
        self.elapsed
    }
    pub fn verified(&self) -> bool {
        self.verified
    }
    pub fn take(self) -> Session {
        self.session
    }

    /// Run a bounded part. A backwards jump consumes one unit too. This
    /// lets the player stop between batches and devices schedule by frame.
    pub fn advance(&mut self, budget: usize) -> Result<bool, &'static str> {
        const INVALID: &str = "记录与房间不符";
        if self.verified {
            return Ok(true);
        }
        for _ in 0..budget {
            let here = &self.reel.recording.segments[self.segment];
            let t = self.session.tl.tick;
            if t < here.actions.range().end {
                let action = here.actions.at(t).ok_or(INVALID)?;
                self.session.step(action.clone());
                self.elapsed += 1;
            } else if let Some(next) = self.reel.recording.segments.get(self.segment + 1) {
                if !self.session.leave(next.fork) {
                    return Err(INVALID);
                }
                self.session.watch(next.actions.range().start);
                if !self.session.arrive() {
                    return Err(INVALID);
                }
                self.segment += 1;
            } else {
                let c = self.session.now();
                if self.elapsed != self.reel.ticks()
                    || c.tick != self.reel.tick
                    || c.done != self.reel.won
                    || c.hash() != self.reel.hash
                {
                    return Err("重演终点与原记录不符");
                }
                self.verified = true;
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests;
