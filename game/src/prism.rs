//! From the density peaks on the first screen into the very same web.
//! Pixels select a cluster locally. Identity is the ordinal plus the web
//! seed, so neither resolution nor a device's particles enter a saved route.
use crate::explore::{Explorer, LW, Place, cradle_in, facing, path::Path};
use inf_core::{V3, codec_struct, m};
use inf_universe::rules::Rules;

#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub seed: u64,
    pub path: Path,
    pub name: String,
    pub galaxy: String,
    pub climate: String,
    pub surface: u64,
    pub radius: f64,
    pub moons: u8,
}
codec_struct!(Route {
    seed,
    path,
    name,
    galaxy,
    climate,
    surface,
    radius,
    moons
});

impl Route {
    /// Keep the expensive garden search off the input and rendering thread.
    pub fn new(seed: u64, knot: u16) -> Self {
        let path = cradle_in(seed, &Rules::home(), knot);
        let at = Place::new(seed, None, path.clone());
        let galaxy = at
            .galaxy
            .as_ref()
            .map_or_else(String::new, |g| g.name.clone());
        let mut route = Self {
            seed,
            path,
            name: galaxy.clone(),
            galaxy,
            climate: "星系".into(),
            surface: 0,
            radius: 0.,
            moons: 0,
        };
        if let Some(l) = at.land.as_ref() {
            route.name = l.name.clone();
            route.surface = l.seed;
            route.radius = l.radius;
            route.climate = l.climate.name().into();
            route.moons = at.planet().map_or(0, |p| p.moons.len().min(255) as u8);
        }
        route
    }
    pub fn matches(&self, seed: u64, index: u16) -> bool {
        self.path.knot.is_some_and(|k| (k as u16) == index)
            && self.seed == seed
            && self.path.ring == 0
            && self.radius.is_finite()
            && self.path.spot.is_none_or(|d| (d.len2() - 1.).abs() < 1e-6)
    }
    /// A separate outing, based on the last displayed camera. The itinerary
    /// traverses each intermediate scale, and the usual controls can stop it.
    pub fn depart(&self, peaks: &[V3], aim: &Aim) -> Option<Explorer> {
        let i = self.path.knot? as u16;
        peaks.get(i as usize)?;
        let mut x = Explorer::new(self.seed, None);
        x.rot = facing(aim.axes[2], aim.axes[1]);
        x.lg = LW + m::log10(aim.eye.len().max(1.1));
        x.knots[0] = peaks.to_vec();
        x.travel(self.path.clone(), None, aim.tan[0].min(aim.tan[1]));
        Some(x)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Aim {
    pub eye: V3,
    pub axes: [V3; 3],
    pub tan: [f64; 2],
    pub size: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub id: u16,
    pub at: [f32; 2],
}
fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

impl Aim {
    pub fn project(&self, point: V3) -> Option<[f32; 2]> {
        let line = point - self.eye;
        let z = -line.dot(self.axes[2]);
        if z <= 1e-6 {
            return None;
        }
        let x = line.dot(self.axes[0]) / (z * self.tan[0]);
        let y = line.dot(self.axes[1]) / (z * self.tan[1]);
        if x.abs() > 1. || y.abs() > 1. || !x.is_finite() || !y.is_finite() {
            return None;
        }
        Some([
            (1. + x as f32) * 0.5 * self.size[0],
            (1. - y as f32) * 0.5 * self.size[1],
        ])
    }
    pub fn marks(&self, peaks: &[V3]) -> Vec<Mark> {
        peaks
            .iter()
            .enumerate()
            .filter_map(|(id, &p)| {
                Some(Mark {
                    id: u16::try_from(id).ok()?,
                    at: self.project(p)?,
                })
            })
            .collect()
    }
}

/// Label a few peaks, separated by at least a touch diameter. Unlabelled
/// peaks remain selectable. A visible glint has priority under its own core.
pub fn jewels(marks: &[Mark], top: f32, bottom: f32, width: f32, u: f32) -> Vec<Mark> {
    let mut out = Vec::<Mark>::new();
    for &m in marks {
        if m.at[1] < top || m.at[1] > bottom || m.at[0] < 24. * u || m.at[0] > width - 24. * u {
            continue;
        }
        if out.iter().all(|q| dist(q.at, m.at) > (64. * u).powi(2)) {
            out.push(m);
            if out.len() == 4 {
                break;
            }
        }
    }
    out
}
pub fn hit(marks: &[Mark], bright: &[Mark], at: [f32; 2], u: f32) -> Option<Mark> {
    let find = |list: &[Mark], limit: f32| {
        list.iter()
            .copied()
            .filter(|m| dist(at, m.at) <= (limit * u).powi(2))
            .min_by(|a, b| {
                dist(at, a.at)
                    .total_cmp(&dist(at, b.at))
                    .then(a.id.cmp(&b.id))
            })
    };
    find(bright, 18.).or_else(|| find(marks, 32.))
}

#[cfg(test)]
mod tests;
