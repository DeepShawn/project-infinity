//! An editor's private notebook. Never part of the postcard.
use super::*;

pub(crate) const SLOT: &str = "loom";
const PAGE: &[u8; 4] = b"WARP";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Drawing {
    revision: u8,
    pub lengths: Lengths,
    pub wire: Wiring,
    pub tested: Option<Card>,
}
codec_struct!(Drawing {
    revision,
    lengths,
    wire,
    tested
});

impl Default for Drawing {
    fn default() -> Self {
        Self {
            revision: REV,
            lengths: DEFAULT,
            wire: FIRST,
            tested: None,
        }
    }
}
impl Drawing {
    pub fn encode(&self) -> Vec<u8> {
        let mut s = Save::new(Kind::Chamber);
        s.put(PAGE, self);
        s.encode()
    }
    pub fn from_bytes(b: &[u8]) -> Option<(Self, Catalog)> {
        if b.len() > 96 {
            return None;
        }
        let s = Save::bounded(b, &[], 96).ok()?;
        let page = s.get::<Self>(PAGE).ok()??;
        if page.revision != REV || page.encode() != b {
            return None;
        }
        let set = Catalog::new(page.lengths)?;
        set.get(page.wire)?;
        if page.tested.is_some() && page.tested != set.card(page.wire) {
            return None;
        }
        Some((page, set))
    }
    pub fn portable(b: &[u8]) -> Option<Vec<u8>> {
        let (mut page, _) = Self::from_bytes(b)?;
        page.tested = None;
        Some(page.encode())
    }
    /// Pair the chosen ends and join both loose ends left behind. Keeping a
    /// perfect matching in the *editor* does not modify the normal game rules.
    pub fn pair(&mut self, a: usize, b: usize) -> bool {
        if a >= 6 || b >= 6 || a == b || self.wire[a] == b as u8 {
            return false;
        }
        let (c, d) = (self.wire[a], self.wire[b]);
        self.wire[c as usize] = d;
        self.wire[d as usize] = c;
        self.wire[a] = b as u8;
        self.wire[b] = a as u8;
        self.tested = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_changes_stay_in_the_enumeration() {
        let set = Catalog::new(DEFAULT).unwrap();
        for route in set.routes() {
            for a in 0..7 {
                for b in 0..7 {
                    let mut page = Drawing {
                        wire: route.wire,
                        tested: set.card(route.wire),
                        ..Default::default()
                    };
                    let before = page;
                    if page.pair(a, b) {
                        assert_ne!(page.wire, before.wire);
                        assert_eq!(page.wire[a], b as u8);
                        assert_eq!(page.tested, None);
                        assert!(set.get(page.wire).is_some());
                    } else {
                        assert_eq!(page, before);
                    }
                }
            }
        }
    }
    #[test]
    fn drawing_and_published_card_are_separate_documents() {
        let set = Catalog::new(DEFAULT).unwrap();
        let card = set.card(FIRST).unwrap();
        let page = Drawing {
            tested: Some(card),
            ..Default::default()
        };
        let b = page.encode();
        assert_eq!(Drawing::from_bytes(&b).unwrap().0, page);
        assert_eq!(Drawing::portable(&b).unwrap(), Drawing::default().encode());
        assert_eq!(Card::read(&Save::decode(&b, &[]).unwrap()), None);
        assert!(Drawing::from_bytes(&card.save().encode()).is_none());
        for wrong in [
            Drawing {
                wire: [6; 6],
                ..page
            },
            Drawing {
                wire: SEPARATE,
                ..page
            },
            Drawing {
                lengths: [0; 3],
                ..page
            },
            Drawing {
                revision: 2,
                ..page
            },
            Drawing {
                lengths: [9, 7, 10],
                ..page
            },
        ] {
            assert!(Drawing::from_bytes(&wrong.encode()).is_none())
        }
        let mut extra = Save::decode(&b, &[]).unwrap();
        extra.put(KEY, &card);
        assert!(Drawing::from_bytes(&extra.encode()).is_none());
    }
}
