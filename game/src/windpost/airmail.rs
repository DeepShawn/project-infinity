//! Small public drawing. It carries two layers of marks, not trajectories.
//! A host rebuilds the street before a guest can play.
use super::{PAGE, Phase, Street, WIDTH, Wind};
use crate::{fix::Call, parallax::VISITS};
use inf_core::save::{FORMAT, Kind, Save, tag};

pub const KEY: &[u8; 4] = b"INK2";
const PACKED: usize = PAGE / 4;
const BYTES: usize = 3 + PACKED;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Postcard {
    site: usize,
    side: usize,
    bitmap: Vec<u8>,
}

impl Postcard {
    pub fn call(&self) -> Call {
        Call::story(self.site).expect("validated map")
    }
    pub fn save(&self) -> Save {
        let mut s = Save::new(Kind::World);
        let mut v = Vec::with_capacity(BYTES);
        v.extend_from_slice(&[1, self.site as u8, self.side as u8]);
        v.extend_from_slice(&self.bitmap);
        s.chunks.push((tag(KEY), v));
        s
    }
    /// Only three existing story sites and the two candidate streets.
    /// No arbitrary seed or scene index is passed on to the history worker.
    pub fn read(save: &Save) -> Option<Self> {
        if save.kind != Kind::World || save.version != FORMAT || save.chunks.len() != 1 {
            return None;
        }
        let raw = save.raw(KEY)?;
        if raw.len() != BYTES || raw[0] != 1 || raw[1] as usize >= VISITS.len() || raw[2] > 1 {
            return None;
        }
        let bitmap = &raw[3..];
        if !bitmap.iter().any(|&k| k & 0x55 != 0) {
            return None;
        }
        Some(Self {
            site: raw[1] as usize,
            side: raw[2] as usize,
            bitmap: bitmap.to_vec(),
        })
    }
    pub(super) fn at(&self, i: usize) -> u8 {
        (self.bitmap[i / 4] >> ((i % 4) * 2)) & 3
    }
    /// Both pens are deterministic. A slot in the shared cell can belong
    /// to only one author even where the two strokes coincide.
    pub fn unfold(&self, pair: [Street; 2]) -> Option<Wind> {
        if pair.iter().any(|p| p.site != self.site) {
            return None;
        }
        let mut w = Wind::new(pair);
        w.clear();
        w.side = self.side;
        for i in 0..PAGE {
            let q = self.at(i);
            if q & 1 != 0 {
                w.dot(i, false)
            }
            if q & 2 != 0 {
                w.dot(i, true)
            }
        }
        if !w.send() {
            return None;
        }
        Some(w)
    }
}

impl Wind {
    pub(super) fn dot(&mut self, i: usize, second: bool) {
        let (r, c) = (i / WIDTH, i % WIDTH);
        let nib = [21, 42, 7, 14][(r * 7 + c * 3 + c / 3) % 4];
        let paint = if second { 63 ^ nib } else { nib };
        if self.drawing[i] & paint == 0 {
            self.drawing[i] |= paint;
            self.mass += 3;
            if second {
                self.second[i] |= paint;
                self.blue += 3;
            }
        }
    }
    pub fn adding(&self) -> bool {
        self.add
    }
    pub fn blue(&self) -> u32 {
        self.blue
    }
    pub fn ready(&self) -> bool {
        self.mass > 0 && (!self.add || self.blue != 0)
    }
    pub fn dye(&self) -> Option<&[u8]> {
        if self.phase() == Phase::Draw {
            Some(&self.second)
        } else {
            self.gas.labels()
        }
    }
    pub fn postcard(&self) -> Option<Postcard> {
        if (!self.solved() && self.stage != Phase::Draw) || !self.ready() {
            return None;
        }
        let mut bitmap = vec![0u8; PACKED];
        for i in 0..PAGE {
            let a = u8::from(self.drawing[i] != self.second[i]);
            let b = u8::from(self.second[i] != 0);
            bitmap[i / 4] |= (a | b << 1) << ((i % 4) * 2);
        }
        Some(Postcard {
            site: self.street().site,
            side: self.side,
            bitmap,
        })
    }
    pub fn reply(&mut self) -> bool {
        if !self.solved() || self.blue > 0 || self.add {
            return false;
        }
        self.add = true;
        self.reset();
        self.other()
    }
    pub fn reset_blue(&mut self) {
        if self.stage == Phase::Draw && self.add {
            for (both, blue) in self.drawing.iter_mut().zip(&self.second) {
                *both &= !*blue
            }
            self.mass -= self.blue;
            self.blue = 0;
            self.second.fill(0);
            self.reset()
        }
    }
}
