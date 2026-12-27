//! Animals that have come about rather than been designed.
//!
//! A genome says how a body is built. What it is worth follows from physics: what its legs can
//! carry under this gravity, how fast it runs with its stride and its muscles, how much warmth its
//! skin loses, what its mouth can reach, how well its wings bear it in this air, and who can catch
//! it. Five ways of life change together, eaters and eaten, each facing the others as they have
//! become by now. So a heavy world has low beasts on thick legs and a light one tall thin ones,
//! and nobody had to say so.

use inf_core::{Codec, DecodeError, Reader, Rng, Writer, clamp01, hash::seed, lerp, m, smoothstep};
use inf_universe::planet::Land;

pub mod family;

pub const GENES: usize = 20;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Genome(pub [f64; GENES]);
/// What each gene is about.
#[derive(Clone, Copy)]
pub enum Gene { Mass, Leg, Shank, Sprawl, Slim, Neck, Carry, Head, Snout, Tail, Slope, Ear, Horn, Coat, Shell, Wing, Chord, Hide, Mark, Eye }
use Gene::*;

/// Ways of life, in the order in which [`Fauna::kinds`] has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role { /** Grazes in herds. */ Herd, /** Reaches for the leaves of trees. */ Tall, /** Lives on little and hides. */ Small, /** Eats the others. */ Hunter, /** Flies. */ Flyer }
pub const ROLES: [Role; 5] = [Role::Herd, Role::Tall, Role::Small, Role::Hunter, Role::Flyer];
impl Role {
    /// Smallest and largest mass that belongs to this way of life, kilograms.
    fn span(self) -> (f64, f64) { match self { Role::Herd => (12.0, 3000.0), Role::Tall => (90.0, 24_000.0), Role::Small => (0.04, 6.0), Role::Hunter => (5.0, 1100.0), Role::Flyer => (0.05, 90.0) } }
    pub fn name(self) -> &'static str { match self { Role::Herd => "群食者", Role::Tall => "高食者", Role::Small => "拾食者", Role::Hunter => "猎食者", Role::Flyer => "飞行者" } }
}

/// What a world offers to those who live on it. Gravity and air are ours at 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct World {
    pub g: f64, /** Kelvin. */ pub temp: f64, pub air: f64, pub wet: f64,
    /// How much grass and how many leaves there are, 0..1.
    pub grass: f64, pub leaves: f64,
    /// Heights of shrubs, and between which heights trees have leaves, metres.
    pub shrub: f64, pub crown: (f64, f64),
}
impl World {
    /// `plants` are the heights of the kinds of plants, in the order of [`crate::flora::NICHES`].
    pub fn of(l: &Land, g: f64, plants: &[f32]) -> World {
        let h = |i: usize, or: f64| plants.get(i).map_or(or, |v| *v as f64).max(0.02);
        let wood = h(0, 14.0).min(h(1, 14.0));
        World { g: g.clamp(0.05, 6.0), temp: l.temp + 6.0, air: l.air.dense, wet: l.wet, grass: smoothstep(0.05, 0.45, l.wet + 0.15), leaves: smoothstep(0.15, 0.7, l.wet + 0.15), shrub: h(4, 1.4), crown: (0.34 * wood, wood) }
    }
}

/// A genome read out in metres, kilograms and radians. Radii are those of a round cross section.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    pub mass: f64, /** Pairs of legs. */ pub pairs: usize,
    /** Length and radius of the trunk. */ pub trunk: f64, pub girth: f64,
    /** Height of the hips, thickness of a leg, and how far legs stand out to the side, 0..1. */ pub leg: f64, pub shank: f64, pub sprawl: f64,
    pub neck: f64, /** How steeply the neck is carried. */ pub carry: f64, pub head: f64, pub snout: f64, pub tail: f64,
    /** How much higher the shoulders are than the hips. */ pub slope: f64, pub ear: f64, pub horn: f64,
    /** Thickness of the fur. */ pub coat: f64, /** 0 is skin, 1 a hard shell. */ pub shell: f64,
    /** Length of a wing and its width. */ pub wing: f64, pub chord: f64, pub eye: f64,
}
impl Genome {
    pub fn get(&self, g: Gene) -> f64 { self.0[g as usize] }
    pub fn random(r: &mut Rng) -> Genome { Genome(core::array::from_fn(|_| r.f64())) }
    pub fn mutate(&self, r: &mut Rng, much: f64) -> Genome { Genome(self.0.map(|g| if r.chance(0.35) { let v = g + much * r.gauss(); clamp01(if v < 0.0 { -v } else if v > 1.0 { 2.0 - v } else { v }) } else { g })) }
    pub fn cross(&self, o: &Genome, r: &mut Rng) -> Genome { self.cross_from(o, r).0 }
    // Keep the actual draw even when the two values happen to be identical.
    fn cross_from(&self, other: &Self, r: &mut Rng) -> (Self, u32) {
        let mut from_second = 0;
        let body = Self(core::array::from_fn(|i| {
            if r.chance(0.5) { self.0[i] }
            else { from_second |= 1 << i; other.0[i] }
        }));
        (body, from_second)
    }
    pub fn form(&self, role: Role, pairs: usize) -> Form {
        let g = |k: Gene| self.get(k);
        let e = |k: Gene, a: f64, b: f64| a * m::pow(b / a, g(k));
        let span = role.span();
        let mass = span.0 * m::pow(span.1 / span.0, g(Mass));
        let fly = role == Role::Flyer;
        // First for a trunk of length one; the mass then says how long it is.
        let r = 0.5 / lerp(1.35, 3.4, g(Slim));
        let (leg, shank) = (if fly { e(Leg, 0.12, 0.9) } else { e(Leg, 0.16, 2.1) }, e(Shank, 0.020, 0.15).min(0.62 * r));
        let (neck, head) = (e(Neck, 0.07, if role == Role::Tall { 2.1 } else { 1.0 }), r * lerp(0.30, 0.86, g(Head)));
        let (snout, tail) = (head * lerp(0.5, 2.3, g(Snout)), e(Tail, 0.05, 1.7));
        let (wing, chord) = if fly { let w = lerp(0.8, 3.4, g(Wing)); (w, w * lerp(0.22, 0.62, g(Chord))) } else { (0.0, 0.0) };
        let body = m::PI * r * r * 0.86 + m::PI * (0.42 * r + 0.35 * head).powi(2) * neck + 4.2 * head.powi(3) + 1.2 * head * head * snout + 2.0 * pairs as f64 * m::PI * (0.74 * shank).powi(2) * leg * 1.1 + 0.05 * r * r * tail + 0.012 * wing * chord;
        let k = m::pow(mass / 1000.0 / body, 1.0 / 3.0);
        let head = head * k;
        Form {
            mass, pairs, trunk: k, girth: r * k, leg: leg * k, shank: shank * k, sprawl: clamp01(g(Sprawl) * 1.2 - 0.2), neck: neck * k, carry: lerp(-0.25, 1.35, g(Carry)), head, snout: snout * k, tail: tail * k,
            slope: lerp(-0.12, 0.26, g(Slope)), ear: head * 2.0 * g(Ear).powi(2), horn: head * 3.4 * smoothstep(0.55, 1.0, g(Horn)), coat: 0.07 * g(Coat).powi(2), shell: smoothstep(0.62, 0.95, g(Shell)),
            wing: wing * k, chord: chord * k, eye: lerp(0.13, 0.34, g(Eye)),
        }
    }
}
impl Form {
    /// Height of the shoulders above the ground.
    pub fn shoulder(&self) -> f64 { self.leg + 0.3 * self.girth + self.slope * self.trunk }
    /// Lowest and highest point the mouth gets to, standing.
    pub fn reach(&self) -> (f64, f64) { let (s, n) = (self.shoulder(), self.neck + self.head + self.snout); ((s - 0.96 * n).max(0.0), s + 0.94 * n) }
    /// Skin through which warmth is lost, square metres.
    fn skin(&self) -> f64 { let t = m::TAU; t * self.girth * self.trunk * 1.2 + t * 0.5 * self.girth * self.neck + 12.0 * self.head * self.head + 2.0 * self.pairs as f64 * t * 0.75 * self.shank * self.leg + 0.25 * t * self.girth * self.tail + 2.4 * self.ear * self.ear }
}

/// How a body fares. Energies are in units of what it burns at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Worth {
    /// Fastest run or flight, metres per second.
    pub speed: f64,
    /// How many times its weight the legs could bear.
    pub margin: f64,
    /// Watts burnt at rest.
    pub basal: f64,
    pub eats: f64, pub spends: f64, /** How often it ends in somebody's stomach. */ pub risk: f64, /** What it lacks to stand or fly at all. */ pub lack: f64,
    pub fit: f64,
}
/// The kind that stands for each way of life while the others change.
type Rivals = [Option<(Form, Worth)>; ROLES.len()];
fn sigmoid(x: f64) -> f64 { 1.0 / (1.0 + m::exp(-x)) }
/// Whether one hunts what weighs so much: about as much as oneself, rather less than more.
pub fn prey(mass: f64, hunter: f64) -> f64 { let d = m::ln(mass / (0.8 * hunter)); m::exp(-d * d / if d > 0.0 { 5.0 } else { 3.0 }) }

pub fn weigh(f: &Form, role: Role, w: &World, rivals: &Rivals) -> Worth {
    let pull = 9.81 * w.g;
    let weight = f.mass * pull;
    // ---- legs ----
    // Muscles and bones bear so much for every square metre; legs that stand out bend more.
    let margin = 2.2e6 * f.shank * f.shank * f.pairs as f64 / (1.0 + 1.6 * f.sprawl) / weight;
    let step = (pull * f.leg).sqrt();
    let muscle = 0.08 * f.mass + 2.0 * f.pairs as f64 * m::PI * (0.74 * f.shank).powi(2) * f.leg * 700.0;
    let work = (0.4 + 0.6 * w.g) * (1.0 + 0.4 * f.sprawl);
    let effort = 10.7 * m::pow(f.mass, 0.684) * work;
    let v = [step * ((margin - 2.2) / 0.9).max(0.02), 330.0 * muscle / (7.0 * m::pow(f.mass, 0.80) * work), 8.0 * step * (1.0 - 0.3 * f.sprawl)];
    let mut speed = m::pow(v.iter().map(|v| m::pow(*v, -5.0)).sum::<f64>(), -0.2);
    let mut lack = (2.6 / margin - 1.0).max(0.0) * 3.0;
    // ---- warmth ----
    let basal = 3.4 * m::pow(f.mass, 0.75);
    let leak = f.skin() / (0.12 + f.coat / 0.045 + 0.05 * f.shell);
    let make = 2.0 * basal;
    let cold = (leak * (311.0 - w.temp) - make).max(0.0) / basal;
    let hot = (make - leak * (311.0 - w.temp).max(0.0) - 22.0 * w.wet.max(0.25) * leak).max(0.0) / basal;
    // ---- the day's work ----
    let long = 0.2 * m::pow(f.mass, 0.30) / f.leg.max(1e-3);
    let far = match role { Role::Herd => 5.0, Role::Tall => 3.0, Role::Small => 0.8, Role::Hunter => 8.0, Role::Flyer => 0.5 } * m::pow(f.mass, 0.12);
    let travel = effort * m::pow(long, 0.6).clamp(0.3, 4.0) * far * 1000.0 / 86_400.0 / basal;
    let (low, high) = f.reach();
    let lift = 0.05 * w.g * high + 0.04 * f.tail / f.trunk + 0.10 * f.horn / f.head + 0.5 * f.shell * (0.3 + 0.7 * w.g).min(2.0) + 0.06 * f.ear / f.head + 0.10 * (f.neck / f.trunk) * w.g;
    let mut spends = 1.9 + travel + cold + hot + lift;
    // ---- food ----
    let mouth = (f.head / (0.024 * m::pow(f.mass, 0.32))).sqrt().clamp(0.4, 1.35) * (0.8 + 0.2 * (f.snout / f.head / 1.4).min(1.2));
    let down = clamp01(1.0 - (low - 0.30 * f.leg) / (0.10 + 0.05 * f.leg));
    let bush = clamp01((high - 0.25) / 0.4) * clamp01(1.0 - (low - w.shrub) / (0.2 + 0.2 * f.leg));
    let tree = clamp01((high - w.crown.0) / (0.4 * (w.crown.1 - w.crown.0)).clamp(0.5, 5.0));
    let food = match role {
        Role::Herd => w.grass * down * 1.1 + 0.35 * bush * w.grass + 0.2 * tree * w.leaves,
        Role::Tall => 0.12 * w.grass * down + 0.4 * bush * w.grass + 1.5 * tree * w.leaves,
        Role::Small => 0.45 + 0.3 * w.grass * down + 0.2 * bush,
        Role::Flyer => 0.4 + 0.5 * w.leaves + 0.2 * w.grass,
        Role::Hunter => 0.0,
    };
    // A large gut has more time for tough food, but to fill it one has to roam.
    let gut = m::pow(f.mass, 0.25);
    let gut = match role { Role::Herd | Role::Tall => gut / (gut + 0.55), Role::Flyer => 1.15 * gut / (gut + 0.30), _ => 0.92 };
    if matches!(role, Role::Herd | Role::Tall) { spends += 0.006 * m::pow(f.mass, 0.60) * m::pow(w.g, 0.5) / (food + 0.25) }
    let mut eats = 5.6 * mouth * gut * food / (food + 0.55);
    let mut risk = 0.0;
    match role {
        Role::Hunter => {
            // What it catches, among all that it could.
            let mut k = 0.0;
            for (i, many) in [(0, 1.0), (1, 0.3), (2, 0.5)] { if let Some((p, q)) = &rivals[i] { k += many * prey(p.mass, f.mass) * sigmoid((speed - q.speed) / 1.6) / (1.0 + 0.8 * (p.horn / p.head) * p.mass / f.mass + 2.5 * p.shell) } }
            // The larger the hunter, the farther apart is what it lives on.
            spends += 0.032 * m::sqrt(f.mass);
            eats = 7.5 * mouth * (0.7 + 0.3 * (f.snout / f.head).min(1.5)) * k / (k + 0.35);
        }
        Role::Flyer => {
            // Wings bear a weight at a certain speed; to stay up at it takes power.
            let area = 1.6 * f.wing * f.chord;
            let air = (1.2 * w.air).max(1e-4);
            let v = (2.0 * weight / (air * area)).sqrt();
            let glide = 5.5 * (f.wing / f.chord).sqrt();
            let spare = 26.0 * f.mass / (weight * v / glide);
            lack += (1.25 / spare - 1.0).max(0.0) * 2.5 + (v / 26.0 - 1.0).max(0.0);
            speed = v * 1.3;
            spends += 0.9 / spare.min(4.0) + 0.7 * area / m::pow(f.mass, 0.67) * 0.4;
        }
        _ => if let Some((h, q)) = &rivals[Role::Hunter as usize] {
            risk = 2.0 * prey(f.mass, h.mass) * sigmoid((q.speed - speed) / 1.6) / (1.0 + 0.8 * (f.horn / f.head) * f.mass / h.mass + 2.5 * f.shell);
            // Those who live hidden are found less often the smaller they are.
            if role == Role::Small { risk = 0.25 * risk + 0.5 * smoothstep(0.1, 1.2, high) }
        },
    }
    Worth { speed, margin, basal, eats, spends, risk, lack, fit: eats - spends - risk - lack }
}

/// How a kind of animal came to be: the fittest of every generation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lineage { pub line: Vec<Genome>, pub fit: Vec<f64> }
const FOLK: usize = 24;
/// Generations between the first animals and those one meets.
pub const AGES: usize = 44;

/// Lets the five ways of life change together. `pairs` is common to all of them: a body plan is
/// older than anything one does with it. `taste` is what each kind finds beautiful in its mates.
/// Lets one kind for every way of life evolve together from the same first ancestor.
pub fn evolve(sd: u64, w: &World, first: &Genome, pairs: usize, ages: usize) -> [(Genome, Lineage); ROLES.len()] {
    select(sd, w, first, pairs, ages, None)
}

fn select(
    sd: u64, w: &World, first: &Genome, pairs: usize, ages: usize,
    mut journal: Option<&mut family::Journal>,
) -> [(Genome, Lineage); ROLES.len()] {
    let mut r = Rng::new(sd ^ 0xfa0a);
    let mut folk: [Vec<Genome>; ROLES.len()] = ROLES.map(|k| { let mut q = Rng::new(seed(sd, k as u64)); (0..FOLK).map(|i| first.mutate(&mut q, if i == 0 { 0.10 } else { 0.24 })).collect() });
    let taste: [[f64; 6]; ROLES.len()] = ROLES.map(|_| core::array::from_fn(|_| 0.42 * r.range(-1.0, 1.0)));
    let mut out: [(Genome, Lineage); ROLES.len()] = ROLES.map(|_| (*first, Lineage::default()));
    let mut rivals: Rivals = [None; ROLES.len()];
    // Hunters descend from something about as large as what they hunt.
    let size = |role: Role, mass: f64| { let s = role.span(); clamp01(m::ln(mass / s.0) / m::ln(s.1 / s.0)) };
    let game = first.form(Role::Herd, pairs).mass;
    for g in &mut folk[Role::Hunter as usize] { g.0[Mass as usize] = clamp01(size(Role::Hunter, 0.5 * game) + 0.14 * r.gauss()) }
    for age in 0..ages {
        let much = lerp(0.20, 0.035, age as f64 / ages as f64);
        let mut next = rivals;
        for (i, role) in ROLES.into_iter().enumerate() {
            let legs = if role == Role::Flyer { pairs.min(2) } else { pairs };
            let all = &folk[i];
            let like = |g: &Genome| [Horn, Ear, Tail, Slope, Mass, Neck].iter().zip(&taste[i]).map(|(k, t)| t * g.get(*k)).sum::<f64>();
            let worth: Vec<(Form, Worth, f64)> = all.iter().map(|g| { let f = g.form(role, legs); let q = weigh(&f, role, w, &rivals); (f, q, q.fit + like(g)) }).collect();
            let mut rank: Vec<usize> = (0..FOLK).collect();
            rank.sort_by(|a, b| worth[*b].2.total_cmp(&worth[*a].2).then(a.cmp(b)));
            let best = rank[0];
            out[i].0 = all[best];
            out[i].1.line.push(all[best]);
            out[i].1.fit.push(worth[best].1.fit);
            next[i] = Some((worth[best].0, worth[best].1));
            let mut record = journal.as_deref_mut().filter(|j| j.kind == i);
            if let Some(log) = &mut record {
                log.row(all, best);
                for (child, &parent) in rank[..3].iter().enumerate() {
                    log.link(child, parent, parent, 0);
                }
            }
            let mut v: Vec<Genome> = rank[..3].iter().map(|k| all[*k]).collect();
            let pick = |r: &mut Rng| {
                let a = r.below(FOLK as u32).min(r.below(FOLK as u32)).min(r.below(FOLK as u32));
                rank[a as usize]
            };
            while v.len() < FOLK {
                let (a, b) = (pick(&mut r), pick(&mut r));
                let (g, mask) = if r.chance(0.7) { all[a].cross_from(&all[b], &mut r) } else { (all[a], 0) };
                if let Some(log) = &mut record { log.link(v.len(), a, b, mask) }
                v.push(g.mutate(&mut r, much))
            }
            folk[i] = v;
        }
        rivals = next;
    }
    out
}

/// How a hide is patterned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hide { Plain, Stripes, Spots, Patches }
/// A kind of animal.
#[derive(Clone, Debug)]
pub struct Species {
    pub role: Role, pub seed: u64, pub gene: Genome, pub form: Form, pub worth: Worth, pub line: Lineage,
    /// Colours as the eye sees them: of the back, of its pattern, of the belly.
    pub back: [f64; 3], pub mark: [f64; 3], pub belly: [f64; 3], pub hide: Hide, /** Size of the pattern in the girth of the body. */ pub grain: f64,
}
#[derive(Clone, Debug)]
pub struct Fauna { pub world: World, pub kinds: Vec<Species> }

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] { [0, 1, 2].map(|i| lerp(a[i], b[i], clamp01(t))) }
impl Fauna {
    /// All animals of a world. `g` is the pull at the ground, ours being 1.
    pub fn of(l: &Land, g: f64, plants: &[f32]) -> Fauna {
        let w = World::of(l, g, plants);
        let sd = seed(l.seed, 0xfa11a);
        let mut r = Rng::new(sd);
        let first = Genome::random(&mut r);
        // The number of legs was settled long ago, by what carried best, and by chance.
        let pairs = (1..=4).map(|n| {
            let mut best = f64::MIN;
            for k in 0..160 { let mut q = Rng::new(seed(sd ^ 0x1e95, k)); let f = Genome::random(&mut q).form(Role::Herd, n); best = best.max(weigh(&f, Role::Herd, &w, &[None; ROLES.len()]).fit) }
            (n, best - 0.10 * n as f64 + r.range(0.0, 0.9))
        }).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
        let made = evolve(sd, &w, &first, pairs, AGES);
        let c = |v: [f64; 3]| v.map(|x| m::pow(clamp01(x), 1.0 / 2.2));
        let (soil, stone, leaf) = (c(l.soil), c(l.stone), crate::flora::tame(c(l.plant)));
        let mut rivals: Rivals = [None; ROLES.len()];
        for _ in 0..2 { for (i, k) in ROLES.into_iter().enumerate() { let f = made[i].0.form(k, if k == Role::Flyer { pairs.min(2) } else { pairs }); rivals[i] = Some((f, weigh(&f, k, &w, &rivals))) } }
        let kinds = made.into_iter().zip(ROLES).enumerate().map(|(i, ((gene, line), role))| {
            let (form, worth) = rivals[i].unwrap();
            let mut r = Rng::new(seed(sd ^ 0xc010, i as u64));
            // Most hide in the colours of their world; those who fly need not.
            let base = match role { Role::Herd => mix(soil, leaf, r.range(0.0, 0.35)), Role::Tall => mix(soil, stone, r.range(0.1, 0.5)), Role::Small => mix(stone, soil, r.range(0.2, 0.8)), Role::Hunter => mix(soil, stone, r.range(0.0, 0.7)), Role::Flyer => { let h = r.f64(); crate::flora::hsv(h, r.range(0.15, 0.6), r.range(0.55, 0.95)) } };
            let back = base.map(|v| (v * r.range(0.78, 1.12)).clamp(0.05, 0.97));
            let dark = r.chance(0.65);
            let mark = if dark { back.map(|v| v * r.range(0.22, 0.42)) } else { mix(back, [0.96, 0.93, 0.86], r.range(0.55, 0.85)) };
            let belly = mix(back, [0.94, 0.91, 0.84], r.range(0.35, 0.75));
            let hide = match (gene.get(Hide) * 0.999 * 5.0) as u8 { 0 => self::Hide::Plain, 1 | 4 => self::Hide::Stripes, 2 => self::Hide::Spots, _ => self::Hide::Patches };
            Species { role, seed: seed(sd, i as u64), gene, form, worth, line, back, mark, belly, hide, grain: lerp(0.22, 0.75, gene.get(Mark)) }
        }).collect();
        Fauna { world: w, kinds }
    }
}
/// What sets a kind apart, and what would happen without it.
#[derive(Clone, Debug, PartialEq)]
pub struct Reason { /** The part of the body, and what one says when it has grown or shrunk. */ pub part: &'static str, pub says: [&'static str; 2], /** How large it is, the first ancestor's being 1. */ pub ratio: f64, /** What would be worse with the ancestor's. */ pub loss: Loss, /** Fitness that would be lost. */ pub worth: f64 }
/// The share of its food it would miss, of strength it would waste, how many times more often it
/// would be eaten; or that its legs, its wings or its warmth would fail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Loss { Eats(f64), Spends(f64), Risk(f64), Falls, Sinks, Climate }
impl Reason {
    /// Two sentences that anyone can follow.
    pub fn tell(&self) -> String {
        let r = self.ratio;
        let [more, less] = self.says;
        let how = if r > 1.95 { format!("{more}到首代代表的 {:.*} 倍", (r < 9.5) as usize, r) } else if r > 1.0 { format!("比首代代表{more}了 {:.0}%", (r - 1.0) * 100.0) } else { format!("比首代代表{less}了 {:.0}%", (1.0 - r) * 100.0) };
        format!("它的{}{how}。换回首代的形态，它{}。", self.part, self.loss.tell())
    }
}
impl Loss {
    /// What is worst about a body of worth `q` compared with one of worth `now`.
    pub fn of(now: &Worth, q: &Worth, role: Role) -> Loss {
        let share = [now.eats - q.eats, q.spends - now.spends, q.risk - now.risk, q.lack - now.lack];
        match (0..4).max_by(|a, b| share[*a].total_cmp(&share[*b])).unwrap() {
            0 => Loss::Eats((share[0] / now.eats.max(1e-6)).clamp(0.0, 1.0)), 1 => Loss::Spends((share[1] / now.spends.max(1e-6)).max(0.0)), 2 => Loss::Risk((q.risk / now.risk.max(0.02)).clamp(1.0, 20.0)),
            _ if q.margin < 1.6 && q.margin < now.margin * 0.98 => Loss::Falls, _ if role == Role::Flyer => Loss::Sinks, _ => Loss::Climate,
        }
    }
    pub fn tell(&self) -> String {
        match self {
            Loss::Eats(p) if *p > 0.93 => "几乎什么也吃不到".into(),
            Loss::Eats(p) => format!("会少吃 {:.0}%", p * 100.0),
            Loss::Spends(p) => format!("每天要多费 {:.0}% 的力气", p * 100.0),
            Loss::Risk(k) => format!("被捕食的机会是现在的 {k:.1} 倍"),
            Loss::Falls => "的腿撑不住自己".into(),
            Loss::Sinks => "在这里的空气里飞不起来".into(),
            Loss::Climate => "受不了这里的冷热".into(),
        }
    }
}
/// How a kind sounds, before anything is added for mood, age or distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Song { /** Hertz of the folds, and of the lowest resonance above them. */ pub pitch: f64, pub tube: f64, /** Octaves climbed at the middle and at the end. */ pub peak: f64, pub end: f64, pub parts: u8, /** Seconds of a part and between two. */ pub long: f64, pub gap: f64, pub rough: f64, pub breath: f64, pub waver: f64 }

impl Fauna {
    /// What this historical shape could do amongst the animals alive today.
    pub fn return_shape(&self, kind: usize, shape: Genome) -> Option<(Form, Worth)> {
        let k = self.kinds.get(kind)?;
        let f = shape.form(k.role, self.legs(kind));
        Some((f, weigh(&f, k.role, &self.world, &self.rivals())))
    }
    fn legs(&self, kind: usize) -> usize { self.kinds[kind].form.pairs }
    /// Everybody as they are today: that is whom a body has to do with.
    fn rivals(&self) -> Rivals { let mut v: Rivals = [None; ROLES.len()]; for k in &self.kinds { v[k.role as usize] = Some((k.form, k.worth)) } v }
    /// The body a kind had when this share of its history had passed, and what it would be worth today.
    pub fn back(&self, kind: usize, t: f64) -> (Form, Worth) {
        let k = &self.kinds[kind];
        let v = &k.line.line;
        if v.len() < 2 || t >= 1.0 { return (k.form, k.worth) }
        let x = clamp01(t) * (v.len() - 1) as f64;
        let i = (x as usize).min(v.len() - 2);
        let g = Genome(core::array::from_fn(|n| lerp(v[i].0[n], v[i + 1].0[n], x - i as f64)));
        let f = g.form(k.role, self.legs(kind));
        (f, weigh(&f, k.role, &self.world, &self.rivals()))
    }
    /// Gives a kind its first ancestor's parts back, one after the other, and looks how it would
    /// fare. The part it could spare least comes first.
    pub fn reasons(&self, kind: usize) -> Vec<Reason> {
        let k = &self.kinds[kind];
        let Some(old) = k.line.line.first() else { return vec![] };
        let rivals = self.rivals();
        let of = |g: &Genome| { let f = g.form(k.role, self.legs(kind)); (f, weigh(&f, k.role, &self.world, &rivals)) };
        let (f, now) = of(&k.gene);
        let (first, _) = of(old);
        type Part = (&'static str, [&'static str; 2], &'static [Gene], fn(&Form) -> f64);
        let (large, long, thick) = (["大", "小"], ["长", "短"], ["厚", "薄"]);
        let parts: [Part; 10] = [
            ("身体", large, &[Mass], |f| m::pow(f.mass, 1.0 / 3.0)), ("腿", long, &[Leg], |f| f.leg / f.trunk), ("腿骨", ["粗", "细"], &[Shank], |f| f.shank / f.trunk), ("脖子", long, &[Neck, Carry], |f| f.neck / f.trunk), ("耳朵", large, &[Ear], |f| f.ear / f.trunk + 0.01),
            ("角", long, &[Horn], |f| f.horn / f.trunk + 0.02), ("皮毛", thick, &[Coat], |f| f.coat + 0.004), ("硬甲", thick, &[Shell], |f| f.shell + 0.1), ("嘴", large, &[Snout, Head], |f| (f.head + f.snout) / f.trunk), ("翅膀", large, &[Wing, Chord], |f| (f.wing * f.chord).sqrt() / f.trunk),
        ];
        let mut v = vec![];
        for (part, says, genes, size) in parts {
            if part == "翅膀" && k.role != Role::Flyer { continue }
            let mut g = k.gene;
            for i in genes { g.0[*i as usize] = old.get(*i) }
            let (_, q) = of(&g);
            let worth = now.fit - q.fit;
            let ratio = size(&f) / size(&first).max(1e-6);
            if worth < 0.03 || (ratio - 1.0).abs() < 0.06 { continue }
            let loss = Loss::of(&now, &q, k.role);
            v.push(Reason { part, says, ratio, loss, worth });
        }
        // Everybody needs a mouth: what can be seen from afar is told first.
        let rank = |q: &Reason| q.worth * if q.part == "嘴" { 0.25 } else { 1.0 };
        v.sort_by(|a, b| rank(b).total_cmp(&rank(a)));
        v
    }
}
impl Species {
    /// The heavier the folds, the lower they beat; the longer neck and head, the deeper what they resound in.
    pub fn song(&self, w: &World) -> Song {
        let mut r = Rng::new(self.seed ^ 0x5046);
        let f = &self.form;
        let size = m::pow(f.mass.max(0.01), 0.2);
        let sound = 331.0 * m::sqrt(w.temp.max(60.0) / 273.0);
        let bird = self.role == Role::Flyer;
        Song {
            pitch: (760.0 * m::pow(f.mass.max(0.005), -0.40) * r.range(0.75, 1.35) * if bird { 1.6 } else { 1.0 }).clamp(14.0, 6000.0),
            tube: sound / (4.0 * (0.75 * f.neck + 0.8 * f.head + 0.3 * f.snout).max(0.01)),
            peak: r.range(-0.2, 0.9), end: r.range(-1.0, 0.35), parts: if bird { r.below(5) as u8 + 2 } else { r.below(3) as u8 + 1 },
            long: 0.20 * size * r.range(0.7, 1.7), gap: 0.10 * size * r.range(0.5, 1.8), rough: r.f64().powi(2) * 0.6, breath: r.range(0.02, 0.35), waver: if r.chance(0.4) { r.range(0.04, 0.28) } else { 0.0 },
        }
    }
    /// Whether it can live there at all.
    pub fn lives(&self) -> bool { self.worth.lack < 0.4 && self.worth.fit > -0.9 }
    /// What one would call it.
    pub fn title(&self) -> String {
        let f = &self.form;
        let legs = match f.pairs { 1 => "二足", 2 => "", 3 => "六足", _ => "八足" };
        let look = if f.shell > 0.5 { "硬甲" } else if f.horn > 1.1 * f.head { "长角" } else if f.neck > 0.9 * f.trunk { "长颈" } else if f.ear > 0.9 * f.head { "巨耳" } else if f.tail > 1.1 * f.trunk { "长尾" } else if f.leg > 1.15 * f.trunk { "高脚" } else if f.leg < 0.38 * f.trunk { "矮脚" } else if f.coat > 0.03 { "长毛" } else { match self.hide { Hide::Stripes => "斑纹", Hide::Spots => "花点", Hide::Patches => "云斑", Hide::Plain => "素" } };
        let sort = match self.role { Role::Flyer => if f.wing * 2.0 > 2.4 { "鹏" } else if f.mass > 1.0 { "鸢" } else { "雀" }, Role::Hunter => if f.sprawl > 0.55 { "鳄" } else if f.mass > 160.0 { "虎" } else { "狼" }, Role::Small => if f.pairs > 2 { "虫" } else if f.tail > 0.7 * f.trunk { "鼠" } else { "兔" }, Role::Tall => if f.mass > 3000.0 { "象" } else { "鹿" }, Role::Herd => if f.mass > 700.0 { "犀" } else if f.mass > 160.0 { "牛" } else { "羚" } };
        format!("{look}{}{sort}", if self.role == Role::Flyer { "" } else { legs })
    }
}

impl Codec for Genome { fn enc(&self, w: &mut Writer) { self.0.enc(w) } fn dec(r: &mut Reader) -> Result<Self, DecodeError> { let mut g = [0.0; GENES]; for v in &mut g { *v = clamp01(r.finite()?) } Ok(Genome(g)) } }
/// Bodies are not written down, only the genes they follow from.
impl Codec for Fauna {
    fn enc(&self, w: &mut Writer) {
        let v = &self.world;
        [v.g, v.temp, v.air, v.wet, v.grass, v.leaves, v.shrub, v.crown.0, v.crown.1].enc(w);
        w.uint(self.kinds.len() as u64);
        for k in &self.kinds {
            let q = &k.worth;
            w.u8(k.role as u8); w.u8(k.form.pairs as u8); w.u8(k.hide as u8); k.seed.enc(w); k.gene.enc(w); k.line.line.enc(w); k.line.fit.enc(w);
            [q.speed, q.margin, q.basal, q.eats, q.spends, q.risk, q.lack, q.fit, k.grain].enc(w);
            for c in [k.back, k.mark, k.belly] { c.enc(w) }
        }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        fn floats<const N: usize>(r: &mut Reader) -> Result<[f64; N], DecodeError> { let mut v = [0.0; N]; for v in &mut v { *v = r.finite()? } Ok(v) }
        let v = floats::<9>(r)?;
        let world = World { g: v[0], temp: v[1], air: v[2], wet: v[3], grass: v[4], leaves: v[5], shrub: v[6], crown: (v[7], v[8]) };
        let n = r.len(64)?;
        let mut kinds = vec![];
        for _ in 0..n {
            let role = *ROLES.get(r.u8()? as usize).ok_or(DecodeError::BadValue("习性"))?;
            let pairs = (r.u8()? as usize).clamp(1, 4);
            let hide = [self::Hide::Plain, self::Hide::Stripes, self::Hide::Spots, self::Hide::Patches][(r.u8()? & 3) as usize];
            let (seed, gene, line, fit) = (Codec::dec(r)?, Genome::dec(r)?, Codec::dec(r)?, Codec::dec(r)?);
            let q = floats::<9>(r)?;
            let worth = Worth { speed: q[0], margin: q[1], basal: q[2], eats: q[3], spends: q[4], risk: q[5], lack: q[6], fit: q[7] };
            kinds.push(Species { role, seed, gene, form: gene.form(role, pairs), worth, line: Lineage { line, fit }, back: floats(r)?, mark: floats(r)?, belly: floats(r)?, hide, grain: q[8] });
        }
        Ok(Fauna { world, kinds })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn world(g: f64) -> World { World { g, temp: 292.0, air: 1.0, wet: 0.6, grass: 1.0, leaves: 1.0, shrub: 1.5, crown: (4.0 / g.max(0.3), 12.0 / g.max(0.3)) } }
    fn live(w: &World, sd: u64) -> [(Genome, Lineage); ROLES.len()] { evolve(sd, w, &Genome::random(&mut Rng::new(sd)), 2, AGES) }
    fn fauna(sd: u64) -> Fauna {
        use inf_universe::{rules::Rules, system::System};
        let s = (sd * 100..).find_map(|k| { let s = System::new(k, &Rules::home()); let g = s.garden()?; Some(s.planets[g].land.clone()) }).unwrap();
        Fauna::of(&s, 1.0, &[])
    }
    #[test] fn every_body_can_be_explained() {
        let mut told = 0;
        for sd in 1..5 {
            let f = fauna(sd);
            for (i, k) in f.kinds.iter().enumerate() {
                let v = f.reasons(i);
                told += !v.is_empty() as usize;
                for q in &v { let t = q.tell(); assert!(t.starts_with("它的") && t.ends_with('。') && !t.contains("NaN") && !t.contains("inf"), "{t}") }
                // The history ends with those who live today, and begins with somebody else.
                assert_eq!(f.back(i, 1.0), (k.form, k.worth));
                let (a, b) = (f.back(i, 0.0).0, f.back(i, 0.9999).0);
                assert_ne!(a, k.form);
                assert!((b.mass / k.form.mass).ln().abs() < 0.02, "{} {}", b.mass, k.form.mass);
                let s = k.song(&f.world);
                assert!(s.pitch.is_finite() && s.tube > 10.0 && s.long > 0.0);
            }
        }
        assert!(told > 12, "{told} of 20");
    }
    #[test] fn large_animals_have_deep_voices() {
        let f = fauna(2);
        let mut k = f.kinds[0].clone();
        let small = { k.form.mass = 0.05; k.song(&f.world) };
        let large = { k.form.mass = 4000.0; k.form.neck = 3.0; k.song(&f.world) };
        assert!(small.pitch > 20.0 * large.pitch && small.tube > large.tube && large.long > small.long);
    }
    /// A mean over several histories.
    fn mean(w: &World, role: Role, f: impl Fn(&Form) -> f64) -> f64 { let n = 12; (0..n).map(|s| f(&live(w, 100 + s)[role as usize].0.form(role, 2))).sum::<f64>() / n as f64 }

    #[test] fn a_body_weighs_what_it_should() {
        let mut r = Rng::new(3);
        for _ in 0..200 {
            let g = Genome::random(&mut r);
            for (role, pairs) in [(Role::Herd, 2), (Role::Tall, 4), (Role::Small, 1), (Role::Hunter, 3), (Role::Flyer, 1)] {
                let f = g.form(role, pairs);
                let trunk = 1000.0 * m::PI * f.girth * f.girth * f.trunk * 0.86;
                assert!(trunk < f.mass && trunk > 0.10 * f.mass, "{role:?} {trunk} of {}", f.mass);
                let v = [f.trunk, f.girth, f.leg, f.shank, f.neck, f.head, f.snout, f.tail];
                assert!(v.iter().all(|v| v.is_finite() && *v > 0.0) && f.reach().0 < f.reach().1);
            }
        }
    }
    #[test] fn numbers_are_those_of_real_animals() {
        // An elephant, a gazelle and a mouse, built by hand, must run about as fast as they do.
        let w = world(1.0);
        let run = |mass: f64, leg: f64, shank: f64, trunk: f64, girth: f64| { let f = Form { mass, leg, shank, trunk, girth, ..Genome([0.4; GENES]).form(Role::Herd, 2) }; let q = weigh(&f, Role::Herd, &w, &[None; ROLES.len()]); (q.speed, q.margin) };
        let (elephant, gazelle, mouse) = (run(5000.0, 1.7, 0.24, 2.9, 0.85), run(35.0, 0.62, 0.034, 0.85, 0.13), run(0.03, 0.022, 0.0032, 0.07, 0.013));
        assert!((5.0..14.0).contains(&elephant.0), "{elephant:?}");
        assert!((13.0..27.0).contains(&gazelle.0), "{gazelle:?}");
        assert!((1.5..6.5).contains(&mouse.0), "{mouse:?}");
    }
    #[test] fn weight_makes_legs_thick_and_lightness_makes_them_long() {
        let slim = |g: f64| mean(&world(g), Role::Herd, |f| f.leg / f.shank);
        let (light, ours, heavy) = (slim(0.3), slim(1.0), slim(3.0));
        assert!(light > ours && ours > heavy && light > 1.4 * heavy, "{light} {ours} {heavy}");
        // In height too: what is tall falls hard.
        let high = |g: f64| mean(&world(g), Role::Tall, |f| f.leg);
        assert!(high(0.3) > 1.2 * high(3.0), "{} {}", high(0.3), high(3.0));
    }
    #[test] fn cold_makes_fur_and_thick_air_makes_wings_small() {
        let coat = |t: f64| mean(&World { temp: t, ..world(1.0) }, Role::Hunter, |f| f.coat);
        assert!(coat(255.0) > 1.5 * coat(304.0), "{} {}", coat(255.0), coat(304.0));
        // Wing area for every kilogram.
        let sail = |a: f64| mean(&World { air: a, ..world(1.0) }, Role::Flyer, |f| f.wing * f.chord / m::pow(f.mass, 0.67));
        assert!(sail(0.4) > 1.15 * sail(2.4), "{} {}", sail(0.4), sail(2.4));
    }
    #[test] fn those_who_eat_leaves_grow_towards_them() {
        let top = |k: f64| mean(&World { crown: (3.0 * k, 9.0 * k), ..world(1.0) }, Role::Tall, |f| f.reach().1);
        assert!(top(1.6) > top(0.5) + 0.6, "{} {}", top(1.6), top(0.5));
    }
    #[test] fn selection_makes_bodies_better() {
        let w = world(1.0);
        let mut alive = 0;
        for sd in 0..8 {
            for (i, (g, l)) in live(&w, sd).iter().enumerate() {
                let (early, late) = (l.fit[0], l.fit[AGES - 6..].iter().sum::<f64>() / 6.0);
                // Eaters and eaten outrun each other, so only those outside that race must improve.
                if ROLES[i] == Role::Tall || ROLES[i] == Role::Flyer { assert!(late > early, "{:?} {early} {late}", ROLES[i]) }
                assert_eq!(l.line.len(), AGES);
                assert_eq!(l.line[AGES - 1], *g);
                alive += (late > -0.9) as usize;
            }
        }
        assert!(alive >= 36, "{alive} of 40 kinds can live on a world like ours");
    }
}
