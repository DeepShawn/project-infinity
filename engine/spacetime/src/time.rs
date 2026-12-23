//! Time as something you can hold.
//!
//! A [`Timeline`] never stores every state. It keeps the input of every tick (a few bytes) and a
//! full snapshot now and then; any moment is rebuilt by loading the snapshot before it and
//! simulating forward. Because the simulations are deterministic, the rebuilt state equals the
//! original bit for bit, which [`Timeline::verify`] checks. Snapshots are stored as differences
//! from a keyframe, and old ones are thinned out so that memory stays within a budget.

use inf_core::{Codec, DecodeError, Reader, Writer, codec};

/// A deterministic simulation that can be put away and taken out again.
pub trait World: Clone {
    type Input: Codec + Clone + PartialEq;
    fn tick(&mut self, input: &Self::Input);
    /// Writes the state that changes. Shared, immutable data (the level) stays behind.
    fn save(&self, w: &mut Writer);
    /// Rebuilds a state written by `save`, borrowing the immutable data from `self`.
    fn load(&self, r: &mut Reader) -> Result<Self, DecodeError>;
    fn hash(&self) -> u64;
}

#[derive(Clone, Debug)]
enum Snap { Key(Vec<u8>), Delta { key: u64, bytes: Vec<u8> } }
impl Snap { fn len(&self) -> usize { match self { Snap::Key(b) => b.len(), Snap::Delta { bytes, .. } => bytes.len() } } }

/// Inputs with runs folded together: holding the stick still for a second costs one entry.
#[derive(Clone, Debug)]
pub struct Log<I> { runs: Vec<(u64, I)>, start: u64, end: u64 }
impl<I: Clone + PartialEq> Log<I> {
    pub fn new(start: u64) -> Self { Log { runs: Vec::new(), start, end: start } }
    pub fn push(&mut self, i: I) {
        if self.runs.last().is_none_or(|r| r.1 != i) { self.runs.push((self.end, i)) }
        self.end += 1;
    }
    /// The input that led from tick `t` to `t + 1`.
    pub fn at(&self, t: u64) -> Option<&I> {
        if t < self.start || t >= self.end { return None }
        let k = self.runs.partition_point(|r| r.0 <= t);
        Some(&self.runs[k - 1].1)
    }
    pub fn truncate(&mut self, t: u64) {
        let t = t.max(self.start);
        if t >= self.end { return }
        self.runs.truncate(self.runs.partition_point(|r| r.0 < t));
        self.end = t;
    }
    pub fn range(&self) -> core::ops::Range<u64> { self.start..self.end }
    pub fn runs(&self) -> usize { self.runs.len() }
}

#[derive(Clone)]
pub struct Timeline<W: World> {
    pub now: W,
    pub tick: u64,
    log: Log<W::Input>,
    snaps: Vec<(u64, Snap)>,
    every: u64,
    budget: usize,
    cache: Vec<(u64, W)>,
}

/// Every this many snapshots, one is stored whole.
const KEY_EVERY: usize = 16;

impl<W: World> Timeline<W> {
    pub fn new(w: W, every: u32, budget: usize) -> Self { Self::starting_at(w, 0, every, budget) }
    pub fn starting_at(w: W, tick: u64, every: u32, budget: usize) -> Self {
        let mut t = Timeline { now: w, tick, log: Log::new(tick), snaps: Vec::new(), every: every.max(1) as u64, budget, cache: Vec::new() };
        t.snapshot();
        t
    }
    /// Puts a history back together from its first state, every input since, and the last state.
    pub fn resume(first: W, inputs: impl IntoIterator<Item = W::Input>, now: W, every: u32, budget: usize) -> Self {
        let mut t = Self::new(first, every, budget);
        for i in inputs { t.log.push(i) }
        t.now = now;
        t.tick = t.log.end;
        if t.tick > 0 { t.snapshot() }
        t
    }
    pub fn start(&self) -> u64 { self.log.start }
    /// The last tick that has been lived through; later than `tick` while looking back.
    pub fn end(&self) -> u64 { self.log.end }
    pub fn input_at(&self, t: u64) -> Option<&W::Input> { self.log.at(t) }
    pub fn snapshots(&self) -> usize { self.snaps.len() }
    pub fn log_runs(&self) -> usize { self.log.runs() }
    /// Bytes held by snapshots.
    pub fn bytes(&self) -> usize { self.snaps.iter().map(|s| s.1.len()).sum() }

    fn snapshot(&mut self) {
        let mut w = Writer::new();
        self.now.save(&mut w);
        let last_key = self.snaps.iter().rposition(|s| matches!(s.1, Snap::Key(_)));
        let snap = match last_key {
            Some(k) if self.snaps.len() - k < KEY_EVERY => {
                let Snap::Key(kb) = &self.snaps[k].1 else { unreachable!() };
                let d = codec::delta(kb, &w.buf);
                if d.len() * 4 < w.buf.len() * 3 { Snap::Delta { key: self.snaps[k].0, bytes: d } } else { Snap::Key(w.buf) }
            }
            _ => Snap::Key(w.buf),
        };
        self.snaps.push((self.tick, snap));
        if self.bytes() > self.budget { self.thin() }
    }
    /// Drops every other old snapshot. The first and the recent ones stay, so rewinding a little
    /// is instant and rewinding far costs more simulation, never a wrong answer.
    fn thin(&mut self) {
        let n = self.snaps.len();
        let keep_from = n.saturating_sub(KEY_EVERY * 2);
        let needed: Vec<u64> = self.snaps.iter().filter_map(|s| if let Snap::Delta { key, .. } = s.1 { Some(key) } else { None }).collect();
        let mut i = 0;
        let mut odd = false;
        self.snaps.retain(|s| {
            let k = i;
            i += 1;
            if k == 0 || k >= keep_from { return true }
            if matches!(s.1, Snap::Key(_)) { return needed.binary_search(&s.0).is_ok() || k % 2 == 0 }
            odd = !odd;
            odd
        });
    }
    /// Lives through one tick. If the present is not the end of the log, what came after is lost.
    pub fn step(&mut self, input: W::Input) {
        if self.tick < self.log.end { self.forget_future() }
        self.now.tick(&input);
        self.log.push(input);
        self.tick += 1;
        if self.tick % self.every == 0 { self.snapshot() }
    }
    fn forget_future(&mut self) {
        let t = self.tick;
        self.log.truncate(t);
        self.snaps.retain(|s| s.0 <= t);
        self.cache.retain(|c| c.0 <= t);
    }
    fn restore(&self, i: usize) -> W {
        let bytes = match &self.snaps[i].1 {
            Snap::Key(b) => b.clone(),
            Snap::Delta { key, bytes } => {
                let k = self.snaps.iter().find(|s| s.0 == *key).expect("keyframe of a delta");
                let Snap::Key(kb) = &k.1 else { unreachable!() };
                codec::undelta(kb, bytes).expect("own delta")
            }
        };
        self.now.load(&mut Reader::new(&bytes)).expect("own snapshot")
    }
    /// The state at any lived tick. Scrubbing backwards is cheap: one stretch between snapshots
    /// is simulated once and then read from a cache.
    pub fn state_at(&mut self, t: u64) -> W {
        let t = t.clamp(self.log.start, self.log.end);
        if let Ok(i) = self.cache.binary_search_by_key(&t, |c| c.0) { return self.cache[i].1.clone() }
        let i = self.snaps.partition_point(|s| s.0 <= t) - 1;
        let (mut k, mut w) = (self.snaps[i].0, self.restore(i));
        self.cache.clear();
        self.cache.push((k, w.clone()));
        while k < t {
            w.tick(self.log.at(k).expect("logged input"));
            k += 1;
            if t - k < 240 { self.cache.push((k, w.clone())) } else { self.cache.clear() }
        }
        w
    }
    /// Moves the present to `t` without forgetting what follows, for pausing and looking back.
    pub fn seek(&mut self, t: u64) {
        let t = t.clamp(self.log.start, self.log.end);
        if t != self.tick { self.now = self.state_at(t); self.tick = t }
    }
    /// The inputs lived between two ticks, for an echo to live through again.
    pub fn track(&self, r: core::ops::Range<u64>) -> Vec<W::Input> { r.filter_map(|t| self.log.at(t).cloned()).collect() }
    /// Re-simulates everything from the first snapshot and compares it with the present.
    pub fn verify(&self) -> bool {
        let mut w = self.restore(0);
        for t in self.log.start..self.tick { match self.log.at(t) { Some(i) => w.tick(i), None => return false } }
        w.hash() == self.now.hash()
    }
    /// Releases the scrub cache once looking back is over.
    pub fn settle(&mut self) { self.cache = Vec::new() }
}

/// One history among several, with the moment it split from its parent.
#[derive(Clone)]
pub struct Line<W: World> { pub time: Timeline<W>, pub parent: Option<usize>, pub born: u64 }

/// Parallel histories. Changing the past does not overwrite it: it grows another branch.
#[derive(Clone)]
pub struct Multiverse<W: World> { pub lines: Vec<Line<W>>, pub active: usize, pub max: usize }
impl<W: World> Multiverse<W> {
    pub fn new(t: Timeline<W>) -> Self { Multiverse { lines: vec![Line { time: t, parent: None, born: 0 }], active: 0, max: 8 } }
    pub fn cur(&self) -> &Timeline<W> { &self.lines[self.active].time }
    pub fn cur_mut(&mut self) -> &mut Timeline<W> { &mut self.lines[self.active].time }
    /// Splits the active history at its present. The new line shares nothing mutable with the
    /// old one; the old one stays exactly as it was and can be entered again.
    pub fn fork(&mut self) -> Option<usize> {
        if self.lines.len() >= self.max { return None }
        let c = self.cur();
        let t = Timeline::starting_at(c.now.clone(), c.tick, c.every as u32, c.budget);
        let born = c.tick;
        self.lines.push(Line { time: t, parent: Some(self.active), born });
        Some(self.lines.len() - 1)
    }
    pub fn switch(&mut self, i: usize) -> bool { if i < self.lines.len() { self.active = i; true } else { false } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::{Rng, StateHasher};

    /// A chaotic toy world: any lost bit of state shows up within a few ticks.
    #[derive(Clone, Debug, PartialEq)]
    struct Toy { p: Vec<f64>, v: Vec<f64>, rng: Rng, broken: bool }
    impl Toy { fn new() -> Self { Toy { p: (0..64).map(|i| i as f64 * 0.7).collect(), v: vec![0.0; 64], rng: Rng::new(5), broken: false } } }
    impl World for Toy {
        type Input = i64;
        fn tick(&mut self, i: &i64) {
            for k in 0..self.p.len() {
                let q = self.p[(k + 1) % self.p.len()];
                self.v[k] = self.v[k] * 0.99 + (q - self.p[k]) * 0.03 + *i as f64 * 1e-3;
                self.p[k] += self.v[k];
            }
            if self.rng.chance(0.05) { let k = self.rng.below(64) as usize; self.v[k] += self.rng.gauss() }
            if *i == 9 { self.broken = true }
        }
        fn save(&self, w: &mut Writer) { self.p.enc(w); self.v.enc(w); self.rng.enc(w); self.broken.enc(w) }
        fn load(&self, r: &mut Reader) -> Result<Self, DecodeError> { Ok(Toy { p: Codec::dec(r)?, v: Codec::dec(r)?, rng: Codec::dec(r)?, broken: Codec::dec(r)? }) }
        fn hash(&self) -> u64 { let mut h = StateHasher::new(); h.f64s(&self.p).f64s(&self.v).u64(self.rng.state).u64(self.broken as u64); h.finish() }
    }
    fn run(t: &mut Timeline<Toy>, n: u64, r: &mut Rng, all: &mut Vec<u64>) {
        for _ in 0..n { t.step(r.below(3) as i64 - 1); all.push(t.now.hash()) }
    }

    #[test] fn every_past_moment_is_restored_exactly() {
        let mut t = Timeline::new(Toy::new(), 30, 1 << 20);
        let (mut r, mut h) = (Rng::new(1), vec![Toy::new().hash()]);
        run(&mut t, 2000, &mut r, &mut h);
        for k in [0u64, 1, 29, 30, 31, 777, 1999, 2000] { assert_eq!(t.state_at(k).hash(), h[k as usize], "tick {k}") }
        for k in (1500..1900).rev() { t.seek(k); assert_eq!(t.now.hash(), h[k as usize]) }
        assert!(t.verify());
    }
    #[test] fn rewinding_and_acting_replaces_the_future() {
        let mut t = Timeline::new(Toy::new(), 30, 1 << 20);
        let (mut r, mut h) = (Rng::new(2), vec![Toy::new().hash()]);
        run(&mut t, 500, &mut r, &mut h);
        t.seek(200);
        assert_eq!(t.end(), 500, "looking back forgets nothing");
        t.step(9);
        assert_eq!((t.tick, t.end()), (201, 201));
        assert!(t.now.broken);
        t.seek(200);
        assert!(!t.now.broken, "what was broken is whole again");
        assert_eq!(t.now.hash(), h[200]);
        assert!(t.verify());
    }
    #[test] fn memory_stays_near_the_budget_and_old_moments_survive() {
        let mut t = Timeline::new(Toy::new(), 10, 40_000);
        let (mut r, mut h) = (Rng::new(3), vec![Toy::new().hash()]);
        run(&mut t, 6000, &mut r, &mut h);
        assert!(t.bytes() < 90_000, "{} bytes in {} snapshots", t.bytes(), t.snapshots());
        for k in [0u64, 123, 3456, 5999] { assert_eq!(t.state_at(k).hash(), h[k as usize]) }
    }
    #[test] fn branches_are_independent() {
        let mut m = Multiverse::new(Timeline::new(Toy::new(), 30, 1 << 20));
        let mut r = Rng::new(4);
        for _ in 0..100 { m.cur_mut().step(r.below(3) as i64) }
        let at = m.cur().now.hash();
        let b = m.fork().unwrap();
        for _ in 0..50 { m.cur_mut().step(1) }
        let a_end = m.cur().now.hash();
        m.switch(b);
        assert_eq!(m.cur().now.hash(), at);
        for _ in 0..50 { m.cur_mut().step(-1) }
        assert_ne!(m.cur().now.hash(), a_end);
        m.switch(0);
        assert_eq!(m.cur().now.hash(), a_end);
        assert!(m.lines.iter().all(|l| l.time.verify()));
    }
    #[test] fn the_input_log_folds_runs() {
        let mut l = Log::new(10);
        for i in 0..100 { l.push(i / 25) }
        assert_eq!(l.runs(), 4);
        assert_eq!((l.at(10), l.at(34), l.at(35), l.at(109), l.at(110), l.at(9)), (Some(&0), Some(&0), Some(&1), Some(&3), None, None));
        l.truncate(35);
        assert_eq!((l.runs(), l.at(34), l.at(35)), (1, Some(&0), None));
    }
}
