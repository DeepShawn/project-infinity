//! History that nobody has written.
//!
//! The land of a living world is divided into some two hundred regions with their soil, their water
//! and the ways between them. People spread over it, wear out fields, invent, trade, fight, fall ill
//! and forget, ten years at a time. Nations are made by the regions that hold together, and end when
//! these no longer do. Every chance is drawn from the place and the year alone, so that a history
//! that is changed by one sign differs from the old one only by what follows from it.

use crate::{fauna::{Fauna, Role}, grove::soil};
use inf_core::{Codec, DecodeError, Reader, V3, Writer, clamp01, codec_struct, hash, lerp, m, noise, smoothstep, v3};
use inf_universe::{names, planet::{Climate, Land}};

/// Years in a step, and steps in a history.
pub const STEP: f64 = 10.0;
pub const STEPS: usize = 1200;
pub const CRAFTS: usize = 27;
/// What can be found out: its name, what one has to know before, how hard it is, and what the first
/// who did it did.
pub struct Craft { pub name: &'static str, needs: u32, pub hard: f64, tell: &'static str }
const fn craft(name: &'static str, needs: &[u8], hard: f64, tell: &'static str) -> Craft { let (mut n, mut i) = (0u32, 0); while i < needs.len() { n |= 1 << needs[i]; i += 1 } Craft { name, needs: n, hard, tell } }
pub mod of {
    pub const FARM: u8 = 0; pub const POTS: u8 = 1; pub const HERDS: u8 = 2; pub const SCRIPT: u8 = 3; pub const BRONZE: u8 = 4; pub const WHEEL: u8 = 5; pub const SAIL: u8 = 6; pub const IRON: u8 = 7; pub const NUMBER: u8 = 8;
    pub const LAW: u8 = 9; pub const CANAL: u8 = 10; pub const THOUGHT: u8 = 11; pub const PAPER: u8 = 12; pub const COMPASS: u8 = 13; pub const PRINT: u8 = 14; pub const POWDER: u8 = 15; pub const PHYSIC: u8 = 16; pub const LENS: u8 = 17;
    pub const STEAM: u8 = 18; pub const SPARK: u8 = 19; pub const RADIO: u8 = 20; pub const VACCINE: u8 = 21; pub const FLIGHT: u8 = 22; pub const ATOM: u8 = 23; pub const ENGINE: u8 = 24; pub const SPACE: u8 = 25; pub const WORLD: u8 = 26;
}
use of::*;
pub static KNOWN: [Craft; CRAFTS] = [
    craft("农耕", &[], 1.0, "留下了一把种子，没有吃掉它们"), craft("制陶", &[FARM], 1.2, "把泥放进火里，得到了石头"), craft("畜牧", &[FARM], 2.0, "让一只野兽跟着自己回了家"), craft("文字", &[FARM, POTS], 9.0, "把一句话留在了泥板上"), craft("青铜", &[POTS], 7.0, "熔化了两种石头，得到第三种"),
    craft("车轮", &[HERDS, POTS], 7.0, "把陶轮立了起来"), craft("航海", &[POTS], 6.0, "第一次看不见岸，又回来了"), craft("铁器", &[BRONZE], 16.0, "把炉火烧到前所未有的热"), craft("数学", &[SCRIPT], 16.0, "发现有些事不用看也知道是真的"),
    craft("法律", &[SCRIPT], 14.0, "把规矩刻在石头上，让所有人都能读"), craft("水利", &[FARM, NUMBER], 14.0, "教一条河改了道"), craft("哲学", &[LAW], 24.0, "问了一个没有人能回答的问题"), craft("造纸", &[SCRIPT, IRON], 22.0, "把树皮捣碎，晾成了薄片"),
    craft("罗盘", &[IRON, SAIL, NUMBER], 26.0, "注意到一根针总指着同一个方向"), craft("印刷", &[PAPER, IRON], 36.0, "让一本书变成了一千本"), craft("火药", &[IRON, PAPER], 34.0, "在寻找长生的时候炸掉了屋顶"), craft("医学", &[THOUGHT, PAPER], 40.0, "开始数哪些病人活了下来"),
    craft("望远镜", &[NUMBER, PRINT], 48.0, "把两片玻璃对准了天空"), craft("蒸汽", &[PRINT, IRON, NUMBER], 100.0, "让水替人干活"), craft("电", &[STEAM, LENS], 130.0, "让一根铜丝亮了起来"), craft("无线电", &[SPARK], 130.0, "向空无一人的地方喊了一声"), craft("疫苗", &[PHYSIC, LENS], 80.0, "用一点点病挡住了病"),
    craft("飞行", &[STEAM, SPARK], 110.0, "离开了地面，十二秒"), craft("核能", &[RADIO], 260.0, "劈开了一颗原子"), craft("计算机", &[RADIO], 230.0, "让一块石头学会了数数"), craft("飞天", &[FLIGHT, ENGINE], 420.0, "第一次从外面看见了自己的世界"), craft("宇宙机", &[ENGINE, THOUGHT], 6000.0, "在一台机器里点亮了一片宇宙"),
];
pub const AGES: [&str; 10] = ["蛮荒", "篝火", "农耕", "青铜", "铁器", "书卷", "蒸汽", "电气", "信息", "星辰"];

/// A way from one region to another: how many kilometres it feels like, and whether it is over water.
#[derive(Clone, Copy, Debug)]
struct Way { to: u16, far: f64, sea: bool }
/// A region, seen from its best place to settle.
#[derive(Clone, Debug)]
pub struct Place { pub dir: V3, /** What the land yields. */ pub fert: f64, pub wet: f64, pub coast: bool, ore: f64, ways: Vec<Way>, pub seed: u64 }
/// Something somebody from outside has done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sign { pub year: f64, pub place: u16, pub kind: u8 }
codec_struct!(Sign { year, place, kind });
impl Sign {
    /// The visitor and the worker must agree on which sign came first. At the same place
    /// and time the order of the visitor's gestures matters, so the sort is stable.
    pub fn order(signs: &mut [Self]) {
        signs.sort_by(|a, b| a.year.total_cmp(&b.year).then(a.place.cmp(&b.place)));
    }
}
/// What signs there are, and what they are called.
pub const COMMON_SIGNS: usize = 5;
/// The encoded optical craft can be learned only by people able to
/// interpret the diagrams. This is separate from the common book sign.
pub const MIRROR: u8 = 8;
pub const SIGNS: [(&str, &str); 9] = [
    ("光", "夜里，天空为他们亮了一次"), ("雨", "干裂的土地上，落下了雨"),
    ("书", "他们在石头里发现了一页看不懂的字"), ("静", "刀举起来，又放下了"), ("劫", "一颗星从天上落了下来"),
    ("尘", "一束星尘划过了屋顶"), ("星", "星雨落在城边，留下了烧红的石头"), ("陨", "陨石击穿了大地，寒冬接踵而来"),
    ("镜", "从星空传回了一张制镜图"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind { Dawn, Found, Invent, Lost, Take, Split, Fall, Plague, Hunger, Winter, Wonder, Sign, Cult, Fire, Leave, Seen, Voice, End }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event { pub step: u16, pub place: u16, pub kind: Kind, pub a: u16, pub b: u16 }
/// Regions that hold together.
#[derive(Clone, Copy, Debug)]
pub struct Nation { pub seed: u64, pub capital: u16, pub from: u16, pub to: u16, /** Regions at its largest, and when. */ pub most: u16, pub peak: u16 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate { /** It still goes on. */ Open, /** They have left for the stars. */ Stars, /** They live in what they have built. */ Machine, /** They burnt it. */ Ash, /** Nobody is left. */ Dust }

/// What a people has to work with, besides its land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gifts { /** Animals that let themselves be tamed, 0 to 1. */ pub herds: f64, /** Beasts that hunt people, 0 to 1. */ pub danger: f64, pub moons: u8, /** Speed that leaves the world, km/s. */ pub escape: f64, pub air: f64 }
codec_struct!(Gifts { herds, danger, moons, escape, air });
impl Gifts {
    /// What a world gives, `g` being the weight of things on it: its animals, its moons, its pull and its air.
    pub fn of(l: &Land, g: f64, moons: usize) -> Gifts {
        let (mut herds, mut danger) = (0.0f64, 0.0f64);
        for k in Fauna::of(l, g, &[14.0; 7]).kinds.iter().filter(|k| k.lives()) {
            // Too small is not worth the trouble, too large cannot be held.
            let z = m::ln(k.form.mass / 260.0);
            match k.role { Role::Herd => herds = herds.max(m::exp(-z * z / 5.0)), Role::Tall | Role::Small => herds = herds.max(0.6 * m::exp(-z * z / 4.0)), Role::Hunter => danger = danger.max(smoothstep(12.0, 320.0, k.form.mass)), Role::Flyer => {} }
        }
        Gifts { herds, danger, moons: moons.min(9) as u8, escape: m::sqrt(2.0 * 9.81 * g * l.radius) / 1000.0, air: l.air.dense }
    }
}

pub struct History {
    pub seed: u64, pub places: Vec<Place>, pub nations: Vec<Nation>, pub events: Vec<Event>, pub signs: Vec<Sign>, pub fate: Fate, /** Where the first fire burnt. */ pub cradle: u16,
    /// For every step and region: people, who rules, awe, how worn out the ground is.
    folk: Vec<u8>, rule: Vec<u16>, awe: Vec<u8>, worn: Vec<u8>,
    /// For every region: from which step on it knew what.
    know: Vec<Vec<(u16, u32)>>,
    /// For every step: all people together, in thousands.
    pub all: Vec<f32>,
    /// For every craft: when it was found first, and where.
    pub first: [Option<(u16, u16)>; CRAFTS],
}

fn pack(p: f64) -> u8 { if p < 0.05 { 0 } else { (1.0 + 13.0 * m::log2(p / 0.05)).clamp(1.0, 255.0) as u8 } }
fn open(v: u8) -> f64 { if v == 0 { 0.0 } else { 0.05 * m::pow(2.0, (v as f64 - 0.5) / 13.0) } }
fn has(k: u32, c: u8) -> bool { k >> c & 1 == 1 }

/// Divides the land into regions. The first of them is the one around `home`, if that is a place
/// where somebody could live: its town stands a short walk away from there.
pub fn places(l: &Land, home: Option<V3>) -> Vec<Place> {
    if l.climate != Climate::Garden { return vec![] }
    const N: usize = 1900;
    let km = l.radius / 1000.0;
    let mut all: Vec<(f64, V3, f64, f64)> = vec![];
    for i in 0..N {
        let y = 1.0 - (2.0 * i as f64 + 1.0) / N as f64;
        let (s, c) = m::sincos(2.399_963_229_728_653 * i as f64);
        let r = m::sqrt(1.0 - y * y);
        let d = v3(r * c, y, r * s);
        let Some(q) = soil(l, d, 400.0) else { continue };
        // Too cold, too high, too dry, and nobody stays.
        let fert = q.green * (0.35 + 0.75 * q.wet) * (1.0 - 0.45 * q.trees) * (1.0 - 0.7 * smoothstep(900.0, 3200.0, q.height));
        if fert > 0.10 { all.push((fert * (1.0 + 0.25 * (hash::seed(l.seed ^ 0xf01c, i as u64) % 1000) as f64 / 1000.0), d, fert, q.wet)) }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    if let Some((d, q)) = home.and_then(|d| Some((d, soil(l, d, 60.0)?))) { all.insert(0, (9.0, d, q.green * (0.5 + 0.6 * q.wet).max(0.45), q.wet)) }
    let mut out: Vec<Place> = vec![];
    let gap = 0.105;
    for (_, d, fert, wet) in all {
        if out.len() >= 200 { break }
        if out.iter().any(|p| (p.dir - d).len2() < gap * gap) { continue }
        // The town itself stands on the best spot around: near water, on even ground.
        let (e, n) = (d.any_perp(), d.any_perp().cross(d));
        let mut best = (-1.0, d);
        let mut coast = false;
        let close = home.is_some() && out.is_empty();
        for k in 0..if close { 60 } else { 18 } {
            let (s, c) = m::sincos(k as f64 * 2.4);
            // Near enough to be seen from the meadow, but not on it.
            let a = if close { (330.0 + 26.0 * m::sqrt(k as f64)) / l.radius } else { 0.0072 * m::sqrt(k as f64) };
            let q = (d + (e * c + n * s) * a).norm();
            let Some(g) = soil(l, q, 60.0) else { coast = true; continue };
            let near = (0..if close { 4 } else { 2 }).filter(|j| { let (s, c) = m::sincos(*j as f64 * 1.571 + 0.4); let (h, w) = l.shape((q + (e * c + n * s) * (if close { 700.0 } else { 2200.0 } / l.radius)).norm(), 60.0); h < w }).count();
            let slope = (0..2).map(|j| { let v = if j == 0 { e } else { n }; let f = if close { 120.0 } else { 900.0 }; (l.height((q + v * (f / l.radius)).norm(), if close { 8.0 } else { 60.0 }) - g.height).abs() / f }).fold(0.0, f64::max);
            let v = g.green * (1.0 - 0.5 * g.trees) + if near == 1 || near == 2 { 0.5 } else { 0.0 } - 6.0 * slope - 0.0002 * g.height;
            if v > best.0 { best = (v, q) }
        }
        let i = out.len() as u64;
        let ore = clamp01(0.55 + 0.9 * noise::noise3(l.seed ^ 0x04e, d * 7.0));
        out.push(Place { dir: best.1, fert, wet, coast, ore, ways: vec![], seed: hash::seed(l.seed ^ 0x10ca, i) });
    }
    // ---- the ways between them ----
    let n = out.len();
    let mut ways: Vec<Vec<Way>> = vec![vec![]; n];
    for i in 0..n {
        let mut near: Vec<(f64, usize)> = (0..n).filter(|j| *j != i).map(|j| ((out[i].dir - out[j].dir).len(), j)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut by_land, mut by_sea) = (0, 0);
        for (a, j) in near.into_iter().take(26) {
            let far = a * km;
            // Known already from the other side.
            if ways[i].iter().any(|w| w.to as usize == j) { if ways[i].iter().any(|w| w.to as usize == j && w.sea) { by_sea += 1 } else { by_land += 1 } continue }
            if by_land >= 6 && by_sea >= 3 { break }
            let (mut wet, mut high) = (0.0, 0.0);
            for s in 1..7 { let (h, w) = l.shape(out[i].dir.lerp(out[j].dir, s as f64 / 7.0).norm(), 3000.0); if h < w { wet += 1.0 } else { high += smoothstep(800.0, 3500.0, h) } }
            let (a, b) = (i as u16, j as u16);
            let far = far * (1.0 + 0.5 * high);
            if wet < 2.5 { if by_land < 6 && far < 2600.0 { by_land += 1; if !ways[i].iter().any(|w| w.to == b) { ways[i].push(Way { to: b, far, sea: false }); ways[j].push(Way { to: a, far, sea: false }) } } }
            else if out[i].coast && out[j].coast && by_sea < 3 { by_sea += 1; if !ways[i].iter().any(|w| w.to == b) { ways[i].push(Way { to: b, far, sea: true }); ways[j].push(Way { to: a, far, sea: true }) } }
        }
    }
    for (p, w) in out.iter_mut().zip(ways) { p.ways = w }
    out
}

/// How a region stands at a moment.
#[derive(Clone, Copy, Debug, Default)]
struct Now { folk: f64, soil: f64, know: u32, rule: u16, bond: f64, awe: f64, immune: f64, ill: bool, stone: f64, taken: u16, top: f64, calm: u16, cap: f64 }

impl History {
    /// Lets a people live from its first fire on. The same land, gifts and signs give the same history.
    pub fn of(l: &Land, places: Vec<Place>, gifts: &Gifts, signs: &[Sign]) -> History {
        let n = places.len();
        let sd = hash::seed(l.seed, 0xf01d);
        let mut signs = signs.to_vec();
        Sign::order(&mut signs);
        let mut h = History { seed: sd, nations: vec![Nation { seed: 0, capital: 0, from: 0, to: 0, most: 0, peak: 0 }], events: vec![], signs, fate: Fate::Open, cradle: 0, folk: vec![0; n * STEPS], rule: vec![0; n * STEPS], awe: vec![0; n * STEPS], worn: vec![0; n * STEPS], know: vec![vec![]; n], all: Vec::with_capacity(STEPS), first: [None; CRAFTS], places };
        if n == 0 { h.all = vec![0.0; STEPS]; h.fate = Fate::Dust; return h }
        // Any number between 0 and 1 that belongs to a year, a place and a question.
        let luck = |t: usize, a: usize, b: usize, q: u64| (hash::seed(sd ^ q.wrapping_mul(0x9e37_79b9_7f4a_7c15), ((t as u64) << 32) | ((a as u64) << 16) | b as u64) >> 11) as f64 / (1u64 << 53) as f64;
        // The first fire burns where the land gives most to those who only gather, away from beasts.
        h.cradle = (0..n).max_by(|a, b| { let v = |i: usize| h.places[i].fert * (0.7 + 0.6 * luck(0, i, 0, 1)); v(*a).total_cmp(&v(*b)) }).unwrap() as u16;
        let mut now: Vec<Now> = h.places.iter().map(|p| Now { soil: 1.0, top: 0.0, stone: 0.0, cap: p.fert, ..Now::default() }).collect();
        now[h.cradle as usize].folk = 2.0;
        h.events.push(Event { step: 0, place: h.cradle, kind: Kind::Dawn, a: 0, b: 0 });
        // How warlike and how curious they are is a matter of what they come from.
        let (rage, wit) = (0.6 + 0.8 * luck(0, 0, 0, 2), 0.75 + 0.5 * luck(0, 0, 0, 3));
        let can = |c: u8, p: &Place| match c { SAIL => p.coast, HERDS => gifts.herds > 0.2, BRONZE | IRON => p.ore > 0.35, FLIGHT => gifts.air > 0.15, _ => true };
        // A rocket has to be e times heavier for every four and a half kilometres a second.
        let hard = |c: u8| KNOWN[c as usize].hard * match c { HERDS => 1.0 / (0.3 + gifts.herds), SAIL | NUMBER => 1.0 / (0.7 + 0.35 * gifts.moons.min(3) as f64), SPACE => m::exp((gifts.escape - 11.2) / 4.5).clamp(0.3, 40.0), FLIGHT => (1.0 / gifts.air.max(0.1)).clamp(0.6, 6.0), _ => 1.0 };
        let km = l.radius / 1000.0;
        // What lies in the ground can be burnt once. Whoever falls after that does not rise again so easily.
        let mut coal = 1.0f64;
        let (mut heat, mut winter, mut next_sign) = (0.0f64, 0usize, 0usize);
        let mut away = 0.0f64;
        let (mut seen, mut voice, mut cult) = (false, false, false);
        let (mut hungry, mut built, mut sick, mut wise) = (0usize, 0usize, None::<(usize, usize, f64)>, 0u32);
        let (mut split, mut ready, mut fires) = (0usize, 0usize, 0u32);
        for t in 0..STEPS {
            // ---- the sky ----
            let year = t as f64;
            let clime = 1.0 + 0.10 * m::sin(year / 61.0 + 1.0) + 0.07 * m::sin(year / 23.0 + 2.6) - if t < winter { 0.45 } else { 0.0 };
            if t > 40 && luck(t, 0, 0, 4) < 0.0022 { winter = t + 2; let i = (luck(t, 0, 0, 5) * n as f64) as u16; h.events.push(Event { step: t as u16, place: i, kind: Kind::Winter, a: 0, b: 0 }) }
            // ---- signs ----
            while next_sign < h.signs.len() && h.signs[next_sign].year < (t + 1) as f64 * STEP {
                let s = h.signs[next_sign];
                next_sign += 1;
                let i = s.place as usize;
                if i >= n { continue }
                h.events.push(Event { step: t as u16, place: s.place, kind: Kind::Sign, a: s.kind as u16, b: 0 });
                let q = &mut now[i];
                match s.kind {
                    0 => { q.awe = 1.0; q.bond = q.bond.max(0.95); q.folk = q.folk.max(3.0) }
                    1 => { q.soil = 1.0; q.folk = (q.folk * 1.5).max(3.0); q.awe = q.awe.max(0.4); let v: Vec<u16> = h.places[i].ways.iter().map(|w| w.to).collect(); for j in v { now[j as usize].soil = now[j as usize].soil.max(0.9) } }
                    2 => { q.awe = q.awe.max(0.5); if let Some(c) = (0..CRAFTS as u8 - 1).find(|c| !has(q.know, *c) && KNOWN[*c as usize].needs & !q.know == 0) && q.folk > 0.5 { q.know |= 1 << c; h.invent(t, i, c) } }
                    3 => { let r = q.rule; for (j, q) in now.iter_mut().enumerate() { if r != 0 && q.rule == r || j == i { q.calm = t as u16 + 30; q.awe = q.awe.max(0.25) } } }
                    MIRROR => {
                        // Received before the normal decade of work, diffusion
                        // and loss. The drawing itself guarantees no building.
                        if q.folk > 0.5 && !has(q.know, LENS) && KNOWN[LENS as usize].needs & !q.know == 0 {
                            q.know |= 1 << LENS;
                            h.invent(t, i, LENS);
                        }
                    }
                    // The courier adjusts a real collision's energy. These three
                    // response bands are rules of the game, not crater physics.
                    5 => { q.awe = q.awe.max(0.6); q.bond = q.bond.max(0.65) }
                    6 => { q.folk *= 0.74; q.soil *= 0.90; q.stone *= 0.86; q.awe = 1.0 }
                    7 => { q.folk *= 0.012; q.soil *= 0.12; q.stone = 0.0; q.awe = 1.0; winter = winter.max(t + 3) }
                    _ => { q.folk *= 0.08; q.soil *= 0.4; q.stone = 0.0; q.awe = 1.0; winter = winter.max(t + 1) }
                }
            }
            // ---- people and ground ----
            let old = now.clone();
            let easy = smoothstep(0.0, 0.30, coal);
            let (mut total, mut smoke, mut worst) = (0.0, 0.0, (250.0, usize::MAX));
            for i in 0..n {
                let (p, q) = (&h.places[i], &mut now[i]);
                let k = q.know;
                let mut cap = if has(k, FARM) { 300.0 } else { 7.0 };
                for (c, f) in [(POTS, 1.15), (HERDS, 1.1 + 0.25 * gifts.herds), (BRONZE, 1.1), (WHEEL, 1.1), (IRON, 1.35), (COMPASS, 1.08), (PHYSIC, 1.1), (VACCINE, 1.6), (ENGINE, 1.25)] { if has(k, c) { cap *= f } }
                let power = if has(k, ATOM) || has(k, ENGINE) { 1.0f64.min(easy + 0.75) } else { easy };
                if has(k, STEAM) { cap *= 1.0 + 1.8 * power }
                if has(k, SPARK) { cap *= 1.0 + 0.9 * power }
                if has(k, CANAL) { cap *= 1.0 + 0.7 * (1.0 - p.wet) }
                // Whoever trades eats what grows elsewhere.
                let trade: f64 = p.ways.iter().map(|w| if old[w.to as usize].folk > 20.0 && way(k, old[w.to as usize].know, w) { 0.035 } else { 0.0 }).sum();
                cap *= p.fert * (0.25 + 0.75 * q.soil) * clime * (1.0 + trade) * (1.0 - 0.45 * smoothstep(0.5, 2.2, heat));
                q.cap = cap;
                let x = q.folk / cap.max(1e-3);
                let grow = if x < 1.0 { 0.105 * (1.0 - x) } else { (-0.42 * (x - 1.0)).max(-0.7) };
                if q.folk > 0.0 {
                    q.folk *= m::exp(grow);
                    if x > 1.45 && q.folk > 30.0 && luck(t, i, 0, 6) < 0.35 { q.bond *= 0.75; if q.folk > worst.0 { worst = (q.folk, i) } }
                    // The beasts of the wild take the smallest camps.
                    if q.folk < 0.12 || q.folk < 1.0 && !has(k, FARM) && luck(t, i, 0, 7) < 0.01 * gifts.danger { q.folk = 0.0 }
                }
                let work = if has(k, FARM) { 0.0088 * m::pow(x.min(1.4), 1.6) * if has(k, STEAM) { 1.35 } else { 1.0 } * if has(k, ENGINE) { 0.35 } else { 1.0 } } else { 0.0 };
                q.soil = (q.soil + 0.0105 * (1.0 - q.soil) - work * q.soil).clamp(0.05, 1.0);
                q.immune *= 0.93;
                q.top = (q.top * 0.997).max(q.folk);
                q.awe *= if has(k, LENS) { 0.982 } else { 0.996 };
                q.stone = q.stone * 0.9995 + q.folk * (0.02 + 0.30 * q.awe);
                if has(k, STEAM) { smoke += q.folk * if has(k, ENGINE) { 0.12 } else if has(k, ATOM) { 0.4 } else { 1.0 } }
                total += q.folk;
                // What nobody practises is forgotten.
                if q.folk < 0.07 * q.top && q.top > 80.0 && q.know.count_ones() > 2 {
                    let keep = if has(k, PAPER) { 0.90 } else if has(k, SCRIPT) { 0.80 } else { 0.70 };
                    for c in (2..CRAFTS as u8).rev() { if has(q.know, c) && !(0..CRAFTS as u8).any(|d| has(q.know, d) && KNOWN[d as usize].needs >> c & 1 == 1) && luck(t, i, c as usize, 8) > keep { q.know &= !(1 << c) } }
                }
            }
            if worst.1 != usize::MAX && t > hungry + 25 { hungry = t; h.events.push(Event { step: t as u16, place: worst.1 as u16, kind: Kind::Hunger, a: 0, b: 0 }) }
            coal = (coal - smoke * 1.5e-7).max(0.0);
            heat = (heat + smoke * 4.2e-6 - 0.0035 * heat).max(0.0);
            // ---- setting out, passing on, falling ill ----
            for i in 0..n {
                let q = old[i];
                if q.folk <= 0.0 { continue }
                for w in &h.places[i].ways {
                    let j = w.to as usize;
                    let o = old[j];
                    if !way(q.know, o.know, w) { continue }
                    if q.folk > 0.35 * q.cap && o.folk < 0.25 * h.places[j].fert * 7.0 && luck(t, i, j, 9) < 0.16 { let v = (0.10 * q.folk).clamp(0.3, 3.0); now[i].folk = (now[i].folk - v).max(0.0); now[j].folk += v; now[j].know |= q.know & 0b111; if o.folk == 0.0 { now[j].awe = now[j].awe.max(0.6 * q.awe) } }
                    if o.folk <= 0.0 { continue }
                    let near = m::exp(-w.far / 1500.0) * if q.rule == o.rule && q.rule != 0 { 1.8 } else { 1.0 };
                    let pass = q.know & !o.know;
                    if pass != 0 && luck(t, i, j, 10) < 0.30 * near { let from = (luck(t, i, j, 11) * CRAFTS as f64) as u8; if let Some(c) = (0..CRAFTS as u8).map(|c| (c + from) % CRAFTS as u8).find(|c| has(pass, *c) && KNOWN[*c as usize].needs & !now[j].know == 0 && (can(*c, &h.places[j]) || matches!(*c, BRONZE | IRON) && q.folk > 100.0) && *c < SPACE && (*c != STEAM || coal > 0.12 || total > 9000.0)) { now[j].know |= 1 << c } }
                    if q.ill && !o.ill && o.immune < 0.5 && luck(t, i, j, 12) < 0.75 * near { now[j].ill = true }
                    if q.awe > o.awe + 0.05 { now[j].awe += (0.05 * near * (q.awe - o.awe)).min(0.05) }
                }
            }
            for i in 0..n {
                let q = &mut now[i];
                let begins = has(q.know, HERDS) as u8 as f64 * smoothstep(250.0, 900.0, q.folk) * 0.0016 * (1.0 - 0.8 * has(q.know, VACCINE) as u8 as f64);
                if q.ill && old[i].ill { q.folk *= 1.0 - 0.42 * (1.0 - q.immune) * if has(q.know, VACCINE) { 0.12 } else if has(q.know, PHYSIC) { 0.55 } else { 1.0 }; q.bond *= 0.85; q.ill = false; q.immune = 0.95 }
                else if !q.ill && q.immune < 0.3 && luck(t, i, 0, 13) < begins { q.ill = true; if sick.is_none() { sick = Some((t, i, total)) } }
            }
            if let Some((s, i, was)) = sick && now.iter().all(|q| !q.ill) { sick = None; let left = now.iter().map(|q| q.folk).sum::<f64>() / was.max(1.0); if left < 0.93 { h.events.push(Event { step: s as u16, place: i as u16, kind: Kind::Plague, a: ((1.0 - left) * 100.0) as u16, b: 0 }) } }
            // ---- finding out ----
            for i in 0..n {
                let q = now[i];
                if q.folk < 0.5 { continue }
                let mut mind = wit * m::pow(q.folk / 50.0, 0.55) * (1.0 + 0.25 * q.awe);
                for (c, f) in [(SCRIPT, 1.35), (THOUGHT, 1.25), (PAPER, 1.25), (PRINT, 1.8), (STEAM, 1.5), (SPARK, 1.5), (ENGINE, 2.2)] { if has(q.know, c) { mind *= f } }
                for c in 0..CRAFTS as u8 {
                    if has(q.know, c) || KNOWN[c as usize].needs & !q.know != 0 || !can(c, &h.places[i]) { continue }
                    if luck(t, i, c as usize, 14) < 0.00125 * mind / (hard(c) * if c == STEAM && h.first[STEAM as usize].is_some() { 1.0 + 40.0 * (1.0 - coal) } else { 1.0 }) { now[i].know |= 1 << c; h.invent(t, i, c) }
                }
            }
            // ---- nations ----
            for i in 0..n {
                let q = now[i];
                if q.rule == 0 && has(q.know, FARM) && q.folk > 30.0 && luck(t, i, 0, 15) < 0.03 { let r = h.found(t, i, None); now[i].rule = r; now[i].bond = 0.45 + 0.3 * luck(t, i, 0, 16); now[i].taken = t as u16 }
                if q.rule != 0 && q.folk < 3.0 { now[i].rule = 0 }
            }
            let m_ = h.nations.len();
            let (mut folk, mut bond, mut size, mut arms) = (vec![0.0; m_], vec![0.0; m_], vec![0u16; m_], vec![0.0; m_]);
            for q in &now { let r = q.rule as usize; if r != 0 { folk[r] += q.folk; bond[r] += q.folk * q.bond; size[r] += 1; arms[r] += q.folk * war(q.know) } }
            for r in 1..m_ { if size[r] > 0 { bond[r] /= folk[r].max(1e-9); let v = &mut h.nations[r]; if size[r] > v.most { (v.most, v.peak) = (size[r], t as u16) } } }
            // Whoever stands at a border holds together; whoever has forgotten borders falls apart.
            for i in 0..n {
                let q = now[i];
                if q.rule == 0 { now[i].bond += (0.4 - q.bond) * 0.02; continue }
                let edge = h.places[i].ways.iter().any(|w| { let o = &now[w.to as usize]; !w.sea && o.rule != q.rule && o.folk > 5.0 });
                let s = q.bond.max(0.02);
                now[i].bond = (s + if edge { 0.075 * s * (1.0 - s) } else { -0.026 * s * if has(q.know, LAW) { 0.62 } else { 1.0 } * if has(q.know, SPARK) { 0.6 } else { 1.0 } } + 0.02 * q.awe * (1.0 - s)).clamp(0.02, 1.0);
            }
            let reach = |k: u32| { let mut r = 700.0; for (c, f) in [(SCRIPT, 1.3), (WHEEL, 1.35), (LAW, 1.2), (COMPASS, 1.25), (PRINT, 1.1), (STEAM, 1.35), (SPARK, 1.3), (FLIGHT, 1.2)] { if has(k, c) { r *= f } } r };
            for i in 0..n {
                let q = now[i];
                let r = q.rule as usize;
                if r == 0 || size[r] == 0 || t < q.calm as usize { continue }
                let cap = h.nations[r].capital as usize;
                for w in &h.places[i].ways {
                    let j = w.to as usize;
                    let o = now[j];
                    if o.rule as usize == r || o.folk < 3.0 || !has(o.know, FARM) || !way(q.know, q.know, w) { continue }
                    // Reason holds some of them back, a common sky others.
                    if luck(t, i, j, 17) > 0.20 * rage * (1.0 - 0.45 * has(q.know, THOUGHT) as u8 as f64) * (1.0 - 0.5 * (q.awe * o.awe).sqrt()) { continue }
                    let far = |a: usize, b: usize| (h.places[a].dir - h.places[b].dir).len() * km;
                    let mine = arms[r] * bond[r] * m::exp(-far(cap, j) / reach(q.know));
                    let s = o.rule as usize;
                    let theirs = o.folk * war(o.know) * (1.2 + 0.9 * o.bond) * if has(o.know, PRINT) { 2.6 } else { 1.0 } + if s != 0 && s < m_ && size[s] > 0 { arms[s] * bond[s] * m::exp(-far(h.nations[s].capital as usize, j) / reach(o.know)) } else { 0.0 };
                    let cost = 0.02 + 0.05 * luck(t, i, j, 18);
                    now[i].folk *= 1.0 - cost;
                    now[j].folk *= 1.0 - 1.8 * cost;
                    if mine > theirs * (0.85 + 0.6 * luck(t, i, j, 19)) {
                        if s != 0 && h.nations[s].capital as usize == j && h.nations[s].most > 3 { h.events.push(Event { step: t as u16, place: j as u16, kind: Kind::Take, a: r as u16, b: s as u16 }) }
                        (now[j].rule, now[j].taken) = (r as u16, t as u16);
                        now[j].bond *= 0.6;
                        now[j].stone *= 0.8;
                        if s != 0 && s < m_ { size[s] = size[s].saturating_sub(1) }
                        size[r] += 1;
                    }
                    break;
                }
            }
            // ---- falling apart ----
            for r in 1..m_ {
                if size[r] == 0 { continue }
                let cap = h.nations[r].capital as usize;
                if now[cap].rule as usize != r {
                    // The capital is lost. Whoever is strongest goes on, if anybody still wants to.
                    let next = (0..n).filter(|i| now[*i].rule as usize == r).max_by(|a, b| now[*a].folk.total_cmp(&now[*b].folk));
                    match next { Some(i) if luck(t, r, 0, 20) < 0.25 + 0.6 * bond[r] => { h.nations[r].capital = i as u16; for q in now.iter_mut().filter(|q| q.rule as usize == r) { q.bond *= 0.7 } } _ => for q in now.iter_mut().filter(|q| q.rule as usize == r) { q.rule = 0 } }
                }
            }
            for i in 0..n {
                let q = now[i];
                let r = q.rule as usize;
                if r == 0 || r >= m_ || h.nations[r].capital as usize == i || size[r] < 2 { continue }
                let far = (h.places[i].dir - h.places[h.nations[r].capital as usize].dir).len() * km;
                let holds = bond[r] * m::exp(-far / (1.7 * reach(q.know))) + 0.12 * q.bond + 0.15 * smoothstep(20.0, 80.0, t as f64 - q.taken as f64) - 0.30 * smoothstep(1.05, 1.5, q.folk / q.cap.max(1e-3)) + 0.18 * q.awe - if has(q.know, PRINT) { 0.10 * (1.0 - smoothstep(60.0, 260.0, t as f64 - q.taken as f64)) + 0.07 * smoothstep(20.0, 70.0, size[r] as f64) } else { 0.0 };
                if holds < 0.20 && luck(t, i, r, 21) < 0.22 {
                    let new = h.found(t, i, Some(r));
                    (now[i].rule, now[i].taken, now[i].bond) = (new, t as u16, 0.62);
                    // Neighbours that are as far from the capital go along.
                    let near: Vec<u16> = h.places[i].ways.iter().filter(|w| !w.sea).map(|w| w.to).collect();
                    for j in near { let j = j as usize; if now[j].rule as usize == r && h.nations[r].capital as usize != j && luck(t, j, i, 22) < 0.55 { (now[j].rule, now[j].taken) = (new, t as u16); now[j].bond = now[j].bond.max(0.45); size[r] = size[r].saturating_sub(1) } }
                    size[r] = size[r].saturating_sub(1);
                    if h.nations[r].most >= 14 && size[r] > 9 && t > split + 12 { split = t; h.events.push(Event { step: t as u16, place: i as u16, kind: Kind::Split, a: new, b: r as u16 }) }
                }
            }
            let mut left = vec![false; h.nations.len()];
            for q in &now { left[q.rule as usize] = true }
            for (r, there) in left.iter().enumerate().skip(1) { let v = &mut h.nations[r]; if !there && v.to == u16::MAX { v.to = t as u16; if v.most >= 12 { let (place, most) = (v.capital, v.most); h.events.push(Event { step: t as u16, place, kind: Kind::Fall, a: r as u16, b: most }) } } }
            // ---- the last weapon ----
            let atom: Vec<usize> = (1..m_).filter(|r| size[*r] > 0 && has(now[h.nations[*r].capital as usize].know, ATOM) && folk[*r] > 0.04 * total).collect();
            if atom.len() > 1 {
                let (a, b) = (atom[(luck(t, 0, 0, 23) * atom.len() as f64) as usize], atom[(luck(t, 0, 0, 24) * atom.len() as f64) as usize]);
                let ca = now[h.nations[a].capital as usize];
                let calm = 1.0 - 0.5 * has(ca.know, THOUGHT) as u8 as f64 - 0.35 * ca.awe - if t < ca.calm as usize { 1.0 } else { 0.0 };
                if a != b && folk[a].min(folk[b]) > 1500.0 && luck(t, 0, 0, 25) < 0.017 * rage * calm * (1.0 + 1.6 * (1.0 - easy)) * if fires > 0 { 0.10 } else { 1.0 } {
                    // Those who have seen it once do it again only when nobody is left who remembers.
                    fires += 1;
                    // Friends keep their promises.
                    let all: Vec<usize> = atom.iter().copied().filter(|r| *r == a || *r == b || luck(t, *r, 0, 29) < 0.82).collect();
                    let wide = all.iter().map(|r| folk[*r]).sum::<f64>() / total;
                    h.events.push(Event { step: t as u16, place: h.nations[a].capital, kind: Kind::Fire, a: a as u16, b: b as u16 });
                    for (i, q) in now.iter_mut().enumerate() { if all.contains(&(q.rule as usize)) && luck(t, i, 0, 26) < 0.92 {
                        q.folk *= 0.02 + 0.08 * luck(t, i, 0, 27);
                        (q.soil, q.bond, q.stone) = (q.soil * 0.35, q.bond * 0.2, q.stone * 0.3);
                        // With the cities go those who knew how they worked.
                        for c in (STEAM..=WORLD).rev() { if has(q.know, c) && !(STEAM..=WORLD).any(|d| has(q.know, d) && KNOWN[d as usize].needs >> c & 1 == 1) && luck(t, i, c as usize, 30) < 0.25 + 0.65 * wide { q.know &= !(1 << c) } }
                    } else { q.folk *= 1.0 - 0.7 * wide; q.soil *= 1.0 - 0.6 * wide } }
                    winter = t + 2 + (16.0 * wide * wide) as usize;
                }
            }
            // ---- monuments, belief, and what lies above ----
            for i in 0..n {
                let q = &mut now[i];
                if q.stone > 900.0 && q.rule != 0 && t > built + 20 && has(q.know, SCRIPT) && luck(t, i, 0, 28) < 0.012 { q.stone -= 700.0; built = t; h.events.push(Event { step: t as u16, place: i as u16, kind: Kind::Wonder, a: q.rule, b: (q.awe > 0.3) as u16 }) }
            }
            if !cult { let v = now.iter().filter(|q| q.awe > 0.3 && q.folk > 5.0).count(); if v > 6 { cult = true; let i = (0..n).max_by(|a, b| (now[*a].awe * now[*a].folk).total_cmp(&(now[*b].awe * now[*b].folk))).unwrap(); h.events.push(Event { step: t as u16, place: i as u16, kind: Kind::Cult, a: now[i].rule, b: v as u16 }) } }
            if !seen && let Some((s, i)) = h.first[LENS as usize] && t > s as usize + 9 { seen = true; h.events.push(Event { step: t as u16, place: i, kind: Kind::Seen, a: 0, b: 0 }) }
            if !voice && let Some((s, i)) = h.first[RADIO as usize] && t > s as usize + 5 { voice = true; h.events.push(Event { step: t as u16, place: i, kind: Kind::Voice, a: 0, b: 0 }) }
            // Whoever can leave, leaves: slowly at first.
            let made = h.first[WORLD as usize].is_some();
            let port = (0..n).filter(|i| has(now[*i].know, if made { WORLD } else { SPACE }) && now[*i].folk > 60.0).max_by(|a, b| now[*a].folk.total_cmp(&now[*b].folk));
            if total > 9000.0 && port.is_some() { ready += 1 } else if h.fate == Fate::Open { ready = 0 }
            if (h.fate != Fate::Open || ready > if made { 8 } else { 40 }) && total > 1.0 {
                let (s, i) = (t as u16, port.unwrap_or(0) as u16);
                if h.fate == Fate::Open { h.fate = if made { Fate::Machine } else { Fate::Stars }; h.events.push(Event { step: t as u16, place: i, kind: Kind::Leave, a: (h.fate == Fate::Machine) as u16, b: s }) }
                away = (away + 0.0022).min(0.16);
                for q in &mut now { q.folk *= 1.0 - away * 0.6; q.soil = (q.soil + 0.03).min(1.0) }
                heat *= 0.98;
            }
            // What nobody anywhere remembers any more.
            let all = now.iter().filter(|q| q.folk > 0.0).fold(0, |a, q| a | q.know);
            for c in 0..CRAFTS as u8 { if has(wise & !all, c) && KNOWN[c as usize].hard > 5.0 { let i = h.know.iter().enumerate().filter(|(_, k)| k.iter().any(|k| has(k.1, c))).map(|(i, _)| i).max_by(|a, b| now[*a].top.total_cmp(&now[*b].top)).unwrap_or(0); h.events.push(Event { step: t as u16, place: i as u16, kind: Kind::Lost, a: c as u16, b: 0 }) } }
            wise = all;
            // ---- kept ----
            for (i, q) in now.iter().enumerate() {
                let a = t * n + i;
                (h.folk[a], h.rule[a], h.awe[a], h.worn[a]) = (pack(q.folk), q.rule, (q.awe * 255.0) as u8, ((1.0 - q.soil) * 255.0) as u8);
                if h.know[i].last().map_or(0, |k| k.1) != q.know { h.know[i].push((t as u16, q.know)) }
            }
            h.all.push(now.iter().map(|q| q.folk).sum::<f64>() as f32);
            if total < 0.5 && t > 5 && h.events.last().is_none_or(|e| e.kind != Kind::End) { h.events.push(Event { step: t as u16, place: h.cradle, kind: Kind::End, a: 0, b: 0 }); if h.fate == Fate::Open { h.fate = if h.events.iter().any(|e| e.kind == Kind::Fire) { Fate::Ash } else { Fate::Dust } } h.all.resize(STEPS, 0.0); break }
        }
        for v in &mut h.nations { if v.to == u16::MAX { v.to = STEPS as u16 } }
        h.events.sort_by_key(|e| e.step);
        // A chronicle that tells everything tells nothing.
        const LINES: usize = 600;
        if h.events.len() > LINES {
            let mut v: Vec<f64> = h.events.iter().map(|e| h.weight(e)).collect();
            v.sort_by(|a, b| b.total_cmp(a));
            let (least, mut room) = (v[LINES], LINES - v.iter().filter(|w| **w > v[LINES]).count());
            let keep: Vec<bool> = h.events.iter().map(|e| { let w = h.weight(e); w > least || w == least && room > 0 && { room -= 1; true } }).collect();
            let mut k = keep.iter();
            h.events.retain(|_| *k.next().unwrap());
        }
        // Whoever is left sits round a fire again.
        let (last, peak) = (h.all[STEPS - 1], h.all.iter().cloned().fold(0.0f32, f32::max));
        if h.fate == Fate::Open && last < 0.20 * peak && peak > 9000.0 { h.fate = if h.events.iter().any(|e| e.kind == Kind::Fire) { Fate::Ash } else { Fate::Dust } }
        h
    }
    fn found(&mut self, t: usize, i: usize, from: Option<usize>) -> u16 {
        let k = self.nations.len();
        self.nations.push(Nation { seed: hash::seed(self.places[i].seed, (t as u64) << 20 | k as u64), capital: i as u16, from: t as u16, to: u16::MAX, most: 1, peak: t as u16 });
        // Only the first of all cities is news.
        if k == 1 && from.is_none() { self.events.push(Event { step: t as u16, place: i as u16, kind: Kind::Found, a: 1, b: 0 }) }
        k as u16
    }
    fn invent(&mut self, t: usize, i: usize, c: u8) {
        let f = &mut self.first[c as usize];
        if f.is_none() { *f = Some((t as u16, i as u16)); self.events.push(Event { step: t as u16, place: i as u16, kind: Kind::Invent, a: c as u16, b: 0 }) }
    }

    // ---- looking things up ---------------------------------------------------------------------------
    /// How much an event matters to somebody who reads the whole of it, 0 to 100.
    pub fn weight(&self, e: &Event) -> f64 {
        let size = |r: u16| self.nations.get(r as usize).map_or(0.0, |n| n.most as f64);
        match e.kind {
            Kind::Dawn | Kind::Sign | Kind::Fire | Kind::Leave | Kind::End => 100.0,
            Kind::Found => 70.0, Kind::Cult | Kind::Seen | Kind::Voice => 62.0,
            Kind::Invent => if [FARM, BRONZE, SCRIPT, IRON, PRINT, STEAM, SPARK, ENGINE, SPACE, WORLD].contains(&(e.a as u8)) { 90.0 } else { 48.0 },
            Kind::Take => (18.0 + 1.6 * size(e.b)).min(95.0), Kind::Split => (12.0 + 1.3 * size(e.b)).min(80.0), Kind::Fall => (16.0 + 1.7 * e.b as f64).min(95.0),
            Kind::Plague => (10.0 + 1.4 * e.a as f64).min(90.0), Kind::Winter => 34.0, Kind::Hunger => 14.0, Kind::Lost => 36.0, Kind::Wonder => 20.0,
        }
    }
    pub fn step(year: f64) -> usize { ((year / STEP).max(0.0) as usize).min(STEPS - 1) }
    /// People of a region in thousands, between two steps as well.
    pub fn folk(&self, i: usize, year: f64) -> f64 {
        let n = self.places.len();
        let x = (year / STEP).clamp(0.0, (STEPS - 1) as f64);
        let (a, k) = (x as usize, x.fract());
        let b = (a + 1).min(STEPS - 1);
        lerp(open(self.folk[a * n + i]), open(self.folk[b * n + i]), k)
    }
    pub fn ruler(&self, i: usize, year: f64) -> u16 { self.rule[Self::step(year) * self.places.len() + i] }
    pub fn awe(&self, i: usize, year: f64) -> f64 { self.awe[Self::step(year) * self.places.len() + i] as f64 / 255.0 }
    pub fn worn(&self, i: usize, year: f64) -> f64 { self.worn[Self::step(year) * self.places.len() + i] as f64 / 255.0 }
    pub fn know(&self, i: usize, year: f64) -> u32 { let t = Self::step(year) as u16; self.know[i].iter().take_while(|k| k.0 <= t).last().map_or(0, |k| k.1) }
    /// How far a region has come, as an index into [`AGES`].
    pub fn age(&self, i: usize, year: f64) -> usize { if self.folk(i, year) <= 0.0 { 0 } else { stage(self.know(i, year)) } }
    /// The age of those who have come farthest.
    pub fn era(&self, year: f64) -> usize { let t = Self::step(year) as u16; let mut k = 0; for (c, f) in self.first.iter().enumerate() { if f.is_some_and(|f| f.0 <= t) { k |= 1 << c } } if self.all[t as usize] <= 0.05 { 0 } else { stage(k) } }
    pub fn city(&self, i: usize) -> String { let p = &self.places[i]; let n = names::word(self.seed, p.seed); if p.coast && n.chars().count() < 3 && p.seed % 3 > 0 { format!("{n}港") } else { n } }
    /// What a nation calls itself; it depends on how large it is, and on what it knows.
    pub fn nation(&self, r: u16, year: f64) -> String {
        let Some(v) = self.nations.get(r as usize).filter(|_| r != 0) else { return "无主之地".into() };
        let n = self.places.len();
        let t = Self::step(year) * n;
        let size = self.rule[t..t + n].iter().filter(|x| **x == r).count();
        let k = self.know(v.capital as usize, year);
        let free = has(k, PRINT) && has(k, THOUGHT) && v.seed % 5 < 3;
        format!("{}{}", names::word(self.seed, v.seed), if has(k, ENGINE) && size > 3 { "联合体" } else if free { if size > 4 { "联邦" } else { "共和国" } } else if size > 7 { "帝国" } else if size > 1 { "王国" } else { "城邦" })
    }
    /// A hue of its own for every nation, 0 to 1.
    pub fn hue(&self, r: u16) -> f64 { (r as f64 * 0.618_034 + 0.11).fract() }
    /// Name of somebody who lived then.
    fn someone(&self, e: &Event) -> String { let s = hash::seed(self.places[e.place as usize].seed, e.step as u64 * 31 + e.a as u64); names::word(self.seed, s) + "·" + &names::word(self.seed, s ^ 0x5eed) }
    pub fn tell(&self, e: &Event) -> String {
        let year = e.step as f64 * STEP;
        let at = self.city(e.place as usize);
        match e.kind {
            Kind::Dawn => format!("在{at}，有人第一次留住了火。"),
            Kind::Found => format!("{at}有了城墙。这是第一座城。"),
            Kind::Invent => format!("{at}的{}{}。{}从此开始。", self.someone(e), KNOWN[e.a as usize].tell, KNOWN[e.a as usize].name),
            Kind::Lost => format!("{at}最后一个懂得{}的人死了。它失传了。", KNOWN[e.a as usize].name),
            Kind::Take => format!("{}攻下了{at}，{}没有了都城。", self.nation(e.a, year), self.nation(e.b, year - STEP)),
            Kind::Split => format!("{at}不再听从{}，自立为{}。", self.nation(e.b, year), self.nation(e.a, year)),
            Kind::Fall => format!("{}消失了。它最大的时候，有 {} 个地方听它的话。", self.nation(e.a, self.nations[e.a as usize].peak as f64 * STEP), e.b),
            Kind::Plague => format!("{at}有人病倒了。这场病带走了世上每一百人中的 {} 个。", e.a),
            Kind::Hunger => format!("{at}的田地养不活这么多人了。"),
            Kind::Winter => format!("{at}附近的火山醒了，天暗了二十年。"),
            Kind::Wonder => if e.b == 1 { format!("{at}的人为天上的你，造了一座塔。") } else { format!("{}在{at}立起一座石碑。", self.nation(e.a, year)) },
            Kind::Sign => format!("{}：{}。", at, SIGNS[(e.a as usize).min(SIGNS.len() - 1)].1),
            Kind::Cult => format!("已有 {} 个地方的人相信：有谁在天外看着。", e.b),
            Kind::Fire => format!("{}与{}同时按下了按钮。", self.nation(e.a, year), self.nation(e.b, year)),
            Kind::Seen => format!("{at}的观星人写道：天空里有一处，像是一只眼睛。"),
            Kind::Voice => format!("{at}向天空发出一句话：「如果你在看，请回答。」"),
            Kind::Leave => if e.a == 1 { "他们一个接一个，走进了自己造的宇宙。".into() } else { "船队离开了。留下的灯，一盏一盏熄灭。".into() },
            Kind::End => "最后一堆火，熄灭了。".into(),
        }
    }
}
/// Whether two who know this can go this way.
fn way(a: u32, b: u32, w: &Way) -> bool { !w.sea || (has(a, SAIL) || has(b, SAIL)) && w.far < 1500.0 || has(a, COMPASS) || has(b, COMPASS) }
fn war(k: u32) -> f64 { let mut v = 1.0; for (c, f) in [(HERDS, 1.2), (BRONZE, 1.4), (WHEEL, 1.15), (IRON, 1.5), (POWDER, 2.0), (STEAM, 1.8), (SPARK, 1.5), (FLIGHT, 2.0), (ATOM, 3.0)] { if has(k, c) { v *= f } } v }
fn stage(k: u32) -> usize { if has(k, SPACE) { 9 } else if has(k, ENGINE) { 8 } else if has(k, SPARK) { 7 } else if has(k, STEAM) { 6 } else if has(k, PAPER) { 5 } else if has(k, IRON) { 4 } else if has(k, BRONZE) { 3 } else if has(k, FARM) { 2 } else { 1 } }

impl History {
    /// The year in which somebody comes upon this world. Where one lives next to it, that is a time
    /// of fields and roofs; the others may be at any point of their way.
    pub fn present(&self, neighbour: bool) -> f64 {
        if neighbour && !self.places.is_empty() { for t in 60..STEPS { let y = t as f64 * STEP; if (9.0..90.0).contains(&self.folk(0, y)) && self.age(0, y) >= 3 { return y + 5.0 } } }
        (STEPS as f64 * STEP) * (0.30 + 0.62 * ((self.seed >> 7) % 1000) as f64 / 1000.0)
    }
}
codec_struct!(Way { to, far, sea });
codec_struct!(Place { dir, fert, wet, coast, ore, ways, seed });
codec_struct!(Nation { seed, capital, from, to, most, peak });
impl Kind { const ALL: &[Kind] = &[Kind::Dawn, Kind::Found, Kind::Invent, Kind::Lost, Kind::Take, Kind::Split, Kind::Fall, Kind::Plague, Kind::Hunger, Kind::Winter, Kind::Wonder, Kind::Sign, Kind::Cult, Kind::Fire, Kind::Leave, Kind::Seen, Kind::Voice, Kind::End]; }
impl Fate { const ALL: &[Fate] = &[Fate::Open, Fate::Stars, Fate::Machine, Fate::Ash, Fate::Dust]; }
inf_core::codec_enum!(Kind);
inf_core::codec_enum!(Fate);
codec_struct!(Event { step, place, kind, a, b });
impl Codec for History {
    fn enc(&self, w: &mut Writer) {
        self.seed.enc(w); self.places.enc(w); self.nations.enc(w); self.events.enc(w); self.signs.enc(w); self.fate.enc(w); self.cradle.enc(w);
        for v in [&self.folk, &self.awe, &self.worn] { w.bytes(v) }
        w.bytes(&self.rule.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
        self.know.enc(w); self.all.enc(w); self.first.to_vec().enc(w);
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        let (seed, places, nations, events, signs, fate, cradle) = (Codec::dec(r)?, Vec::<Place>::dec(r)?, Vec::<Nation>::dec(r)?, Vec::<Event>::dec(r)?, Codec::dec(r)?, Codec::dec(r)?, Codec::dec(r)?);
        let n = places.len();
        let mut b = || r.bytes().map(<[u8]>::to_vec);
        let (folk, awe, worn, rule) = (b()?, b()?, b()?, b()?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<u16>>());
        let (know, all, first) = (Vec::<Vec<(u16, u32)>>::dec(r)?, Vec::<f32>::dec(r)?, Vec::<Option<(u16, u16)>>::dec(r)?);
        // Whoever looks things up relies on these.
        let whole = [folk.len(), awe.len(), worn.len(), rule.len()].iter().all(|l| *l == n * STEPS) && know.len() == n && all.len() == STEPS && first.len() == CRAFTS && !nations.is_empty()
            && rule.iter().all(|r| (*r as usize) < nations.len()) && events.iter().all(|e| (e.place as usize) < n && (e.step as usize) < STEPS) && nations.iter().all(|v| (v.capital as usize) < n.max(1)) && places.iter().all(|p| p.ways.iter().all(|w| (w.to as usize) < n));
        if !whole { return Err(DecodeError::BadValue("编年")) }
        Ok(History { seed, places, nations, events, signs, fate, cradle, folk, rule, awe, worn, know, all, first: core::array::from_fn(|i| first[i]) })
    }
}

/// Whose land is whose, and where on it towns, roads and fields lie: for every texel of a map of
/// the world, twice as wide as high.
#[derive(Clone, Debug, PartialEq)]
pub struct Atlas { pub wide: u32, /** Region, 255 for nobody's. */ pub who: Vec<u8>, /** Closeness to a town or a road. */ pub town: Vec<u8>, /** How early a field is laid out here. */ pub field: Vec<u8> }
impl Codec for Atlas {
    fn enc(&self, w: &mut Writer) { self.wide.enc(w); for v in [&self.who, &self.town, &self.field] { w.bytes(v) } }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> { let wide = u32::dec(r)?; let mut b = || r.bytes().map(<[u8]>::to_vec); let a = Atlas { wide, who: b()?, town: b()?, field: b()? }; let n = wide as usize * (wide as usize / 2); if [&a.who, &a.town, &a.field].iter().all(|v| v.len() == n) { Ok(a) } else { Err(DecodeError::BadValue("地图")) } }
}
/// Direction of a texel.
fn texel(x: f64, y: f64, w: f64) -> V3 { let (s, c) = m::sincos((x / w - 0.5) * m::TAU); let (sl, cl) = m::sincos((0.5 - y / (0.5 * w)) * m::PI); v3(cl * c, sl, cl * s) }
impl Atlas {
    pub fn of(l: &Land, p: &[Place], wide: usize) -> Atlas {
        let (w, h) = (wide, wide / 2);
        let mut a = Atlas { wide: w as u32, who: vec![255; w * h], town: vec![0; w * h], field: vec![0; w * h] };
        if p.is_empty() { return a }
        let sd = l.seed ^ 0xa71a5;
        // Borders follow no ruler: the ground is bent a little before it is measured.
        let bend = |d: V3| { let q = d * 5.0; let r = d * 17.0; (d + v3(noise::noise3(sd, q), noise::noise3(sd ^ 1, q), noise::noise3(sd ^ 2, q)) * 0.040 + v3(noise::noise3(sd ^ 3, r), noise::noise3(sd ^ 4, r), noise::noise3(sd ^ 5, r)) * 0.014).norm() };
        const B: usize = 8;
        let far = 0.155f64;
        for by in 0..h.div_ceil(B) { for bx in 0..w.div_ceil(B) {
            // Corners are bent, everything between them is interpolated.
            let at = |i: usize, j: usize| bend(texel(((bx + i) * B) as f64, ((by + j) * B) as f64, w as f64));
            let q = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
            let mid = (q[0] + q[1] + q[2] + q[3]).norm();
            let r = q.iter().map(|v| (*v - mid).len()).fold(0.0, f64::max);
            let near = p.iter().map(|p| (p.dir - mid).len()).fold(9.0, f64::min);
            if near - r > far { continue }
            let some: Vec<(usize, V3)> = p.iter().enumerate().filter(|(_, p)| (p.dir - mid).len() < near + 2.0 * r + 1e-6).map(|(i, p)| (i, p.dir)).collect();
            for y in by * B..((by + 1) * B).min(h) { for x in bx * B..((bx + 1) * B).min(w) {
                let (fx, fy) = ((x - bx * B) as f64 / B as f64, (y - by * B) as f64 / B as f64);
                let d = q[0].lerp(q[1], fx).lerp(q[2].lerp(q[3], fx), fy).norm();
                let (i, e) = some.iter().map(|(i, v)| (*i, (*v - d).len2())).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                if e < far * far {
                    a.who[y * w + x] = i as u8;
                    let k = clamp01(1.0 - m::sqrt(e) / 0.085 + 0.9 * noise::noise3(sd ^ 6, d * 42.0));
                    a.field[y * w + x] = (255.0 * k * clamp01(0.35 + p[i].fert)) as u8;
                }
            } }
        } }
        // ---- towns and what connects them ----
        let one = m::TAU / w as f64;
        let mut dot = |d: V3, v: f64, r: f64| {
            let lat = m::asin(d.y.clamp(-1.0, 1.0));
            let (cx, cy) = ((m::atan2(d.z, d.x) / m::TAU + 0.5) * w as f64, (0.5 - lat / m::PI) * h as f64);
            let (ry, rx) = ((2.4 * r).ceil() as i64, (2.4 * r / m::cos(lat).max(0.05)).ceil() as i64);
            for y in (cy as i64 - ry).max(0)..=(cy as i64 + ry).min(h as i64 - 1) { for x in cx as i64 - rx..=cx as i64 + rx {
                let x = x.rem_euclid(w as i64) as usize;
                let e = (texel(x as f64 + 0.5, y as f64 + 0.5, w as f64) - d).len() / (one * r);
                let k = (255.0 * v * m::exp(-e * e)) as u8;
                let t = &mut a.town[y as usize * w + x];
                *t = (*t).max(k);
            } }
        };
        for (i, q) in p.iter().enumerate() {
            for way in q.ways.iter().filter(|w| !w.sea && w.to as usize > i) {
                let to = p[way.to as usize].dir;
                let n = ((to - q.dir).len() / (one * 0.45)).ceil().max(1.0) as usize;
                for k in 0..=n { let f = k as f64 / n as f64; let d = q.dir.lerp(to, f).norm(); let s = m::sin(f * m::PI); dot((d + (bend(d) - d) * (0.5 * s)).norm(), 0.20, 0.42) }
            }
            dot(q.dir, 1.0, 0.95);
            let mut r = inf_core::Rng::new(q.seed ^ 0x70e4);
            let (e, n) = (q.dir.any_perp(), q.dir.any_perp().cross(q.dir));
            for k in 1..11 {
                let (s, c) = m::sincos(r.range(0.0, m::TAU));
                let d = (q.dir + (e * c + n * s) * (0.055 * m::sqrt(r.f64()))).norm();
                let (g, sea) = l.shape(d, 3000.0);
                if g > sea { dot(d, m::pow(1.0 / (k as f64 + 1.0), 0.75), 0.62) }
            }
        }
        a
    }
    /// Fields, lamps, who rules, and what is happening, for a year: the four channels of the life map.
    pub fn paint(&self, h: &History, year: f64, out: &mut Vec<[u8; 4]>) {
        let t = History::step(year);
        let n = h.places.len();
        let mut tone = vec![[0.0f32; 4]; 256];
        for (i, v) in tone.iter_mut().enumerate().take(n) {
            let folk = h.folk(i, year);
            if folk <= 0.0 { continue }
            let (age, r) = (h.age(i, year), h.ruler(i, year));
            let bright = match age { 0..=1 => 0.0, 2 => 0.05, 3 => 0.08, 4 => 0.12, 5 => 0.17, 6 => 0.34, 7 => 0.72, _ => 1.0 } * smoothstep(0.0, 1.0, m::log10(folk.max(0.05) / 0.05) / 4.3);
            // How much of the good ground is under the plough.
            let farm = if age >= 2 { clamp01(m::pow(folk / (260.0 * h.places[i].fert), 0.45)) * 0.85 } else { 0.0 };
            let fresh = (0..4).map(|k| if t > k && h.rule[(t - k) * n + i] != h.rule[(t - k - 1) * n + i] && h.rule[(t - k) * n + i] != 0 { 1.0 - 0.25 * k as f64 } else { 0.0 }).fold(0.0, f64::max);
            let burnt = t > 0 && open(h.folk[t * n + i]) < 0.35 * open(h.folk[(t - 1) * n + i]) && folk > 0.5;
            *v = [farm as f32, if burnt { 2.5 } else { bright as f32 }, if r == 0 { 0.0 } else { 1.0 + (h.hue(r) * 253.0) as f32 }, if burnt { 1.0 } else { 0.6 * fresh as f32 }];
        }
        out.clear();
        out.extend(self.who.iter().zip(&self.town).zip(&self.field).map(|((who, town), field)| {
            let v = &tone[*who as usize];
            if v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0 { return [0; 4] }
            let lamp = *town as f32 / 255.0 * v[1] * 1.15;
            let farm = ((*field as f32 / 255.0 - 1.0 + v[0]) * 3.0).clamp(0.0, 1.0);
            [(farm * 255.0) as u8, (lamp.min(1.0) * 255.0) as u8, v[2] as u8, (v[3] * 255.0) as u8]
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::{Rng, hash::StateHasher};
    use inf_universe::planet::Air;
    fn world(s: u64) -> (Land, Gifts) {
        let mut r = Rng::new(s);
        let l = Land::new(s * 7919, format!("世界{s}"), Climate::Garden, r.range(4.6e6, 7.6e6), r.range(284.0, 294.0), r.range(0.45, 0.72), Air::new(Climate::Garden, 1.0, 288.0, &mut r));
        (l, Gifts { herds: r.range(0.3, 1.0), danger: r.range(0.0, 1.0), moons: r.below(3) as u8, escape: r.range(8.0, 13.0), air: r.range(0.7, 1.4) })
    }
    fn print(h: &History) -> u64 { let mut k = StateHasher::new(); k.bytes(&h.folk); for v in &h.rule { k.u64(*v as u64); } k.u64(h.events.len() as u64); k.finish() }
    #[test] fn a_history_repeats_itself_from_the_same_beginning_only() {
        let (l, g) = world(7);
        let p = places(&l, None);
        assert!((100..=200).contains(&p.len()));
        // Every way leads there and back.
        for (i, q) in p.iter().enumerate() { for w in &q.ways { assert!(p[w.to as usize].ways.iter().any(|v| v.to as usize == i && v.sea == w.sea)) } }
        let a = History::of(&l, p.clone(), &g, &[]);
        assert_eq!(print(&a), print(&History::of(&l, places(&l, None), &g, &[])));
        // A sign leaves everything before it as it was, and hardly anything after it.
        let year = 3000.0;
        let b = History::of(&l, p, &g, &[Sign { year, place: a.cradle, kind: 4 }]);
        let n = a.places.len();
        let s = History::step(year);
        assert_eq!(a.folk[..s * n], b.folk[..s * n]);
        assert_eq!(a.rule[..s * n], b.rule[..s * n]);
        assert_ne!(a.folk[s * n..], b.folk[s * n..]);
        let end = STEPS - 1;
        assert_ne!(a.rule[end * n..], b.rule[end * n..]);
    }
    #[test] fn nobody_knows_the_second_thing_before_the_first() {
        for s in [3, 7, 8] {
            let (l, g) = world(s);
            let h = History::of(&l, places(&l, None), &g, &[]);
            for k in &h.know { for (_, k) in k { for c in 0..CRAFTS as u8 { if has(*k, c) { assert_eq!(KNOWN[c as usize].needs & !k, 0, "{} without what it needs", KNOWN[c as usize].name) } } } }
            for (c, f) in h.first.iter().enumerate() { if let Some(f) = f { for d in 0..CRAFTS { if KNOWN[c].needs >> d & 1 == 1 { assert!(h.first[d].unwrap().0 <= f.0) } } } }
            // Years go forward, and every line can be told.
            assert!(h.events.windows(2).all(|e| e[0].step <= e[1].step));
            for e in &h.events { let s = h.tell(e); assert!((s.ends_with('。') || s.ends_with('」')) && !s.contains("{}"), "{s}") }
            assert!((40..=600).contains(&h.events.len()), "{} events", h.events.len());
            for k in [Kind::Dawn, Kind::Found] { assert!(h.events.iter().any(|e| e.kind == k)) }
        }
    }
    #[test] fn worlds_fare_differently_and_empires_rise_and_fall() {
        let mut far = std::collections::HashSet::new();
        let (mut rise, mut fall) = (0, 0);
        for s in 1..=10 {
            let (l, g) = world(s);
            let h = History::of(&l, places(&l, None), &g, &[]);
            far.insert(h.era((STEPS - 1) as f64 * STEP));
            assert!(h.all[0] > 0.0 && h.all.iter().all(|v| v.is_finite() && *v < 5e6));
            for v in h.nations.iter().skip(1) { if v.most >= 12 { rise += 1; if (v.to as usize) < STEPS { fall += 1 } } }
            // No region feeds more people than its land and what they know allow.
            for t in (0..STEPS).step_by(97) { for i in 0..h.places.len() { let y = t as f64 * STEP; let f = h.folk(i, y); if !has(h.know(i, y), FARM) { assert!(f < 14.0, "{f} thousand who only gather") } } }
        }
        assert!(far.len() >= 3, "all worlds came equally far: {far:?}");
        assert!(rise > 20 && fall * 3 > rise, "{rise} empires, {fall} of them fell");
    }
    #[test] fn a_history_survives_the_wire_and_paints_its_world() {
        let (l, g) = world(7);
        let p = places(&l, None);
        let h = History::of(&l, p.clone(), &g, &[]);
        let b = h.to_bytes();
        let c = History::from_bytes(&b).unwrap();
        assert_eq!((print(&c), c.fate, c.events.len()), (print(&h), h.fate, h.events.len()));
        for cut in [b.len() / 2, b.len() - 1] { assert!(History::from_bytes(&b[..cut]).is_err()) }
        let a = Atlas::of(&l, &p, 256);
        assert_eq!(Atlas::from_bytes(&a.to_bytes()).as_ref(), Ok(&a));
        // Every region has land, and its town lies on it or close by.
        for (i, q) in p.iter().enumerate() { let n = a.who.iter().filter(|w| **w as usize == i).count(); assert!(n > 3, "region {i} has {n} texels at {:?}", q.dir) }
        let lamps = |year: f64| { let mut o = vec![]; a.paint(&h, year, &mut o); o.iter().map(|c| c[1] as u64).sum::<u64>() };
        let bright = h.first[SPARK as usize].unwrap().0 as f64 * STEP + 400.0;
        assert_eq!(lamps(0.0), 0);
        assert!(lamps(bright) > 20 * lamps(3000.0).max(1), "{} {}", lamps(bright), lamps(3000.0));
    }
    #[test] fn who_cannot_leave_stays() {
        let (l, g) = world(8);
        let p = places(&l, None);
        let a = History::of(&l, p.clone(), &Gifts { escape: 9.0, ..g }, &[]);
        let b = History::of(&l, p, &Gifts { escape: 34.0, ..g }, &[]);
        assert!(a.first[SPACE as usize].is_some());
        assert!(b.first[SPACE as usize].is_none_or(|s| s.0 > a.first[SPACE as usize].unwrap().0 + 100));
    }
}
