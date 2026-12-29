//! Two different walks can carry exactly the same interference state.
//! A postcard records the *broken* journey and the station that went
//! dark. The recipient must build a different, unbroken journey.
use super::{
    Guide, PORTS, Root, Route, Test,
    spin::{Spin, walks},
};
use inf_core::save::{Kind, Save, tag};
use std::sync::OnceLock;

pub const KEY: &[u8; 4] = b"MISS";
const LEN: usize = 6;
const ABSENT: u8 = 255;

#[derive(Clone, Copy)]
struct Circuit {
    path: [u8; LEN],
    signal: Root,
    mask: u32,
}
fn mask(r: Route) -> u32 {
    r.hops().iter().fold(0, |a, i| a | 1 << i)
}
pub fn circuit(r: Route) -> bool {
    r.count() == LEN && r.here().port() == 0 && mask(r).count_ones() == LEN as u32
}

fn atlas() -> &'static [Circuit] {
    static TABLE: OnceLock<Vec<Circuit>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut all = Vec::new();
        walks(|r| {
            if circuit(r) {
                all.push(Circuit {
                    path: r.hops().try_into().unwrap(),
                    signal: Spin::lift(r).raw(),
                    mask: mask(r),
                });
            }
        });
        all.sort_unstable_by_key(|c| c.path);
        all
    })
}
/// Bound the range by the chosen stations *before* counting. Each tap
/// reduces the range, regardless of whether the player uses the hint.
fn range(r: Route) -> &'static [Circuit] {
    if r.count() > LEN {
        return &[];
    }
    let all = atlas();
    let path = r.hops();
    let lower = all.partition_point(|row| &row.path[..path.len()] < path);
    let tail = &all[lower..];
    &tail[..tail.partition_point(|row| row.path.starts_with(path))]
}

/// Count the number of replacements for each station in the broken
/// circuit. Zero means no valid letter can be made with that outage.
pub fn closures(r: Route) -> [u16; PORTS] {
    let mut ways = [0; PORTS];
    if !circuit(r) {
        return ways;
    }
    let target = Spin::lift(r).raw();
    for q in atlas().iter().filter(|q| q.signal == target) {
        for &p in r.hops() {
            if q.mask & (1 << p) == 0 {
                ways[usize::from(p)] += 1
            }
        }
    }
    ways
}

/// A route may never become physically stranded. The interference
/// signature is a *separate* constraint and can still be missed.
pub fn moves(r: Route, puzzle: Option<Seal>, hint: bool) -> Guide {
    let mut g = Guide::default();
    let dark = puzzle.map_or(0, |p| 1 << p.lost);
    let wanted = puzzle.filter(|_| hint).map(Seal::signature);
    for q in range(r) {
        if q.mask & dark != 0 || wanted.is_some_and(|s| s != q.signal) {
            continue;
        }
        g.count += 1;
        if let Some(i) = q.path.get(r.count()) {
            g.next |= 1 << i;
        }
    }
    g
}
pub fn advance(r: Route, to: usize, puzzle: Option<Seal>) -> Option<Route> {
    if to >= PORTS || r.count() >= LEN {
        return None;
    }
    let next = r.follow(Test::Free, to)?;
    (!range(next).is_empty() && puzzle.is_none_or(|p| mask(next) & (1 << p.lost) == 0))
        .then_some(next)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seal {
    original: Route,
    lost: u8,
}
impl Seal {
    pub fn new(original: Route, lost: usize) -> Option<Self> {
        if lost == 0 || lost >= PORTS || closures(original)[lost] == 0 {
            return None;
        }
        Some(Self {
            original,
            lost: lost as u8,
        })
    }
    pub fn original(self) -> Route {
        self.original
    }
    pub fn lost(self) -> usize {
        usize::from(self.lost)
    }
    pub fn signature(self) -> Root {
        Spin::lift(self.original).raw()
    }
    pub fn accepts(self, r: Route) -> bool {
        circuit(r) && mask(r) & (1 << self.lost) == 0 && Spin::lift(r).raw() == self.signature()
    }
    pub fn card(self) -> Card {
        Card {
            seal: self,
            reply: None,
        }
    }
    pub fn answer(self, r: Route) -> Option<Card> {
        self.accepts(r).then_some(Card {
            seal: self,
            reply: Some(r),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    seal: Seal,
    reply: Option<Route>,
}
impl Card {
    pub fn puzzle(self) -> Seal {
        self.seal
    }
    pub fn reply(self) -> Option<Route> {
        self.reply
    }
    pub fn save(self) -> Save {
        // Payload: version | lost station | 5 intermediate stations
        // | 5 reply stations or five identical absence markers.
        let mut bytes = vec![1, self.seal.lost];
        bytes.extend_from_slice(&self.seal.original.hops()[..5]);
        if let Some(reply) = self.reply {
            bytes.extend_from_slice(&reply.hops()[..5]);
        } else {
            bytes.extend_from_slice(&[ABSENT; 5]);
        }
        let mut s = Save::new(Kind::World);
        s.chunks.push((tag(KEY), bytes));
        s
    }
    pub fn read(s: &Save) -> Option<Self> {
        if s.kind != Kind::World || s.chunks.len() != 1 {
            return None;
        }
        let b = s.raw(KEY)?;
        if b.len() != 12 || b[0] != 1 || b[1] == 0 || usize::from(b[1]) >= PORTS {
            return None;
        }
        let path = |p: &[u8]| {
            let mut steps = [0; 6];
            steps[..5].copy_from_slice(p);
            Route::read(Test::Free, &steps)
        };
        let seal = Seal::new(path(&b[2..7])?, usize::from(b[1]))?;
        if b[7..] == [ABSENT; 5] {
            Some(seal.card())
        } else {
            seal.answer(path(&b[7..])?)
        }
    }
}

mod desk;
pub use desk::{Desk, SLOT, VISIT};

#[cfg(test)]
mod tests;
