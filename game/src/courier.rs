//! The falling star. Only observations travel between a sandbox, a living
//! world and a chamber. No precomputed census, path or outcome is stored.
use crate::{
    draft::Plan,
    explore::{Explorer, Place, arrive, cradle, folk::Era, ground::Feet},
    sandbox::scenes::Unit,
};
use inf_core::{
    V3, codec_struct, m,
    save::{Kind, Save},
};
use inf_life::{
    folk::{History, STEP, Sign},
    town::Town,
};
use inf_physics::cosmos::Event;

pub const YEAR: f64 = 5665.0;
pub const RECIPIENT: usize = 0;
const AU_METRES: f64 = 149_597_870_700.0;
const JULIAN_YEAR: f64 = 31_557_600.0;
const SOLAR_KG: f64 = 1.98847e30;
pub const KEY: &str = "courier";

/// Travel to a place, using the same procedural systems as a journey from orbit.
pub fn meadow(seed: u64) -> Explorer {
    let mut x = Explorer::new(seed, None);
    let home = cradle(x.here.seed, &x.here.rules);
    let dir = home.spot.expect("a place to stand");
    x.here = Place::new(seed, None, home);
    x.lg = 0.3;
    let mut f = Feet { dir, fwd: dir.any_perp(), pitch: 0.05, ground: 0.0 };
    f.turn(0.6);
    x.feet = Some(f);
    x.years = x.morning(dir);
    x
}

/// The room and the lab start ten metres from the same monument. Only
/// position, seed and time are specified. The inhabitants have yet to evolve.
pub fn square() -> (Explorer, Era) {
    let mut x = meadow(7);
    let l = x.here.land.as_ref().expect("an inhabited world");
    let place = &inf_life::folk::places(l, Some(arrive(l, 3)))[RECIPIENT];
    let back = inf_life::town::orientation(place.dir, place.seed).rot(V3::Z);
    let dir = (place.dir + back * (10.0 / l.radius)).norm();
    let mut f = Feet { dir, fwd: (dir * back.dot(dir) - back).norm(), pitch: 0.113, ground: 0.0 };
    f.turn(-0.065);
    x.feet = Some(f);
    x.lg = 0.23;
    x.years = x.morning(dir);
    let era = Era { world: l.seed, year: YEAR, signs: vec![] };
    (x, era)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub bodies: [u32; 2],
    pub joules: f64,
}
codec_struct!(Spark { bodies, joules });

impl Spark {
    /// Only physical two-body impacts have two nonzero IDs. A hand-triggered
    /// explosion carries a zero sentinel and is never a source of energy here.
    pub fn observe(event: &Event, unit: Unit) -> Option<Self> {
        let Event::Impact { energy, of, .. } = *event else { return None };
        let speed = (unit.au * AU_METRES) / (unit.year * JULIAN_YEAR);
        let hit = Spark { bodies: of, joules: energy * unit.sun * SOLAR_KG * speed * speed };
        hit.valid().then_some(hit)
    }
    pub fn best(events: &[Event], unit: Unit) -> Option<Self> {
        events.iter().filter_map(|e| Self::observe(e, unit)).max_by(|a, b| a.joules.total_cmp(&b.joules))
    }
    fn valid(self) -> bool {
        self.bodies[0] != self.bodies[1] && !self.bodies.contains(&0) && (1e23..=1e60).contains(&self.joules)
    }
    pub fn filters(self) -> u8 {
        (m::log10(self.joules).floor() - 15.0).clamp(1.0, 45.0) as u8
    }
    pub fn arrive(self, layers: u8) -> f64 {
        self.joules / m::pow(10.0, layers.min(self.filters()) as f64)
    }
    pub fn sign(self, layers: u8) -> Sign {
        let e = self.arrive(layers);
        let kind = if e < 1e18 {
            5
        } else if e < 1e22 {
            6
        } else {
            7
        };
        Sign { year: YEAR, kind, place: RECIPIENT as u16 }
    }
}

/// A witness can be made only from the two versions of the *same* place.
/// Quantized apertures keep old links independent of floating point thresholds.
#[derive(Clone, Debug, PartialEq)]
pub struct Receipt {
    pub before: u16,
    pub after: u16,
    pub old: u16,
    pub ruins: u16,
    pub board: Plan,
}
codec_struct!(Receipt { before, after, old, ruins, board });
impl Receipt {
    pub fn compare(original: &History, changed: &History, chosen: Sign) -> Option<Self> {
        if original.seed != changed.seed
            || !original.signs.is_empty()
            || changed.signs != [chosen]
            || chosen.place as usize != RECIPIENT
            || chosen.year != YEAR
            || !(5..=7).contains(&chosen.kind)
        {
            return None;
        }
        let place = RECIPIENT;
        let before = Town::at(original, place, YEAR)?;
        let after = Town::at(changed, place, YEAR)?;
        if before.seed != after.seed
            || after.sign != Some((History::step(YEAR) as u16, chosen.kind))
            || Town::at(original, place, YEAR - STEP)? != Town::at(changed, place, YEAR - STEP)?
        {
            return None;
        }
        let dawn = Town::at(original, place, before.first? as f64 * STEP)?;
        let board = Plan::rubbing(&original.city(place), [&dawn, &after, &before]);
        Some(Self {
            before: before.homes as u16,
            after: after.homes as u16,
            old: before.ruins as u16,
            ruins: after.ruins as u16,
            board,
        })
    }
    pub fn accepted(&self) -> bool {
        self.before > 0 && self.ruins > self.old && u32::from(self.after) * 5 >= u32::from(self.before) * 4
    }
}

/// A single local letter, never loaded from another player's share code.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Letter {
    pub spark: Option<Spark>,
    pub layers: u8,
    pub result: Option<Receipt>,
    pub sealed: bool,
}
codec_struct!(Letter { spark, layers, result, sealed });
impl Letter {
    pub fn pack(&self) -> Vec<u8> {
        let mut s = Save::new(Kind::Profile);
        s.put(b"MAIL", self);
        s.encode()
    }
    pub fn unpack(data: &[u8]) -> Option<Self> {
        if data.len() > 1024 {
            return None;
        }
        let save = Save::bounded(data, &[], 1024).ok()?;
        if save.kind != Kind::Profile {
            return None;
        }
        let l = save.get::<Self>(b"MAIL").ok()??;
        let Some(spark) = l.spark else { return (l == Letter::default()).then_some(l) };
        if !spark.valid() || l.layers > spark.filters() || (l.sealed && l.board().is_none()) {
            return None;
        }
        if let Some(r) = &l.result
            && (r.board.issue().is_some() || !r.board.four || r.before == 0 || r.after > 1024 || r.before > 1024)
        {
            return None;
        }
        Some(l)
    }
    pub fn collect(spark: Spark) -> Self {
        Self { spark: Some(spark), layers: spark.filters() / 2, ..Default::default() }
    }
    pub fn adjust(&mut self, layers: u8) {
        if let Some(s) = self.spark
            && !self.sealed
        {
            let new = layers.min(s.filters());
            if new != self.layers {
                self.layers = new;
                self.result = None
            }
        }
    }
    pub fn observe(&mut self, original: &History, changed: &History) -> bool {
        let Some(s) = self.spark else { return false };
        let Some(r) = Receipt::compare(original, changed, s.sign(self.layers)) else { return false };
        if self.sealed {
            return false;
        }
        self.result = Some(r);
        true
    }
    pub fn board(&self) -> Option<&Plan> {
        self.result.as_ref().filter(|r| r.accepted()).map(|r| &r.board)
    }
    pub fn step(&self) -> usize {
        if self.sealed {
            3
        } else if self.board().is_some() {
            2
        } else if self.spark.is_some() {
            1
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests;

/// Reproduce a delivery without a platform shell. The laboratory and
/// regression tests use the same scene, inputs and worker task as the player.
pub(crate) mod survey {
    use super::*;
    use crate::{
        app::work::{self, Done, Ground, Task},
        sandbox::{
            World,
            scenes::{Recipe, find},
        },
    };
    use inf_universe::system::Where;

    pub fn collision() -> Option<(u64, Spark)> {
        let r = Recipe::new(find("moon")?, 7, 600);
        let mut w = World::new(r, 0);
        (0..1800).find_map(|_| {
            w.live(1. / 60.);
            Spark::best(&w.happened, w.unit).map(|spark| (w.tick(), spark))
        })
    }

    pub fn history_task(x: &Explorer, signs: Vec<Sign>) -> Option<Task> {
        let Some(Where::Planet(i)) = x.here.path.body else { return None };
        let at =
            Ground { system: x.here.system.as_ref()?.seed, rules: x.here.rules, planet: i as u16, moon: u16::MAX, sites: vec![] };
        Some(Task::Folk { at, signs, map: 0 })
    }
    pub fn history(x: &Explorer, signs: Vec<Sign>) -> Option<Box<History>> {
        let Done::Folk(h, _) = work::run(&history_task(x, signs)?) else { return None };
        Some(h)
    }
}
