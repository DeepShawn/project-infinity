//! Only initial conditions travel. A saved counterexample is checked by
//! running it again, including when the notebook arrived in a journey.
use super::{
    Flight, Point, TICKS, WORLDS,
    board::{Board, LESSONS, Mode},
    rule::{Claim, Note},
};
use inf_core::{Codec, codec_struct};

pub const SLOT: &str = "proofs";
pub const INCOMING: &str = "footnote";
const ABSENT: u8 = 255;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Book {
    edition: u8,
    lesson: u8,
    author: bool,
    draft: Note,
    last: [u8; 4],
    solutions: [u8; 3],
}
codec_struct!(Book {
    edition,
    lesson,
    author,
    draft,
    last,
    solutions
});
impl Default for Book {
    fn default() -> Self {
        Self {
            edition: 1,
            lesson: 0,
            author: false,
            draft: Note {
                claim: LESSONS[0].claim,
                witness: None,
            },
            last: [Point::CENTER.0; 4],
            solutions: [ABSENT; 3],
        }
    }
}
impl Book {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 64 {
            return None;
        }
        let b = Self::from_bytes(bytes).ok()?;
        if b.to_bytes() != bytes
            || b.edition != 1
            || b.lesson as usize >= LESSONS.len()
            || b.draft.witness.is_some()
            || b.last.iter().any(|p| *p as usize >= WORLDS)
        {
            return None;
        }
        b.draft.claim.compile()?;
        for (i, &k) in b.solutions.iter().enumerate() {
            if k != ABSENT {
                let mut flight = Flight::begin(Point::new(k as usize)?);
                let found = flight.advance(TICKS)?;
                if LESSONS[i].claim.compile()?.evaluate(found)? {
                    return None;
                }
            }
        }
        Some(b)
    }
    pub fn completed(&self) -> usize {
        self.solutions.iter().filter(|p| **p != ABSENT).count()
    }
    pub fn boundary(&self) -> Option<Point> {
        Point::new(self.solutions[0] as usize)
    }
    pub fn goto_boundary(&mut self) {
        self.lesson = 0;
        self.author = false;
    }
    pub fn claim(&self) -> Claim {
        self.draft.claim
    }
    pub fn desk(&self) -> Board {
        let mode = if self.author {
            Mode::Author
        } else {
            Mode::Lesson(self.lesson as usize)
        };
        let mut board = Board::new(mode, self.draft.claim).expect("validated claim");
        board.select(Point(
            self.last[if self.author { 3 } else { self.lesson as usize }],
        ));
        board
    }
    pub fn update(&mut self, board: &Board) {
        match board.mode {
            Mode::Guest(_) => (),
            Mode::Lesson(i) => {
                self.author = false;
                self.lesson = i as u8;
                self.last[i] = board.point().0;
            }
            Mode::Author => {
                self.author = true;
                self.last[3] = board.point().0;
                self.draft = board.question();
            }
        }
    }
    pub fn record(&mut self, board: &Board) -> bool {
        let Mode::Lesson(i) = board.mode else {
            return false;
        };
        let Some(note) = board.response() else {
            return false;
        };
        if i >= LESSONS.len() || note.claim != LESSONS[i].claim {
            return false;
        }
        self.update(board);
        self.solutions[i] = board.point().0;
        true
    }
    pub fn next(&mut self) {
        self.lesson = (self.lesson + 1) % LESSONS.len() as u8;
    }
    pub fn toggle(&mut self) {
        self.author = !self.author;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_external_stamp_is_recomputed_and_cannot_be_forged_by_changing_one_coordinate() {
        let mut b = Book::default();
        assert_eq!(b.completed(), 0);
        for (i, p) in [42, 6, 43].into_iter().enumerate() {
            let mut q = b.desk();
            q.select(Point::new(p).unwrap());
            assert!(!b.record(&q));
            q.step(TICKS);
            assert!(b.record(&q));
            assert_eq!(b.completed(), i + 1);
            assert_eq!(Book::read(&b.to_bytes()), Some(b.clone()));
            let mut wrong = b.clone();
            wrong.solutions[i] = Point::CENTER.0;
            assert_eq!(Book::read(&wrong.to_bytes()), None);
            b.next();
        }
        b.toggle();
        let mut q = b.desk();
        assert!(q.edit(LESSONS[2].claim));
        q.select(Point::new(33).unwrap());
        b.update(&q);
        let copy = Book::read(&b.to_bytes()).unwrap().desk();
        assert_eq!(copy.mode, Mode::Author);
        assert_eq!(copy.point(), q.point());
        assert_eq!(copy.claim(), q.claim());
        assert_eq!(copy.tested(), 0);
        assert_eq!(copy.response(), None);
    }
}
