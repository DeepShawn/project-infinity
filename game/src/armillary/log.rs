//! One in-progress route per challenge, and an independently replayable
//! successful route. Only port numbers go into a save, never a heading.
use super::{Route, Test};

pub const SLOT: &str = "armillary";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Log {
    test: Test,
    tries: [Route; 5],
    kept: [Option<Route>; 4],
}
impl Default for Log {
    fn default() -> Self {
        Self {
            test: Test::Triangle,
            tries: [Route::default(); 5],
            kept: [None; 4],
        }
    }
}
impl Log {
    pub fn test(&self) -> Test {
        self.test
    }
    pub fn route(&self) -> Route {
        self.tries[self.test as usize]
    }
    pub fn kept(&self, test: Test) -> Option<Route> {
        self.kept.get(test as usize).copied().flatten()
    }
    pub fn count(&self) -> usize {
        self.kept.iter().flatten().count()
    }

    pub fn select(&mut self, test: Test) -> bool {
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
        self.tries[self.test as usize] = r;
        if r.meets(self.test) {
            self.kept[self.test as usize] = Some(r);
        }
        true
    }
    pub fn sail(&mut self, to: usize) -> bool {
        self.record(self.route().follow(self.test, to))
    }
    pub fn undo(&mut self) -> bool {
        self.record(self.route().undo(self.test))
    }
    pub fn reset(&mut self) -> bool {
        self.record(Some(Route::default()))
    }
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
    pub fn recall(&mut self) -> bool {
        self.record(self.kept(self.test))
    }
    pub fn write(&self) -> Vec<u8> {
        let mut out = vec![1, self.test as u8];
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
        if !(11..=61).contains(&input.len()) {
            return None;
        }
        let [1, kind, rest @ ..] = input else {
            return None;
        };
        let mut log = Self {
            test: *Test::ALL.get(usize::from(*kind))?,
            ..Self::default()
        };
        let mut body = rest;
        let mut read = |test| {
            let (&len, next) = body.split_first()?;
            let (path, rest) = next.split_at_checked(usize::from(len))?;
            body = rest;
            Route::read(test, path)
        };
        for (slot, test) in log.tries.iter_mut().zip(Test::ALL) {
            *slot = read(test)?;
        }
        for ((slot, now), test) in log.kept.iter_mut().zip(log.tries).zip(Test::ALL) {
            let r = read(test)?;
            if r.count() > 0 {
                if !r.meets(test) {
                    return None;
                }
                *slot = Some(r)
            }
            if now.meets(test) && Some(now) != *slot {
                return None;
            }
        }
        body.is_empty().then_some(log)
    }
}
