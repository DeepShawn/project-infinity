//! Stationary optical instruments. A recording carries the station index,
//! never the result. Echoes therefore use the topology of their own present.
use crate::chamber::Chamber;
use crate::level::{Level, power};
use inf_core::{V4, v4};
use inf_physics::rigid::ruler::{self, End, Extent, Reading};

#[cfg(test)]
mod tests;
pub const MAX_STATIONS: usize = 8;
pub const REACH: f64 = 512.;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Objective {
    Horizon(f64),
    Divergent,
}

impl Objective {
    pub fn holds(self, result: &Reading) -> bool {
        let End::Loop(path) = result.end else {
            return false;
        };
        match (self, path.extent) {
            (Self::Horizon(want), Extent::Finite(v)) => (want - v).abs() <= 0.0001,
            (Self::Divergent, Extent::Infinite) => true,
            _ => false,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub space: u16,
    pub origin: V4,
    pub direction: V4,
    pub goal: Objective,
    pub signal: u8,
    // Stored in a free bit above all physical levers on the same sheet.
    pub bit: u64,
}

impl Station {
    pub fn read(&self, world: &Chamber, sheet: usize) -> Option<Reading> {
        world.sheets.get(sheet)?;
        let space = (sheet * world.places() + self.space as usize)
            .try_into()
            .ok()?;
        ruler::measure(
            &world.ar,
            &world.bodies,
            space,
            self.origin,
            self.direction,
            REACH,
            None,
        )
    }
}

/// A bounded, declarative instrument language. The opt-in version header
/// leaves the script field of old levels inert. No executable input.
pub fn stations(l: &Level) -> Option<Vec<Station>> {
    if l.powers & power::SURVEY == 0 {
        return Some(vec![]);
    }
    if l.script.len() > 2048 {
        return None;
    }
    let mut lines = l.script.lines().map(str::trim).filter(|s| !s.is_empty());
    if lines.next()? != "尺规 1" {
        return None;
    }
    let mut out = vec![];
    for line in lines {
        let k = l.levers.len().checked_add(out.len())?;
        if out.len() >= MAX_STATIONS || k >= 64 {
            return None;
        }
        let mut words = line.split_whitespace();
        let signal: u8 = words.next()?.parse().ok()?;
        let space: u16 = words.next()?.parse().ok()?;
        if signal >= 64 || space as usize >= l.places.len() {
            return None;
        }
        let mut number = || {
            words
                .next()?
                .parse::<f64>()
                .ok()
                .filter(|x| x.abs() <= 10000.)
        };
        let origin = v4(number()?, number()?, number()?, number()?);
        let direction = match words.next()? {
            "+X" => V4::X,
            "-X" => -V4::X,
            "+Y" => V4::Y,
            "-Y" => -V4::Y,
            "+Z" => V4::Z,
            "-Z" => -V4::Z,
            "+W" => V4::W,
            "-W" => -V4::W,
            _ => return None,
        };
        if !l.four && (origin.w != 0. || direction.w != 0.) {
            return None;
        }
        let goal = match words.next()? {
            "∞" => Objective::Divergent,
            s => Objective::Horizon(
                s.parse::<f64>()
                    .ok()
                    .filter(|v| (0.01..=10000.).contains(v))?,
            ),
        };
        if words.next().is_some() {
            return None;
        }
        out.push(Station {
            space,
            origin,
            direction,
            goal,
            signal,
            bit: 1 << k,
        });
    }
    (!out.is_empty()).then_some(out)
}
