//! Three cuts, four exercises and one plate sent by another player.
use super::{Cast, FLAT, LIMIT, Pose, STONES, TOLERANCE, card::Card};
use inf_core::{Codec, codec_struct};
use inf_dimension::{Polytope, fit::Contact};

pub(crate) const SLOT: &str = "facets";
pub const NAMES: [&str; 4] = ["镜中两面", "第二道斜切", "无对称心", "雪晶"];
pub const COUNT: usize = STONES.len();
const EDITION: u8 = 1;
const TARGET: [Pose; COUNT] = [[2, 0, 0], [2, -2, 0], [-1, 2, 1], [1, -2, 3]];
const INITIAL: [Pose; COUNT] = [[-2, 0, 0], FLAT, FLAT, FLAT];

fn dials(stage: usize) -> usize {
    (stage + 1).min(3)
}
fn legal(q: Pose, n: usize) -> bool {
    q.iter()
        .enumerate()
        .all(|(i, &a)| (-LIMIT..=LIMIT).contains(&a) && (i < n || a == 0))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Album {
    edition: u8,
    stage: u8,
    pieces: [Pose; COUNT],
    accepted: [Option<Pose>; COUNT],
    stone: u8,
    author: Pose,
}
codec_struct!(Album {
    edition,
    stage,
    pieces,
    accepted,
    stone,
    author
});

impl Default for Album {
    fn default() -> Self {
        Self {
            edition: EDITION,
            stage: 0,
            pieces: INITIAL,
            accepted: [None; COUNT],
            stone: 0,
            author: [1, -1, 2],
        }
    }
}

impl Album {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 96 {
            return None;
        }
        let a = Self::from_bytes(bytes).ok()?;
        if a.edition != EDITION
            || a.stage as usize >= COUNT
            || a.stone as usize >= COUNT
            || !legal(a.author, 3)
            || a.to_bytes() != bytes
        {
            return None;
        }
        for i in 0..COUNT {
            if !legal(a.pieces[i], dials(i)) {
                return None;
            }
            if let Some(q) = a.accepted[i] {
                if !legal(q, dials(i)) {
                    return None;
                }
                let b = Polytope::new(STONES[i]);
                if !Cast::cut(&b, q).matches(&Cast::cut(&b, TARGET[i])) {
                    return None;
                }
            }
        }
        Some(a)
    }
    pub fn stage(&self) -> usize {
        self.stage.into()
    }
    pub fn count(&self) -> usize {
        self.accepted.iter().flatten().count()
    }
    pub fn first_pose(&self) -> Option<Pose> {
        self.accepted[0]
    }
    pub fn accepted(&self, i: usize) -> bool {
        self.accepted.get(i).is_some_and(Option::is_some)
    }
    pub fn exercise(&mut self, i: usize) -> Option<Board> {
        let body = Polytope::new(*STONES.get(i)?);
        let mould = Cast::cut(&body, TARGET[i]);
        self.stage = i as u8;
        Some(Board::make(body, self.pieces[i], Some(mould), dials(i)))
    }
    pub fn resume(&mut self) -> Board {
        self.exercise(self.stage()).unwrap()
    }
    pub fn design(&self) -> Board {
        let body = Polytope::new(STONES[self.stone as usize]);
        Board::make(body, self.author, None, 3)
    }
    pub fn turn_stone(&mut self) -> Board {
        self.stone = (self.stone + 1) % COUNT as u8;
        self.design()
    }
    pub fn keep(&mut self, b: &Board) {
        if b.mould.is_some() {
            self.pieces[self.stage()] = b.pose;
        } else {
            self.author = b.pose;
        }
    }
    pub fn stamp(&mut self, b: &Board) -> bool {
        let i = self.stage();
        if b.body.kind != STONES[i]
            || !legal(b.pose, dials(i))
            || !b.exact()
            || !b.piece.matches(&Cast::cut(&b.body, TARGET[i]))
        {
            return false;
        }
        self.keep(b);
        self.accepted[i] = Some(b.pose);
        true
    }
    pub fn reset(&mut self) -> Board {
        self.pieces[self.stage()] = INITIAL[self.stage()];
        self.resume()
    }
}

pub struct Board {
    pub body: Polytope,
    pub piece: Cast,
    pub pose: Pose,
    pub mould: Option<Cast>,
    pub dials: usize,
    pub gaps: Option<[Contact; 3]>,
}

impl Board {
    pub fn guest(body: Polytope, mould: Cast) -> Self {
        Self::make(body, FLAT, Some(mould), 3)
    }
    fn make(body: Polytope, pose: Pose, mould: Option<Cast>, dials: usize) -> Self {
        let piece = Cast::cut(&body, pose);
        let gaps = mould.as_ref().and_then(|goal| piece.fit(goal));
        Self {
            body,
            piece,
            pose,
            dials,
            mould,
            gaps,
        }
    }
    pub fn change(&mut self, i: usize, value: i8) -> bool {
        if i >= self.dials || value == self.pose[i] || !(-LIMIT..=LIMIT).contains(&value) {
            return false;
        }
        self.pose[i] = value;
        self.piece = Cast::cut(&self.body, self.pose);
        self.gaps = self.mould.as_ref().and_then(|goal| self.piece.fit(goal));
        true
    }
    pub fn exact(&self) -> bool {
        self.gaps
            .is_some_and(|g| g.iter().all(|p| p.distance <= TOLERANCE))
    }
    pub fn worst(&self) -> Option<usize> {
        let g = self.gaps?;
        (0..3).max_by(|&a, &b| g[a].distance.total_cmp(&g[b].distance))
    }
    pub fn hint(&self) -> Option<(usize, i8)> {
        let cast = self.mould.as_ref()?;
        let nearest =
            Card::capture(&self.body, cast)?.nearest(&self.body, cast, self.pose, self.dials)?;
        let i = (0..self.dials).find(|&i| self.pose[i] != nearest[i])?;
        Some((i, (nearest[i] - self.pose[i]).signum()))
    }
    pub fn card(&self) -> Option<Card> {
        if self.mould.is_some() {
            return None;
        }
        let card = Card::capture(&self.body, &self.piece)?;
        let (_, other) = Card::read(&card.save())?;
        self.piece.matches(&other).then_some(card)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bearing_the_real_answer_is_the_only_way_to_keep_a_stamp() {
        let mut a = Album::default();
        let mut first = a.resume();
        assert!(!first.change(1, 2));
        assert!(!first.change(3, 3));
        assert!(!first.change(0, 4));
        assert!(!a.stamp(&first));
        let mut wrong = a.clone();
        wrong.accepted[0] = Some([0; 3]);
        assert!(Album::read(&wrong.to_bytes()).is_none());
        for (i, q) in TARGET.iter().enumerate() {
            let mut b = a.exercise(i).unwrap();
            assert!(!b.exact());
            for j in 0..b.dials {
                b.change(j, q[j]);
            }
            assert!(a.stamp(&b));
            assert_eq!(a.count(), i + 1);
            assert_eq!(Album::read(&a.to_bytes()).unwrap(), a);
            assert!(!a.reset().exact());
            assert!(a.accepted(i));
        }
        assert!(a.exercise(COUNT).is_none());
        a.author = [-128, 0, 0];
        assert!(Album::read(&a.to_bytes()).is_none());
    }
    #[test]
    fn a_guest_can_get_help_without_the_senders_dial_settings() {
        let mut a = Album::default();
        for _ in 0..COUNT {
            let design = a.turn_stone();
            let card = design.card().unwrap();
            let (body, cast) = Card::read(&card.save()).unwrap();
            let mut b = Board::guest(body, cast);
            assert!(!a.stamp(&b) && b.card().is_none());
            for _ in 0..18 {
                if b.exact() {
                    break;
                }
                let (i, sign) = b.hint().unwrap();
                assert!(b.change(i, b.pose[i] + sign));
            }
            assert!(b.exact() && b.hint().is_none());
        }
        assert_eq!(a.count(), 0);
    }
}
