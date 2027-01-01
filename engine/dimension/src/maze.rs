//! Mazes with passages along the fourth axis.
//!
//! Cells form an `x × z × w` grid (height is left to gravity). A maze made with `needs_w` comes
//! with a proof, checked while generating: a being confined to the starting slice cannot reach
//! the goal, and one that can move along w can.

pub mod weave;

use inf_core::Rng;
use std::collections::VecDeque;

pub type Cell = [i32; 3];
#[derive(Clone, Debug)]
pub struct Maze {
    pub size: Cell,
    /// For every cell, whether there is a passage towards +x, +z and +w.
    pub open: Vec<[bool; 3]>,
    pub start: Cell,
    pub goal: Cell,
    pub path: Vec<Cell>,
    /// Steps along w in the shortest solution.
    pub w_steps: u32,
}
impl Maze {
    fn idx(size: Cell, c: Cell) -> usize { (c[0] + size[0] * (c[1] + size[1] * c[2])) as usize }
    pub fn at(&self, c: Cell) -> [bool; 3] { self.open[Self::idx(self.size, c)] }
    fn inside(&self, c: Cell) -> bool { (0..3).all(|i| c[i] >= 0 && c[i] < self.size[i]) }
    /// Whether one can go from `c` to its neighbour along `axis` in direction `dir` (±1).
    pub fn passage(&self, c: Cell, axis: usize, dir: i32) -> bool {
        let mut n = c;
        n[axis] += dir;
        self.inside(n) && self.at(if dir > 0 { c } else { n })[axis]
    }
    /// Shortest route from `a` to `b`; `flat` forbids moving along w.
    pub fn solve(&self, a: Cell, b: Cell, flat: bool) -> Option<Vec<Cell>> {
        let mut from = vec![usize::MAX; self.open.len()];
        let i = |c| Self::idx(self.size, c);
        let cell = |k: usize| { let k = k as i32; [k % self.size[0], k / self.size[0] % self.size[1], k / (self.size[0] * self.size[1])] };
        let mut q = VecDeque::from([a]);
        from[i(a)] = i(a);
        while let Some(c) = q.pop_front() {
            if c == b {
                let mut p = vec![b];
                let mut k = i(b);
                while from[k] != k { k = from[k]; p.push(cell(k)) }
                p.reverse();
                return Some(p);
            }
            for ax in 0..if flat { 2 } else { 3 } { for d in [1, -1] {
                if !self.passage(c, ax, d) { continue }
                let mut n = c;
                n[ax] += d;
                if from[i(n)] == usize::MAX { from[i(n)] = i(c); q.push_back(n) }
            } }
        }
        None
    }
    /// `loops` is the chance of opening each remaining wall, for mazes with more than one route.
    pub fn generate(seed: u64, size: Cell, loops: f64, needs_w: bool) -> Maze {
        assert!(size.iter().all(|s| *s >= 1) && (!needs_w || (size[2] >= 2 && size[0] * size[1] >= 4)));
        for attempt in 0..10_000u64 {
            let mut r = Rng::new(inf_core::hash::seed(seed, attempt));
            let n = (size[0] * size[1] * size[2]) as usize;
            let mut m = Maze { size, open: vec![[false; 3]; n], start: [0, 0, 0], goal: [size[0] - 1, size[1] - 1, if needs_w { 0 } else { size[2] - 1 }], path: Vec::new(), w_steps: 0 };
            // A depth-first walk gives long winding corridors.
            let mut seen = vec![false; n];
            let mut st = vec![m.start];
            seen[0] = true;
            while let Some(&c) = st.last() {
                let mut opts = Vec::new();
                for ax in 0..3 { for d in [1, -1] {
                    let mut k = c;
                    k[ax] += d;
                    if m.inside(k) && !seen[Self::idx(size, k)] { opts.push((ax, d, k)) }
                } }
                if opts.is_empty() { st.pop(); continue }
                let &(ax, d, k) = r.pick(&opts);
                let lo = if d > 0 { c } else { k };
                m.open[Self::idx(size, lo)][ax] = true;
                seen[Self::idx(size, k)] = true;
                st.push(k);
            }
            if loops > 0.0 { for z in 0..size[2] { for y in 0..size[1] { for x in 0..size[0] { for ax in 0..3 {
                let c = [x, y, z];
                if c[ax] + 1 < size[ax] && r.chance(loops) { m.open[Self::idx(size, c)][ax] = true }
            } } } } }
            m.path = m.solve(m.start, m.goal, false).expect("a spanning tree connects every cell");
            m.w_steps = m.path.windows(2).filter(|p| p[0][2] != p[1][2]).count() as u32;
            if needs_w && (m.solve(m.start, m.goal, true).is_some() || m.w_steps < 2) { continue }
            return m;
        }
        unreachable!("no maze after 10000 attempts")
    }
    pub fn dead_ends(&self) -> usize {
        let s = self.size;
        (0..s[2]).flat_map(|w| (0..s[1]).flat_map(move |z| (0..s[0]).map(move |x| [x, z, w])))
            .filter(|c| (0..3).flat_map(|a| [(a, 1), (a, -1)]).filter(|(a, d)| self.passage(*c, *a, *d)).count() == 1).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_flat_being_is_stuck_where_we_are_not() {
        for seed in 0..60 {
            let m = Maze::generate(seed, [4, 4, 3], 0.0, true);
            assert!(m.solve(m.start, m.goal, true).is_none(), "seed {seed}: solvable in 3D");
            let p = m.solve(m.start, m.goal, false).expect("solvable in 4D");
            assert_eq!(p, m.path);
            assert!(m.w_steps >= 2);
            assert_eq!((m.start[2], m.goal[2]), (0, 0), "the goal is in plain sight");
        }
    }
    #[test] fn every_cell_can_be_reached_and_the_seed_decides_everything() {
        let m = Maze::generate(7, [5, 5, 3], 0.05, true);
        for x in 0..5 { for z in 0..5 { for w in 0..3 { assert!(m.solve(m.start, [x, z, w], false).is_some()) } } }
        assert_eq!(m.open, Maze::generate(7, [5, 5, 3], 0.05, true).open);
        assert_ne!(m.open, Maze::generate(8, [5, 5, 3], 0.05, true).open);
        assert!(m.dead_ends() > 3);
    }
    #[test] fn passages_are_two_way() {
        let m = Maze::generate(3, [4, 5, 3], 0.1, false);
        for x in 0..4 { for z in 0..5 { for w in 0..3 { for a in 0..3 {
            let c = [x, z, w];
            let mut n = c;
            n[a] += 1;
            if m.inside(n) { assert_eq!(m.passage(c, a, 1), m.passage(n, a, -1)) } else { assert!(!m.passage(c, a, 1)) }
        } } } }
    }
}
