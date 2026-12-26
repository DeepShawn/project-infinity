//! The optical workshop. An author chooses the lengths and wiring, but
//! transmits only three half-lengths and a measured horizon. All solutions
//! are discovered anew from the six apertures of the collision world.
use super::{optics::gallery, *};
use inf_core::{
    codec_struct,
    save::{Kind, Save},
};
use inf_physics::rigid::ruler::{End, Extent};
use std::sync::Arc;

pub(crate) mod paper;

pub const KEY: &[u8; 4] = b"WEFT";
pub const MIN: u8 = 4;
pub const MAX: u8 = 12;
const REV: u8 = 1;
const SCALE: f64 = 100_000.;
pub type Lengths = [u8; 3];
pub type Wiring = [u8; 6];
pub const SEPARATE: Wiring = [1, 0, 3, 2, 5, 4];
pub const FIRST: Wiring = [3, 4, 5, 0, 1, 2];
pub const DEFAULT: Lengths = [4, 7, 10];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    edition: u8,
    lengths: Lengths,
    units: u32,
}
codec_struct!(Card {
    edition,
    lengths,
    units
});

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Route {
    pub wire: Wiring,
    pub path: [u8; 3],
    pub period: usize,
    pub ratio: f64,
    pub horizon: Option<f64>,
}

impl Route {
    fn units(&self) -> Option<u32> {
        self.horizon.map(|v| (v * SCALE).round() as u32)
    }
}

/// A catalogue is transient, computed only when dimensions change.
pub struct Catalog {
    lengths: Lengths,
    widths: [f64; 6],
    routes: Vec<Route>,
}

/// Every matching occurs once. Choosing a mate for the first unmatched
/// endpoint leaves one smaller matching. Recursion depth is exactly three.
fn matchings() -> Vec<Wiring> {
    fn fill(w: &mut Wiring, out: &mut Vec<Wiring>) {
        let Some(a) = w.iter().position(|&v| v == 6) else {
            out.push(*w);
            return;
        };
        for b in a + 1..6 {
            if w[b] != 6 {
                continue;
            }
            w[a] = b as u8;
            w[b] = a as u8;
            fill(w, out);
            w[a] = 6;
            w[b] = 6;
        }
    }
    let mut out = Vec::with_capacity(15);
    fill(&mut [6; 6], &mut out);
    out
}

fn build(lengths: Lengths, wire: Wiring, target: f64) -> Level {
    let mut l = Level::new("三重廊");
    l.powers |= power::SURVEY | power::FOLD | power::REWIND;
    l.places[0].mood = Mood::Deep;
    l.space(UP, Mood::Ember);
    l.space(UP, Mood::Mist);
    for (i, z) in lengths.into_iter().enumerate() {
        gallery(
            &mut l,
            i as u16,
            z as f64,
            true,
            [[3, 1], [4, 2], [5, 0]][i],
        );
    }
    for (p, b) in l.portals.iter_mut().zip(wire) {
        p.gate.link = Some(b.into());
    }
    l.goal.pos = at(0., 0.7, -2.65);
    l.script = format!("尺规 1\n0 0 0 {EYE} 0 0 -Z {target}");
    l.goal.logic = Logic::all(1);
    l.intro = format!("三条长廊，六扇门。\n点量尺，量出 {target:.3} 米的尽头。");
    l.note(0, at(0., 0., -2.4), 1.35, "接好三对门，留印后走进光心。");
    l
}

impl Catalog {
    pub fn new(lengths: Lengths) -> Option<Self> {
        if !lengths.iter().all(|v| (MIN..=MAX).contains(v)) {
            return None;
        }
        let level = build(lengths, SEPARATE, 1.);
        if level.fault().is_some() {
            return None;
        }
        let widths = core::array::from_fn(|i| level.portals[i].gate.half.x * 2.);
        let mut c = Chamber::new(Arc::new(level));
        let station = *c.built.stations.first()?;
        let mut routes = Vec::with_capacity(15);
        for wire in matchings() {
            // Six open, free gates. Everything else, including each solid,
            // stays fixed. The actual game rebuilds this same net on Sew.
            for (g, b) in Arc::make_mut(&mut c.ar).net.gates.iter_mut().zip(wire) {
                g.link = Some(u16::from(b));
            }
            let reading = station.read(&c, 0)?;
            let End::Loop(curve) = reading.end else {
                return None;
            };
            if curve.anchor != 0 || !(1..=3).contains(&curve.period) {
                return None;
            }
            let mut path = [6; 3];
            for (p, leg) in path.iter_mut().take(curve.period).zip(reading.legs.iter()) {
                *p = leg.exit?.try_into().ok()?;
            }
            let horizon = match curve.extent {
                Extent::Finite(v) if v > 0. && v < 1_000. => Some(v),
                Extent::Infinite => None,
                _ => return None,
            };
            routes.push(Route {
                wire,
                path,
                period: curve.period,
                ratio: curve.ratio,
                horizon,
            });
        }
        Some(Self {
            lengths,
            widths,
            routes,
        })
    }
    pub fn lengths(&self) -> Lengths {
        self.lengths
    }
    pub fn widths(&self) -> [f64; 6] {
        self.widths
    }
    pub fn routes(&self) -> &[Route] {
        &self.routes
    }
    pub fn get(&self, wire: Wiring) -> Option<&Route> {
        self.routes.iter().find(|r| r.wire == wire)
    }
    pub fn preview(&self, wire: Wiring) -> Option<Level> {
        let r = self.get(wire)?;
        Some(build(self.lengths, wire, r.horizon.unwrap_or(1.)))
    }
    pub fn solutions(&self, card: Card) -> usize {
        if self.lengths != card.lengths {
            return 0;
        }
        self.routes
            .iter()
            .filter(|r| r.units() == Some(card.units))
            .count()
    }
    pub fn card(&self, wire: Wiring) -> Option<Card> {
        let r = self.get(wire)?;
        let units = r.units()?;
        if r.period != 3
            || self
                .routes
                .iter()
                .any(|s| s.period < 3 && s.units() == Some(units))
        {
            return None;
        }
        Some(Card {
            edition: REV,
            lengths: self.lengths,
            units,
        })
    }
    pub fn options(&self) -> impl Iterator<Item = &Route> {
        self.routes.iter().filter(|r| self.card(r.wire).is_some())
    }
}
impl Card {
    pub fn lengths(self) -> Lengths {
        self.lengths
    }
    pub fn target(self) -> f64 {
        f64::from(self.units) / SCALE
    }
    pub fn room(self) -> Level {
        build(self.lengths, SEPARATE, self.target())
    }
    pub fn save(self) -> Save {
        let mut s = Save::new(Kind::Chamber);
        s.put(KEY, &self);
        s
    }
    pub fn read(s: &Save) -> Option<Self> {
        if s.kind != Kind::Chamber || s.chunks.len() != 1 || s.raw(KEY)?.len() > 12 {
            return None;
        }
        let card = s.get::<Self>(KEY).ok()??;
        if card.edition != REV || card.units == 0 || card.save() != *s {
            return None;
        }
        let catalog = Catalog::new(card.lengths)?;
        catalog
            .options()
            .find_map(|r| catalog.card(r.wire).filter(|&c| c == card))
    }
}

#[cfg(test)]
mod tests;
