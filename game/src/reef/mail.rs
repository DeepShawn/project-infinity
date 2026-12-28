//! One fixed-size recipe. There are no solver flags in a letter. The
//! position of each tower is explicit so tie-breaking need not be shared.
use super::{Chart, LEN, resolve};
use crate::ripple::N;
use inf_core::save::{Kind, Save, tag};
use inf_physics::membrane::{END, PERIOD};
pub const KEY: &[u8; 4] = b"REEF";
const SIZE: usize = 1 + LEN + 4 + 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Letter {
    pub chart: Chart,
    pub sites: [usize; 2],
    pub reply: Option<usize>,
}
impl Letter {
    pub fn save(self) -> Save {
        let mut s = Save::new(Kind::World);
        let mut body = Vec::with_capacity(SIZE);
        body.push(1);
        body.extend_from_slice(&self.chart.write());
        for site in self.sites {
            body.extend_from_slice(&(site as u16).to_le_bytes());
        }
        body.push(self.reply.map_or(255, |k| k as u8));
        s.chunks.push((tag(KEY), body));
        s
    }
    pub fn read(s: &Save) -> Option<Self> {
        if s.kind != Kind::World || s.chunks.len() != 1 {
            return None;
        }
        let b = s.raw(KEY)?;
        if b.len() != SIZE || b[0] != 1 {
            return None;
        }
        let chart = Chart::read(&b[1..=LEN])?;
        let sites = [LEN + 1, LEN + 3].map(|i| u16::from_le_bytes([b[i], b[i + 1]]) as usize);
        if sites[0] == sites[1] || sites.iter().any(|&p| p >= N) {
            return None;
        }
        let reply = match b[SIZE - 1] as usize {
            255 => None,
            p if p < PERIOD => Some(p),
            _ => return None,
        };
        Some(Self {
            chart,
            sites,
            reply,
        })
    }
    /// Parse alone never authorizes an answer or lights the towers.
    /// A single simulation validates both towers as well as any reply.
    pub fn open(self) -> Option<super::Desk> {
        let mut water = self.chart.sea();
        water.advance(END);
        let pair = resolve(&water, self.sites)?;
        if self.reply.is_some_and(|t| t != pair.phase) {
            return None;
        }
        Some(super::Desk::guest(self, water, pair))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_letter_can_never_install_a_spurious_verdict() {
        let mut chart = Chart::default();
        chart.line(23, 71, true);
        let note = Letter {
            chart,
            sites: [862, 926],
            reply: None,
        };
        let data = note.save();
        assert_eq!(data.raw(KEY).unwrap().len(), 26);
        assert_eq!(data.raw(KEY).unwrap()[25], 255);
        let code = data.to_code();
        let decoded = Letter::read(&Save::from_code(&code, &[]).unwrap()).unwrap();
        assert_eq!(decoded, note);
        let mut guest = decoded.open().unwrap();
        assert!(guest.answered().is_none());
        guest.set_phase(15);
        let response = guest.answered().unwrap();
        let file = response.save().encode();
        let result = Letter::read(&Save::decode(&file, &[]).unwrap()).unwrap();
        let opened = result.open().unwrap();
        assert!(opened.solved() && opened.received());
        println!(
            "reef code {code} {} bytes, response {} bytes",
            data.encode().len(),
            file.len()
        );
        let mut bad = response;
        bad.reply = Some(14);
        assert!(bad.open().is_none());
        bad.reply = Some(24);
        assert!(Letter::read(&bad.save()).is_none());
        for sites in [[usize::MAX, 926], [862, 862], [0, 999], [862, 863]] {
            assert!(Letter { sites, ..note }.open().is_none());
        }
        let mut broken = data.clone();
        broken.chunks[0].1.push(1);
        assert!(Letter::read(&broken).is_none());
        let mut bad = data.clone();
        bad.chunks[0].1[0] = 2;
        assert!(Letter::read(&bad).is_none());
        let mut extra = data.clone();
        extra.put(b"WAVE", &0u16);
        assert!(Letter::read(&extra).is_none());
        assert!(data.encode().len() <= 64);
    }
}
