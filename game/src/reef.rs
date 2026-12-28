//! Draw a coastline first. Then look for a question that *this* ocean can ask.
use crate::ripple::{H, N, SOURCE, W, cell};
use inf_physics::membrane::{PERIOD, Phase, Sea, Shore, WINDOW};

pub const ACROSS: usize = 16;
pub const DOWN: usize = 10;
pub const COUNT: usize = ACROSS * DOWN;
pub const LEN: usize = COUNT / 8;
pub fn anchor(i: usize) -> usize {
    cell(2 + 3 * (i % ACROSS), 3 + 3 * (i / ACROSS))
}
pub const SLOT: &str = "isobaths";
pub const INCOMING: &str = "reef-letter";
pub mod mail;
pub fn tile(x: usize, y: usize) -> Option<usize> {
    if x >= W || y >= H {
        return None;
    }
    // A stroke that meets a border must really seal it. In particular,
    // leave no half-visible water channel at y=0 or y=H-1.
    Some(x.saturating_sub(1) / 3 + ACROSS * (y.saturating_sub(2).min(29) / 3))
}
pub fn fixed(i: usize) -> bool {
    SOURCE.iter().any(|s| tile(s % W, s / W) == Some(i))
}
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Chart([u8; LEN]);
impl Chart {
    pub fn count(self) -> u32 {
        self.0.iter().map(|b| b.count_ones()).sum()
    }
    pub fn has(self, i: usize) -> bool {
        i < COUNT && self.0[i / 8] & (1 << (i % 8)) != 0
    }
    pub fn set(&mut self, i: usize, on: bool) -> bool {
        if i >= COUNT || fixed(i) || self.has(i) == on {
            return false;
        }
        self.0[i / 8] ^= 1 << (i % 8);
        true
    }
    /// Integer line through centres. A whole gesture uses one polarity.
    pub fn line(&mut self, from: usize, to: usize, on: bool) {
        if from >= COUNT || to >= COUNT {
            return;
        }
        let (first, last) = (from.min(to), from.max(to));
        let x = (first % ACROSS) as i32;
        let y = (first / ACROSS) as i32;
        let dx = (last % ACROSS) as i32 - x;
        let dy = (last / ACROSS) as i32 - y;
        let n = dx.abs().max(dy.abs()).max(1);
        for j in 0..=n {
            let px = (x * n + dx * j + n / 2) / n;
            let py = (y * n + dy * j + n / 2) / n;
            self.set(px as usize + py as usize * ACROSS, on);
        }
    }
    pub fn sea(self) -> Sea {
        let wet: [bool; N] =
            std::array::from_fn(|i| !tile(i % W, i / W).is_some_and(|j| self.has(j)));
        Sea::new(Shore::new(W, H, &wet, &[]).unwrap(), SOURCE).unwrap()
    }
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let map = Self(bytes.try_into().ok()?);
        (0..COUNT).all(|i| !fixed(i) || !map.has(i)).then_some(map)
    }
    pub fn write(self) -> [u8; LEN] {
        self.0
    }
}

const MARGIN: i32 = 3;

#[derive(Clone, Copy)]
struct Site {
    index: usize,
    power: [u16; PERIOD],
    low: u32,
    high: u32,
}
impl Site {
    fn observe(sea: &Sea, i: usize) -> Option<Self> {
        let g = sea.reading(i)?;
        let mut r = Self {
            index: i,
            power: [0; PERIOD],
            low: 0,
            high: 0,
        };
        for (t, power) in r.power.iter_mut().enumerate() {
            *power = g.percent(Phase::new(t))?;
            if *power <= crate::ripple::DARK {
                r.low |= 1 << t
            }
            if *power >= crate::ripple::BRIGHT {
                r.high |= 1 << t
            }
        }
        Some(r)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pair {
    pub sites: [usize; 2],
    pub phase: usize,
    pub gap: i32,
}
impl Pair {
    fn between(a: &Site, b: &Site) -> Option<Self> {
        let bits = a.low & b.high;
        if !bits.is_power_of_two() {
            return None;
        }
        let phase = bits.trailing_zeros() as usize;
        // The distance to the first verdict that could change, if either
        // reading moved. Include the nearest *rejected* phase as well.
        let mut gap = i32::MAX;
        for i in 0..PERIOD {
            let x = i32::from(crate::ripple::DARK) - i32::from(a.power[i]);
            let y = i32::from(b.power[i]) - i32::from(crate::ripple::BRIGHT);
            let q = x.min(y);
            gap = gap.min(if i == phase { q } else { -q });
            if gap < MARGIN {
                return None;
            }
        }
        Some(Self {
            sites: [a.index, b.index],
            phase,
            gap,
        })
    }
    pub fn matches(self, sea: &Sea) -> bool {
        let [x, y] = self.sites.map(|i| Site::observe(sea, i));
        x.zip(y)
            .is_some_and(|(a, b)| Self::between(&a, &b) == Some(self))
    }
}

fn near_water(sea: &Sea, i: usize) -> bool {
    (25..W - 3).contains(&(i % W))
        && (3..H - 3).contains(&(i / W))
        && [-1, 0, 1].iter().all(|&dy| {
            [-1, 0, 1]
                .iter()
                .all(|&dx| sea.shore.water(i.wrapping_add_signed(dx + dy * W as isize)))
        })
}
pub fn resolve(sea: &Sea, sites: [usize; 2]) -> Option<Pair> {
    let [i, j] = sites;
    if !sea.ready() || sea.shore.size() != [W, H] || !near_water(sea, i) || !near_water(sea, j) {
        return None;
    }
    let dx = (i % W).abs_diff(j % W);
    let dy = (i / W).abs_diff(j / W);
    if dx * dx + dy * dy < 81 {
        return None;
    }
    Pair::between(&Site::observe(sea, i)?, &Site::observe(sea, j)?).filter(|p| p.phase != 0)
}

fn candidates(sea: &Sea) -> Vec<Site> {
    let mut all = Vec::new();
    for y in 3..H - 3 {
        for x in 25..W - 3 {
            let i = cell(x, y);
            // No beacon may touch a reef or be outside the receiving basin.
            if near_water(sea, i)
                && let Some(location) = Site::observe(sea, i)
                && location.low | location.high != 0
            {
                all.push(location)
            }
        }
    }
    all
}

pub fn choose(sea: &Sea) -> Option<Pair> {
    if !sea.ready() || sea.shore.size() != [W, H] {
        return None;
    }
    let all = candidates(sea);
    let mut best = None;
    let mut quality = (0, 0);
    for a in all.iter().filter(|s| s.low != 0) {
        for b in all.iter().filter(|s| s.high != 0) {
            let dx = (a.index % W).abs_diff(b.index % W);
            let dy = (a.index / W).abs_diff(b.index / W);
            let distance = dx * dx + dy * dy;
            if distance >= 81
                && let Some(pair) = Pair::between(a, b)
                && pair.phase != 0
                && (pair.gap, distance) > quality
            {
                best = Some(pair);
                quality = (pair.gap, distance);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ripple::{BRIGHT, DARK};
    use inf_physics::membrane::END;

    #[test]
    fn chart_pixels_and_long_strokes() {
        for i in 0..COUNT {
            let j = anchor(i);
            for dy in [0, W, 2 * W] {
                for dx in 0..3 {
                    let p = j + dx + dy - W - 1;
                    assert_eq!(tile(p % W, p / W), Some(i));
                }
            }
            let mut graph = Chart::default();
            assert_eq!(graph.set(i, true), !fixed(i));
            assert_eq!(Chart::read(&graph.write()), Some(graph));
            let mut bad = graph.write();
            bad[i / 8] |= 1 << (i % 8);
            assert_eq!(Chart::read(&bad).is_none(), fixed(i));
            for end in 0..COUNT {
                let mut forward = Chart::default();
                let mut back = forward;
                forward.line(i, end, true);
                back.line(end, i, true);
                assert_eq!(forward, back);
                forward.line(end, i, false);
                assert_eq!(forward, Chart::default());
            }
        }
        let mut blocked = Chart::default();
        blocked.line(3, 147, true);
        for y in 0..DOWN {
            assert!(blocked.has(y * ACROSS + 3))
        }
        blocked.line(usize::MAX, 0, true);
        let mut sea = blocked.sea();
        sea.advance(END);
        assert_eq!(choose(&sea), None);
    }

    #[test]
    fn conjunctions_equal_full_enumeration() {
        let mut sea = Chart::default().sea();
        assert_ne!(sea.tick(), END);
        assert!(choose(&sea).is_none());
        sea.advance(END);
        let sites = candidates(&sea);
        let mut tested = 0;
        for a in &sites {
            for b in &sites {
                let mut valid = vec![];
                for t in 0..PERIOD {
                    if a.power[t] <= DARK && b.power[t] >= BRIGHT {
                        valid.push(t)
                    }
                }
                let flags = a.low & b.high;
                assert_eq!(valid.len(), flags.count_ones() as usize);
                for &t in &valid {
                    assert_ne!(flags & (1 << t), 0)
                }
                if let Some(answer) = Pair::between(a, b) {
                    assert_eq!(valid, [answer.phase]);
                    tested += 1;
                }
            }
        }
        println!("positions {}, pairs within tolerance {tested}", sites.len());
        assert!(tested > 1);
        let pair = choose(&sea).unwrap();
        assert_eq!(
            pair,
            Pair {
                sites: [867, 368],
                phase: 9,
                gap: 9
            }
        );
        assert!(pair.matches(&sea));
    }

    #[test]
    fn a_breakwater_asks_a_different_question() {
        let mut c = Chart::default();
        c.line(23, 71, true);
        let mut s = c.sea();
        s.advance(END);
        let p = choose(&s).unwrap();
        println!("breakwater {p:?}");
        assert!(p.matches(&s));
        let mut clear = Chart::default().sea();
        clear.advance(END);
        assert_ne!(p, choose(&clear).unwrap());
        let mut full = Chart::default();
        for j in 0..COUNT {
            full.set(j, true);
        }
        let mut dry = full.sea();
        dry.advance(END);
        assert!(choose(&dry).is_none());
        assert!(!p.matches(&dry));
    }
}

use mail::Letter;
#[derive(Clone, Copy)]
enum Mode {
    Draw,
    Challenge(Letter),
}
#[derive(Clone, Copy)]
struct Stroke {
    before: Chart,
    last: usize,
    add: bool,
}

pub struct Desk {
    mode: Mode,
    chart: Chart,
    water: Option<Sea>,
    towers: Option<Pair>,
    undo: std::collections::VecDeque<Chart>,
    stroke: Option<Stroke>,
    phase: usize,
}
impl Desk {
    pub fn author(chart: Chart) -> Self {
        Self {
            mode: Mode::Draw,
            chart,
            water: Some(chart.sea()),
            towers: None,
            undo: Default::default(),
            stroke: None,
            phase: 0,
        }
    }
    fn guest(letter: Letter, sea: Sea, towers: Pair) -> Self {
        Self {
            mode: Mode::Challenge(letter),
            chart: letter.chart,
            water: Some(sea),
            towers: Some(towers),
            phase: letter.reply.unwrap_or(0),
            stroke: None,
            undo: Default::default(),
        }
    }
    pub fn incoming(&self) -> Option<Letter> {
        match self.mode {
            Mode::Draw => None,
            Mode::Challenge(note) => Some(note),
        }
    }
    pub fn received(&self) -> bool {
        self.incoming().and_then(|c| c.reply).is_some()
    }
    pub fn chart(&self) -> Chart {
        self.chart
    }
    pub fn phase(&self) -> usize {
        self.phase
    }
    pub fn sites(&self) -> Option<[usize; 2]> {
        self.towers.map(|r| r.sites)
    }
    pub fn set_phase(&mut self, k: usize) {
        self.phase = k % PERIOD
    }
    pub fn solved(&self) -> bool {
        self.towers.is_some_and(|p| p.phase == self.phase)
    }
    pub fn lights(&self) -> [Option<u16>; 2] {
        let (Some(sea), Some(towers)) = (&self.water, self.towers) else {
            return [None, None];
        };
        towers
            .sites
            .map(|s| sea.reading(s)?.percent(Phase::new(self.phase)))
    }
    /// The same final two cycles used by the gauges. Subtract each DC
    /// offset and divide by that tower's all-phase RMS, so the mean square
    /// of each trace is exactly the ratio displayed beside its tower.
    pub fn traces(&self) -> Option<[[f32; WINDOW]; 2]> {
        let sea = self.water()?;
        let phase = Phase::new(self.phase);
        let sites = self.sites()?;
        let mut waves = [[0.; WINDOW]; 2];
        for (i, signal) in waves.iter_mut().enumerate() {
            let rms = inf_core::m::sqrt(sea.reading(sites[i])?.average());
            if rms <= 0.0 {
                return None;
            }
            for (n, height) in signal.iter_mut().enumerate() {
                let sample = sea.slice(sea.tick() + 1 - WINDOW + n)?;
                *height = phase.value(sample[sites[i]]);
            }
            let mean = signal.iter().sum::<f32>() / WINDOW as f32;
            for height in signal {
                *height = (*height - mean) / rms as f32;
            }
        }
        Some(waves)
    }
    pub fn water(&self) -> Option<&Sea> {
        self.water.as_ref()
    }
    pub fn ready(&self) -> bool {
        self.water().is_some_and(Sea::ready)
    }
    pub fn painting(&self) -> bool {
        self.stroke.is_some()
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn step(&mut self) {
        if let Some(sea) = &mut self.water
            && !sea.ready()
        {
            sea.advance(8);
            if sea.ready() {
                self.towers = choose(sea);
            }
        }
    }
    /// Updating the coastline invalidates *every* previous sample, even
    /// while a finger is down. Solve once per stroke, never per pixel.
    pub fn paint(&mut self, i: usize) {
        if self.incoming().is_some() || i >= COUNT {
            return;
        }
        let first = self.stroke.is_none();
        if first && fixed(i) {
            return;
        }
        let stroke = self.stroke.get_or_insert(Stroke {
            before: self.chart,
            last: i,
            add: !self.chart.has(i),
        });
        self.chart.line(stroke.last, i, stroke.add);
        stroke.last = i;
        if first {
            self.water = None;
            self.towers = None;
        }
    }
    fn reset(&mut self) {
        self.stroke = None;
        self.water = Some(self.chart.sea());
        self.towers = None;
        self.phase = 0;
    }
    fn remember(&mut self, before: Chart) {
        if self.undo.len() == 32 {
            self.undo.pop_front();
        }
        self.undo.push_back(before);
        self.reset();
    }
    pub fn lift(&mut self) -> bool {
        let Some(stroke) = self.stroke.take() else {
            return false;
        };
        self.remember(stroke.before);
        true
    }
    pub fn undo(&mut self) -> bool {
        if self.painting() {
            return false;
        }
        let Some(chart) = self.undo.pop_back() else {
            return false;
        };
        self.chart = chart;
        self.reset();
        true
    }
    pub fn clear(&mut self) -> bool {
        if self.incoming().is_some() || self.painting() || self.chart == Chart::default() {
            return false;
        }
        let old = std::mem::take(&mut self.chart);
        self.remember(old);
        true
    }
    pub fn challenge(&self) -> Option<Letter> {
        Some(Letter {
            chart: self.chart,
            sites: self.sites()?,
            reply: None,
        })
    }
    pub fn answered(&self) -> Option<Letter> {
        let mut note = self.challenge()?;
        if !self.solved() {
            return None;
        }
        note.reply = Some(self.phase);
        Some(note)
    }
}
#[cfg(test)]
mod workshop {
    use super::*;
    fn run(d: &mut Desk) {
        for _ in 0..24 {
            d.step();
        }
        assert!(d.ready());
    }
    #[test]
    fn finish_or_interrupt_a_stroke() {
        let mut d = Desk::author(Chart::default());
        run(&mut d);
        let first = d.challenge().unwrap();
        d.paint(23);
        d.paint(71);
        for _ in 0..30 {
            d.step()
        }
        assert!(d.challenge().is_none() && !d.ready() && d.water().is_none());
        assert_eq!(d.chart().count(), 4);
        assert!(d.lift() && !d.lift());
        for _ in 0..23 {
            d.step();
        }
        assert!(d.challenge().is_none() && !d.ready());
        d.paint(71);
        d.lift();
        d.step();
        assert!(d.undo() && d.challenge().is_none());
        run(&mut d);
        let second = d.challenge().unwrap();
        assert_ne!(first, second);
        let mut g = second.open().unwrap();
        g.paint(33);
        assert!(!g.lift() && !g.clear() && !g.undo());
        assert_eq!(g.chart(), second.chart);
        g.set_phase(15);
        assert!(g.solved());
        assert!(g.answered().unwrap().open().unwrap().received());
        assert!(d.undo());
        run(&mut d);
        assert_eq!(d.challenge().unwrap(), first);
        assert_eq!(d.phase(), 0);
        assert!(!d.solved());
        for _ in 0..40 {
            d.paint(5);
            d.lift();
        }
        assert_eq!(d.undo.len(), 32);
    }
}
