//! Listening to the fourth coordinate. A listening array succeeds only
//! when *every* possible source has a different first-arrival record.
//! Exact coincidence of the analogue times is not required: the instrument
//! reads one tick every 250 microseconds, on all platforms.
use inf_core::{V4, v3, v4};
use inf_physics::rigid::{
    Arena,
    acoustics::{Point, listen},
};
use inf_spacetime::Gate;

pub(crate) mod hunt;

pub const SLOT: &str = "sonar";
pub const COUNT: usize = 3;
pub const SOCKETS: usize = 8;
pub const TICKS: f64 = 4000.;
pub type Stamp = [u16; SOCKETS];
pub type Site = [i8; 4];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Array {
    pub selected: u8,
    pub turn: bool,
}
impl Array {
    pub fn has(self, i: usize) -> bool {
        i < SOCKETS && self.selected & (1 << i) != 0
    }
    pub fn size(self) -> usize {
        self.selected.count_ones() as usize
    }
}
#[derive(Clone, Debug, Default)]
pub struct ResultSet {
    /// Distinct messages. A non-empty equivalence class contributes one.
    pub groups: usize,
    /// Sites with no indistinguishable neighbour.
    pub clear: Vec<bool>,
    /// Adjacent pairs in each unresolved class. There are N - groups of them.
    pub twins: Vec<[usize; 2]>,
}
impl ResultSet {
    pub fn unique(&self) -> bool {
        self.groups > 0 && self.twins.is_empty()
    }
}
#[derive(Clone, Debug)]
pub struct Trace {
    pub site: Site,
    pub time: Stamp,
}
pub struct Field {
    pub stage: usize,
    pub turn: bool,
    pub traces: Vec<Trace>,
    ports: usize,
    budget: usize,
}
fn rig(stage: usize, turn: bool) -> (Arena, [V4; SOCKETS]) {
    let mut ar = Arena::default();
    let mut ears = [V4::X, -V4::X, V4::Y, -V4::Y, V4::Z, -V4::Z, V4::W, -V4::W].map(|a| a * 4.);
    if stage == 2 {
        // All eight receivers stay in the ordinary w=0 hyperplane. Only
        // the *remote* mouth of the second portal changes orientation.
        ears[6] = v4(2., -2., 1.5, 0.);
        ears[7] = v4(-2., 2., -1.5, 0.);
        for (i, side) in [-1., 1.].into_iter().enumerate() {
            let local = V4::Z * side;
            let remote = if i == 1 && turn { V4::W } else { local };
            let opening = v3(2.5, 2.5, 2.5);
            let wide = if i == 1 { 0.5 } else { 1. };
            ar.net
                .gates
                .push(Gate::upright(0, local * 6., -local, opening));
            ar.net
                .gates
                .push(Gate::upright(1, remote * 4., -remote, opening * wide));
            ar.net.connect(i as u16 * 2, i as u16 * 2 + 1)
        }
    }
    (ar, ears)
}
fn listen_at(ar: &Arena, ear: V4, source: Point) -> (u16, f64) {
    let paths = listen(ar, Point { space: 0, pos: ear }, source);
    let Some(sound) = paths.arrivals().first() else {
        return (0, 0.);
    };
    let t = sound.seconds() * TICKS;
    (t.round() as u16, t)
}
fn xyz([x, y, z, w]: Site) -> V4 {
    v4(x as f64, y as f64, z as f64, w as f64)
}
impl Field {
    pub fn new(stage: usize, turn: bool) -> Option<Self> {
        if stage >= COUNT || turn && stage != 2 {
            return None;
        }
        let ports = if stage == 0 { 4 } else { 8 };
        let budget = [2, 4, 2][stage];
        let (arena, ears) = rig(stage, turn);
        let mut traces = Vec::with_capacity(if stage == 0 { 25 } else { 81 });
        let scale = if stage == 0 { 2 } else { 1 };
        let extra = if stage == 0 { 0 } else { 1 };
        for w in -extra..=extra {
            for z in -extra..=extra {
                for y in -scale..=scale {
                    for x in -scale..=scale {
                        let site = [x, y, z, w];
                        let pos = Point {
                            space: u16::from(stage == 2),
                            pos: xyz(site),
                        };
                        let mut time = [0; SOCKETS];
                        for i in 0..ports {
                            time[i] = listen_at(&arena, ears[i], pos).0
                        }
                        traces.push(Trace { site, time })
                    }
                }
            }
        }
        Some(Self {
            stage,
            turn,
            traces,
            ports,
            budget,
        })
    }
    pub fn ports(&self) -> usize {
        self.ports
    }
    pub fn budget(&self) -> usize {
        self.budget
    }
    pub fn fits(&self, a: Array) -> bool {
        a.turn == self.turn && a.size() <= self.budget && u16::from(a.selected) < (1 << self.ports)
    }
    pub fn toggle(&self, a: &mut Array, i: usize) -> bool {
        if i >= self.ports {
            return false;
        }
        let next = Array {
            selected: a.selected ^ (1 << i),
            ..*a
        };
        if !self.fits(next) {
            return false;
        }
        *a = next;
        true
    }
    pub fn classify(&self, mask: u8) -> ResultSet {
        // Small, deterministic ordering. Resolve ties by site index so the same
        // two sites can be revisited after changing a socket and changing it back.
        let mut keys = Vec::with_capacity(self.traces.len());
        for (i, t) in self.traces.iter().enumerate() {
            keys.push((t.heard(mask), i));
        }
        keys.sort_unstable();
        let mut clear = vec![true; keys.len()];
        let mut twins = Vec::new();
        for pair in keys.windows(2) {
            if pair[0].0 != pair[1].0 {
                continue;
            }
            let (a, b) = (pair[0].1, pair[1].1);
            clear[a] = false;
            clear[b] = false;
            twins.push([a, b]);
        }
        // Keep the ordering deterministic. Prefer an actual W reflection
        // over two points that are also distinct in a three-dimensional view.
        if self.stage > 0
            && let Some((_, i)) = twins
                .iter()
                .enumerate()
                .filter_map(|(i, &[a, b])| {
                    let left = self.traces[a].site;
                    let right = self.traces[b].site;
                    // Prefer the centre line of a slice, breaking ties by
                    // first arrival. Independent of the order of socket taps.
                    (left[..3] == right[..3] && left[3] == -right[3])
                        .then_some((left[0].pow(2) + left[1].pow(2), i))
                })
                .min()
        {
            twins.swap(0, i);
        }
        ResultSet {
            groups: keys.len() - twins.len(),
            clear,
            twins,
        }
    }
    pub fn solved(&self, a: Array) -> bool {
        self.fits(a) && self.classify(a.selected).unique()
    }
}

#[derive(Debug, PartialEq, Eq, Default)]
pub struct Book([Option<Array>; COUNT]);
impl Book {
    pub fn count(&self) -> usize {
        self.0.iter().flatten().count()
    }
    pub fn next(&self) -> usize {
        self.0.iter().position(Option::is_none).unwrap_or(0)
    }
    pub fn record(&self, stage: usize) -> Option<Array> {
        self.0.get(stage).copied().flatten()
    }
    pub fn mark(&mut self, field: &Field, a: Array) -> bool {
        if !field.solved(a) {
            return false;
        }
        self.0[field.stage] = Some(a);
        true
    }
    pub fn write(&self) -> [u8; 5] {
        let mut out = [1, 0, 0, 0, 0];
        for (i, a) in self.0.iter().enumerate() {
            if let Some(a) = a {
                out[i + 1] = a.selected;
                out[4] |= u8::from(a.turn) << i
            }
        }
        out
    }
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let &[1, a, b, c, z] = bytes else { return None };
        if z & !4 != 0 {
            return None;
        }
        let mut book = Self::default();
        for (stage, selected) in [a, b, c].into_iter().enumerate() {
            let turn = z & (1 << stage) != 0;
            if selected == 0 {
                if turn {
                    return None;
                }
                continue;
            }
            let field = Field::new(stage, turn)?;
            if !book.mark(&field, Array { selected, turn }) {
                return None;
            }
        }
        Some(book)
    }
}
#[cfg(test)]
mod tests;
