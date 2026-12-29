//! Author and recipient have disjoint desks. A received puzzle cannot
//! edit the blocked station, or write a reply into the author's save.
use super::{Card, Guide, Route, Seal, Test, advance, closures, moves};

pub const SLOT: &str = "detour";
pub const VISIT: &str = "detour-in";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Desk {
    source: Route,
    seal: Option<Seal>,
    attempt: Route,
    solved: Option<Route>,
    received: Option<Card>,
    testing: bool,
}

impl Desk {
    pub fn open(card: Card) -> Self {
        Self {
            source: card.puzzle().original(),
            seal: Some(card.puzzle()),
            attempt: card.reply().unwrap_or_default(),
            solved: card.reply(),
            received: Some(card),
            testing: true,
        }
    }
    pub fn draft(source: Route) -> Option<Self> {
        let ways = closures(source);
        let cut = source
            .hops()
            .iter()
            .copied()
            .filter(|&p| ways[usize::from(p)] != 0)
            .min_by_key(|&p| ways[usize::from(p)])?;
        Some(Self {
            source,
            seal: Seal::new(source, usize::from(cut)),
            ..Self::default()
        })
    }
    pub fn received(self) -> Option<Card> {
        self.received
    }
    pub fn testing(self) -> bool {
        self.testing
    }
    pub fn seal(self) -> Option<Seal> {
        self.seal
    }
    pub fn selecting(self) -> bool {
        self.seal.is_some() && !self.testing
    }
    pub fn source(self) -> Route {
        self.source
    }
    pub fn route(self) -> Route {
        if self.testing {
            self.attempt
        } else {
            self.source
        }
    }
    pub fn marked(self) -> Option<Route> {
        self.solved
    }
    pub fn solved(self) -> bool {
        self.testing && self.seal.is_some_and(|s| s.accepts(self.attempt))
    }
    pub fn hint(self) -> Guide {
        moves(self.route(), self.seal, true)
    }
    pub fn step(self, to: usize) -> Option<Route> {
        advance(self.route(), to, self.seal)
    }
    pub fn fail_at(&mut self, v: usize) -> bool {
        if !self.selecting() {
            return false;
        }
        let Some(seal) = Seal::new(self.source, v) else {
            return false;
        };
        if self.seal != Some(seal) {
            *self = Self {
                source: self.source,
                seal: Some(seal),
                ..Self::default()
            }
        }
        true
    }
    pub fn tap(&mut self, v: usize) -> bool {
        if self.selecting() {
            return self.fail_at(v);
        }
        let Some(next) = self.step(v) else {
            return false;
        };
        if self.testing {
            self.attempt = next;
            if self.solved() {
                self.solved = Some(next)
            }
        } else if next.count() == 6 {
            let Some(full) = Self::draft(next) else {
                return false;
            };
            *self = full;
        } else {
            self.source = next
        }
        true
    }
    pub fn test(&mut self) -> bool {
        if !self.selecting() {
            return false;
        }
        self.testing = true;
        true
    }
    pub fn edit(&mut self) -> bool {
        if self.received.is_some() || !self.testing {
            return false;
        }
        self.testing = false;
        true
    }
    pub fn recall(&mut self) -> bool {
        if !self.testing {
            return false;
        }
        let Some(r) = self.solved else { return false };
        self.attempt = r;
        true
    }
    pub fn undo(&mut self) -> bool {
        let Some(shorter) = self.route().undo(Test::Free) else {
            return false;
        };
        if self.testing {
            self.attempt = shorter
        } else {
            *self = Self {
                source: shorter,
                ..Self::default()
            }
        }
        true
    }
    pub fn reset(&mut self) {
        if self.testing {
            self.attempt = Route::default()
        } else {
            *self = Self::default()
        }
    }
    pub fn outgoing(self) -> Option<Card> {
        let seal = self.seal?;
        if self.testing {
            seal.answer(self.attempt)
        } else {
            Some(seal.card())
        }
    }
    /// No derived counts, lamps, signatures or imported code in the
    /// checkpoint. A received reply can be recovered after another solve.
    pub fn write(self) -> Vec<u8> {
        let mut b = vec![
            1,
            u8::from(self.received.is_some()),
            u8::from(self.testing),
            self.seal.map_or(255, |s| s.lost() as u8),
        ];
        for route in [
            self.source,
            self.attempt,
            self.solved.unwrap_or_default(),
            self.received.and_then(Card::reply).unwrap_or_default(),
        ] {
            b.push(route.count() as u8);
            b.extend_from_slice(route.hops());
        }
        b
    }
    pub fn read(b: &[u8], guest: bool) -> Option<Self> {
        if !(8..=32).contains(&b.len()) {
            return None;
        }
        let &[1, role, testing, dark, ref tail @ ..] = b else {
            return None;
        };
        if role != u8::from(guest) || testing > 1 || guest && testing == 0 {
            return None;
        }
        let mut body = tail;
        let mut take = || {
            let (&n, rest) = body.split_first()?;
            if n > 6 {
                return None;
            }
            let (a, t) = rest.split_at_checked(usize::from(n))?;
            body = t;
            Route::read(Test::Free, a)
        };
        let source = take()?;
        let attempt = take()?;
        let mark = take()?;
        let reply = take()?;
        if !body.is_empty() || !guest && reply.count() != 0 {
            return None;
        }
        if dark == 255 {
            if guest
                || testing != 0
                || source.count() >= 6
                || attempt.count() + mark.count() != 0
                || moves(source, None, false).count == 0
            {
                return None;
            }
            return Some(Self {
                source,
                ..Self::default()
            });
        }
        let seal = Seal::new(source, usize::from(dark))?;
        if moves(attempt, Some(seal), false).count == 0 {
            return None;
        }
        let solved = (mark.count() != 0).then_some(mark);
        if solved.is_some_and(|r| !seal.accepts(r))
            || seal.accepts(attempt) && solved != Some(attempt)
        {
            return None;
        }
        let received = if !guest {
            None
        } else if reply.count() == 0 {
            Some(seal.card())
        } else {
            solved?;
            Some(seal.answer(reply)?)
        };
        Some(Self {
            source,
            seal: Some(seal),
            attempt,
            solved,
            received,
            testing: testing != 0,
        })
    }
}
