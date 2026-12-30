//! Half-sun exposures record a second and the actual observer, never the
//! reported area, a screenshot, or a bit saying the puzzle was solved.
use super::{
    BODY, Kind, LAST, MOON, Network, Rules, SITES, SYSTEM, Save, Sky, System, V3, View, years,
};

pub const SLOT: &str = "dayfall";
pub const MARGIN: f64 = 0.015;
type Entries = [Option<(u16, [f64; 3])>; 3];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Album(Entries);

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub second: u16,
    pub eye: V3,
}

pub fn near(eye: V3, centre: V3, radius: f64) -> bool {
    // Positions in the planet's rotating frame, in metres. Keep the
    // neighbourhood small enough that two cities can never overlap.
    let high = eye.len();
    (high - radius).abs() <= 25_000. && (eye - centre * high).len() <= 750.
}

pub fn view(system: &System, shot: Shot) -> Option<View> {
    if system.seed != SYSTEM || shot.second > LAST {
        return None;
    }
    Sky::at(system, &Rules::home(), BODY, MOON, years(shot.second))?.observe(shot.eye)
}

pub fn enough(v: View) -> bool {
    v.above() && (v.covered - 0.5).abs() <= MARGIN
}

fn valid(system: &System, dir: V3, shot: Shot) -> bool {
    system
        .planet(BODY)
        .is_some_and(|p| near(shot.eye, dir, p.radius()))
        && view(system, shot).is_some_and(enough)
}

impl Network {
    pub fn ground_view(&self, shot: Shot) -> Option<View> {
        view(&self.system, shot)
    }
}

impl Album {
    pub fn shot(self, i: usize) -> Option<Shot> {
        let (second, [x, y, z]) = self.0.get(i).copied().flatten()?;
        Some(Shot {
            second,
            eye: V3 { x, y, z },
        })
    }

    pub fn times(self) -> [i32; 3] {
        self.0.map(|p| p.map_or(-1, |(s, _)| s as i32))
    }

    pub fn count(self) -> usize {
        self.0.iter().flatten().count()
    }

    pub fn keep(&mut self, n: &Network, i: usize, shot: Shot) -> bool {
        let Some(site) = n.sites.get(i) else {
            return false;
        };
        if !valid(&n.system, site.dir, shot) {
            return false;
        }
        let e = shot.eye;
        self.0[i] = Some((shot.second, [e.x, e.y, e.z]));
        true
    }

    pub fn write(self) -> Vec<u8> {
        let mut f = Save::new(Kind::Profile);
        f.put(b"DAY1", &self.0);
        f.encode()
    }

    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 256 {
            return None;
        }
        let f = Save::bounded(bytes, &[], 256).ok()?;
        if f.kind != Kind::Profile || f.chunks.len() != 1 {
            return None;
        }
        let album = Self(f.get::<Entries>(b"DAY1").ok()??);
        if album.count() == 0 {
            return None;
        }
        let system = System::new(SYSTEM, &Rules::home());
        let land = &system.planet(BODY)?.land;
        // Rebuild just the city sites, no population or technology history.
        let places = inf_life::folk::places(land, Some(crate::explore::arrive(land, 3)));
        for (i, site) in SITES.into_iter().enumerate() {
            if let Some(shot) = album.shot(i)
                && !valid(&system, places.get(site)?.dir, shot)
            {
                return None;
            }
        }
        Some(album)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        app::work::{Done, run},
        explore::Explorer,
        umbra::{Plate, history},
    };
    pub(crate) fn samples() -> (Network, [Shot; 3]) {
        let Done::Folk(h, _) = run(&history(false)) else {
            unreachable!()
        };
        let n = Network::new(&h).unwrap();
        let a = std::array::from_fn(|i| {
            let (address, _) = n.street(Plate::default(), i).unwrap();
            Shot {
                second: [409, 605, 445][i],
                eye: Explorer::at(&address).land_eye(),
            }
        });
        (n, a)
    }

    #[test]
    fn the_street_and_the_instrument_are_different_observers() {
        let (n, s) = samples();
        let mut a = Album::default();
        for (i, shot) in s.into_iter().enumerate() {
            let tower = Shot {
                eye: n.sites[i].eye,
                ..shot
            };
            let at = |shot| view(&n.system, shot).unwrap().covered;
            assert!((at(shot) - at(tower)).abs() > 1e-8);
            assert!(!a.keep(&n, (i + 1) % 3, shot));
            assert!(!a.keep(&n, i, Shot { second: 0, ..shot }));
            assert!(a.keep(&n, i, shot));
            assert_eq!(a.count(), i + 1);
            assert_eq!(Album::read(&a.write()), Some(a));
        }
        assert_eq!(a.times(), [409, 605, 445]);
        assert!(!a.keep(&n, 3, s[2]));
        assert!(a.keep(
            &n,
            0,
            Shot {
                second: 586,
                ..s[0]
            }
        ));
        assert_eq!(a.times(), [586, 605, 445]);
        assert!(!a.keep(
            &n,
            2,
            Shot {
                second: 446,
                ..s[2]
            }
        ));
        assert_eq!(a.times(), [586, 605, 445]);
    }

    #[test]
    fn the_moon_moves_across_the_actual_field_of_view() {
        let (n, s) = samples();
        for (i, shot) in s.into_iter().enumerate() {
            let mut results = vec![];
            for t in 0..=LAST {
                let a = view(&n.system, Shot { second: t, ..shot }).unwrap();
                if enough(a) {
                    results.push(t)
                }
            }
            assert_eq!(
                &results[..],
                [&[408, 409, 410, 585, 586][..], &[605], &[445]][i]
            );
        }
    }

    #[test]
    fn forged_area_corrupt_or_empty_album_does_not_travel() {
        let (n, s) = samples();
        let mut a = Album::default();
        assert!(Album::read(&a.write()).is_none());
        assert!(a.keep(&n, 0, s[0]));
        let bytes = a.write();
        for n in 0..bytes.len() {
            assert!(Album::read(&bytes[..n]).is_none())
        }
        for bad in [0, 700, LAST + 1, u16::MAX] {
            let mut fake = a;
            fake.0[0].as_mut().unwrap().0 = bad;
            assert!(Album::read(&fake.write()).is_none())
        }
        for x in [0., f64::NAN, f64::INFINITY, 1e200] {
            let mut fake = a;
            fake.0[0].as_mut().unwrap().1[0] = x;
            assert!(Album::read(&fake.write()).is_none())
        }
        a.0.swap(0, 1);
        assert!(Album::read(&a.write()).is_none());
        assert!(Album::read(&[0; 257]).is_none());
    }
}
