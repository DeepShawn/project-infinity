//! One in-progress route per challenge, and an independently replayable
//! successful route. Only port numbers go into a save, never a heading.
use super::{Route, Test, spin::Task};

pub const SLOT: &str = "armillary";

/// The two instruments share the same filing protocol. A family
/// supplies its own graph gates, scoring rule and exact byte budget.
pub trait Family: Copy + Eq {
    const ITEMS: [Self; 5];
    const MAX: usize;
    fn index(self) -> usize;
    fn rebuild(self, steps: &[u8]) -> Option<Route>;
    fn passed(self, r: Route) -> bool;
    fn advance(self, r: Route, to: usize) -> Option<Route>;
}

impl Family for Test {
    const ITEMS: [Self; 5] = Self::ALL;
    const MAX: usize = 61;
    fn index(self) -> usize {
        self as usize
    }
    fn rebuild(self, steps: &[u8]) -> Option<Route> {
        Route::read(self, steps)
    }
    fn passed(self, r: Route) -> bool {
        r.meets(self)
    }
    fn advance(self, r: Route, to: usize) -> Option<Route> {
        r.follow(self, to)
    }
}
impl Family for Task {
    const ITEMS: [Self; 5] = Self::ALL;
    const MAX: usize = 83;
    fn index(self) -> usize {
        self as usize
    }
    fn rebuild(self, steps: &[u8]) -> Option<Route> {
        self.load(steps)
    }
    fn passed(self, r: Route) -> bool {
        self.solved(r)
    }
    fn advance(self, r: Route, to: usize) -> Option<Route> {
        self.step(r, to)
    }
}

pub type Log = Book<Test>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Book<T> {
    test: T,
    tries: [Route; 5],
    kept: [Option<Route>; 4],
}
impl<T: Family> Default for Book<T> {
    fn default() -> Self {
        Self {
            test: T::ITEMS[0],
            tries: [Route::default(); 5],
            kept: [None; 4],
        }
    }
}
impl<T: Family> Book<T> {
    pub fn test(&self) -> T {
        self.test
    }
    pub fn route(&self) -> Route {
        self.tries[self.test.index()]
    }
    pub fn kept(&self, test: T) -> Option<Route> {
        self.kept.get(test.index()).copied().flatten()
    }
    pub fn count(&self) -> usize {
        self.kept.iter().flatten().count()
    }

    pub fn select(&mut self, test: T) -> bool {
        if test == self.test {
            return false;
        }
        self.test = test;
        true
    }
    fn record(&mut self, route: Option<Route>) -> bool {
        let Some(r) = route else { return false };
        if self.route() == r {
            return false;
        }
        self.tries[self.test.index()] = r;
        if self.test.passed(r) {
            self.kept[self.test.index()] = Some(r);
        }
        true
    }
    pub fn sail(&mut self, to: usize) -> bool {
        self.record(self.test.advance(self.route(), to))
    }
    pub fn undo(&mut self) -> bool {
        let route = self.route();
        self.record(
            route
                .hops()
                .split_last()
                .and_then(|(_, prefix)| self.test.rebuild(prefix)),
        )
    }
    pub fn reset(&mut self) -> bool {
        self.record(Some(Route::default()))
    }
    pub fn recall(&mut self) -> bool {
        self.record(self.kept(self.test))
    }
    pub fn write(&self) -> Vec<u8> {
        let mut out = vec![1, self.test.index() as u8];
        for route in self
            .tries
            .into_iter()
            .chain(self.kept.map(Option::unwrap_or_default))
        {
            out.push(route.count() as u8);
            out.extend_from_slice(route.hops());
        }
        out
    }
    pub fn read(input: &[u8]) -> Option<Self> {
        if !(11..=T::MAX).contains(&input.len()) {
            return None;
        }
        let [1, kind, rest @ ..] = input else {
            return None;
        };
        let mut log = Self {
            test: *T::ITEMS.get(usize::from(*kind))?,
            ..Self::default()
        };
        let mut body = rest;
        let mut read = |test: T| {
            let (&len, next) = body.split_first()?;
            let (path, rest) = next.split_at_checked(usize::from(len))?;
            body = rest;
            test.rebuild(path)
        };
        for (slot, test) in log.tries.iter_mut().zip(T::ITEMS) {
            *slot = read(test)?;
        }
        for ((slot, now), test) in log.kept.iter_mut().zip(log.tries).zip(T::ITEMS) {
            let r = read(test)?;
            if r.count() > 0 {
                if !test.passed(r) {
                    return None;
                }
                *slot = Some(r)
            }
            if test.passed(now) && Some(now) != *slot {
                return None;
            }
        }
        body.is_empty().then_some(log)
    }
}

impl Book<Test> {
    /// Compose the same two closed triangles in the other order. No
    /// direction is edited and a previous certificate remains available.
    pub fn exchange(&mut self) -> bool {
        if self.test != Test::Order {
            return false;
        }
        let r = self.route();
        let [a, b, 0, c, d, 0] = *r.hops() else {
            return false;
        };
        self.record(Route::read(self.test, &[c, d, 0, a, b, 0]))
    }
}
