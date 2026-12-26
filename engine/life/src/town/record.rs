//! The years one might want to stand in, for a single place.
//! A record indexes the frozen history once, not once per frame.

use crate::folk::{AGES, History, Kind, STEP, STEPS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Settled,
    Empty,
    Return,
    Age(usize),
    Decline,
    Event(usize),
}

#[derive(Clone, Debug)]
pub struct Record {
    pub people: Vec<f32>,
    pub ages: Vec<usize>,
    pub changes: Vec<(usize, Change)>,
}

impl Record {
    pub fn new(h: &History, i: usize) -> Option<Self> {
        h.places.get(i)?;
        let mut people = vec![];
        let mut ages = vec![];
        let mut changes = vec![];
        let mut events = vec![None; STEPS];
        for (j, e) in h.events.iter().enumerate().filter(|(_, e)| e.place as usize == i) {
            let rank = match e.kind {
                Kind::Sign => 6,
                Kind::Wonder => 5,
                Kind::Voice | Kind::Seen | Kind::Leave => 4,
                Kind::Dawn | Kind::Found | Kind::Invent | Kind::Lost => 3,
                Kind::Cult | Kind::Fall => continue,
                _ => 1,
            };
            let at = &mut events[e.step as usize];
            if at.is_none_or(|(old, _)| old <= rank) {
                *at = Some((rank, j))
            }
        }
        let mut ever = false;
        let (mut last, mut prev) = (0.0, 0);
        for (s, event) in events.into_iter().enumerate() {
            let y = s as f64 * STEP;
            let n = h.folk(i, y);
            let age = h.age(i, y);
            people.push(n as f32);
            ages.push(age);
            let change = if n > 0.0 && !ever {
                Some(Change::Settled)
            } else if n > 0.0 && last == 0.0 {
                Some(Change::Return)
            } else if n == 0.0 && last > 0.0 {
                Some(Change::Empty)
            } else if let Some((_, j)) = event {
                Some(Change::Event(j))
            } else if age != prev {
                Some(Change::Age(age))
            } else if n < 0.35 * last && last > 1.0 {
                Some(Change::Decline)
            } else {
                None
            };
            if let Some(c) = change {
                changes.push((s, c))
            }
            ever |= n > 0.0;
            last = n;
            prev = age;
        }
        Some(Self { people, ages, changes })
    }

    pub fn turn(&self, step: usize, forward: bool) -> Option<usize> {
        if forward {
            self.changes.get(self.changes.partition_point(|(s, _)| *s <= step)).map(|c| c.0)
        } else {
            let end = self.changes.partition_point(|(s, _)| *s < step);
            self.changes[..end].last().map(|c| c.0)
        }
    }

    /// The most recent entry. Never tell someone about an event that is yet to happen.
    pub fn at(&self, step: usize) -> Option<(usize, Change)> {
        let end = self.changes.partition_point(|(s, _)| *s <= step);
        self.changes[..end].last().copied()
    }
}

impl Change {
    pub fn tell(self, h: &History, i: usize) -> String {
        let city = h.city(i);
        match self {
            Self::Settled => format!("最早的一群人在{city}安了家。"),
            Self::Empty => format!("{city}最后一户人家离开了。"),
            Self::Return => format!("人们又在{city}升起了炊烟。"),
            Self::Decline => format!("十年间，{city}的人口少了一大半。"),
            Self::Age(a) => format!("{city}走进了{}时代。", AGES[a]),
            Self::Event(j) => h.tell(&h.events[j]),
        }
    }
}
