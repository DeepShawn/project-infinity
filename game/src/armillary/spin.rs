//! Two coherent paths on the same 3-sphere as the armillary.
//!
//! The lift remembers more than any collection of ordinary arrows can.
//! A rotor and its negative turn the arrows identically but exchange
//! the bright and dark ports of a balanced spin interferometer.
use super::{Guide, PORTS, Root, Route, STEPS, Test, chart, visit};
use inf_core::{Quat, m};
use inf_dimension::transport::Arc3;
use std::sync::OnceLock;

fn multiply([a, b, c, d]: Root, [r, i, j, k]: Root) -> Root {
    [
        a * r - b * i - c * j - d * k,
        a * i + b * r + c * k - d * j,
        a * j - b * k + c * r + d * i,
        a * k + b * j - c * i + d * r,
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spin(Root);

impl Spin {
    pub const START: Self = Self([2, 0, 0, 0]);
    pub fn raw(self) -> Root {
        self.0
    }

    /// If q = p exp(A), parallel transport in the local frame turns by
    /// exp(-A/2). An edge has angle pi/3 and the imaginary components of
    /// q^-1 p are all +/- 1/2. The lift is (3,+/-1,+/-1,+/-1)/sqrt(12).
    /// Store the numerator over 2 sqrt(3)^n. Products have even entries
    /// and remain in the Hurwitz lattice. Max component at step 12: 1458.
    fn along(self, from: usize, to: usize) -> Self {
        let s = chart();
        debug_assert!(s.linked(from, to));
        let [r, i, j, k] = s.vertices[to];
        let [a, b, c, d] = multiply([r, -i, -j, -k], s.vertices[from]);
        debug_assert!(a == 1 && [b, c, d].iter().all(|x| x.abs() == 1));
        let z = multiply([3, b, c, d], self.0);
        debug_assert!(z.iter().all(|x| x % 2 == 0));
        Self(z.map(|x| x / 2))
    }
    /// Input is always an already validated walk of at most twelve edges.
    pub fn lift(r: Route) -> Self {
        let mut z = Self::START;
        let mut from = 0;
        for &to in r.hops() {
            z = z.along(from, usize::from(to));
            from = usize::from(to);
        }
        z
    }
    pub fn rotor(self) -> Quat {
        let [w, x, y, z] = self.0.map(f64::from);
        Quat { w, x, y, z }.norm()
    }
    /// Sign-preserving sample. Quat::slerp may change the sign.
    pub fn transit(r: Route, to: usize, fraction: f64) -> Option<Quat> {
        let s = chart();
        let from = r.here().port();
        if r.count() == STEPS || !s.linked(from, to) {
            return None;
        }
        let arc = Arc3::between(s.point(from)?, s.point(to)?)?;
        Some(arc.spin(fraction)? * Self::lift(r).rotor())
    }
}

/// Unpolarised spin-1/2 input, ideal equal splitting and no loss.
/// Re tr(A* B)/2 equals the signed Euclidean dot product in SU(2).
/// The second exit carries exactly the complementary intensity.
pub fn exits(a: Quat, b: Quat, phase: f64) -> [f64; 2] {
    let c = a.dot(b).clamp(-1., 1.);
    let share = 0.5 * (1. + c * m::cos(phase));
    [share, 1. - share]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Eclipse,
    Half,
    Twin,
    Double,
    Bench,
}

const DARK: Root = [-54, 0, 0, 0];
const OFFSET: [u8; 6] = [1, 2, 4, 16, 21, 0];

impl Task {
    pub const ALL: [Self; 5] = [
        Self::Eclipse,
        Self::Half,
        Self::Twin,
        Self::Double,
        Self::Bench,
    ];
    pub fn limit(self) -> usize {
        if matches!(self, Self::Double | Self::Bench) {
            STEPS
        } else {
            6
        }
    }
    pub fn guide_arm(self) -> Route {
        if self == Self::Twin {
            Route::read(Test::Free, &OFFSET).unwrap()
        } else {
            Route::default()
        }
    }
    pub fn load(self, steps: &[u8]) -> Option<Route> {
        if steps.len() > self.limit()
            || self == Self::Double && steps.get(5).is_some_and(|&p| p != 0)
        {
            return None;
        }
        Route::read(Test::Free, steps)
    }
    pub fn step(self, r: Route, to: usize) -> Option<Route> {
        if r.count() >= self.limit() || self == Self::Double && r.count() == 5 && to != 0 {
            return None;
        }
        r.follow(Test::Free, to)
    }
    pub fn solved(self, r: Route) -> bool {
        if r.count() != self.limit() || r.here().port() != 0 || self == Self::Bench {
            return false;
        }
        let raw = Spin::lift(r).raw();
        match self {
            Self::Eclipse => raw == DARK,
            Self::Half => matches!(raw, [0, -54 | 54, 0, 0]),
            Self::Twin => raw == Spin::lift(self.guide_arm()).raw().map(|x| -x),
            Self::Double => {
                let (first, second) = r.hops().split_at(6);
                let a = self.load(first);
                raw == [1458, 0, 0, 0]
                    && a.is_some_and(|a| Self::Eclipse.solved(a))
                    && second
                        .iter()
                        .all(|&x| x == 0 || x == 6 || !first.contains(&x))
            }
            Self::Bench => false,
        }
    }
    pub fn guidance(self, r: Route) -> Guide {
        let mut g = Guide::default();
        if self == Self::Bench || r.count() >= self.limit() {
            return g;
        }
        for path in answers(self) {
            if path.hops().starts_with(r.hops()) {
                g.count += 1;
                g.next |= 1 << path.hops()[r.count()];
            }
        }
        g
    }
}

/// Join two three-hop halves by meeting station. The 512 prefixes
/// yield only 11,968 closed walks. Two six-hop dark circles are enough
/// to search the fourth task without storing or trying 8^12 paths.
pub fn walks(mut f: impl FnMut(Route)) {
    let mut half: [Vec<[u8; 3]>; PORTS] = std::array::from_fn(|_| Vec::new());
    visit(Test::Free, Route::default(), 3, &mut |path| {
        half[path.here().port()].push(path.hops().try_into().unwrap());
    });
    for group in half {
        for &[i, j, k] in &group {
            for &[x, y, _] in &group {
                let full = Route::read(Test::Free, &[i, j, k, y, x, 0]).unwrap();
                f(full);
            }
        }
    }
}

pub fn answers(task: Task) -> &'static [Route] {
    static SOLUTIONS: OnceLock<[Vec<Route>; 4]> = OnceLock::new();
    if task == Task::Bench {
        return &[];
    }
    &SOLUTIONS.get_or_init(|| {
        let mut list: [Vec<Route>; 4] = std::array::from_fn(|_| Vec::new());
        walks(|r| {
            for test in [Task::Eclipse, Task::Half, Task::Twin] {
                if test.solved(r) {
                    list[test as usize].push(r)
                }
            }
        });
        for i in 0..list[0].len() {
            for j in 0..list[0].len() {
                let mut steps = [0; 12];
                steps[..6].copy_from_slice(list[0][i].hops());
                steps[6..].copy_from_slice(list[0][j].hops());
                let r = Task::Double.load(&steps).unwrap();
                if Task::Double.solved(r) {
                    list[3].push(r)
                }
            }
        }
        list
    })[task as usize]
}

pub const SLOT: &str = "spin";
pub type Book = super::log::Book<Task>;

/// The free bench may compare with any closed voyage. The reference
/// stores a path, never a rotor supplied by another player.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plate {
    pub book: Book,
    reference: Route,
}

impl Plate {
    pub fn arm(&self) -> Route {
        let task = self.book.test();
        if task == Task::Bench {
            self.reference
        } else {
            task.guide_arm()
        }
    }
    pub fn replace(&mut self) -> bool {
        let path = self.book.route();
        if self.book.test() != Task::Bench || path.here().port() != 0 || path.count() == 0 {
            return false;
        }
        self.reference = path;
        self.book.reset();
        true
    }
    /// Exchange two complete arms of the free bench. The stationary
    /// zero-step arm is a valid route, including for recovering a
    /// captured path. An open arm must not become a reference.
    pub fn exchange(&mut self) -> bool {
        if self.book.test() != Task::Bench || self.book.route().here().port() != 0 {
            return false;
        }
        let mut next = self.book;
        next.reset();
        for &i in self.reference.hops() {
            if !next.sail(usize::from(i)) {
                return false;
            }
        }
        self.reference = self.book.route();
        self.book = next;
        true
    }
    pub fn clear(&mut self) {
        if self.book.test() == Task::Bench {
            self.reference = Route::default()
        }
    }
    pub fn write(&self) -> Vec<u8> {
        let n = self.reference.count();
        let mut buf = vec![n as u8];
        buf.extend_from_slice(self.reference.hops());
        buf.extend_from_slice(&self.book.write());
        buf
    }
    pub fn read(data: &[u8]) -> Option<Self> {
        if !(12..=96).contains(&data.len()) {
            return None;
        }
        let (&n, tail) = data.split_first()?;
        let (a, b) = tail.split_at_checked(usize::from(n))?;
        let reference = Task::Bench.load(a)?;
        if reference.here().port() != 0 {
            return None;
        }
        let book = Book::read(b)?;
        Some(Self { reference, book })
    }
}

#[cfg(test)]
mod tests;
