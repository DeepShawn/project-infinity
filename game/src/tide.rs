//! The tidal crossing. The same headland is addressable in Exploration.
//! Navigation is evaluated on a fixed 3 m survey grid, at 15 second steps.
//! Moving the time control looks up an ephemeris, never a canned water level.
use crate::explore::path::{Address, Path};
use inf_core::{Quat, V3, m, v3};
use inf_universe::{
    planet::{Climate, Land},
    rules::Rules,
    stars::StarId,
    system::{System, Where},
    tide::{Field, Tide},
};

pub mod chart;
#[cfg(test)]
mod tests;
pub mod voyage;
pub mod watch;

pub const HOME: u64 = 23;
pub const SYSTEM: u64 = 860016082737780607;
pub const BODY: Where = Where::Planet(2);
pub const MOON: Where = Where::Moon(2, 0);
pub const FIRST: u16 = 210; // 03:30
pub const LAST: u16 = 810; // 13:30
pub const STEPS: u16 = 4; // 15 s per tick
pub const METRES: f64 = 3.;
pub const LENS: usize = 60;
pub const PIER: usize = 120;
pub const SAMPLES: usize = PIER + 1;
pub const HEIGHT: f64 = 1.8; // cabin roof above the water
pub const DRAUGHT: f64 = 1.5;
pub const BRIDGE: f64 = 6.5;
pub const ARCH: usize = 108;
pub const END_SUN: f64 = 0.069_756_473_744_125_3; // sin(4°), acceptance of the horizontal lens

/// Grid in the tangent plane of a site chosen from a scan of real coastlines.
#[derive(Clone, Copy, Debug)]
pub struct Shore {
    pub up: V3,
    pub along: V3,
    pub inland: V3,
    pub radius: f64,
}

impl Shore {
    pub fn new(radius: f64) -> Self {
        let up = v3(-0.9860801999680, 0.1313257510801, 0.1019773814842).norm();
        let east = V3::Y.cross(up).norm();
        let north = up.cross(east);
        let (s, c) = m::sincos(m::TAU / 3.);
        let along = east * c + north * s;
        Self {
            up,
            along,
            inland: up.cross(along),
            radius,
        }
    }
    pub fn dir(self, x: f64, y: f64) -> V3 {
        (self.up + (self.along * x + self.inland * y) / self.radius).norm()
    }
    pub fn station(self, i: usize) -> V3 {
        self.dir((i as f64 - LENS as f64) * METRES, 0.)
    }
    /// The open boat rounds the seaward end of the arch on the way home.
    pub fn outer(self, i: usize) -> V3 {
        let away = i.min(PIER - i).min(14);
        self.dir((i as f64 - LENS as f64) * METRES, -(away as f64) * METRES)
    }
    /// Leave room to see the whole tower, just offshore from its base.
    pub fn approach(self, years: f64) -> Address {
        let mut a = self.address(years, 0);
        let n = self.dir(-158., -76.);
        a.path.spot = Some(n);
        a.fwd = (self.station(0) - n).norm();
        a.pitch = 0.24;
        a
    }
    pub fn address(self, years: f64, i: usize) -> Address {
        Address {
            seed: HOME,
            rules: None,
            path: Path {
                ring: 0,
                knot: Some(65536),
                star: Some(StarId {
                    k: 5,
                    x: 106,
                    y: -1,
                    z: 58,
                }),
                body: Some(BODY),
                spot: Some(self.station(i)),
            },
            outer: vec![],
            lg: m::log10(1.7),
            rot: Quat::ID,
            years,
            age: 0.,
            fwd: self.inland,
            pitch: -0.05,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    pub tide: Field,
    pub sun: V3,
    pub moon: V3,
    pub moon_high: f64,
}
impl Sky {
    pub fn moon_height(self, n: V3) -> f64 {
        let c = self.moon.dot(n);
        self.moon_high * (1.5 * c * c - 0.5)
    }
}

/// Everything needed to repeat a measurement. Index zero is 03:30.
/// No terrain is kept here except the sounding at each navigation station.
pub struct Coast {
    pub shore: Shore,
    pub land: Land,
    pub sun_temperature: f64,
    pub normals: [V3; SAMPLES],
    pub heights: [f64; SAMPLES],
    pub outer: [V3; SAMPLES],
    pub floor: [f64; SAMPLES],
    sky: Vec<Sky>,
}

pub fn years(tick: u16) -> f64 {
    f64::from(tick) / (8766. * 60. * f64::from(STEPS))
}

impl Coast {
    pub fn new() -> Option<Self> {
        let rules = Rules::home();
        let sys = System::new(SYSTEM, &rules);
        let land = sys.planet(BODY)?.land.clone();
        if land.climate != Climate::Garden {
            return None;
        }
        let shore = Shore::new(land.radius);
        let normals = core::array::from_fn(|i| shore.station(i));
        let mut heights = [0.; SAMPLES];
        let outer = core::array::from_fn(|i| shore.outer(i));
        let mut floor = [0.; SAMPLES];
        for (n, h) in normals
            .iter()
            .zip(&mut heights)
            .chain(outer.iter().zip(&mut floor))
        {
            let (bed, water) = land.shape(*n, 1.);
            if !bed.is_finite() || water != 0. {
                return None;
            }
            *h = bed
        }
        let star = Where::Star(sys.sun() as u8);
        let sun_temperature = sys.stars[sys.sun()].temp;
        let mut sky = Vec::with_capacity(usize::from((LAST - FIRST) * STEPS) + 1);
        for tick in FIRST * STEPS..=LAST * STEPS {
            let date = years(tick);
            let tide = Tide::at(&sys, BODY, date, &rules)?;
            let m = tide.sources.iter().find(|s| s.body == MOON)?;
            let s = tide.sources.iter().find(|s| s.body == star)?;
            sky.push(Sky {
                tide: tide.field,
                sun: s.axis,
                moon: m.axis,
                moon_high: m.high,
            });
        }
        Some(Self {
            shore,
            land,
            sun_temperature,
            normals,
            heights,
            outer,
            floor,
            sky,
        })
    }
    pub fn at(&self, tick: u16) -> Sky {
        self.sky[usize::from(tick.clamp(FIRST * STEPS, LAST * STEPS) - FIRST * STEPS)]
    }
    pub fn sample(&self, tick: u16, i: usize) -> Sounding {
        self.on_route(tick, i, false)
    }
    pub fn on_route(&self, tick: u16, i: usize, outside: bool) -> Sounding {
        let sky = self.at(tick);
        let (normal, bed) = if outside {
            (self.outer[i], self.floor[i])
        } else {
            (self.normals[i], self.heights[i])
        };
        Sounding {
            tick,
            index: i,
            bed,
            water: sky.tide.height(normal),
            light: sky.sun.dot(normal),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sounding {
    pub tick: u16,
    pub index: usize,
    pub bed: f64,
    pub water: f64,
    pub light: f64,
}
impl Sounding {
    pub fn depth(self) -> f64 {
        self.water - self.bed
    }
    pub fn top(self) -> f64 {
        self.bed.max(self.water)
    }
}
