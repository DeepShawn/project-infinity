//! A second trip through a woven maze, synchronised by landings rather
//! than wall time. The old trail is immutable. Only the new one can fork.
pub mod duet;
use super::{Map, Move};
use inf_dimension::maze::{Cell, weave::tile_cell};

pub const LIMIT: usize = 32;
const GOAL: u8 = 15;
const LAYER: u8 = 16;
fn index([x, y, w]: Cell) -> u8 {
    (x + 4 * y + 16 * w) as u8
}

#[derive(Clone)]
pub struct Trail {
    feet: Vec<u8>,
    omitted: u32,
}

impl Default for Trail {
    fn default() -> Self {
        Self {
            feet: vec![0],
            omitted: 0,
        }
    }
}

impl Trail {
    pub fn feet(&self) -> &[u8] {
        &self.feet
    }
    pub fn omitted(&self) -> u32 {
        self.omitted
    }

    /// Called only when the walking controller confirms a landing. A walk
    /// of 33 edges on a 32-vertex tree must contain an immediate reversal.
    pub fn land(&mut self, c: Cell) -> bool {
        if !(0..4).contains(&c[0]) || !(0..4).contains(&c[1]) || !(0..2).contains(&c[2]) {
            return false;
        }
        self.feet.push(index(c));
        if self.feet.len() > LIMIT + 1 {
            let Some(a) = self.feet.windows(3).position(|w| w[0] == w[2]) else {
                self.feet.pop();
                return false;
            };
            self.feet.drain(a + 1..a + 3);
            self.omitted = self.omitted.saturating_add(2);
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meeting {
    pub beat: usize,
    pub tile: u8,
}

/// Keep the graph for the two papers separate from the mutable timeline.
/// A bit is set only if the corresponding ordinary movement is allowed.
struct Streets {
    neighbours: [u32; 32],
    distance: [[u8; 32]; 32],
}
impl Streets {
    fn new(map: &Map) -> Self {
        let neighbours = std::array::from_fn(|i| {
            Move::ALL
                .into_iter()
                .filter_map(|m| map.next(tile_cell(i), m))
                .fold(0u32, |bits, to| bits | (1 << index(to)))
        });
        let distance = std::array::from_fn(|source| {
            let mut d = [u8::MAX; 32];
            let mut current = 1u32 << source;
            let mut seen = current;
            let mut steps = 0;
            while current != 0 {
                let mut next = 0;
                while current != 0 {
                    let tile = current.trailing_zeros() as usize;
                    current &= current - 1;
                    d[tile] = steps;
                    next |= neighbours[tile];
                }
                current = next & !seen;
                seen |= current;
                steps += 1;
            }
            d
        });
        Self {
            neighbours,
            distance,
        }
    }

    fn contacts(&self, feet: &[u8]) -> Option<[Meeting; 2]> {
        if feet.len() > LIMIT + 1
            || feet.first() != Some(&0)
            || feet.last() != Some(&GOAL)
            || feet.iter().any(|t| *t >= 32)
            || feet
                .windows(2)
                .any(|w| w[0] == GOAL || self.neighbours[w[0] as usize] & (1 << w[1]) == 0)
        {
            return None;
        }
        let visited = feet.iter().fold(0u32, |seen, &k| seen | (1 << k));
        let away = |k: u8| u8::from(self.neighbours[k as usize] & (1 << (k ^ LAYER)) == 0);
        let fresh = |k: u8| u8::from(visited & (1 << k) == 0);
        let mut best = None;
        for (i, &old) in feet.iter().enumerate() {
            let a = old ^ LAYER;
            if a >= 16 || a % 4 >= 2 {
                continue;
            }
            let p = self.distance[0][a as usize] as usize;
            if p < 2 || p > i {
                continue;
            }
            for (j, &other) in feet.iter().enumerate().skip(i + 3) {
                let b = other ^ LAYER;
                if b < 16 || b % 4 < 2 {
                    continue;
                }
                let q = self.distance[a as usize][b as usize] as usize;
                if q < 3 || q > j - i {
                    continue;
                }
                // Prefer a meeting away from the shafts and the old trail.
                // Stable traversal breaks any remaining tie by earlier beats.
                let score = (
                    away(a) + away(b),
                    fresh(a) + fresh(b),
                    LIMIT - (j - p - q),
                    q,
                    p,
                );
                if best.as_ref().is_none_or(|(prev, _)| score > *prev) {
                    best = Some((
                        score,
                        [Meeting { beat: i, tile: a }, Meeting { beat: j, tile: b }],
                    ));
                }
            }
        }
        best.map(|(_, pair)| pair)
    }
}

pub struct Chase {
    streets: Streets,
    echo: Trail,
    stars: [Meeting; 2],
    live: Vec<u8>,
    cursor: usize,
}

impl Chase {
    pub fn new(map: &Map, trail: &Trail) -> Option<Self> {
        let streets = Streets::new(map);
        let stars = streets.contacts(trail.feet())?;
        Some(Self {
            streets,
            echo: trail.clone(),
            stars,
            live: vec![0],
            cursor: 0,
        })
    }
    pub fn echo(&self) -> &Trail {
        &self.echo
    }
    pub fn stars(&self) -> [Meeting; 2] {
        self.stars
    }
    pub fn live(&self) -> &[u8] {
        &self.live
    }
    pub fn beat(&self) -> usize {
        self.cursor
    }
    pub fn here(&self) -> u8 {
        self.live[self.cursor]
    }
    pub fn shadow(&self) -> u8 {
        self.echo.feet[self.cursor]
    }
    pub fn links(&self, tile: u8) -> u32 {
        self.streets
            .neighbours
            .get(tile as usize)
            .copied()
            .unwrap_or(0)
    }
    fn next_at(&self, beat: usize) -> Option<Meeting> {
        self.stars
            .into_iter()
            .find(|m| beat < m.beat || self.live[m.beat] != m.tile)
    }
    pub fn next(&self) -> Option<Meeting> {
        self.next_at(self.cursor)
    }
    pub fn caught(&self) -> usize {
        match self.next() {
            Some(m) if m == self.stars[0] => 0,
            Some(_) => 1,
            None => 2,
        }
    }
    fn possible_at(&self, t: usize) -> bool {
        self.next_at(t).is_none_or(|m| {
            t + self.streets.distance[self.live[t] as usize][m.tile as usize] as usize <= m.beat
        })
    }
    pub fn possible(&self) -> bool {
        self.possible_at(self.cursor)
    }
    pub fn hint(&self) -> Option<u8> {
        let m = self.next()?;
        if !self.possible() {
            return None;
        }
        let k = self.here();
        if k == m.tile {
            return Some(k);
        }
        let d = &self.streets.distance[m.tile as usize];
        (0u8..32).find(|&i| self.links(k) & (1 << i) != 0 && d[i as usize] < d[k as usize])
    }

    pub fn seek(&mut self, beat: usize) -> bool {
        if beat >= self.live.len() {
            return false;
        }
        self.cursor = beat;
        true
    }
    pub fn rescue(&mut self) {
        while self.cursor > 0 && !self.possible() {
            self.cursor -= 1;
        }
    }
    pub fn reset(&mut self) {
        self.cursor = 0;
        self.live.truncate(1);
    }
    /// Keep only the part of a received reply up to its displayed beat.
    /// A takeover on the final beat starts a new attempt from the entrance.
    pub fn take_over(&mut self) {
        if self.next().is_none() {
            self.reset()
        } else {
            self.live.truncate(self.cursor + 1)
        }
    }
    /// Replay landings, never import a clock, score or pass flag.
    pub fn read_answer(&mut self, moves: &[u8]) -> bool {
        self.reset();
        if moves.len() > LIMIT
            || !moves.iter().all(|&tile| self.step(tile))
            || self.next().is_some()
        {
            self.reset();
            return false;
        }
        self.seek(0)
    }
    pub fn can_step(&self) -> bool {
        self.next().is_some_and(|m| self.cursor < m.beat)
    }
    pub fn step(&mut self, to: u8) -> bool {
        if !self.can_step()
            || to >= 32
            || (to != self.here() && self.links(self.here()) & (1 << to) == 0)
        {
            return false;
        }
        self.cursor += 1;
        if self.live.get(self.cursor) != Some(&to) {
            self.live.truncate(self.cursor);
            self.live.push(to);
        }
        true
    }
}

#[cfg(test)]
mod tests;
