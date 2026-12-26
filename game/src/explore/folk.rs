//! The people of the world one looks at. A worker lets them live through their whole history; the
//! year one looks at, and what one has done to them, is kept here. Whenever the year changes, the
//! map of their fields, lamps and lands is painted anew.

use super::{Explorer, cradle};
use crate::app::work::{Ground, Task};
use inf_core::{V3, codec_struct, hash, m};
use inf_life::folk::{Atlas, CRAFTS, Event, Fate, History, KNOWN, Kind, SIGNS, STEP, STEPS, Sign};
use inf_renderer::Renderer;
use inf_universe::planet::Climate;

/// Years a history is long.
pub const YEARS: f64 = STEPS as f64 * STEP;
/// How often one may reach into one world.
pub const MOST: usize = 12;

/// The year in which a world is looked at, and what somebody from outside has done to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Era { pub world: u64, /** Below 0: nobody has chosen one. */ pub year: f64, pub signs: Vec<Sign> }
codec_struct!(Era { world, year, signs });
impl Era { pub fn sane(&self) -> bool { (-1.0..=YEARS).contains(&self.year) && self.signs.len() <= MOST && self.signs.iter().all(|s| (0.0..YEARS).contains(&s.year) && s.place < 200 && (s.kind as usize) < SIGNS.len()) } }

/// A name on the globe.
#[derive(Clone, Debug)]
pub struct Label { pub dir: V3, pub name: String, /** Thousands of people. */ pub folk: f64, /** Regions, 0 for a town. */ pub size: usize, pub hue: f64, pub place: usize }

#[derive(Default)]
pub struct Folk {
    world: u64, /** What a worker is computing just now. */ asked: Option<Vec<Sign>>, wide: u32, edition: u32,
    pub tale: Option<Box<History>>, /** The history as it was before the last sign. */ pub before: Option<Box<History>>, atlas: Option<Atlas>,
    /// What is known about the worlds one has been to, the last one at the end.
    pub eras: Vec<Era>, pub changed: bool,
    /// Only the signs of the other history have to be saved. Rebuild it in the
    /// background, after the active one. Swapping the two then needs no worker.
    pub others: Vec<Era>, asked_before: bool,
    now: f64, map: Vec<[u8; 4]>, painted: Option<(usize, u32)>, labels: Vec<Label>, named: Option<(usize, u32)>,
    /// How strongly the lands are coloured on the globe, 0 to 1.
    pub lands: f32,
}

impl Folk {
    pub fn world(&self) -> u64 { self.world }
    pub(super) fn edition(&self) -> u32 { self.edition }
    pub fn year(&self) -> f64 { self.now }
    /// The year in which nobody has moved the hand yet.
    pub fn go(&mut self, year: f64) { let y = year.clamp(0.0, YEARS - 0.01); if y != self.now { self.now = y; if let Some(e) = self.era() { e.year = y; self.changed = true } } }
    fn era(&mut self) -> Option<&mut Era> {
        if self.world == 0 { return None }
        if let Some(i) = self.eras.iter().position(|e| e.world == self.world) { let e = self.eras.remove(i); self.eras.push(e) } else { self.eras.push(Era { world: self.world, year: -1.0, signs: vec![] }); }
        while self.eras.len() > 60 { let old = self.eras.remove(0); self.others.retain(|e| e.world != old.world) }
        self.eras.last_mut()
    }
    pub fn signs(&self) -> &[Sign] { self.eras.iter().find(|e| e.world == self.world).map_or(&[], |e| &e.signs) }
    pub fn other(&self) -> Option<&Era> { self.others.iter().find(|e| e.world == self.world && e.signs != self.signs()) }
    fn remember(&mut self) {
        let Some(t) = &self.tale else { return };
        if t.signs == self.signs() { return }
        self.others.retain(|e| e.world != self.world);
        self.others.push(Era { world: self.world, year: self.now, signs: t.signs.clone() });
    }
    pub fn can_switch(&self) -> bool {
        !self.waits() && self.before.as_ref().is_some_and(|b| b.signs != self.signs())
    }
    /// Both histories are seen from exactly the same year and position. The
    /// history one stepped into is also the one in a saved or shared address.
    pub fn switch(&mut self) -> bool {
        if !self.can_switch() { return false }
        let signs = self.before.as_ref().unwrap().signs.clone();
        let year = self.now;
        let Some(e) = self.era() else { return false };
        (e.year, e.signs) = (year, signs);
        self.remember();
        std::mem::swap(&mut self.tale, &mut self.before);
        self.edition += 1;
        self.changed = true;
        true
    }
    /// Reaches into the world. Its history has to be lived again from there on.
    pub fn sign(&mut self, s: Sign) -> bool {
        if !(0.0..YEARS).contains(&s.year) || s.kind as usize >= SIGNS.len()
            || self.tale.as_ref().is_none_or(|t| s.place as usize >= t.places.len()) { return false }
        let year = self.now;
        let Some(e) = self.era() else { return false };
        if e.signs.len() >= MOST { return false }
        e.year = year;
        e.signs.push(s);
        Sign::order(&mut e.signs);
        self.remember();
        self.changed = true;
        true
    }
    /// Takes a sign back, as if it had never been given.
    pub fn recall(&mut self, i: usize) { if let Some(e) = self.era() && i < e.signs.len() { e.signs.remove(i); self.remember(); self.changed = true } }
    /// Whether a changed history is still being lived.
    pub fn waits(&self) -> bool { self.tale.as_ref().is_none_or(|t| t.signs != self.signs()) }
    /// The laws of the world have changed, or its map was used for something else.
    pub fn forget(&mut self) { *self = Folk { eras: std::mem::take(&mut self.eras), others: std::mem::take(&mut self.others), changed: self.changed, ..Folk::default() } }
    pub fn lent(&mut self) { self.painted = None }

    /// Asks for what is missing.
    pub fn tend(&mut self, x: &Explorer, tier: usize, at: impl FnOnce() -> Option<Ground>) -> Option<Task> {
        let l = x.here.land.as_ref().filter(|l| l.climate == Climate::Garden)?;
        if self.world != l.seed {
            self.forget();
            self.world = l.seed;
            // Old saves and links can list simultaneous signs in the order of the taps.
            for e in self.eras.iter_mut().chain(&mut self.others).filter(|e| e.world == l.seed) { Sign::order(&mut e.signs) }
        }
        if self.asked.is_some() || x.lg > m::log10(l.radius) + 1.5 || x.lg < -2.0 { return None }
        let wide = if tier == 0 { 512 } else { 1024 };
        let map = if self.wide == wide { 0 } else { wide };
        let other = map == 0 && !self.waits();
        let signs = if other {
            if self.before.is_some() { return None }
            self.other()?.signs.clone()
        } else { self.signs().to_vec() };
        let at = at()?;
        self.asked_before = other;
        self.asked = Some(signs.clone());
        Some(Task::Folk { at, signs, map })
    }
    pub fn came(&mut self, x: &Explorer, world: u64, h: Box<History>, a: Option<Atlas>) {
        if world != self.world || self.asked.as_ref() != Some(&h.signs) { return }
        self.asked = None;
        if self.asked_before {
            if !self.waits() && self.other().is_some_and(|e| e.signs == h.signs) {
                self.before = Some(h);
                self.edition += 1;
            }
            return
        }
        // A second touch may already have undone the first while its work was in flight.
        if h.signs != self.signs() { return }
        if let Some(a) = a { self.wide = a.wide; self.atlas = Some(a) }
        let new = self.tale.as_ref().is_none_or(|t| t.signs != h.signs);
        if new { self.before = self.tale.replace(h) }
        self.edition += 1;
        if self.before.is_none() && let Some(t) = &self.tale {
            let y = self.eras.iter().find(|e| e.world == world).map_or(-1.0, |e| e.year);
            // Where every journey starts, they have fields and roofs. The others may be anywhere on their way.
            let home = || { let c = cradle(x.here.seed, &x.here.rules); (c.knot, c.star, c.body) == (x.here.path.knot, x.here.path.star, x.here.path.body) };
            self.now = if y >= 0.0 { y.min(YEARS - 0.01) } else { t.present(hash::seed(world, 0x9ea4) % 5 < 2 || home()) };
        }
    }
    pub fn lost(&mut self) { self.asked = None }

    /// Paints the map if the year or the history has changed.
    pub fn paint(&mut self, r: &mut Renderer) {
        let (Some(t), Some(a)) = (&self.tale, &self.atlas) else { return };
        let k = (History::step(self.now), self.edition);
        if self.painted == Some(k) { return }
        a.paint(t, self.now, &mut self.map);
        r.land.set_life(&r.gpu, &mut r.shared, a.wide, a.wide / 2, &self.map);
        self.painted = Some(k);
    }
    /// Whether the life map shows the world with this seed.
    pub fn shows(&self, world: u64) -> bool { self.world == world && self.painted.is_some() }
    pub fn count(&self) -> f64 { self.tale.as_ref().map_or(0.0, |t| t.all[History::step(self.now)] as f64) }

    /// The names of this year: nations first, the largest at the top, then towns.
    pub fn labels(&mut self) -> &[Label] {
        let Some(t) = &self.tale else { return &[] };
        let k = (History::step(self.now), self.edition);
        if self.named != Some(k) {
            self.named = Some(k);
            self.labels.clear();
            let y = self.now;
            let mut lands: Vec<(u16, V3, f64, usize)> = vec![];
            for (i, p) in t.places.iter().enumerate() {
                let (r, f) = (t.ruler(i, y), t.folk(i, y));
                if r == 0 || f <= 0.0 { continue }
                match lands.iter_mut().find(|v| v.0 == r) { Some(v) => { v.1 += p.dir; v.2 += f; v.3 += 1 } None => lands.push((r, p.dir, f, 1)) }
            }
            lands.sort_by(|a, b| (b.3, b.2).partial_cmp(&(a.3, a.2)).unwrap());
            for (r, sum, folk, size) in lands.into_iter().filter(|l| l.3 > 1).take(26) {
                // The middle of a land may lie in a neighbour's. Then its name stands on its own nearest place.
                let mid = sum.norm();
                let place = (0..t.places.len()).filter(|i| t.ruler(*i, y) == r).min_by(|a, b| (t.places[*a].dir - mid).len2().total_cmp(&(t.places[*b].dir - mid).len2())).unwrap();
                let own = t.places[place].dir;
                self.labels.push(Label { dir: if (own - mid).len() < 0.075 { mid } else { own }, name: t.nation(r, y), folk, size, hue: t.hue(r), place });
            }
            let mut towns: Vec<(f64, usize)> = (0..t.places.len()).map(|i| (t.folk(i, y), i)).filter(|f| f.0 > 1.5).collect();
            towns.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (folk, i) in towns.into_iter().take(70) { self.labels.push(Label { dir: t.places[i].dir, name: t.city(i), folk, size: 0, hue: t.hue(t.ruler(i, y)), place: i }) }
        }
        &self.labels
    }
    /// The region one means when one touches the globe at `d`.
    pub fn near(&self, d: V3) -> Option<usize> { let t = self.tale.as_ref()?; let (i, e) = t.places.iter().enumerate().map(|(i, p)| (i, (p.dir - d).len())).min_by(|a, b| a.1.total_cmp(&b.1))?; (e < 0.16).then_some(i) }
    /// The last event that mattered, and those that passed between two moments.
    pub fn last(&self, year: f64) -> Option<usize> {
        let t = self.tale.as_ref()?;
        let s = History::step(year) as u16;
        let past = |least: f64, long: u16| t.events.iter().enumerate().filter(|(_, e)| e.step <= s && s - e.step < long && t.weight(e) >= least).max_by(|a, b| (a.1.step, t.weight(a.1)).partial_cmp(&(b.1.step, t.weight(b.1))).unwrap()).map(|v| v.0);
        past(80.0, 9).or_else(|| past(45.0, 16)).or_else(|| past(30.0, 40)).or_else(|| past(60.0, u16::MAX)).or_else(|| past(0.0, u16::MAX))
    }
}

/// What a sign has changed: said in one sentence, the greatest difference first.
pub fn differs(old: &History, new: &History, s: &Sign) -> String {
    let sign = SIGNS[(s.kind as usize).min(SIGNS.len() - 1)].0;
    let end = |f: Fate| match f { Fate::Stars => "去了星星", Fate::Machine => "走进了自己造的宇宙", Fate::Ash => "把自己烧成了灰", Fate::Dust => "一个也没有留下", Fate::Open => "还在大地上，没有走远" };
    let fire = |h: &History| h.events.iter().find(|e| e.kind == Kind::Fire).map(|e| e.step as f64 * STEP);
    let said = |c: usize| KNOWN[c].name;
    if old.fate != new.fate { return format!("没有这个「{sign}」，一万两千年之后，他们{}。\n有了它，他们{}。", end(old.fate), end(new.fate)) }
    match (fire(old), fire(new)) {
        (Some(a), None) => return format!("{a:.0} 年的那场大火，再也不会发生了。"),
        (None, Some(b)) => return format!("在原来的历史里，{b:.0} 年的那场大火从未有过。"),
        _ => {}
    }
    let mut most: Option<(f64, usize, f64)> = None;
    for c in 0..CRAFTS { match (old.first[c], new.first[c]) {
        (Some(_), None) => return format!("他们再也没有等到{}。", said(c)),
        (None, Some(b)) => return format!("他们有了本来永远不会有的东西：{}，在 {:.0} 年。", said(c), b.0 as f64 * STEP),
        (Some(a), Some(b)) => { let d = (b.0 as f64 - a.0 as f64) * STEP; let w = d.abs() * KNOWN[c].hard.sqrt(); if w > most.map_or(0.0, |m| m.0) { most = Some((w, c, d)) } }
        _ => {}
    } }
    match most {
        Some((_, c, d)) if d.abs() >= 50.0 => format!("因为这个「{sign}」，{}{}了 {:.0} 年。", said(c), if d < 0.0 { "早来" } else { "迟来" }, d.abs()),
        _ => { let (a, b) = (old.all[STEPS - 1].max(0.01), new.all[STEPS - 1].max(0.01)); let k = (b / a - 1.0) * 100.0; if k.abs() >= 3.0 { format!("一万两千年之后，世上的人{}了百分之 {:.0}。", if k > 0.0 { "多" } else { "少" }, k.abs()) } else { "历史晃了一下，又回到了原来的路上。".into() } }
    }
}
/// A few words for the place itself while the years pass.
pub fn brief(t: &History, e: &Event) -> String {
    match e.kind {
        Kind::Dawn => "第一堆火".into(), Kind::Found => "第一座城".into(), Kind::Invent => KNOWN[e.a as usize].name.into(), Kind::Lost => format!("{}失传", KNOWN[e.a as usize].name),
        Kind::Take => "陷落".into(), Kind::Split => "自立".into(), Kind::Fall => "亡国".into(), Kind::Plague => "瘟疫".into(), Kind::Hunger => "饥荒".into(), Kind::Winter => "火山".into(), Kind::Wonder => "丰碑".into(),
        Kind::Sign => SIGNS[(e.a as usize).min(SIGNS.len() - 1)].0.into(), Kind::Cult => "信仰".into(), Kind::Fire => "大火".into(), Kind::Leave => if t.fate == Fate::Machine { "他们走进了机器" } else { "启航" }.into(), Kind::Seen => "一只眼睛".into(), Kind::Voice => "「请回答」".into(), Kind::End => "最后一堆火".into(),
    }
}
/// People, given in thousands.
pub fn people(k: f64) -> String {
    let n = k * 1000.0;
    if n >= 1e8 { format!("{:.1} 亿人", n / 1e8) } else if n >= 1e5 { format!("{:.0} 万人", n / 1e4) } else if n >= 1e4 { format!("{:.1} 万人", n / 1e4) } else if n >= 1000.0 { format!("{:.0} 人", (n / 100.0).round() * 100.0) } else if n >= 10.0 { format!("{:.0} 人", (n / 10.0).round() * 10.0) } else if n > 0.0 { format!("{:.0} 人", n.round().max(1.0)) } else { "没有人".into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::work::{Done, run};
    use inf_core::Codec;
    use inf_universe::{rules::Rules, system::Where};
    /// Somebody who looks at the first living world of a universe.
    fn over(seed: u64) -> Explorer { let mut a = Explorer::new(seed, None).address(); a.path = cradle(seed, &Rules::home()); a.lg = 7.2; Explorer::at(&a) }
    /// Lets the workers do what is wanted, through the wire. Returns whether there was anything to do.
    fn work(f: &mut Folk, x: &Explorer) -> bool {
        let at = || { let Some(Where::Planet(i)) = x.here.path.body else { return None }; Some(Ground { system: x.here.system.as_ref()?.seed, rules: x.here.rules, planet: i as u16, moon: u16::MAX, sites: vec![] }) };
        let Some(t) = f.tend(x, 0, at) else { return false };
        assert!(f.tend(x, 0, || panic!("asked twice")).is_none());
        let Done::Folk(h, a) = Done::from_bytes(&run(&t).to_bytes()).unwrap() else { panic!("no history") };
        f.came(x, x.here.land.as_ref().unwrap().seed, h, a);
        true
    }
    #[test] fn a_sign_changes_what_follows_and_can_be_taken_back() {
        let x = over(7);
        let mut f = Folk::default();
        assert!(f.waits() && work(&mut f, &x) && !f.waits() && !work(&mut f, &x));
        // The first world anybody comes to has roofs and fields, but no lamps yet, or not many.
        assert!(f.count() > 100.0 && !f.changed && f.labels().iter().any(|l| l.size > 1) && f.labels().iter().any(|l| l.size == 0));
        let t = f.tale.as_ref().unwrap();
        assert!((2..=6).contains(&t.era(f.year())), "{}", t.era(f.year()));
        let first = t.to_bytes();
        let place = f.near(t.places[t.cradle as usize].dir).unwrap();
        assert_eq!(place, t.cradle as usize);
        f.go(2500.0);
        let s = Sign { year: f.year(), place: place as u16, kind: 2 };
        assert!(f.sign(s) && f.waits() && f.changed);
        assert!(work(&mut f, &x) && !f.waits());
        let (old, new) = (f.before.as_ref().unwrap(), f.tale.as_ref().unwrap());
        let k = History::step(2500.0);
        assert_eq!(old.all[..k], new.all[..k]);
        assert_ne!(old.all[k..], new.all[k..]);
        let word = differs(old, new, &s);
        assert!(word.ends_with('。') && word.chars().count() > 8, "{word}");
        assert_eq!(f.year(), 2500.0);
        // Taking it back leads to the very same history as in the beginning.
        f.recall(0);
        assert!(work(&mut f, &x));
        assert_eq!(f.tale.as_ref().unwrap().to_bytes(), first);
    }
    #[test] fn what_one_has_done_to_a_world_is_kept() {
        let x = over(7);
        let mut f = Folk::default();
        work(&mut f, &x);
        f.go(4321.0);
        for i in 0..MOST { assert!(f.sign(Sign { year: 600.0 * (MOST - i) as f64, place: i as u16, kind: (i % 5) as u8 })) }
        assert!(!f.sign(Sign { year: 1.0, place: 0, kind: 0 }));
        assert!(f.signs().windows(2).all(|s| s[0].year <= s[1].year));
        let kept = Vec::<Era>::from_bytes(&f.eras.to_bytes()).unwrap();
        assert_eq!(kept, f.eras);
        // Next time the same world shows the same year and the same changed history.
        let mut g = Folk { eras: kept, ..Folk::default() };
        assert!(work(&mut g, &x) && !g.waits());
        assert_eq!((g.year(), g.signs().len()), (4321.0, MOST));
        // Strangers may send anything.
        let e = f.eras[0].clone();
        assert!(e.sane() && !Era { year: f64::NAN, ..e.clone() }.sane() && !Era { signs: vec![e.signs[0]; MOST + 1], ..e.clone() }.sane() && !Era { signs: vec![Sign { kind: 9, ..e.signs[0] }], ..e }.sane());
    }
    #[test] fn simultaneous_signs_settle_once_even_in_an_old_link() {
        let x = over(7);
        let mut f = Folk::default();
        assert!(work(&mut f, &x));
        let year = f.year();
        for (place, kind) in [(2, 2), (0, 4), (0, 1)] {
            assert!(f.sign(Sign { year, place, kind }));
        }
        assert_eq!(f.signs().iter().map(|s| s.kind).collect::<Vec<_>>(), [4, 1, 2]);
        assert!(work(&mut f, &x) && !work(&mut f, &x));
        let mut eras = f.eras.clone();
        eras[0].signs.rotate_right(1);
        let mut g = Folk { eras, ..Folk::default() };
        assert!(work(&mut g, &x) && !work(&mut g, &x));
        assert_eq!(g.year(), year);
        assert_eq!(g.tale.unwrap().to_bytes(), f.tale.unwrap().to_bytes());
    }

    #[test] fn both_streets_can_be_walked_again_without_rewriting_either() {
        use inf_life::town::Town;
        let x = over(7);
        let mut f = Folk::default();
        assert!(work(&mut f, &x) && !f.switch());
        let year = f.year();
        let now = |f: &Folk| Town::at(f.tale.as_ref().unwrap(), 0, f.year()).unwrap();
        let town = now(&f);
        let first = f.tale.as_ref().unwrap().to_bytes();
        assert!(!f.sign(Sign { year, place: u16::MAX, kind: 4 }));
        assert!(f.sign(Sign { year, place: 0, kind: 4 }) && !f.switch());
        assert!(work(&mut f, &x) && !work(&mut f, &x));
        let rubble = now(&f);
        assert!(town.homes > rubble.homes && rubble.ruins > town.ruins);
        let second = f.tale.as_ref().unwrap().to_bytes();
        assert!(f.switch() && !f.waits() && !work(&mut f, &x));
        assert_eq!(f.year(), year);
        assert_eq!(now(&f), town);
        assert_eq!(f.tale.as_ref().unwrap().to_bytes(), first);
        assert_eq!(f.other().unwrap().signs.len(), 1);
        let mut g = Folk {
            eras: Vec::<Era>::from_bytes(&f.eras.to_bytes()).unwrap(),
            others: Vec::<Era>::from_bytes(&f.others.to_bytes()).unwrap(),
            ..Folk::default()
        };
        assert!(work(&mut g, &x) && !g.waits() && !g.can_switch());
        assert!(work(&mut g, &x) && !work(&mut g, &x));
        assert_eq!(now(&g), town);
        assert!(g.switch() && !g.waits() && !work(&mut g, &x));
        assert_eq!(g.tale.as_ref().unwrap().to_bytes(), second);
        assert_eq!(now(&g), rubble);
        assert!(g.other().unwrap().signs.is_empty());
        assert!(g.switch() && g.switch());
        assert_eq!(now(&g), rubble);
    }
}
