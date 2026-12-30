//! A right-handed stamp fits a left-handed mould only after a turn
//! through W. The three coloured four-balls are bonded to a fixed centre.
//! The rods are sight lines, only the spherical parts contact the stops.
use inf_core::{
    V4,
    save::{Kind, Save, tag},
    v4,
};
use inf_dimension::chiral::{Frame, Hit, Quarter};
use std::collections::VecDeque;

pub const KEY: &[u8; 4] = b"HAND";
pub const BEADS: [V4; 3] = [
    v4(5., 1., -1., 0.),
    v4(-1., 4., 1., 0.),
    v4(1., -2., 3., 0.),
];
pub const RADIUS: f64 = 0.75;
pub const PLANES: [(usize, usize); 3] = [(0, 1), (1, 2), (0, 3)];
const BRIDGE: [V4; 2] = [v4(3., 1., -1., 4.), v4(3., 1., -1., -4.)];
const TOWER: [V4; 4] = [
    v4(-1., -4., -4., 1.),
    v4(-1., 4., -4., -1.),
    v4(1., -4., -4., -1.),
    v4(1., 4., -4., 1.),
];
const STOPS: [&[V4]; 3] = [&[], &BRIDGE, &TOWER];

pub fn turn(action: usize) -> Option<Quarter> {
    let &(a, b) = PLANES.get(action / 2)?;
    Quarter::new(a, b, action.is_multiple_of(2))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Seal {
    site: usize,
    target: Frame,
}
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub bead: usize,
    pub obstacle: usize,
    pub arc: Hit,
}

impl Seal {
    pub fn new(site: usize, target: Frame) -> Option<Self> {
        (site < STOPS.len() && target.hand() == -1).then_some(Self { site, target })
    }
    pub fn story(site: usize) -> Option<Self> {
        let rows = match site {
            0 | 1 => [-1, 2, 3, -4],
            2 => [3, -2, -1, -4],
            _ => return None,
        };
        Self::new(site, Frame::from_rows(rows)?)
    }
    /// All 24 left-handed moulds with their three colours on W=0.
    /// Copying a puzzle stores the rows, never its position on this dial.
    pub fn moulds() -> [Frame; 24] {
        let mirror = Frame::from_rows([-1, 2, 3, -4]).unwrap();
        let mut out = [mirror; 24];
        let mut n = 1;
        let mut i = 0;
        while i < n {
            for a in [0, 2] {
                let next = out[i].turn(turn(a).unwrap());
                if !out[..n].contains(&next) {
                    out[n] = next;
                    n += 1;
                }
            }
            i += 1;
        }
        debug_assert_eq!(n, 24);
        out
    }
    pub fn site(self) -> usize {
        self.site
    }
    pub fn target(self) -> Frame {
        self.target
    }
    pub fn stops(self) -> &'static [V4] {
        STOPS[self.site]
    }
    pub fn save(self) -> Save {
        let mut s = Save::new(Kind::World);
        let mut v = vec![1, self.site as u8];
        v.extend(self.target.rows().map(|a| a as u8));
        s.chunks.push((tag(KEY), v));
        s
    }
    pub fn read(s: &Save) -> Option<Self> {
        if s.kind != Kind::World || s.chunks.len() != 1 {
            return None;
        }
        let &[1, site, i, j, k, w] = s.raw(KEY)? else {
            return None;
        };
        let target = Frame::from_rows([i, j, k, w].map(|a| a as i8))?;
        Self::new(site.into(), target)
    }
    /// Sweep the full arcs. Pick the earliest colliding pair in a fixed
    /// order, even when another bead later passes closer to a stop.
    pub fn obstructed(self, from: Frame, step: Quarter) -> Option<Contact> {
        let mut event: Option<Contact> = None;
        for (bead, v) in BEADS.into_iter().enumerate() {
            let p = from.apply(v);
            for (obstacle, &q) in self.stops().iter().enumerate() {
                if let Some(arc) = step.sweep(p, q, 2. * RADIUS)
                    && event.as_ref().is_none_or(|a| arc.first < a.arc.first)
                {
                    event = Some(Contact {
                        bead,
                        obstacle,
                        arc,
                    });
                }
            }
        }
        event
    }
    /// All contacts are reversible. Flood out from the goal so that
    /// one bounded table serves every guess, undo and request for help.
    pub fn distances(self, allow_w: bool) -> [u8; Frame::COUNT] {
        let mut q = VecDeque::from([self.target]);
        let mut d = [u8::MAX; Frame::COUNT];
        d[self.target.index()] = 0;
        let n = if allow_w { 6 } else { 4 };
        while let Some(f) = q.pop_front() {
            for a in 0..n {
                let k = turn(a).unwrap();
                let g = f.turn(k);
                if d[g.index()] == u8::MAX && self.obstructed(f, k).is_none() {
                    d[g.index()] = d[f.index()] + 1;
                    q.push_back(g);
                }
            }
        }
        d
    }
}

pub struct Desk {
    pub seal: Seal,
    at: Frame,
    d: [u8; Frame::COUNT],
    trace: VecDeque<usize>,
    turns: usize,
}

impl Desk {
    pub fn start(s: Seal) -> Self {
        Self {
            seal: s,
            at: Frame::ID,
            d: s.distances(true),
            trace: VecDeque::new(),
            turns: 0,
        }
    }
    pub fn frame(&self) -> Frame {
        self.at
    }
    pub fn solved(&self) -> bool {
        self.at == self.seal.target
    }
    pub fn steps(&self) -> usize {
        self.turns
    }
    pub fn rest(&self) -> u8 {
        self.d[self.at.index()]
    }
    pub fn matched(&self) -> usize {
        BEADS
            .into_iter()
            .filter(|&p| self.at.apply(p) == self.seal.target.apply(p))
            .count()
    }
    pub fn undo(&self) -> Option<usize> {
        self.trace.back().map(|k| k ^ 1)
    }
    pub fn hint(&self) -> Option<usize> {
        (0..6).find(|&a| {
            let k = turn(a).unwrap();
            self.d[self.at.turn(k).index()] < self.rest()
                && self.seal.obstructed(self.at, k).is_none()
        })
    }
    pub fn try_turn(&mut self, a: usize, undo: bool) -> bool {
        let Some(k) = turn(a) else { return false };
        if (undo && self.undo() != Some(a)) || self.seal.obstructed(self.at, k).is_some() {
            return false;
        }
        self.at = self.at.turn(k);
        if undo {
            self.trace.pop_back();
            self.turns -= 1;
        } else {
            if self.trace.len() == 64 {
                self.trace.pop_front();
            }
            self.trace.push_back(a);
            self.turns = self.turns.saturating_add(1);
        }
        true
    }
}

#[cfg(test)]
mod tests;
