//! A flash with two perfectly plausible origins. Evolve the towns before
//! positioning the antennas. The navigator receives only time tags.
use crate::parallax::{VISITS, Visit};
use inf_core::{
    V3, hash,
    save::{Kind, Save, tag},
};
use inf_life::folk::{History, STEP};
use inf_universe::ranging::{ClockLine, Event};

pub const KEY: &[u8; 4] = b"CALL";
pub const SPAN: f64 = 0.68;
const LIGHT: f64 = 299_792_458.;
const SECOND: [usize; 3] = [16, 23, 55];
const UV: [(f64, f64); 4] = [(-0.9, 1.2), (1.3, 1.7), (-0.2, 2.7), (0.4, 1.)];
// Start time in units of the planet's light crossing radius, eccentricity factor.
const CONFIG: [(f64, f64); 6] = [
    (0.16, 0.31),
    (0.30, 0.27),
    (0.097, 0.36),
    (0.33, 0.21),
    (0.236, 0.39),
    (0.071, 0.25),
];
pub const VARIANTS: usize = CONFIG.len();
pub const TAPS: usize = 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Call {
    pub site: usize,
    pub array: usize,
    pub from: usize,
}
impl Call {
    pub fn story(site: usize) -> Option<Self> {
        Some(Self {
            site,
            array: site,
            from: *[1, 0, 1].get(site)?,
        })
    }
    fn valid(self) -> bool {
        self.site < VISITS.len() && self.from < 2 && self.array < VARIANTS
    }
    pub fn read(s: &Save) -> Option<Self> {
        if s.kind != Kind::World || s.chunks.len() != 1 {
            return None;
        }
        let &[1, site, array, from] = s.raw(KEY)? else {
            return None;
        };
        let c = Self {
            site: site.into(),
            array: array.into(),
            from: from.into(),
        };
        c.valid().then_some(c)
    }
    /// Recipes do not contain a player's guesses, win flag or town geometry.
    pub fn save(self) -> Option<Save> {
        if !self.valid() {
            return None;
        }
        let mut s = Save::new(Kind::World);
        s.chunks.push((
            tag(KEY),
            vec![1, self.site as u8, self.array as u8, self.from as u8],
        ));
        Some(s)
    }
}

/// All that survives from the worker's full historical simulation.
#[derive(Clone, Debug)]
pub struct Pair {
    pub site: usize,
    pub names: [String; 2],
    pub cities: [Visit; 2],
    pub directions: [V3; 2],
    pub radius: f64,
}
impl Pair {
    pub fn find(site: usize, world: u64, radius: f64, h: &History) -> Option<Self> {
        let a = *VISITS.get(site)?;
        let b = Visit {
            city: *SECOND.get(site)?,
            ..a
        };
        if h.seed != hash::seed(world, 0xf01d)
            || !h.signs.is_empty()
            || !radius.is_finite()
            || radius <= 0.
        {
            return None;
        }
        let directions = [h.places.get(a.city)?.dir, h.places.get(b.city)?.dir];
        let time = a.decade as f64 * STEP;
        if [a, b]
            .iter()
            .any(|v| h.folk(v.city, time) <= 0. || h.age(v.city, time) == 0)
        {
            return None;
        }
        Some(Self {
            site,
            names: [h.city(a.city), h.city(b.city)],
            cities: [a, b],
            directions,
            radius,
        })
    }
    pub fn ms(&self) -> f64 {
        1000. * self.radius / LIGHT
    }
    /// One recording for each fixed listening post. No post is moved after emission.
    pub fn record(&self, c: Call) -> Option<Signal> {
        if !c.valid() || c.site != self.site {
            return None;
        }
        let [p, q] = self.directions;
        let f = (p - q).len() * 0.5;
        if !(0.18..=0.57).contains(&f) {
            return None;
        }
        let (early, beta) = CONFIG[c.array];
        let along = (q - p).norm();
        let up = (p + q).norm();
        let across = up.cross(along);
        let mid = (p + q) * 0.5;
        let sheet = |u: f64, v: f64| {
            mid + along * (beta * (f * f + (u * u + v * v) / (1. - beta * beta)).sqrt())
                + across * u
                + up * v
        };
        let wave = Event {
            at: self.directions[c.from],
            time: early + 2. * f * beta * c.from as f64,
        };
        let clock = |at| Event {
            at,
            time: wave.arrival(at),
        };
        let four = UV.map(|(u, v)| clock(sheet(u, v)));
        let posts = [-1.9, -0.65, 0., 0.48, 0.9].map(|x| {
            let at = sheet(0., 2.7) + along * x;
            Post {
                at,
                tick: quantise(self.ms() * wave.arrival(at)),
            }
        });
        let signal = Signal::receive(four, posts, self.ms())?;
        // Reject an ill-posed prompt before offering it. Keep this sanity
        // check outside the inversion, which has no access to the towns.
        if signal
            .roots
            .iter()
            .zip(self.directions)
            .any(|(e, d)| (e.at - d).len() > 1e-7)
        {
            return None;
        }
        Some(signal)
    }
}
fn quantise(ms: f64) -> u32 {
    (ms * 10.).round() as u32
}

#[derive(Clone, Copy, Debug)]
pub struct Post {
    pub at: V3,
    pub tick: u32,
}
#[derive(Clone, Copy, Debug)]
pub struct Signal {
    pub four: [Event; 4],
    pub posts: [Post; TAPS],
    pub roots: [Event; 2],
    pub line: ClockLine,
    pub ms: f64,
}
impl Signal {
    fn receive(four: [Event; 4], posts: [Post; TAPS], ms: f64) -> Option<Self> {
        let line = ClockLine::through(four)?;
        let [Some(a), Some(b)] = line.sources() else {
            return None;
        };
        if !(0.0..SPAN).contains(&a.time) || b.time >= SPAN || b.time - a.time < 0.08 {
            return None;
        }
        Some(Self {
            four,
            posts,
            roots: [a, b],
            line,
            ms,
        })
    }
    /// Clock predictions in tenths of a millisecond, the archive's resolution.
    pub fn predictions(&self, k: usize) -> Option<[u32; 2]> {
        let at = self.posts.get(k)?.at;
        Some(
            self.roots
                .map(|event| quantise(self.ms * event.arrival(at))),
        )
    }
    /// One bit per hypothesis still compatible with the archive.
    pub fn mask(&self, k: usize) -> u8 {
        let Some([a, b]) = self.predictions(k) else {
            return 0;
        };
        let t = self.posts[k].tick;
        u8::from(a == t) | (u8::from(b == t) << 1)
    }
    pub fn offsets(&self, t: f64) -> [f64; 4] {
        self.line.errors(self.line.at(t)).map(|x| x * self.ms)
    }
    pub fn worst(&self, t: f64) -> f64 {
        self.offsets(t).into_iter().map(f64::abs).fold(0., f64::max)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Trace,
    Listen,
    Found(usize),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Far,
    Repeated,
    Noted(usize),
    Both,
    Ambiguous,
    Miss,
    Found(usize),
    Ignore,
}

#[derive(Debug)]
pub struct Dial {
    pub wave: Signal,
    time: f64,
    marked: u8,
    post: usize,
    result: Option<usize>,
}
impl Dial {
    pub fn new(wave: Signal) -> Self {
        Self {
            wave,
            time: 0.,
            marked: 0,
            post: 2,
            result: None,
        }
    }
    pub fn time(&self) -> f64 {
        self.time
    }
    pub fn stage(&self) -> Stage {
        if let Some(i) = self.result {
            Stage::Found(i)
        } else if self.marked == 3 {
            Stage::Listen
        } else {
            Stage::Trace
        }
    }
    pub fn marked(&self) -> u8 {
        self.marked
    }
    pub fn post(&self) -> usize {
        self.post
    }
    pub fn select(&mut self, k: usize) {
        if k < TAPS && self.stage() == Stage::Listen {
            self.post = k
        }
    }
    pub fn tune(&mut self, position: f64) {
        if position.is_finite() && self.stage() == Stage::Trace {
            self.time = position.clamp(0., SPAN)
        }
    }
    pub fn near(&self) -> Option<usize> {
        self.wave
            .roots
            .iter()
            .position(|r| (r.time - self.time).abs() <= 0.021 * SPAN)
    }
    /// The cursor has a finite touch capture width. Only the exact root
    /// of all four equations is written in the notebook, never the guess.
    pub fn mark(&mut self) -> Outcome {
        if self.stage() != Stage::Trace {
            return Outcome::Ignore;
        }
        let Some(i) = self.near() else {
            return Outcome::Far;
        };
        self.time = self.wave.roots[i].time;
        if self.marked & (1 << i) != 0 {
            return Outcome::Repeated;
        }
        self.marked |= 1 << i;
        if self.marked == 3 {
            Outcome::Both
        } else {
            Outcome::Noted(i)
        }
    }
    pub fn pick(&mut self, i: usize) -> Outcome {
        if self.stage() != Stage::Listen || i > 1 {
            return Outcome::Ignore;
        }
        let mask = self.wave.mask(self.post);
        if mask.count_ones() != 1 {
            return Outcome::Ambiguous;
        }
        if mask & (1 << i) == 0 {
            return Outcome::Miss;
        }
        self.result = Some(i);
        self.time = self.wave.roots[i].time;
        Outcome::Found(i)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn pair(i: usize) -> Pair {
        let (x, h, _) = VISITS[i].reconstruct().unwrap();
        let l = x.here.land.as_ref().unwrap();
        assert!(Pair::find(i, l.seed ^ 1, l.radius, &h).is_none());
        Pair::find(i, l.seed, l.radius, &h).unwrap()
    }
    #[test]
    fn all_36_calls_are_ambiguous_in_exactly_one_spare_archive() {
        let mut n = 0;
        for site in 0..3 {
            let p = pair(site);
            for array in 0..VARIANTS {
                let a = p
                    .record(Call {
                        site,
                        array,
                        from: 0,
                    })
                    .unwrap();
                for from in 0..2 {
                    let call = Call { site, array, from };
                    let wave = p.record(call).unwrap();
                    assert_eq!(Call::read(&call.save().unwrap()), Some(call));
                    for (i, root) in wave.roots.iter().enumerate() {
                        assert!((root.at - p.directions[i]).len() < 1e-10);
                        assert!(wave.worst(root.time) < 1e-9);
                        assert!(
                            wave.four
                                .iter()
                                .zip(a.four)
                                .all(|(r, t)| (r.time - t.time).abs() < 1e-10)
                        );
                        for r in wave
                            .four
                            .iter()
                            .map(|r| r.at)
                            .chain(wave.posts.iter().map(|p| p.at))
                        {
                            assert!((r - root.at).norm().dot(root.at) > 0.);
                        }
                    }
                    assert_eq!(wave.mask(TAPS), 0);
                    for k in 0..TAPS {
                        assert_eq!(wave.mask(k), if k == 2 { 3 } else { 1 << from });
                    }
                    n += 1;
                }
            }
        }
        assert_eq!(n, 36);
    }
    #[test]
    fn one_guess_cannot_count_twice_and_a_blind_post_cannot_resolve_it() {
        let wave = pair(0).record(Call::story(0).unwrap()).unwrap();
        let mut d = Dial::new(wave);
        d.tune(f64::NAN);
        assert_eq!(d.mark(), Outcome::Far);
        assert_eq!(d.pick(1), Outcome::Ignore);
        d.tune(SPAN * 0.59);
        assert_eq!(d.mark(), Outcome::Noted(1));
        assert_eq!(d.time(), wave.roots[1].time);
        assert_eq!(d.mark(), Outcome::Repeated);
        assert_eq!(d.marked(), 2);
        d.tune(SPAN * 0.235);
        assert_eq!(d.mark(), Outcome::Both);
        assert_eq!(d.pick(1), Outcome::Ambiguous);
        assert_eq!(d.stage(), Stage::Listen);
        d.select(0);
        assert_eq!(d.pick(0), Outcome::Miss);
        assert_eq!(d.pick(1), Outcome::Found(1));
        d.tune(0.);
        assert_eq!(d.stage(), Stage::Found(1));
        assert_eq!(d.time(), wave.roots[1].time);
        d.select(2);
        assert_eq!(d.post(), 0);
        assert_eq!(d.mark(), Outcome::Ignore);
        assert_eq!(d.pick(0), Outcome::Ignore);
        // Interpret only a measured tick. A substituted post can produce
        // another answer or no physically admissible answer.
        let mut changed = wave;
        changed.posts[0].tick = wave.predictions(0).unwrap()[0];
        assert_eq!(changed.mask(0), 1);
        changed.posts[0].tick = 0;
        assert_eq!(changed.mask(0), 0);
    }
    #[test]
    fn a_share_contains_only_a_bounded_recipe() {
        assert!(Call::story(3).is_none());
        let call = Call::story(0).unwrap();
        for bytes in [
            &[1, 0, 0][..],
            &[1, 3, 0, 1],
            &[1, 0, 6, 0],
            &[0, 1, 1, 0],
            &[1, 0, 0, 2],
            &[1, 0, 0, 0, 1],
        ] {
            let mut f = call.save().unwrap();
            f.chunks[0].1 = bytes.to_vec();
            assert!(Call::read(&f).is_none())
        }
        let mut f = call.save().unwrap();
        f.chunks.push(f.chunks[0].clone());
        assert!(Call::read(&f).is_none());
        assert!(Call { array: 256, ..call }.save().is_none());
    }
}
