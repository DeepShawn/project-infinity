//! Only the current experiment owns trajectories. The other squares remember
//! the four rounded observations; changing a claim never changes a measurement.
use super::{
    Facts, Flight, Point, TICKS, WORLDS,
    rule::{Claim, Clause, Judge, Measure, Note},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inquiry {
    Unknown,
    Counterexample(Point),
    CheckedGrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Lesson(usize),
    Author,
    Guest(Note),
}

pub struct Lesson {
    pub title: &'static str,
    pub clue: &'static str,
    pub story: &'static str,
    pub claim: Claim,
}

pub const LESSONS: [Lesson; 3] = [
    Lesson {
        title: "边界",
        clue: "试试让三颗星跑得快一些，再松开引力。",
        story: "我在三体舞场外画了一道圆。所有开局都会留在里面吗？",
        claim: Claim {
            a: Clause {
                measure: Measure::Peak,
                lower: false,
                amount: 26,
            },
            b: None,
        },
    },
    Lesson {
        title: "缺席",
        clue: "让它们慢一点，再把引力推高。星星碰到一起会合并。",
        story: "一年过去，点名的时候，真的每一次都能见到三颗星吗？",
        claim: Claim {
            a: Clause {
                measure: Measure::Stars,
                lower: true,
                amount: 3,
            },
            b: None,
        },
    },
    Lesson {
        title: "回头客",
        clue: "先找能飞过边界的开局。在那些开局中找年末又缩回来的那一个。",
        story: "如果有星飞过一条远界，到年末一定还有星留在近界以外吗？",
        claim: Claim {
            a: Clause {
                measure: Measure::Peak,
                lower: false,
                amount: 31,
            },
            b: Some((
                false,
                Clause {
                    measure: Measure::Outer,
                    lower: true,
                    amount: 26,
                },
            )),
        },
    },
];
pub struct Board {
    pub mode: Mode,
    pub flight: Flight,
    claim: Claim,
    judge: Judge,
    records: [Option<Facts>; WORLDS],
    verdicts: [Option<bool>; WORLDS],
    survey: bool,
    fault: bool,
}
impl Board {
    pub fn new(mode: Mode, own: Claim) -> Option<Self> {
        let (claim, p) = match mode {
            Mode::Lesson(i) => (LESSONS.get(i)?.claim, Point::CENTER),
            Mode::Author => (own, Point::CENTER),
            Mode::Guest(note) => (note.claim, note.witness.unwrap_or(Point::CENTER)),
        };
        let judge = claim.compile()?;
        Some(Self {
            mode,
            flight: Flight::begin(p),
            claim,
            judge,
            records: [None; WORLDS],
            verdicts: [None; WORLDS],
            survey: false,
            fault: false,
        })
    }
    pub fn claim(&self) -> Claim {
        self.claim
    }
    pub fn point(&self) -> Point {
        self.flight.point
    }
    pub fn facts(&self, p: Point) -> Option<Facts> {
        self.records[p.index()]
    }
    pub fn tested(&self) -> usize {
        self.verdicts.iter().flatten().count()
    }
    pub fn rejected(&self) -> usize {
        self.verdicts.iter().filter(|r| **r == Some(false)).count()
    }
    pub fn verdict(&self, p: Point) -> Option<bool> {
        self.verdicts[p.index()]
    }
    pub fn live(&self) -> Option<bool> {
        self.flight.facts()?;
        self.verdict(self.point())
    }
    pub fn fault(&self) -> bool {
        self.fault
    }
    pub fn surveying(&self) -> bool {
        self.survey
    }
    pub fn inquiry(&self) -> Inquiry {
        if let Some(k) = self.verdicts.iter().position(|x| *x == Some(false)) {
            Inquiry::Counterexample(Point::new(k).expect("grid"))
        } else if self.tested() == WORLDS {
            Inquiry::CheckedGrid
        } else {
            Inquiry::Unknown
        }
    }
    pub fn response(&self) -> Option<Note> {
        if self.live()? {
            return None;
        }
        Some(Note {
            claim: self.claim,
            witness: Some(self.point()),
        })
    }
    pub fn question(&self) -> Note {
        Note {
            claim: self.claim,
            witness: None,
        }
    }
    pub fn select(&mut self, p: Point) {
        self.survey = false;
        if self.point() != p {
            self.flight = Flight::begin(p)
        }
    }
    pub fn edit(&mut self, claim: Claim) -> bool {
        if self.mode != Mode::Author {
            return false;
        }
        let Some(judge) = claim.compile() else {
            return false;
        };
        let mut next = [None; WORLDS];
        for (i, f) in self.records.iter().enumerate() {
            if let Some(x) = f {
                let Some(b) = judge.evaluate(*x) else {
                    return false;
                };
                next[i] = Some(b)
            }
        }
        self.claim = claim;
        self.judge = judge;
        self.verdicts = next;
        true
    }
    pub fn toggle_survey(&mut self) {
        if !matches!(self.mode, Mode::Lesson(_)) && self.tested() < WORLDS && !self.fault {
            self.survey = !self.survey;
        }
    }
    /// The caller supplies a count, never a dt. Visiting a square interrupts
    /// the scan without giving credit for a partial orbit.
    pub fn step(&mut self, budget: usize) {
        if budget == 0 || self.fault {
            return;
        }
        if self.flight.tick() == TICKS {
            if !self.survey {
                return;
            }
            let Some(k) = self.records.iter().position(Option::is_none) else {
                self.survey = false;
                return;
            };
            self.flight = Flight::begin(Point::new(k).expect("grid"))
        }
        if let Some(facts) = self.flight.advance(budget.min(TICKS)) {
            let k = self.point().index();
            let Some(verdict) = self.judge.evaluate(facts) else {
                self.fault = true;
                self.survey = false;
                return;
            };
            self.records[k] = Some(facts);
            self.verdicts[k] = Some(verdict);
            if self.tested() == WORLDS {
                self.survey = false;
            }
        }
    }
}
