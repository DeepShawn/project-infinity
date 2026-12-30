//! One eclipse seen from three towns in two histories. Only the people
//! diverge. All the lenses look at the same orbits at the same instant.
use crate::{
    app::work::{Ground, Task},
    explore::{folk::Era, path::Address},
    tide::{BODY, MOON, SYSTEM, Shore},
};
use inf_core::{
    V3, hash,
    save::{Kind, Save},
};
use inf_life::{
    folk::{History, STEP, Sign, of::LENS},
    town::{self, House, Town},
};
use inf_universe::{
    eclipse::{Sky, View},
    rules::Rules,
    system::{System, Where},
};

pub mod dayfall;

#[cfg(test)]
mod tests;

pub const YEAR: f64 = 11760.;
pub const LAST: u16 = 720;
pub const MARGIN: f64 = 0.025;
pub const SITES: [usize; 3] = [70, 18, 41];
pub const BOOK: Sign = Sign {
    year: 2510.,
    place: 130,
    kind: 2,
};
pub(crate) const SLOT: &str = "negatives";

pub fn years(second: u16) -> f64 {
    // 36 complete Julian days after the epoch, starting at 19:40 UT.
    YEAR + (3_181_200. + second as f64) / 31_557_600.
}
pub fn history(book: bool) -> Task {
    let Where::Planet(i) = BODY else {
        unreachable!()
    };
    Task::Folk {
        at: Ground {
            system: SYSTEM,
            rules: Rules::home(),
            planet: i as u16,
            moon: u16::MAX,
            sites: vec![],
        },
        signs: if book { vec![BOOK] } else { vec![] },
        map: 0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Census {
    pub people: u32,
    pub building: Option<House>,
    pub lens: bool,
    pub past: bool,
}
impl Census {
    fn at(h: &History, i: usize) -> Option<Self> {
        let now = Town::at(h, i, YEAR)?;
        let old = Town::at(h, i, YEAR - STEP)?;
        Some(Self {
            people: (now.population * 1000.).round() as u32,
            building: now.plots.first().map(|p| p.house),
            lens: now.has(LENS),
            past: old.has(LENS) && old.plots.first().is_some_and(|p| p.house == House::Orrery),
        })
    }
    pub fn works(self) -> bool {
        self.people > 0 && self.lens && self.building == Some(House::Orrery)
    }
}

pub struct Site {
    pub name: String,
    pub dir: V3,
    pub eye: V3,
    pub seed: u64,
    pub original: Census,
    pub revised: Option<Census>,
}
impl Site {
    pub fn census(&self, second: bool) -> Option<Census> {
        if second {
            self.revised
        } else {
            Some(self.original)
        }
    }
}

/// A plate records inputs only. Even a syntactically valid file must be
/// observed afresh, after both local history workers have returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plate {
    pub second: u16,
    pub mask: u8,
}
impl Default for Plate {
    fn default() -> Self {
        Self {
            second: 383,
            mask: 0,
        }
    }
}
impl Plate {
    pub fn branch(self, i: usize) -> bool {
        i < 3 && self.mask & (1 << i) != 0
    }
    pub fn pack(self) -> Vec<u8> {
        let mut f = Save::new(Kind::Profile);
        f.put(b"UMB1", &[self.second, self.mask as u16]);
        f.encode()
    }
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 64 {
            return None;
        }
        let f = Save::bounded(bytes, &[], 64).ok()?;
        let [second, mask] = f.get::<[u16; 2]>(b"UMB1").ok()??;
        let plate = Self {
            second,
            mask: mask as u8,
        };
        (second <= LAST && mask < 8 && bytes == plate.pack()).then_some(plate)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposure {
    pub eyes: [Option<View>; 3],
    pub delta: Option<f64>,
    pub total: bool,
    pub crossing: bool,
}
impl Exposure {
    pub fn matches(self) -> bool {
        self.total && self.crossing && self.delta.is_some_and(|d| d.abs() <= MARGIN)
    }
}
pub struct Network {
    system: System,
    pub world: u64,
    pub sites: [Site; 3],
    pub scribe: String,
}
impl Network {
    pub fn new(h: &History) -> Option<Self> {
        let mut system = System::new(SYSTEM, &Rules::home());
        let Where::Planet(i) = BODY else { return None };
        let land = &mut system.planets.get_mut(i as usize)?.land;
        let world = land.seed;
        if h.seed != hash::seed(world, 0xf01d) || !h.signs.is_empty() {
            return None;
        }
        h.places.get(BOOK.place as usize)?;
        let mut site = |i: usize| {
            let p = h.places.get(i)?;
            // The same graded site and the same instrument as in the street.
            land.sites.clear();
            let z = land.level(p.dir, town::SITE) + House::Orrery.bounds().y;
            Some(Site {
                name: h.city(i),
                dir: p.dir,
                eye: p.dir * (land.radius + z),
                seed: p.seed,
                original: Census::at(h, i)?,
                revised: None,
            })
        };
        let sites = [site(SITES[0])?, site(SITES[1])?, site(SITES[2])?];
        land.sites.clear();
        Some(Self {
            system,
            world,
            sites,
            scribe: h.city(BOOK.place as usize),
        })
    }
    pub fn revise(&mut self, h: &History) -> Option<()> {
        if h.seed != hash::seed(self.world, 0xf01d) || h.signs != [BOOK] {
            return None;
        }
        let read = |k: usize| {
            let i = SITES[k];
            let p = h.places.get(i)?;
            if p.dir != self.sites[k].dir || p.seed != self.sites[k].seed {
                return None;
            }
            Census::at(h, i)
        };
        let towns = [read(0)?, read(1)?, read(2)?];
        for (site, census) in self.sites.iter_mut().zip(towns) {
            site.revised = Some(census);
        }
        Some(())
    }
    pub fn pair(&self) -> bool {
        self.sites[0].revised.is_some()
    }
    fn sky(&self, second: u16) -> Option<Sky> {
        Sky::at(&self.system, &Rules::home(), BODY, MOON, years(second))
    }
    fn read(&self, plate: Plate) -> [Option<View>; 3] {
        let Some(sky) = self.sky(plate.second) else {
            return [None; 3];
        };
        std::array::from_fn(|i| {
            let site = &self.sites[i];
            if !site.census(plate.branch(i))?.works() {
                return None;
            }
            sky.observe(site.eye).filter(|v| v.above())
        })
    }
    pub fn expose(&self, plate: Plate) -> Exposure {
        let eyes = self.read(plate);
        let total = eyes[1].is_some_and(|v| v.covered == 1.);
        let mut crossing = false;
        let delta = if let [Some(a), _, Some(b)] = eyes {
            if plate.second > 0
                && plate.second < LAST
                && plate.mask < 8
                && [a, b].iter().all(|v| (0.1..=0.9).contains(&v.covered))
            {
                let past = self.read(Plate {
                    second: plate.second - 1,
                    ..plate
                });
                if let [Some(before), _, Some(after)] = past {
                    crossing = before.covered < a.covered && b.covered < after.covered;
                }
            }
            Some(a.covered - b.covered)
        } else {
            None
        };
        Exposure {
            eyes,
            total,
            crossing,
            delta,
        }
    }
    pub fn curve(&self, mask: u8) -> [[Option<f32>; 3]; 121] {
        std::array::from_fn(|i| {
            self.read(Plate {
                second: i as u16 * (LAST / 120),
                mask,
            })
            .map(|v| v.map(|a| a.covered as f32))
        })
    }
    /// Step into the street that owns this instrument. An absent tower
    /// has an address too, so the player can see what replaced it.
    pub fn street(&self, plate: Plate, i: usize) -> Option<(Address, Era)> {
        let site = self.sites.get(i)?;
        let book = plate.branch(i);
        site.census(book)?;
        let radius = self.system.planet(BODY)?.land.radius;
        let mut a = Shore::new(radius).address(years(plate.second), 0);
        let back = town::orientation(site.dir, site.seed).rot(V3::Z);
        let dir = (site.dir + back * (12. / radius)).norm();
        a.path.spot = Some(dir);
        a.fwd = (dir * back.dot(dir) - back).norm();
        a.pitch = 0.14;
        let history = Era {
            world: self.world,
            year: YEAR,
            signs: if book { vec![BOOK] } else { vec![] },
        };
        Some((a, history))
    }
}
