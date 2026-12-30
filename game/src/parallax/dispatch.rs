//! A drawing travels as a list of choices. The recipient computes the two
//! plates, light cones, signs and both generations of the town independently.
use super::{VISITS, roll::Card};
use inf_core::save::{Kind, Save, tag};

pub const KEY: &[u8; 4] = b"FOLI";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dispatch {
    pub plates: Card,
    /// Both zero means the sender is asking for help.
    pub turns: [u8; 2],
}

impl Dispatch {
    pub fn read(f: &Save) -> Option<Self> {
        if f.kind != Kind::World || f.chunks.len() != 1 {
            return None;
        }
        let &[1, site, a, b, d, first, second] = f.raw(KEY)? else {
            return None;
        };
        let plates = Card {
            site: site as usize,
            record: Some([a, b, d]),
        };
        plates.save()?;
        if [first, second] != [0, 0]
            && (!(1..=32).contains(&first)
                || if site == 2 {
                    second <= first || second > 32
                } else {
                    second != 0
                })
        {
            return None;
        }
        Some(Self {
            plates,
            turns: [first, second],
        })
    }
    pub fn save(self) -> Option<Save> {
        VISITS.get(self.plates.site)?;
        let [a, b, d] = self.plates.record?;
        let [n, m] = self.turns;
        let mut f = Save::new(Kind::World);
        f.chunks
            .push((tag(KEY), vec![1, self.plates.site as u8, a, b, d, n, m]));
        (Self::read(&f) == Some(self)).then_some(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_and_route_are_bounded_before_generating_a_world() {
        let plates = Card {
            site: 0,
            record: Some([0, 6, 35]),
        };
        let invitation = Dispatch {
            plates,
            turns: [0, 0],
        };
        let parcel = invitation.save().unwrap();
        for (i, bad) in [
            (0, 0),
            (0, 2),
            (1, 3),
            (2, 12),
            (3, 12),
            (4, 4),
            (4, 121),
            (5, 33),
            (6, 1),
        ] {
            let mut tampered = invitation.save().unwrap();
            tampered.chunks[0].1[i] = bad;
            assert!(Dispatch::read(&tampered).is_none());
        }
        let mut other = invitation.save().unwrap();
        other.chunks.push(other.chunks[0].clone());
        assert!(Dispatch::read(&other).is_none());
        assert!(Dispatch::read(&plates.save().unwrap()).is_none());
        assert!(Card::read(&parcel).is_none());
        for turns in [[7, 0], [0, 7], [2, 2], [10, 9], [1, 33]] {
            let message = Dispatch {
                plates: Card { site: 2, ..plates },
                turns,
            };
            assert!(message.save().is_none());
        }
        for (i, record, answer) in [
            (0, [0, 6, 35], [6, 0]),
            (1, [9, 8, 11], [6, 0]),
            (2, [1, 11, 24], [7, 15]),
        ] {
            for turns in [[0, 0], answer] {
                let message = Dispatch {
                    plates: Card {
                        site: i,
                        record: Some(record),
                    },
                    turns,
                };
                let payload = message.save().unwrap();
                assert_eq!(Dispatch::read(&payload), Some(message));
                println!("delivery {i} {turns:?} {}", payload.to_code());
            }
        }
    }
}
