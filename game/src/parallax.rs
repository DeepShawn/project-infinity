//! A star measured by two generations of observers in an evolving city.
//! Dates, observer frames and a reachable neighbour are derived at play time.
pub mod dispatch;
pub mod dome;
pub mod library;
pub mod roll;
use crate::{
    courier::meadow,
    explore::{
        Explorer, arrive,
        folk::Era,
        ground::Feet,
        path::{LY, Path},
    },
};
use inf_core::{V3, m};
use inf_life::{
    folk::{History, STEP, STEPS, of},
    town::{House, Town},
};
use inf_renderer::deep::in_disc;
use inf_universe::{
    names,
    parallax::{ARCSEC, Sight},
    stars::{self, StarId},
    system::{AU, Where},
};

pub const NIGHTS: usize = 12;
const AU_PER_LY: f64 = LY / AU;
const CLEAR: f64 = 8.;
const SHIFT: f64 = 1.;

#[derive(Clone, Copy, Debug)]
pub struct Visit {
    pub seed: u64,
    pub city: usize,
    pub decade: usize,
}

pub const VISITS: [Visit; 3] = [
    Visit {
        seed: 7,
        city: 62,
        decade: 1147,
    },
    Visit {
        seed: 11,
        city: 22,
        decade: 1173,
    },
    Visit {
        seed: 5,
        city: 6,
        decade: 1139,
    },
];

pub const SOUTH: Visit = Visit {
    seed: 5,
    city: 0,
    decade: 1034,
};

impl Visit {
    /// Re-run the normal worker task in an offline experiment.
    pub fn reconstruct(self) -> Option<(Explorer, Box<History>, Plates)> {
        let (x, _) = self.square()?;
        let h = crate::courier::survey::history(&x, vec![])?;
        let p = Plates::find(self, &x, &h)?;
        Some((x, h, p))
    }

    pub fn square(self) -> Option<(Explorer, Era)> {
        let mut x = meadow(self.seed);
        let land = x.here.land.as_ref()?;
        let places = inf_life::folk::places(land, Some(arrive(land, 3)));
        let place = places.get(self.city)?;
        let back = inf_life::town::orientation(place.dir, place.seed).rot(V3::Z);
        let dir = (place.dir + back * (13. / land.radius)).norm();
        x.feet = Some(Feet {
            dir,
            fwd: (dir * back.dot(dir) - back).norm(),
            pitch: 0.101,
            ground: 0.,
        });
        x.lg = 0.24;
        x.years = (self.decade as f64 + 0.5) * STEP;
        x.years = x.morning(dir);
        let era = Era {
            world: land.seed,
            year: self.decade as f64 * STEP,
            signs: vec![],
        };
        Some((x, era))
    }

    /// Require a living population throughout and a real change at the square.
    pub fn interval(self, h: &History) -> Option<[usize; 2]> {
        let i = self.city;
        h.places.get(i)?;
        let centre = self.decade;
        let present = |t: usize| h.folk(i, t as f64 * STEP) > 0.;
        let knows = |t: usize| h.know(i, t as f64 * STEP) & (1 << of::LENS) != 0;
        if centre >= STEPS || knows(centre) {
            return None;
        }
        let a = (0..centre).rev().find(|&t| knows(t))?;
        let b = (centre + 1..STEPS).find(|&t| knows(t))?;
        let plot = |t: usize| Some(Town::at(h, i, t as f64 * STEP)?.plots.first()?.house);
        ((a..=b).all(present)
            && plot(a)? == House::Orrery
            && plot(b)? == House::Orrery
            && plot(centre)? != House::Orrery)
            .then_some([a, b])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Night {
    pub years: f64,
    pub eye: V3,
    pub up: V3,
    pub sun: f64,
}

impl Night {
    fn around(x: &Explorer, dir: V3, years: f64) -> Option<Self> {
        let h = &x.here;
        let system = h.system.as_ref()?;
        let w = h.path.body?;
        let day = h.planet()?.day.max(1.) / 8766.;
        let sky = |years| {
            let up = system.turn(w, years, &h.rules).rot(dir).norm();
            let eye = system.place(w, years, &h.rules) + up * system.radius(w);
            let sun = (0..system.stars.len())
                .map(|i| {
                    let p = system.place(Where::Star(i as u8), years, &h.rules);
                    m::asin(up.dot((p - eye).norm())).to_degrees()
                })
                .fold(-90., f64::max);
            Self {
                years,
                eye,
                up,
                sun,
            }
        };
        (0..24)
            .map(|k| sky(years + (k as f64 - 11.5) / 24. * day))
            .min_by(|a, b| a.sun.total_cmp(&b.sun))
    }

    pub fn altitude(self, target: V3) -> f64 {
        m::asin(self.up.dot((target - self.eye).norm())).to_degrees()
    }

    pub fn clear(self, target: V3) -> bool {
        self.sun <= -CLEAR && self.altitude(target) >= CLEAR
    }
}

#[derive(Clone, Debug)]
pub struct Plates {
    pub city: String,
    pub name: String,
    pub interval: [usize; 2],
    pub nights: [[Night; NIGHTS]; 2],
    pub target: V3,
    pub id: StarId,
    pub axis: V3,
    pub field: Vec<(V3, f32)>,
}

impl Plates {
    pub fn find(visit: Visit, x: &Explorer, h: &History) -> Option<Self> {
        let interval = visit.interval(h)?;
        let dir = h.places.get(visit.city)?.dir;
        let mut nights = [[Night::around(x, dir, 0.)?; NIGHTS]; 2];
        for (decade, set) in interval.iter().zip(&mut nights) {
            for (i, night) in set.iter_mut().enumerate() {
                let date = (*decade as f64 + (i as f64 + 0.5) / NIGHTS as f64) * STEP;
                *night = Night::around(x, dir, date)?;
                if History::step(night.years) != *decade {
                    return None;
                }
            }
        }
        let g = x.here.galaxy.as_ref()?;
        let origin = x.here.star(x.age);
        let mut nearby = Vec::new();
        let mut field = Vec::new();
        stars::near(g, 0, origin, x.age, 2, |p| {
            let pos = in_disc(g, (p.pos - origin) * g.radius) * AU_PER_LY;
            if Some(p.id) != x.here.path.star {
                field.push((
                    pos,
                    ((p.lum / (pos.len2() / (AU_PER_LY * AU_PER_LY))).sqrt() as f32)
                        .clamp(0.03, 1.8),
                ));
            }
            if Some(p.id) != x.here.path.star && (0.6..=12.).contains(&(pos.len() / AU_PER_LY)) {
                nearby.push((pos, p.id));
            }
        });
        nearby.sort_by(|a, b| a.0.len2().total_cmp(&b.0.len2()).then(a.1.cmp(&b.1)));
        for (target, id) in nearby {
            let p = Self {
                city: h.city(visit.city),
                name: names::star(id.seed(g)),
                interval,
                nights,
                target,
                id,
                axis: x.here.planet()?.axis(),
                field: Vec::new(),
            };
            let choices = (0..NIGHTS)
                .filter(|&a| (0..NIGHTS).filter(|&b| p.pair(a, b).is_some()).count() >= 2)
                .count();
            if choices >= 3 {
                return Some(Self { field, ..p });
            }
        }
        None
    }

    pub fn pair(&self, a: usize, b: usize) -> Option<Pair> {
        let first = self.nights[0].get(a)?;
        let second = self.nights[1].get(b)?;
        if !first.clear(self.target) || !second.clear(self.target) {
            return None;
        }
        Pair::from_sights(
            Sight::at(first.eye, self.target),
            Sight::at(second.eye, self.target),
        )
    }

    pub fn destination(&self, x: &Explorer) -> Path {
        Path {
            ring: x.here.path.ring,
            knot: x.here.path.knot,
            star: Some(self.id),
            body: None,
            spot: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub first: Sight,
    pub second: Sight,
    pub angle: f64,
    pub range: f64,
}

impl Pair {
    pub fn from_sights(first: Sight, second: Sight) -> Option<Self> {
        let angle = first.angle(second);
        if angle < SHIFT {
            return None;
        }
        let range = first.meet(second)?.len() / AU_PER_LY;
        Some(Self {
            first,
            second,
            angle,
            range,
        })
    }

    /// The signed prediction displacement in the plane of the observation.
    pub fn shift(self, guess: f64) -> Option<f64> {
        let candidate = self.first.predict(guess * AU_PER_LY)?;
        let trial = Sight::at(self.second.eye, candidate);
        let axis = self.first.ray.cross(self.second.ray).norm();
        Some(
            m::atan2(
                self.first.ray.cross(trial.ray).dot(axis),
                self.first.ray.dot(trial.ray),
            ) * ARCSEC,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_valid_second_photo_can_guide_a_flight() {
        use super::roll::{Card, MAX, MIN, Phase, Roll};
        for (i, visit) in VISITS.into_iter().enumerate() {
            let (mut x, h, p) = visit.reconstruct().unwrap();
            assert_eq!(visit.interval(&h), Some(p.interval));
            assert!(
                Visit {
                    decade: p.interval[0],
                    ..visit
                }
                .interval(&h)
                .is_none()
            );
            let mut best = None;
            let mut most = 0.;
            let mut denied = 0;
            for a in 0..NIGHTS {
                for b in 0..NIGHTS {
                    let mut r = Roll::default();
                    r.advance(&p).unwrap();
                    r.choose(a);
                    let mut valid = r.advance(&p).is_ok();
                    if valid {
                        r.choose(b);
                        valid = r.advance(&p).is_ok();
                    }
                    let Some(pair) = p.pair(a, b) else {
                        assert!(!valid);
                        denied += 1;
                        let fake = Card {
                            site: i,
                            record: Some([a as u8, b as u8, 35]),
                        };
                        assert!(fake.replay(&p).is_none());
                        continue;
                    };
                    assert!(valid);
                    assert_eq!(r.phase, Phase::Focus);
                    let mut won = 0;
                    for d in MIN..=MAX {
                        let mut t = r;
                        t.tune(d);
                        if t.advance(&p).is_ok() {
                            won += 1;
                            let card = t.card(i).unwrap();
                            assert_eq!(
                                Card::read(&card.save().unwrap()).unwrap().replay(&p),
                                Some(t)
                            );
                            assert!((f64::from(d) * 0.1 - p.target.len() / AU_PER_LY).abs() < 0.05);
                            if pair.angle > most {
                                most = pair.angle;
                                best = Some(t);
                            }
                        } else {
                            assert_eq!(t.phase, Phase::Focus);
                            assert!(t.card(i).is_none());
                        }
                    }
                    assert_eq!(won, 1);
                }
            }
            assert!(denied > 0);
            let mut r = best.unwrap();
            r.rewind();
            assert!(r.card(i).is_none());
            r.rewind();
            assert_eq!(r.phase, Phase::Second);
            x.pace = 0.;
            x.years = r.night(&p).years;
            let to = p.destination(&x);
            assert_ne!(x.here.path.star, to.star);
            x.travel(to.clone(), None, 0.32);
            assert!(x.goal.is_some() && !x.route.is_empty());
            let mut elapsed = 0u32;
            while (x.goal.is_some() || !x.route.is_empty()) && elapsed < 3600 {
                x.step(1. / 60., &Default::default());
                elapsed += 1;
            }
            assert!(elapsed > 240 && elapsed < 3600);
            assert_eq!(x.here.path.star, Some(p.id));
            assert_eq!(x.here.path.body, None);
            assert_eq!(x.here.system.as_ref().unwrap().name, p.name);
            println!("ARRIVED {} {} {elapsed}", p.city, p.name);
        }
    }

    #[test]
    fn two_squares_under_the_same_sky() {
        let (x, h, p) = VISITS[2].reconstruct().unwrap();
        assert_eq!(SOUTH.interval(&h), Some([1031, 1036]));
        assert!(Plates::find(SOUTH, &x, &h).is_none());
        let high = |v: Visit| {
            90. - (m::asin(h.places[v.city].dir.y) - m::asin(p.axis.dot(p.target.norm())))
                .abs()
                .to_degrees()
        };
        assert!(high(SOUTH) < -49.);
        assert!(high(VISITS[2]) > 50.);
    }

    #[test]
    fn the_returning_orrery() {
        for visit in VISITS {
            let (x, _) = visit.square().unwrap();
            let h = crate::courier::survey::history(&x, vec![]).unwrap();
            let p = Plates::find(visit, &x, &h).expect("two nights");
            println!(
                "{} {:?} {} {:.7} ly {:?}",
                p.city,
                p.interval,
                p.name,
                p.target.len() / AU_PER_LY,
                p.id
            );
            let mut best = (0., 0, 0);
            for (a, night) in p.nights[0].iter().enumerate() {
                let mut set = String::new();
                for b in 0..NIGHTS {
                    if let Some(pair) = p.pair(a, b) {
                        if pair.angle > best.0 {
                            best = (pair.angle, a, b);
                        }
                        assert!((pair.range - p.target.len() / AU_PER_LY).abs() < 1e-7);
                        assert!((pair.shift(pair.range).unwrap() - pair.angle).abs() < 1e-8);
                        set.push(if pair.angle > 4. { '*' } else { '+' });
                    } else {
                        set.push('.')
                    }
                }
                println!(
                    "{:>2} {:.4} sun{:>6.1} alt{:>6.1} {set} second{:>6.1}",
                    a,
                    night.years,
                    night.sun,
                    night.altitude(p.target),
                    p.nights[1][a].altitude(p.target)
                );
            }
            println!("BEST {best:?}");
        }
    }
}
