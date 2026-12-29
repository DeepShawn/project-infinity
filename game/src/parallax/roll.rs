//! One visit, two plates and a measurement. A postcard can contain the
//! chosen nights and distance. No computed solution is trusted.
use super::{NIGHTS, Night, Pair, Plates, VISITS};
use inf_core::save::{Kind, Save, tag};

pub const KEY: &[u8; 4] = b"GLAS";
pub const MIN: u8 = 5;
pub const MAX: u8 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Gap,
    First,
    Second,
    Focus,
    Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Sun,
    Below,
    NoReturn,
    Small,
    Near,
    Far,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub site: usize,
    pub record: Option<[u8; 3]>,
}

impl Card {
    pub fn visit(site: usize) -> Self {
        Self { site, record: None }
    }

    pub fn read(file: &Save) -> Option<Self> {
        if file.kind != Kind::World || file.chunks.len() != 1 {
            return None;
        }
        let [1, site, rest @ ..] = file.raw(KEY)? else {
            return None;
        };
        let site = usize::from(*site);
        VISITS.get(site)?;
        let record = match rest {
            [] => None,
            &[a, b, d] if usize::from(a.max(b)) < NIGHTS && (MIN..=MAX).contains(&d) => {
                Some([a, b, d])
            }
            _ => return None,
        };
        Some(Self { site, record })
    }

    pub fn save(self) -> Option<Save> {
        VISITS.get(self.site)?;
        let mut f = Save::new(Kind::World);
        let mut data = vec![1, self.site as u8];
        if let Some(answer) = self.record {
            data.extend(answer);
        }
        f.chunks.push((tag(KEY), data));
        (Self::read(&f) == Some(self)).then_some(f)
    }

    pub fn replay(self, plates: &Plates) -> Option<Roll> {
        let mut r = Roll::default();
        if let Some([a, b, d]) = self.record {
            r.advance(plates).ok()?;
            r.choose(usize::from(a));
            r.advance(plates).ok()?;
            r.choose(usize::from(b));
            r.advance(plates).ok()?;
            r.tune(d);
            r.advance(plates).ok()?;
        }
        Some(r)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roll {
    pub phase: Phase,
    pub nights: [usize; 2],
    pub dial: u8,
}

impl Default for Roll {
    fn default() -> Self {
        Self {
            phase: Phase::Gap,
            nights: [0; 2],
            dial: 60,
        }
    }
}

impl Roll {
    pub fn card(self, site: usize) -> Option<Card> {
        (self.phase == Phase::Fixed).then_some(Card {
            site,
            record: Some([self.nights[0] as u8, self.nights[1] as u8, self.dial]),
        })
    }
    pub fn choose(&mut self, index: usize) {
        if index < NIGHTS {
            match self.phase {
                Phase::First => self.nights[0] = index,
                Phase::Second => self.nights[1] = index,
                _ => {}
            }
        }
    }
    pub fn tune(&mut self, d: u8) {
        if self.phase == Phase::Focus {
            self.dial = d.clamp(MIN, MAX);
        }
    }
    pub fn page(self) -> usize {
        usize::from(!matches!(self.phase, Phase::Gap | Phase::First))
    }
    pub fn night(self, p: &Plates) -> Night {
        let k = self.page();
        p.nights[k][self.nights[k]]
    }
    pub fn pair(self, p: &Plates) -> Option<Pair> {
        p.pair(self.nights[0], self.nights[1])
    }
    pub fn ready(self, p: &Plates) -> Result<(), Block> {
        match self.phase {
            Phase::Gap | Phase::Fixed => Ok(()),
            Phase::First | Phase::Second => {
                let at = self.night(p);
                if at.sun > -super::CLEAR {
                    return Err(Block::Sun);
                }
                if at.altitude(p.target) < super::CLEAR {
                    return Err(Block::Below);
                }
                if self.phase == Phase::First {
                    if !(0..NIGHTS).any(|i| p.pair(self.nights[0], i).is_some()) {
                        return Err(Block::NoReturn);
                    }
                } else if self.pair(p).is_none() {
                    return Err(Block::Small);
                }
                Ok(())
            }
            Phase::Focus => {
                let pair = self.pair(p).ok_or(Block::Small)?;
                // A division is a tenth of a light year. Resolve to the
                // nearest division using only the two measured rays.
                let range = pair.range * 10.;
                if self.dial as f64 + 0.5 < range {
                    Err(Block::Near)
                } else if self.dial as f64 - 0.5 > range {
                    Err(Block::Far)
                } else {
                    Ok(())
                }
            }
        }
    }
    pub fn advance(&mut self, p: &Plates) -> Result<(), Block> {
        self.ready(p)?;
        self.phase = match self.phase {
            Phase::Gap => Phase::First,
            Phase::First => Phase::Second,
            Phase::Second => Phase::Focus,
            Phase::Focus | Phase::Fixed => Phase::Fixed,
        };
        Ok(())
    }
    pub fn rewind(&mut self) {
        self.phase = match self.phase {
            Phase::First | Phase::Gap => Phase::Gap,
            Phase::Second => Phase::First,
            Phase::Focus => Phase::Second,
            Phase::Fixed => Phase::Focus,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_cards_are_bounded() {
        for site in 0..VISITS.len() {
            let card = Card::visit(site);
            let save = card.save().unwrap();
            assert_eq!(Card::read(&save), Some(card));
            println!("INVITE {site} {}", save.to_code());
        }
        assert!(Card::visit(VISITS.len()).save().is_none());
        let mut file = Card::visit(0).save().unwrap();
        for data in [
            &[1u8, 0, 1][..],
            &[2, 0],
            &[1, 3],
            &[1, 0, 12, 0, 35],
            &[1, 0, 0, 13, 35],
            &[1, 0, 0, 0, 121],
            &[1, 0, 1, 1, 2],
            &[1, 0, 1, 1, 35, 0],
        ] {
            file.chunks[0].1 = data.to_vec();
            assert!(Card::read(&file).is_none());
        }
        file.chunks[0].1 = vec![1, 0];
        file.chunks.push(file.chunks[0].clone());
        assert!(Card::read(&file).is_none());
    }
}
