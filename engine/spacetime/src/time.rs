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
    /// About how many bytes a copy takes, which decides how many are kept at hand.
    fn weight(&self) -> usize { 4096 }
}
/// Bytes of copies kept for looking back smoothly.
const NEAR: usize = 24 << 20;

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
    /// Append a branch up to its fork, without expanding even a very long
    /// stretch of identical input. Adjacent matching runs at a seam coalesce.
    fn append_until(&mut self, other: &Self, to: u64) {
        let stop = to.clamp(other.start, other.end);
        let base = self.end;
        for (at, input) in other.runs.iter().take_while(|r| r.0 < stop) {
            if self.runs.last().is_none_or(|r| &r.1 != input) {
                self.runs.push((base + (at - other.start), input.clone()));
            }
        }
        self.end = base + (stop - other.start);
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
    /// The same record, with every input from tick `from` on seen through `f`.
    pub fn change(&mut self, from: u64, mut f: impl FnMut(u64, &I) -> I) {
        let old = std::mem::take(&mut self.runs);
        let out = &mut self.runs;
        let mut put = |t: u64, i: I| if out.last().is_none_or(|r: &(u64, I)| r.1 != i) { out.push((t, i)) };
        for (k, (t, i)) in old.iter().enumerate() {
            let to = old.get(k + 1).map_or(self.end, |r| r.0);
            if *t < from { put(*t, i.clone()) }
            if to <= from { continue }
            // The first one stands alone, even if the next ones were the same.
            let a = (*t).max(from);
            put(a, f(a, i));
            if a == from && from + 1 < to { put(from + 1, f(from + 1, i)) }
        }
    }
    pub fn range(&self) -> core::ops::Range<u64> { self.start..self.end }
    pub fn runs(&self) -> usize { self.runs.len() }
    /// The runs as (first tick, input).
    pub fn iter(&self) -> impl Iterator<Item = &(u64, I)> { self.runs.iter() }
}
impl<I: Codec + Clone + PartialEq> Codec for Log<I> {
    fn enc(&self, w: &mut Writer) {
        self.start.enc(w);
        self.end.enc(w);
        w.uint(self.runs.len() as u64);
        let mut last = self.start;
        for (t, i) in &self.runs { w.uint(t - last); i.enc(w); last = *t }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        let (start, end) = (u64::dec(r)?, u64::dec(r)?);
        let n = r.len(1)?;
        let mut at = start;
        let mut runs = Vec::with_capacity(n.min(65536));
        for k in 0..n {
            let by = r.uint()?;
            // The first run starts with the log, and no two begin together.
            if (k == 0) != (by == 0) { return Err(DecodeError::BadValue("时间")) }
            at = at.checked_add(by).ok_or(DecodeError::BadValue("时间"))?;
            runs.push((at, I::dec(r)?));
        }
        if end < start || runs.is_empty() != (end == start) || (!runs.is_empty() && at >= end) { return Err(DecodeError::BadValue("时间")) }
        Ok(Log { runs, start, end })
    }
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
    /// The stretch before the one in `cache`, worked out while time runs backwards.
    before: Vec<(u64, W)>,
}

/// Every this many snapshots, one is stored whole.
const KEY_EVERY: usize = 16;

impl<W: World> Timeline<W> {
    pub fn new(w: W, every: u32, budget: usize) -> Self { Self::starting_at(w, 0, every, budget) }
    pub fn starting_at(w: W, tick: u64, every: u32, budget: usize) -> Self {
        let mut t = Timeline { now: w, tick, log: Log::new(tick), snaps: Vec::new(), every: every.max(1) as u64, budget, cache: Vec::new(), before: Vec::new() };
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
    /// A history that has been recorded but not lived through yet.
    pub fn awaiting(first: W, log: Log<W::Input>, every: u32, budget: usize) -> Self { let mut t = Self::starting_at(first, log.start, every, budget); t.log = log; t }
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
    /// Changes what was put in from tick `t` on and stands at `t` again. The rest is still recorded
    /// and can be lived through anew, with other consequences.
    pub fn rewrite(&mut self, t: u64, f: impl FnMut(u64, &W::Input) -> W::Input) {
        self.seek(t);
        let t = self.tick;
        self.log.change(t, f);
        self.snaps.retain(|s| s.0 <= t);
        self.settle();
    }
    /// What was recorded after this moment never happened.
    pub fn forget(&mut self) { if self.tick < self.log.end { self.forget_future() } }
    fn forget_future(&mut self) {
        let t = self.tick;
        self.log.truncate(t);
        self.snaps.retain(|s| s.0 <= t);
        self.cache.clear();
        self.before.clear();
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
        if self.before.first().is_some_and(|b| b.0 <= t) && self.cache.first().is_some_and(|c| t < c.0) {
            self.look_back(u32::MAX);
            self.cache = std::mem::take(&mut self.before);
            if let Ok(i) = self.cache.binary_search_by_key(&t, |c| c.0) { return self.cache[i].1.clone() }
        }
        self.before.clear();
        let i = self.snaps.partition_point(|s| s.0 <= t) - 1;
        let (mut k, mut w) = (self.snaps[i].0, self.restore(i));
        self.cache.clear();
        self.cache.push((k, w.clone()));
        let keep = self.keep();
        while k < t {
            w.tick(self.log.at(k).expect("logged input"));
            k += 1;
            if t - k < keep { self.cache.push((k, w.clone())) } else { self.cache.clear() }
        }
        w
    }
    fn keep(&self) -> u64 { (NEAR / self.now.weight().max(1)).clamp(4, 240) as u64 }
    /// Works on the stretch before the one that is being looked at, `n` ticks at a time, so that
    /// time can run backwards without a stumble at every snapshot.
    pub fn look_back(&mut self, n: u32) {
        let Some(first) = self.cache.first().map(|c| c.0) else { return };
        if first <= self.log.start { return }
        if self.before.is_empty() {
            let i = self.snaps.partition_point(|s| s.0 < first) - 1;
            if first - self.snaps[i].0 > self.keep() { return }
            self.before.push((self.snaps[i].0, self.restore(i)));
        }
        for _ in 0..n {
            let (k, w) = self.before.last().unwrap();
            if k + 1 >= first { break }
            let (k, mut w) = (*k, w.clone());
            w.tick(self.log.at(k).expect("logged input"));
            self.before.push((k + 1, w));
        }
    }
    /// One tick along the recorded future, for watching it again. Returns false at its end.
    pub fn relive(&mut self) -> bool {
        let Some(i) = self.log.at(self.tick) else { return false };
        self.now.tick(i);
        self.tick += 1;
        // Histories that came from a file have no snapshots yet.
        if self.tick % self.every == 0 && self.snaps.last().is_none_or(|s| s.0 < self.tick) { self.snapshot() }
        true
    }
    /// Moves a copy along this history: a small step forward costs just that step.
    pub fn follow(&self, at: &mut Option<(u64, W)>, t: u64) {
        let t = t.clamp(self.log.start, self.log.end);
        if !at.as_ref().is_some_and(|(k, _)| *k <= t && t - *k <= self.every) {
            let i = self.snaps.partition_point(|s| s.0 <= t) - 1;
            *at = Some((self.snaps[i].0, self.restore(i)));
        }
        let (k, w) = at.as_mut().unwrap();
        while *k < t { w.tick(self.log.at(*k).expect("logged input")); *k += 1 }
    }
    pub fn log(&self) -> &Log<W::Input> { &self.log }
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
    pub fn settle(&mut self) { self.cache = Vec::new(); self.before = Vec::new() }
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
    pub fn fork(&mut self) -> Option<usize> { self.fork_from(self.active) }
    pub fn fork_from(&mut self, i: usize) -> Option<usize> {
        if self.lines.len() >= self.max { return None }
        let c = &self.lines.get(i)?.time;
        let t = Timeline::starting_at(c.now.clone(), c.tick, c.every as u32, c.budget);
        let born = c.tick;
        self.lines.push(Line { time: t, parent: Some(i), born });
        Some(self.lines.len() - 1)
    }
    /// Goes back to `t` for good: what the active line lived through afterwards never happened. If
    /// it only began later, it grows anew out of the line it came from; if others grew out of it
    /// since, it stays for their sake and a new one is made. Returns false if there are too many.
    pub fn restart(&mut self, t: u64) -> bool {
        let a = self.active;
        let needed = self.lines.iter().any(|l| l.parent == Some(a) && l.born > t);
        let mut i = a;
        while self.lines[i].time.start() > t { match self.lines[i].parent { Some(p) => i = p, None => break } }
        if i == a && !needed { let c = self.cur_mut(); c.seek(t); c.forget(); c.settle(); return true }
        if needed && self.lines.len() >= self.max { return false }
        let from = &self.lines[i].time;
        let mut at = None;
        from.follow(&mut at, t);
        let Some((t, w)) = at else { return false };
        let line = Line { time: Timeline::starting_at(w, t, from.every as u32, from.budget), parent: Some(i), born: t };
        if needed { self.lines.push(line); self.active = self.lines.len() - 1 } else { self.lines[a] = line }
        true
    }
    /// Everything that was done from the very beginning to the present of the active line.
    pub fn whole(&self) -> Log<W::Input> {
        let mut path = vec![(self.active, self.cur().tick)];
        while let Some(p) = self.lines[path[path.len() - 1].0].parent { let born = self.lines[path[path.len() - 1].0].born; path.push((p, born)) }
        let mut out = Log::new(self.lines[path[path.len() - 1].0].time.start());
        for (i, to) in path.into_iter().rev() { out.append_until(self.lines[i].time.log(), to) }
        out
    }
    pub fn switch(&mut self, i: usize) -> bool { if i < self.lines.len() { self.active = i; true } else { false } }
    /// Forgets a line that nothing has grown from. The first one stays.
    pub fn prune(&mut self, i: usize) -> bool {
        if i == 0 || i >= self.lines.len() || i == self.active || self.lines.iter().any(|l| l.parent == Some(i)) { return false }
        self.lines.remove(i);
        if self.active > i { self.active -= 1 }
        for l in &mut self.lines { if let Some(p) = &mut l.parent && *p > i { *p -= 1 } }
        true
    }
    /// Writes every history: where each began, all that was done, and where it stands.
    pub fn store(&self, w: &mut Writer) {
        w.uint(self.active as u64);
        w.uint(self.lines.len() as u64);
        for l in &self.lines {
            w.uint(l.parent.map_or(0, |p| p as u64 + 1));
            l.born.enc(w);
            let t = &l.time;
            t.log.enc(w);
            t.tick.enc(w);
            for s in [&t.restore(0), &t.now] { let mut b = Writer::new(); s.save(&mut b); b.buf.enc(w) }
        }
    }
    /// Reads what `store` wrote. `like` lends the parts that never change.
    pub fn fetch(like: &W, r: &mut Reader, every: u32, budget: usize) -> Result<Self, DecodeError> {
        Self::fetch_checked(like, r, every, budget, |_| true)
    }
    /// Validate both the original and the current states before either is
    /// accepted as an internal keyframe. Each world sets its own limits.
    pub fn fetch_checked(like: &W, r: &mut Reader, every: u32, budget: usize, valid: impl Fn(&W) -> bool) -> Result<Self, DecodeError> {
        let bad = DecodeError::BadValue("时间线");
        let (active, n) = (usize::dec(r)?, usize::dec(r)?);
        if n == 0 || n > 64 || active >= n { return Err(bad) }
        let mut lines: Vec<Line<W>> = Vec::with_capacity(n);
        for i in 0..n {
            let parent = match usize::dec(r)? { 0 => None, p if p <= i => Some(p - 1), _ => return Err(bad) };
            let born = u64::dec(r)?;
            let log: Log<W::Input> = Codec::dec(r)?;
            let tick = u64::dec(r)?;
            let mut state = || -> Result<W, DecodeError> { let b: Vec<u8> = Codec::dec(r)?; like.load(&mut Reader::new(&b)) };
            let (first, now) = (state()?, state()?);
            if tick < log.start || tick > log.end || log.end > (1 << 52) || !valid(&first) || !valid(&now) { return Err(bad) }
            if let Some(p) = parent {
                let ancestor = &lines[p].time;
                if born != log.start || !(ancestor.start()..=ancestor.end()).contains(&born) { return Err(bad) }
            }
            let mut t = Timeline::starting_at(first, log.start, every, budget);
            t.log = log;
            if tick > t.tick { t.now = now; t.tick = tick; t.snapshot() }
            lines.push(Line { time: t, parent, born });
        }
        Ok(Multiverse { lines, active, max: 8 })
    }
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
        for k in (1000..1450).rev() { t.seek(k); t.look_back(2); assert_eq!(t.now.hash(), h[k as usize]) }
        for k in [990u64, 1100, 960, 959, 958, 700] { t.seek(k); t.look_back(1); assert_eq!(t.now.hash(), h[k as usize]) }
        assert!(t.verify());
    }
    #[test] fn a_rewritten_past_is_as_if_it_had_always_been_so() {
        for from in [0u64, 1, 57, 499] {
            let mut t = Timeline::new(Toy::new(), 30, 1 << 20);
            let (mut r, mut h) = (Rng::new(8), vec![]);
            run(&mut t, 500, &mut r, &mut h);
            let old: Vec<i64> = (0..500).map(|k| *t.input_at(k).unwrap()).collect();
            // One word is said at the first moment, and from the next on everything is the other way round.
            let new = |k: u64, i: &i64| if k < from { *i } else if k == from { 7 } else { -i };
            t.rewrite(from, |k, i| new(k, i));
            assert_eq!((t.tick, t.end()), (from, 500));
            let mut other = Timeline::new(Toy::new(), 30, 1 << 20);
            for (k, i) in old.iter().enumerate() { assert_eq!(t.input_at(k as u64), Some(&new(k as u64, i)), "tick {k}, from {from}"); other.step(new(k as u64, i)) }
            while t.relive() {}
            assert_eq!((t.tick, t.now.hash()), (500, other.now.hash()));
            assert!(t.verify() && t.log_runs() == other.log_runs());
        }
    }
    #[test] fn a_line_can_begin_anew_without_harming_its_children() {
        let mut t = Timeline::new(Toy::new(), 30, 1 << 20);
        let (mut r, mut h) = (Rng::new(3), vec![Toy::new().hash()]);
        run(&mut t, 100, &mut r, &mut h);
        let mut m = Multiverse::new(t);
        // Nobody depends on what came after: the same line goes on from there.
        assert!(m.restart(40));
        assert_eq!((m.lines.len(), m.cur().tick, m.cur().end(), m.cur().now.hash()), (1, 40, 40, h[40]));
        for _ in 0..40 { m.cur_mut().step(1) }
        // A child that grew out of it later keeps it alive.
        m.cur_mut().seek(60);
        let there = m.cur().now.hash();
        let k = m.fork().unwrap();
        m.switch(k);
        for _ in 0..20 { m.cur_mut().step(-1) }
        let child = m.cur().now.hash();
        m.switch(0);
        assert!(m.restart(50));
        assert_eq!((m.lines.len(), m.active, m.cur().tick), (3, 2, 50));
        let fifty = m.cur().now.hash();
        assert_eq!((m.lines[0].time.end(), m.lines[1].time.now.hash()), (80, child));
        // The child itself may go back to before it was born: then it is born earlier.
        m.switch(1);
        assert!(m.restart(50));
        assert_eq!((m.lines.len(), m.active, m.cur().start(), m.cur().now.hash()), (3, 1, 50, fifty));
        m.switch(0);
        m.cur_mut().seek(60);
        assert_eq!(m.cur().now.hash(), there);
    }
    #[test] fn a_recorded_future_can_be_lived_through_again() {
        let mut t = Timeline::new(Toy::new(), 30, 1 << 20);
        let (mut r, mut h) = (Rng::new(4), vec![Toy::new().hash()]);
        run(&mut t, 500, &mut r, &mut h);
        t.seek(120);
        while t.relive() { assert_eq!(t.now.hash(), h[t.tick as usize]) }
        assert_eq!((t.tick, t.end()), (500, 500));
        // A copy walks beside it, in small steps and in leaps.
        let mut c = None;
        for k in [0u64, 1, 2, 40, 300, 301, 499, 7, 500, 900] { t.follow(&mut c, k); assert_eq!(c.as_ref().unwrap().1.hash(), h[k.min(500) as usize], "{k}") }
    }
    #[test] fn joining_histories_is_byte_identical_to_playing_every_tick() {
        let mut m = Multiverse::new(Timeline::new(Toy::new(), 12, 1 << 20));
        let mut r = Rng::new(62);
        let mut reference = Log::new(0);
        for turn in 0..8 {
            if turn > 0 {
                let k = m.cur().tick.saturating_sub(r.below(44) as u64);
                m.cur_mut().seek(k);
                reference.truncate(k);
                let next = m.fork().unwrap();
                m.switch(next);
            }
            for i in 0..280 {
                let v = if !(125..218).contains(&i) { 7 } else { r.below(4) as i64 };
                m.cur_mut().step(v);
                reference.push(v);
            }
            assert_eq!(m.whole().to_bytes(), reference.to_bytes());
        }
        let mut out = Log::new(0);
        let long = Log { start: 70, end: 1_000_000_070, runs: vec![(70, 4), (500_000_070, 7)] };
        out.append_until(&long, 900_000_070);
        assert_eq!((out.runs(), out.end, out.at(500_000_000)), (2, 900_000_000, Some(&7)));
    }
    #[test] fn all_histories_survive_being_written_down() {
        let mut m = Multiverse::new(Timeline::new(Toy::new(), 20, 1 << 20));
        let (mut r, mut h) = (Rng::new(8), vec![]);
        run(m.cur_mut(), 100, &mut r, &mut h);
        m.cur_mut().seek(60);
        let i = m.fork().unwrap();
        m.switch(i);
        run(m.cur_mut(), 50, &mut r, &mut h);
        m.cur_mut().seek(80);
        let mut w = Writer::new();
        m.store(&mut w);
        let mut b = Multiverse::fetch(&Toy::new(), &mut Reader::new(&w.buf), 20, 1 << 20).unwrap();
        assert_eq!((b.active, b.lines.len(), b.lines[1].parent, b.lines[1].born), (1, 2, Some(0), 60));
        // The whole way from the beginning, across the fork, leads to the same present.
        let mut again = Timeline::awaiting(Toy::new(), m.whole(), 20, 1 << 20);
        while again.relive() {}
        assert_eq!((again.tick, again.now.hash()), (80, m.cur().now.hash()));
        for i in 0..2 {
            assert_eq!(b.lines[i].time.now.hash(), m.lines[i].time.now.hash());
            assert_eq!(b.lines[i].time.end(), m.lines[i].time.end());
            for t in [0u64, 30, 61, 85, 100, 110] { assert_eq!(b.lines[i].time.state_at(t).hash(), m.lines[i].time.state_at(t).hash(), "line {i} tick {t}") }
        }
        // Broken data is refused, not believed.
        for cut in [0, 1, 2, 9, w.buf.len() / 2, w.buf.len() - 1] { assert!(Multiverse::fetch(&Toy::new(), &mut Reader::new(&w.buf[..cut]), 20, 1 << 20).is_err()) }
        assert!(!b.prune(0) && !b.prune(1));
        b.switch(0);
        assert!(b.prune(1) && b.lines.len() == 1);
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
