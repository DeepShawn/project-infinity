//! Follow two independently inherited parts of a procedural animal.
//! Any two paths whose tips split and meet again make a playable question.

use inf_life::fauna::{
    AGES, Form, Gene, Role,
    family::{Family, Junction, Step},
};

/// A control traces the source of a shape parameter. Physical measurements
/// are derived from the entire body, not inherited independently in metres.
#[derive(Clone, Copy)]
pub struct Feature {
    pub part: usize,
    pub label: &'static str,
    pub size: fn(&Form) -> f64,
}
const fn feature(g: Gene, label: &'static str, size: fn(&Form) -> f64) -> Feature {
    Feature {
        part: g as usize,
        label,
        size,
    }
}

pub const FEATURES: [Feature; 10] = [
    feature(Gene::Leg, "腿长", |f| f.leg),
    feature(Gene::Neck, "颈长", |f| f.neck),
    feature(Gene::Tail, "尾长", |f| f.tail),
    feature(Gene::Snout, "吻长", |f| f.snout),
    feature(Gene::Slim, "躯干半径", |f| f.girth),
    feature(Gene::Head, "头部", |f| f.head),
    feature(Gene::Shank, "腿粗", |f| f.shank),
    feature(Gene::Ear, "耳长", |f| f.ear),
    feature(Gene::Wing, "翼长", |f| f.wing),
    feature(Gene::Chord, "翼宽", |f| f.chord),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    parts: [usize; 2],
    pub join: Junction,
}

impl Pair {
    pub fn source(self, i: usize) -> Feature {
        FEATURES[self.parts[i]]
    }
    pub fn see(self, f: &Family, age: usize) -> Option<[Step; 2]> {
        Some([
            f.at(age, self.source(0).part)?,
            f.at(age, self.source(1).part)?,
        ])
    }
    pub fn together(self, f: &Family, age: usize) -> bool {
        self.see(f, age).is_some_and(|[a, b]| a.slot == b.slot)
    }
}

/// All usable questions from a real group. Prefer visible separations and a
/// reunion with an individual the previous leader chart did not show.
pub fn questions(f: &Family) -> Vec<Pair> {
    let n = if f.origin().role() == Role::Flyer {
        FEATURES.len()
    } else {
        FEATURES.len() - 2
    };
    let mut choices = vec![];
    for (a, x) in FEATURES.iter().take(n).enumerate() {
        for (b, y) in FEATURES.iter().take(n).enumerate().skip(a + 1) {
            if let Some(join) = f.junction(x.part, y.part) {
                choices.push(Pair {
                    parts: [a, b],
                    join,
                })
            }
        }
    }
    choices.sort_by_key(|pair| {
        let j = pair.join;
        let span = j.apart - j.together;
        let unusual = pair.see(f, j.together).is_some_and(|v| !v[0].winner);
        let preferred = (4..=24).contains(&span) && j.together >= 3 && j.apart + 2 < AGES;
        (!preferred, !unusual, span.abs_diff(12), pair.parts)
    });
    choices
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reading {
    Present,
    Separate,
    Missed,
    Found,
}

pub struct Search {
    family: Box<Family>,
    pairs: Vec<Pair>,
    choice: usize,
    age: usize,
    recorded: bool,
}

impl Search {
    pub fn new(family: Box<Family>) -> Self {
        let pairs = questions(&family);
        Self {
            family,
            pairs,
            choice: 0,
            age: AGES - 1,
            recorded: false,
        }
    }
    pub fn family(&self) -> &Family {
        &self.family
    }
    pub fn count(&self) -> usize {
        self.pairs.len()
    }
    pub fn pair(&self) -> Option<Pair> {
        self.pairs.get(self.choice).copied()
    }
    pub fn number(&self) -> usize {
        self.choice
    }
    pub fn age(&self) -> usize {
        self.age
    }
    pub fn recorded(&self) -> bool {
        self.recorded
    }
    pub fn select(&mut self, by: isize) {
        if self.pairs.len() < 2 {
            return;
        }
        self.choice = (self.choice as isize + by.rem_euclid(self.pairs.len() as isize))
            .rem_euclid(self.pairs.len() as isize) as usize;
        self.recorded = false;
        self.age = AGES - 1;
    }
    pub fn seek(&mut self, age: usize) {
        self.age = age.min(AGES - 1);
    }
    pub fn view(&self) -> [Step; 2] {
        if let Some(pair) = self.pair() {
            pair.see(&self.family, self.age).unwrap()
        } else {
            [self.family.at(self.age, FEATURES[0].part).unwrap(); 2]
        }
    }
    pub fn inspect(&self) -> Option<Reading> {
        let pair = self.pair()?;
        Some(if self.age > pair.join.apart {
            Reading::Present
        } else if self.age > pair.join.together {
            Reading::Separate
        } else if self.age < pair.join.together {
            Reading::Missed
        } else {
            Reading::Found
        })
    }
    pub fn mark(&mut self) -> Option<Reading> {
        let q = self.inspect()?;
        if q == Reading::Found {
            self.recorded = true
        }
        Some(q)
    }
    pub fn ancestor(&self) -> Option<Step> {
        if !self.recorded {
            return None;
        }
        let pair = self.pair()?;
        let [a, b] = pair.see(&self.family, pair.join.together)?;
        (a.slot == b.slot && a.body == b.body).then_some(a)
    }
}

#[cfg(test)]
mod tests;
