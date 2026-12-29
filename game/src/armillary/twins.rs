//! The link of a vertex of the 24-cell is a cube. At each home port,
//! two directed spherical triangles must undo each other's holonomy.
//! The chart is local, addresses on screen and in cards are global.
use super::{Needle, PORTS, Route, Test, chart, ports};
use inf_core::save::{Kind, Save, tag};
use std::sync::OnceLock;

pub const KEY: &[u8; 4] = b"TWIN";

#[derive(Default)]
struct Frame {
    local: [u8; PORTS],
    world: [u8; PORTS],
}

fn frame(home: usize) -> &'static Frame {
    static FRAMES: OnceLock<[Frame; PORTS]> = OnceLock::new();
    &FRAMES.get_or_init(|| {
        let roots = &chart().vertices;
        std::array::from_fn(|station| {
            let base = roots[station];
            // A signed permutation takes this vertex to (1, 1, 0, 0).
            // Resolve the axis order by coordinate index. No camera enters
            // this basis, including on the negative half of the sphere.
            let mut order = [0, 1, 2, 3];
            order.sort_unstable_by_key(|&i| (base[i] == 0, i));
            let mut axes = Frame::default();
            for (i, p) in roots.iter().enumerate() {
                let q = order.map(|a| if base[a] < 0 { -p[a] } else { p[a] });
                let j = roots.iter().position(|v| *v == q).expect("root");
                axes.local[i] = j as u8;
                axes.world[j] = i as u8;
            }
            axes
        })
    })[home]
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Course {
    home: u8,
    route: Route,
}

impl Course {
    pub fn new(home: usize) -> Option<Self> {
        (home < PORTS).then_some(Self {
            home: home as u8,
            route: Route::default(),
        })
    }
    pub fn home(self) -> usize {
        usize::from(self.home)
    }
    pub fn count(self) -> usize {
        self.route.count()
    }
    pub fn route(self) -> Route {
        self.route
    }
    /// Station IDs include the home at step zero.
    pub fn stop(self, step: usize) -> Option<usize> {
        if step == 0 {
            return Some(self.home());
        }
        let j = usize::from(*self.route.hops().get(step - 1)?);
        Some(usize::from(frame(self.home()).world[j]))
    }
    pub fn here(self) -> usize {
        self.stop(self.count()).expect("current station")
    }
    pub fn neighbours(self) -> u32 {
        chart().neighbours(self.home())
    }
    /// Tangent coordinates of q - p/2 in a rotated orthonormal basis,
    /// scaled by sqrt(2). Exactly the eight sign vectors.
    pub fn corner(self, station: usize) -> Option<[i32; 3]> {
        if !chart().linked(self.home(), station) {
            return None;
        }
        let [a, b, c, d] = chart().vertices[usize::from(frame(self.home()).local[station])];
        Some([b - a, c + d, c - d])
    }
    /// Continuous sample for flight effects, never used to award a win.
    pub fn transit(self, station: usize, t: f64) -> Option<[f64; 3]> {
        let to = usize::from(*frame(self.home()).local.get(station)?);
        let (p, v) = self.route.here().transit(to, t)?;
        Some(super::compass(p, v))
    }
    pub fn opposite(self, station: usize) -> Option<usize> {
        let c = self.corner(station)?.map(|x| -x);
        ports(self.neighbours()).find(|&p| self.corner(p) == Some(c))
    }
    pub fn blocked(self) -> u32 {
        if self.count() < 3 {
            return 0;
        }
        (1 << self.stop(1).unwrap()) | (1 << self.stop(2).unwrap())
    }
    pub fn choices(self) -> u32 {
        let allowed = self.neighbours() & !self.blocked();
        match self.count() {
            0 | 3 => allowed,
            1 | 4 => chart().neighbours(self.here()) & allowed,
            2 | 5 => 1 << self.home(),
            _ => 0,
        }
    }
    pub fn step(self, station: usize) -> Option<Self> {
        if station >= PORTS || self.choices() & (1 << station) == 0 {
            return None;
        }
        let j = usize::from(frame(self.home()).local[station]);
        Some(Self {
            route: self.route.follow(Test::Free, j)?,
            ..self
        })
    }
    pub fn undo(self) -> Option<Self> {
        Some(Self {
            route: self.route.undo(Test::Free)?,
            ..self
        })
    }
    pub fn prefix(mut self, steps: usize) -> Option<Self> {
        if steps > self.count() {
            return None;
        }
        while self.count() > steps {
            self = self.undo()?;
        }
        Some(self)
    }
    /// Score using the transported integer arrow. Do not accept a rounded
    /// angular readout or a copy of the geometric hint as evidence.
    pub fn solved(self) -> bool {
        let n = self.route.here();
        self.count() == 6
            && self.here() == self.home()
            && n.raw() == Needle::NORTH.raw().map(|x| x * n.scale())
    }
    /// An isometry fixing home reverses all three tangent axes. Apply
    /// it to the first loop, then run that loop backwards. Only supply
    /// a next step when the moves already made still admit this solution.
    pub fn clue(self) -> Option<usize> {
        if !(3..6).contains(&self.count()) {
            return None;
        }
        let path = [
            self.opposite(self.stop(2)?)?,
            self.opposite(self.stop(1)?)?,
            self.home(),
        ];
        let k = self.count() - 3;
        if (0..k).any(|i| self.stop(i + 4) != Some(path[i])) {
            return None;
        }
        Some(path[k])
    }
    /// A blank lesson, an outbound triangle, or a verifiable response.
    /// Partial return journeys and unsuccessful attempts stay private.
    pub fn card(self) -> Save {
        let mut data = vec![1, self.home];
        if self.count() >= 3 {
            for i in [1, 2] {
                data.push(self.stop(i).unwrap() as u8);
            }
        }
        if self.solved() {
            for i in [4, 5] {
                data.push(self.stop(i).unwrap() as u8);
            }
        }
        let mut s = Save::new(Kind::World);
        s.chunks.push((tag(KEY), data));
        s
    }
    pub fn read(s: &Save) -> Option<Self> {
        if s.kind != Kind::World || s.chunks.len() != 1 {
            return None;
        }
        let [1, home, data @ ..] = s.raw(KEY)? else {
            return None;
        };
        if !matches!(data.len(), 0 | 2 | 4) {
            return None;
        }
        let mut c = Self::new(usize::from(*home))?;
        for leg in data.chunks_exact(2) {
            c = c
                .step(usize::from(leg[0]))?
                .step(usize::from(leg[1]))?
                .step(c.home())?;
        }
        (c.count() != 6 || c.solved()).then_some(c)
    }
}

#[cfg(test)]
mod tests;
