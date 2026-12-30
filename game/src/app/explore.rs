//! The ring of scales under one's fingers: spread them and fall in.
//!
//! The ruler at the right edge is the main instrument. It shows where one is between the largest
//! and the smallest, and a thumb resting on it travels. Everything in the picture can be touched.

use super::{Cx, Go, Reply, Screen, annals::Dial, beast::Pet, ride::Will, pen::*, play::{Origin, Play}, touch::*, work::Done};
use crate::explore::{folk::Era, path::*, quest::{self, Core, LAWS}, sight::{self, Sight}, view::Canvas, *};
use inf_audio::{Cmd, Kind, Nature, Tone};
use inf_core::{Codec, V3, hash, m, poem, save::{Kind as Kept, Save}};
use inf_life::herd::Mood;
use inf_renderer::{Align, Look};
use inf_universe::{atom, galaxy::Form, planet::Climate, rules::Rules, system::{AU, Where}};

mod bearing;
pub(super) mod dayfall;
mod glass;
mod waypoint;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sheet { None, Laws, Places, World }
pub struct Explore {
    delivery: Option<super::letter::Delivery>,
    glass: Option<Box<glass::Scope>>,
    survey: bool,
    day: Option<Box<dayfall::Finder>>,
    pub(super) subject: Option<town::Subject>,
    pub x: Explorer, pub(super) c: Canvas, pub(super) tan: [f64; 2], cores: Vec<Core>,
    /// The animal somebody has touched.
    pub(super) pet: Option<Pet>, /** What the hands want of the animal one is. */ pub(super) will: Will, /** What the place around sounds like, and when one listened last. */ around: Nature, ears: f32,
    /// Where the instrument is flying to by itself.
    pub(super) way: Option<Core>,
    /// How far the ruler is pulled, and turning that goes on after the finger has left.
    pull: f32, spin: [f64; 2], stick: Option<(i64, [f32; 2])>,
    pub(super) stage: Stage, since: f32, open: f32, heard: bool, /** What is being told: words, seconds, and the stage they belong to. */ pub(super) said: Vec<(String, f32, Option<Stage>)>, ping: Option<([f32; 2], f32)>, /** Where the golden stone and its name are. */ gem: [[f32; 2]; 2],
    sheet: Sheet, page: usize, clock: bool, photo: bool, flash: f32,
    /// Seconds since the atom swallowed a photon.
    photon: Option<f32>, undone: bool, sing: f32, kept: f32, rules: Rules, loops: u32,
    pub(super) dial: Dial, /** The part of the picture the length on the ruler covers. */ pub(super) ruled: [f32; 4], /** The chronicle of worlds that came with a link, and whether one's own has been read. */ guest: Option<(Era, Option<Era>)>, read: bool,
}
/// Lengths with names, as powers of ten of metres.
const UNITS: [(f64, &str); 12] = [(23.976, "亿光年"), (19.976, "万光年"), (15.976, "光年"), (11.175, "天文单位"), (7.0, "万千米"), (3.0, "千米"), (0.0, "米"), (-3.0, "毫米"), (-6.0, "微米"), (-9.0, "纳米"), (-12.0, "皮米"), (-15.0, "飞米")];
const WORDS: [&str; 9] = [
    "每一粒微光，都是一座星系。", "几千亿颗恒星，绕着一个看不见的中心。", "星与星之间，几乎什么也没有。", "一颗恒星，和绕着它的尘埃。", "一颗行星。轻点它，落到那里去。",
    "站在这里，抬头看来时的路。", "每一个立方里，都有更小的立方。", "电子没有位置，只有可能。", "质子里，还有一片宇宙。",
];

/// Where someone stood, as a code to send.
pub fn code(a: &Address, era: Option<&Era>) -> String { address(a, era, None) }
fn address(a: &Address, era: Option<&Era>, other: Option<&Era>) -> String {
    let mut s = Save::new(Kept::World);
    s.put(b"ADDR", a);
    if let Some(e) = era {
        s.put(b"FOLK", e);
        if let Some(b) = other.filter(|b| b.world == e.world && b.signs != e.signs) { s.put(b"FORK", b) }
    }
    s.to_code()
}

impl Explore {
    fn of(x: Explorer) -> Explore {
        let cores = quest::cores(x.home, x.own);
        let rules = x.own.unwrap_or(Rules::home());
        let stage = x.stage();
        Explore { day:None, glass:None, delivery:None, survey:false, cores, rules, stage, dial: Dial::default(), ruled: [0.0; 4], guest: None, read: false, loops: x.loops, x, c: Canvas::new(), tan: [0.3, 0.62], way: None, pull: 0.0, spin: [0.0; 2], stick: None, since: 0.0, open: 0.0, heard: false, said: vec![], ping: None, gem: [[-1e3; 2];2], sheet: Sheet::None, page: 0, clock: false, photo: false, flash: 0.0, photon: None, undone: false, will: Will::default(), sing: 0.0, kept: 0.0, pet: None, subject: None, around: Nature::default(), ears: 0.0 }
    }
    /// Goes on where one was last, or starts outside the universe that belongs to the player.
    pub fn new(seed: u64, last: Option<Vec<u8>>) -> Explore {
        match last.and_then(|b| Address::from_bytes(&b).ok()) { Some(a) if a.sane() => Explore::of(Explorer::at(&a)), _ => Explore::of(Explorer::new(seed, None)) }
    }
    /// The mission owns neither the traveller's position nor the personal chronicle.
    pub(super) fn delivery(letter:crate::courier::Letter) -> Self {
        let (x,era)=crate::courier::square();
        let mut e=Explore::of(x);
        e.c.folk.eras.push(era);
        e.read=true;
        e.delivery=Some(super::letter::Delivery::new(letter, e.x.feet.expect("a town square")));
        e
    }
    pub(super) fn outing(x: Explorer, name:&str) -> Self {
        let mut e=Self::of(x);
        e.read=true;
        e.survey=true;
        e.say(&format!("正在前往{name}。\n触碰画面可中断航行。"));
        e
    }
    pub(super) fn coast(a: &Address) -> Self {
        let mut e = Self::of(Explorer::at(a));
        e.survey = true;
        e.c.beacon_lit = true;
        e.read = true;
        e.say("岫舟丙 · 灯塔外海。潮水仍在变。\n走近塔基，或向外缩到整颗星球。");
        e
    }
    /// An authenticated site, re-entered in the same decade as the recording.
    pub(super) fn rescue(visit: crate::parallax::Visit, name: &str) -> Option<Self> {
        let (mut x, era) = visit.square()?;
        // Use the first morning of the record's civil year. The inherited
        // star plate normally uses the middle year of its decade.
        x.years = era.year;
        x.years = x.morning(x.feet?.dir);
        x.pace = 0.;
        let mut e = Self::of(x);
        e.survey = true;
        e.read = true;
        e.c.folk.eras.push(era);
        e.say(&format!("{name} · 你收到了我们的信。\n沿地面走到广场，点一点这里的建筑。"));
        Some(e)
    }
    pub(super) fn observatory(a: &Address, era: Era, other: Option<Era>, finder: dayfall::Finder) -> Self {
        let mut e = Self::of(Explorer::at(a));
        e.survey = true;
        e.read = true;
        e.c.folk.eras.push(era);
        e.c.folk.others.extend(other);
        e.day=Some(Box::new(finder));
        e.x.pace=0.;
        e.say("点「日」追月影，或走到广场点星仪和石碑。");
        e
    }
    pub fn visit(a: &Address, era: Option<Era>, other: Option<Era>) -> Explore {
        let mut e = Explore::of(Explorer::at(a));
        let era = era.filter(|t| t.sane() && e.x.here.land.as_ref().is_some_and(|l| l.seed == t.world));
        e.say(if era.as_ref().is_some_and(|e| !e.signs.is_empty()) { "有人在这里停留过，还动过他们的历史。" } else { "有人在这里停留过。" });
        if let Some(g) = era {
            let b = other.filter(|t| t.sane() && t.world == g.world && t.signs != g.signs);
            e.guest = Some((g, b));
        }
        e
    }
    pub(super) fn say(&mut self, s: &str) { if self.said.iter().all(|t| t.0 != s) { self.said.push((s.into(), 0.0, None)) } }
    fn small(&self) -> f64 { self.tan[0].min(self.tan[1]) }
    fn keep(&mut self, cx: &mut Cx) {
        if self.survey || self.delivery.is_some() {self.c.folk.changed=false;self.kept=0.;return}
        cx.host.save("explore", Some(&self.x.address().to_bytes()));
        if std::mem::take(&mut self.c.folk.changed) {
            let mut s = Save::new(Kept::Profile);
            s.put(b"FOLK", &self.c.folk.eras);
            if !self.c.folk.others.is_empty() { s.put(b"FORK", &self.c.folk.others) }
            cx.host.save("annals", Some(&s.encode()))
        }
        self.kept = 0.0
    }
    /// A temporary trip stays temporary across fresh skies and bookmarks.
    fn onward(&self, mut next: Self) -> Self {
        next.survey |= self.survey;
        next
    }
    /// What the player has done to the worlds so far, and what came with a link.
    fn recall(&mut self, cx: &mut Cx) {
        if std::mem::replace(&mut self.read, true) { return }
        if !self.survey && let Some(s) = cx.host.load("annals").and_then(|b| Save::decode(&b, &[]).ok()) {
            let eras = |tag| s.get::<Vec<Era>>(tag).ok().flatten().unwrap_or_default().into_iter().filter(Era::sane).take(60).collect();
            self.c.folk.eras = eras(b"FOLK");
            self.c.folk.others = eras(b"FORK");
        }
        if let Some((g, b)) = self.guest.take() {
            self.c.folk.eras.retain(|e| e.world != g.world);
            self.c.folk.others.retain(|e| e.world != g.world);
            self.c.folk.eras.push(g);
            self.c.folk.others.extend(b);
        }
    }
    /// This place as a code, with what has been done to its people.
    fn here(&self) -> String {
        let f = &self.c.folk;
        let w = self.x.here.land.as_ref().map_or(0, |l| l.seed);
        let era = f.eras.iter().find(|e| e.world == w && (e.year >= 0.0 || !e.signs.is_empty()));
        address(&self.x.address(), era, f.other())
    }

    // ---- hands ---------------------------------------------------------------------------------------
    fn hands(&mut self, cx: &mut Cx, tap: &mut Option<([f64; 2], [f32; 2])>) -> Steer {
        let (w, h, u, dt) = (cx.w, cx.h, cx.u, cx.dt as f64);
        let px = [2.0 * self.tan[0] / w as f64, 2.0 * self.tan[1] / h as f64];
        let at = |p: [f32; 2]| [(p[0] - 0.5 * w) as f64 * px[0], (0.5 * h - p[1]) as f64 * px[1]];
        let mut s = Steer::default();
        let ground = self.x.feet.is_some() && self.x.lg > -0.35 && self.x.stoop() < 0.5;
        let riding = self.riding();
        let low = ground && self.x.lg < 2.5 || riding;
        let tall = h > w;
        let g = cx.touch.gesture();
        let k = (if tall { 390.0 / w } else { 700.0 / w }).clamp(0.4, 1.6) as f64 * cx.profile.sense as f64;
        s.at = at(g.at);
        // Where nothing is, a spread of the fingers reaches farther.
        s.zoom = g.zoom as f64 / std::f64::consts::LN_10 * (0.6 + 0.4 * self.x.swift());
        s.twist = g.twist as f64;
        if s.zoom != 0.0 && g.n > 1 { let v = -s.zoom / dt.max(0.008); self.x.vel += (v.clamp(-6.0, 6.0) - self.x.vel) * 0.25 }
        let free: Vec<Pointer> = cx.touch.free().copied().collect();
        if self.stick.is_some_and(|b| !low || !free.iter().any(|q| q.id == b.0 && !q.up)) { self.stick = None }
        let zone = |q: &Pointer| !q.mouse && q.start[0] < w * if tall { 0.46 } else { 0.4 } && q.start[1] > h * if tall { 0.5 } else { 0.3 };
        for q in &free {
            if q.fresh && low && self.stick.is_none() && free.len() == 1 && zone(q) { self.stick = Some((q.id, q.start)) }
            if q.tapped() || (q.up && !q.lost && !q.moved && q.age < 0.8 && q.mouse) { *tap = Some((at(q.pos), q.pos)); continue }
            if let Some((sid, b)) = self.stick && sid == q.id {
                let d = [q.pos[0] - b[0], q.pos[1] - b[1]];
                let l = d[0].hypot(d[1]).max(1e-3);
                let f = ((l / (50.0 * u) - 0.14) / 0.86).clamp(0.0, 1.0);
                s.walk = [(d[0] / l * f) as f64, (-d[1] / l * f) as f64];
            }
        }
        let one = free.len() - self.stick.is_some() as usize == 1;
        if let Some(q) = free.iter().find(|q| self.stick.is_none_or(|b| b.0 != q.id)).filter(|q| one && (q.moved || q.mouse)) {
            let d = q.by().map(|v| v as f64);
            if low { let f = if cx.profile.flip { -1.0 } else { 1.0 }; s.look = [-d[0] * 0.0046 * k * f, d[1] * 0.0042 * k * f] }
            else if ground { s.pan = [d[0] * px[0], d[1] * px[1]] }
            else { self.spin = [d[0] * 0.0068 * k / dt.max(0.004), d[1] * 0.0068 * k / dt.max(0.004)] }
        }
        if free.len() == 2 && ground && !low { s.pan = [g.pan[0] as f64 * px[0], g.pan[1] as f64 * px[1]] }
        if !ground { s.turn = self.spin.map(|v| v * dt) }
        let rest = if free.is_empty() { 2.4 } else { 14.0 };
        self.spin = self.spin.map(|v| v * m::exp(-rest * dt));
        // Keys: walk where there is ground, fall where there is none.
        let t = &cx.touch;
        let key = |a: Key, b: Key| t.key(a) as i32 as f64 - t.key(b) as i32 as f64;
        let (side, ahead) = (key(Key::D, Key::A) + key(Key::Right, Key::Left), key(Key::W, Key::S) + key(Key::Up, Key::Down));
        let mut push = key(Key::E, Key::Q) + key(Key::Equal, Key::Minus);
        if low { if side != 0.0 || ahead != 0.0 { s.walk = [side, ahead] } } else if ground { s.pan[0] -= side * dt; s.pan[1] += ahead * dt; push += 0.0 } else { push += ahead; s.turn[0] += side * dt * 0.9 }
        s.push = (self.pull as f64 + push.clamp(-1.0, 1.0) * 0.75).clamp(-1.0, 1.0);
        if riding { s.zoom += push.clamp(-1.0, 1.0) * 0.8 * dt; s.push = 0.0; if s.walk != [0.0; 2] && (side != 0.0 || ahead != 0.0) { let l = side.hypot(ahead); s.walk = s.walk.map(|v| v / l * 0.5) } }
        if cx.profile.gyro && let Some(v) = cx.touch.motion.spin { let v = v.map(|v| v as f64 * dt); if low { s.look[0] += v[1]; s.look[1] += v[0] } else if !ground { s.turn[0] += v[1]; s.turn[1] += v[0]; s.twist -= v[2] } }
        if s.push != 0.0 || s.zoom != 0.0 || s.walk != [0.0; 2] { self.way = None }
        s
    }
    /// A finger has touched the picture.
    fn point(&mut self, cx: &mut Cx, at: [f64; 2], px: [f32; 2]) {
        if self.choose_place(at) { cx.play(Kind::Choose, 0.7, 1.1); self.ping = Some((px, 0.0)); return }
        let tan = self.small();
        let slack = 30.0 * cx.u as f64 * 2.0 * self.tan[1] / cx.h as f64;
        let lg = self.x.lg;
        let mut to: Option<Path> = None;
        let crystal = self.stage == Stage::Ground && lg < 1.2 && self.on_crystal(at) && self.c.crystal_visible(&self.x);
        if self.stage == Stage::Ground && !crystal && let Some(f) = self.finger(at) {
            let animal = self.c.beasts.touched(f, 0.7 * slack);
            if self.touch_street(f, 0.55 * slack, animal) {
                cx.play(Kind::Choose, 0.75, 1.18);
                self.ping = Some((px, 0.0));
                return
            }
            if self.subject.take().is_some() { return }
            if let Some(i) = animal {
                self.pet = Pet::new(&self.c, i);
                if self.pet.is_some() { self.x.goal = None; cx.play(Kind::Choose, 0.9, 1.1); self.ping = Some((px, 0.0)); return }
            }
        }
        match self.stage {
            Stage::Crystal => { self.x.goal = Some(Goal { lg: lg - 1.0, rot: None }); self.x.route.clear() }
            Stage::Atom => { if self.photon.is_none_or(|t| t > 2.2) { self.photon = Some(0.0); cx.play(Kind::Glass, 0.8, 1.0); let nm = self.x.here.grain.light(); self.say(&format!("它吞下一个 {nm:.0} 纳米的光子。")) } return }
            Stage::Core => { self.x.goal = Some(Goal { lg: LP - 0.4, rot: None }); self.x.route.clear() }
            Stage::Ground if crystal => { self.subject = None; self.x.goal = Some(Goal { lg: -1.15, rot: None }); self.x.route.clear() }
            _ => {
                let list = self.c.sights(&self.x);
                let hit: Option<&Sight> = sight::pick(&list, at, slack);
                let me = &self.x.here.path;
                let solid = self.x.here.land.as_ref().is_some_and(|l| l.climate != Climate::Gas);
                let below = self.x.ground_at(at).filter(|_| me.body.is_some() && solid && lg < 9.6);
                // The world in focus is touched at a place, everything else as a whole.
                if let Some(d) = below && hit.is_none_or(|s| s.path.body == me.body) { to = Some(Path { spot: Some(d), ..me.clone() }) }
                else if let Some(s) = hit.filter(|s| (s.path.knot, s.path.star, s.path.body) != (me.knot, me.star, me.body) || lg > self.x.frame(&s.path, tan).lg + 0.25) { to = Some(s.path.clone()) }
                else if self.stage == Stage::Galaxy && let Some(s) = self.x.star_at(at) { to = Some(Path { star: Some(s), body: None, spot: None, ..me.clone() }) }
            }
        }
        if let Some(p) = to {
            let near = p.spot.is_some() && self.stage == Stage::Ground;
            self.x.choose(p, tan);
            // Over the ground a touch brings the place closer by degrees.
            if near && let Some(g) = &mut self.x.goal { g.lg = (lg - 0.7).max(m::log10(1.7)) }
            self.way = None;
            cx.play(Kind::Choose, 0.9, 1.0);
        } else if matches!(self.stage, Stage::Crystal | Stage::Core) || self.x.goal.is_some() { cx.play(Kind::Tick, 1.0, 0.8) }
        self.ping = Some((px, 0.0));
    }
    /// Where a finger points, as seen by one who stands on the ground.
    fn finger(&self, at: [f64; 2]) -> Option<V3> { self.x.feet?; let a = self.x.land_axes(); Some((a[0] * at[0] + a[1] * at[1] - a[2]).norm()) }
    fn on_crystal(&self, at: [f64; 2]) -> bool {
        let Some(s) = &self.x.seed else { return false };
        let a = self.x.land_axes();
        let v = s.at - s.turn.rot(V3::splat(UNIT)) - self.x.land_eye();
        let z = -v.dot(a[2]);
        z > 0.0 && (v.dot(a[0]) / z - at[0]).hypot(v.dot(a[1]) / z - at[1]) < UNIT * 2.6 / z + 0.05
    }
    /// Flies to a law by itself, through as many universes as it takes.
    fn seek(&mut self, c: Core) {
        let tan = self.small();
        if c.path.ring == self.x.ring() {
            if c.path.knot.is_none() { self.x.goal = Some(Goal { lg: c.lg, rot: None }); self.x.route.clear() } else { self.x.travel(c.path.clone(), Some(c.lg), tan) }
        } else {
            let (s, r) = universe(self.x.home, self.x.ring(), self.x.own);
            self.x.travel(Path { ring: self.x.ring(), ..cradle(s, &r) }, Some(LP - 0.3), tan);
        }
        self.way = Some(c);
    }

    // ---- words -----------------------------------------------------------------------------------------
    /// What one is looking at, and what is known about it.
    fn about(&self) -> (String, String) {
        if let Some(q) = self.town_name() { return q }
        let p = &self.x.here;
        let sys = p.system.as_ref();
        match self.stage {
            Stage::Web => (["起源", "第二重宇宙", "第三重宇宙"][p.path.ring as usize % 3].into(), p.rules.describe()),
            Stage::Galaxy | Stage::Stars if sys.is_none() || self.stage == Stage::Galaxy => p.galaxy.as_ref().map_or(("星系团".into(), String::new()), |g| (g.name.clone(), format!("{} · 直径 {}", match g.form { Form::Spiral => "旋涡星系", Form::Barred => "棒旋星系", Form::Elliptic => "椭圆星系", Form::Irregular => "不规则星系", Form::Ring => "环状星系" }, length(2.0 * g.radius * LY)))),
            Stage::Ground => p.land.as_ref().map_or(Default::default(), |l| { let mass = p.planet().map_or(1.0, |p| p.mass); let g = 6.674e-11 * 1.989e30 * mass * p.rules.g / (l.radius * l.radius) / 9.81; let f = self.x.feet.map_or(0.0, |f| f.ground); (l.name.clone(), format!("海拔 {f:.0} 米 · {:.0} ℃ · 重力 {g:.2}", l.temp - 273.0)) }),
            Stage::Crystal => (if p.grain.other == p.grain.z { format!("{}的晶体", p.grain.name()) } else { format!("{}与{}的晶体", p.grain.name(), atom::ELEMENTS[(p.grain.other as usize - 1).min(35)]) }, format!("第 {} 层立方", ((-self.x.lg).max(0.0) / m::log10(3.0)) as u32 + 1)),
            Stage::Atom => (format!("{}原子", p.grain.name()), format!("{} 个电子 · 最外层 {}{} 态", p.grain.z, p.grain.state.n, ["s", "p", "d", "f"][p.grain.state.l.min(3) as usize])),
            Stage::Core => { let a = p.grain.core.len(); (format!("{}-{a} 原子核", p.grain.name()), format!("{} 个质子 · {} 个中子", p.grain.z, a - p.grain.z as usize)) }
            _ => match (sys, p.path.body) { (Some(s), Some(b)) => about(s, b), (Some(s), None) if s.planets.is_empty() => about(s, Where::Star(0)), (Some(s), None) => (s.name.clone(), format!("{} 颗恒星 · {} 颗行星", s.stars.len(), s.planets.len())), _ => Default::default() },
        }
    }
    /// The first law that has not been found.
    fn next(&self, cx: &Cx) -> Option<Core> { self.cores.iter().find(|c| !quest::known(c.law, &|s| cx.profile.has(s).is_some())).cloned() }

    // ---- the instrument --------------------------------------------------------------------------------
    fn ruler(&mut self, p: &mut Pen, next: Option<&Core>) {
        let (w, h, u) = (p.w, p.h, p.u);
        let [_, st, sr, sb] = p.safe;
        let tall = p.portrait();
        let x = w - sr - 18.0 * u;
        let (y0, y1) = if tall { (st + 0.25 * h, h - sb - 0.19 * h) } else { (st + 62.0 * u, h - sb - 24.0 * u) };
        let (mid, half) = (0.5 * (y0 + y1), 0.5 * (y1 - y0));
        let q = p.press(id("ruler"), x - 26.0 * u, y0, 44.0 * u + sr, y1 - y0);
        if q.fresh { p.play(Kind::Grab, 0.5, 1.4) }
        let to = if q.down { ((q.at[1] - mid) / (half * 0.8)).clamp(-1.0, 1.0) } else { 0.0 };
        let dt = p.dt;
        self.pull = if q.down { p.touch.ease(id("pull"), to, 16.0, dt) } else { p.touch.forget(id("pull")); self.pull * (1.0 - (-14.0 * dt).exp()) };
        if self.pull.abs() < 0.01 && !q.down { self.pull = 0.0 }
        let live = p.touch.ease(id("live"), if q.down || self.x.vel.abs() > 0.15 || q.hover { 1.0 } else { 0.0 }, 5.0, dt);
        let step = half / 5.4;
        let lg = self.x.lg;
        let round = once_around();
        p.ui.shade(x - 5.0 * u, y0, 12.0 * u, y1 - y0, 6.0 * u, 18.0 * u, of(INK, 0.30 + 0.15 * live));
        let place = |v: f64| { let y = mid + (lg - v) as f32 * step; let e = (y - mid) / half; (y, (1.0 - e * e).max(0.0)) };
        for n in (lg - 5.5).ceil() as i32..=(lg + 5.5).floor() as i32 { let (y, a) = place(n as f64); p.ui.line(x - 4.0 * u, y, x + 2.0 * u, y, 1.0, of(IVORY, 0.42 * a)) }
        // The ring closes: below the smallest length lies the largest again.
        for (v, name) in UNITS { for k in [-1.0, 0.0, 1.0] {
            let v = v + k * round;
            if (v - lg).abs() > 5.4 { continue }
            let (y, a) = place(v);
            p.ui.line(x - 9.0 * u, y, x + 3.0 * u, y, 1.2, of(BRASS, 0.85 * a));
            if (y - mid).abs() > 16.0 * u { p.text(x - 14.0 * u, y + 3.8 * u, 10.5 * u, name, Align::Right, of(BRASS, a * (0.30 + 0.6 * live))); }
        } }
        if let Some(c) = next && c.path.ring == self.x.ring() && (c.lg - lg).abs() < 5.4 { let (y, a) = place(c.lg); gem(p, x - 1.0 * u, y, 4.2 * u, a) }
        // The hand.
        let y = mid + self.pull * half * 0.8;
        p.ui.line(x - 1.0 * u, mid, x - 1.0 * u, y, 2.0, of(BRASS, 0.8));
        p.ui.disc(x - 1.0 * u, y, 8.0 * u, of(INK, 0.9));
        p.ui.ring(x - 1.0 * u, y, 8.0 * u, 1.6, of(BRASS, 0.95));
        p.ui.disc(x - 1.0 * u, y, 2.4 * u, of(IVORY, 0.95));
        let s = length(self.x.d());
        self.ruled = [x - 34.0 * u - p.width(&s, 12.5 * u), mid - 13.0 * u, w, mid + 13.0 * u];
        p.ui.shade(x - 30.0 * u - p.width(&s, 12.5 * u), mid - 10.0 * u, p.width(&s, 12.5 * u) + 14.0 * u, 20.0 * u, 8.0 * u, 9.0 * u, of(INK, 0.4));
        p.text(x - 18.0 * u, mid + 4.5 * u, 12.5 * u, &s, Align::Right, of(IVORY, 0.95));
    }
    /// The way to the next law: a golden stone in the picture, or at its edge.
    fn guide(&mut self, p: &mut Pen, c: &Core) -> Option<Go> {
        let (w, h, u) = (p.w, p.h, p.u);
        let sb = p.safe[3];
        let me = &self.x.here.path;
        let same = c.path.ring == self.x.ring();
        // Deeper than the place itself: the way is straight on.
        let inside = same && c.lg < -0.4 && me.body == c.path.body && me.star == c.path.star && me.knot == c.path.knot && self.x.feet.is_some() || same && self.x.lg < -0.3 && c.lg < -0.3 || same && c.path.knot.is_none();
        // Something larger cannot be pointed at from within a grain of sand.
        let above = same && self.x.lg < -0.35 && c.lg > self.x.lg + 1.0;
        let v = if above { None } else if inside { Some(inf_core::v3(0.0, 0.0, 1.0)) } else if same { self.x.toward(&c.path) } else { None };
        let there = same && (c.lg - self.x.lg).abs() < if c.lg < -0.4 { 0.8 } else if c.path.spot.is_some() { 1.1 } else { 0.7 } && (inside || c.path.body == me.body && c.path.star == me.star && c.path.knot == me.knot);
        let Some(v) = v else {
            // In another universe: further in.
            let (x, y) = (0.5 * w, h - sb - 92.0 * u);
            gem(p, x, y - 16.0 * u, 5.0 * u, 0.9);
            if p.word(id("core"), x, y + 6.0 * u, 12.5 * u, 0.15, &format!("{}之核在{}", LAWS[c.law].name, if same { "更大的尺度上" } else if (c.path.ring + RING - self.x.ring()) % RING == 1 { "下一重宇宙里" } else { "更深的宇宙里" }), of(BRASS, 0.9)) { self.seek(c.clone()) }
            return None;
        };
        let far = v.len();
        let (tx, ty) = (v.x / v.z.abs().max(1e-300) / self.tan[0], v.y / v.z.abs().max(1e-300) / self.tan[1]);
        let on = v.z > 0.0 && tx.abs() < 0.92 && ty.abs() < 0.9;
        let projection = || [0.5 * w * (1.0 + tx as f32), 0.5 * h * (1.0 - ty as f32)];
        let t = p.time as f32;
        if there && on {
            let [x,y] = projection();
            // The law itself: rings that turn around nothing.
            let size = if c.path.spot.is_some() && c.lg > 0.0 { (0.85 / far / self.tan[1] * 0.5 * h as f64) as f32 } else { 52.0 * u }.clamp(13.0 * u, 88.0 * u);
            p.core(x, y, size, 1.0, t * 0.7);
            p.ui.shade(x - 34.0 * u, y + size + 6.0 * u, 68.0 * u, 38.0 * u, 10.0 * u, 14.0 * u, of(INK, 0.5));
            p.text(x, y + size + 20.0 * u, 13.0 * u, &format!("{}之核", LAWS[c.law].name), Align::Center, of(IVORY, 0.98));
            p.spaced(x, y + size + 37.0 * u, 11.0 * u, 0.1, "触碰它", Align::Center, of([1.0, 0.84, 0.55], 0.72 + 0.28 * (t * 2.2).sin()));
            let q = p.press(id("core"), x - size, y - size, 2.0 * size, 2.0 * size + 40.0 * u);
            if q.clicked { p.play(Kind::Arrive, 1.0, 1.0); return Some(self.enter(c.law, &[])) }
        } else {
            let visible = v.z > 0.0 && tx.abs() <= 1.0 && ty.abs() <= 1.0;
            let world = visible.then(projection);
            let toward = [v.x / self.tan[0] * w as f64, -v.y / self.tan[1] * h as f64];
            let ground = self.stage == Stage::Ground;
            let town = ground && self.c.wild.town.is_some();
            let lane = bearing::Lane::new([w, h], p.safe, u, town);
            let marker = lane.clear_scale(world, toward, self.ruled, u);
            let [x, y] = marker.at;
            self.gem = [marker.at, waypoint::paint(p, marker, world, ground, LAWS[c.law].name)];
            if p.press(id("core"), x - 22.0 * u, y - 22.0 * u, 44.0 * u, 44.0 * u).clicked { p.play(Kind::Choose, 1.0, 1.2); self.seek(c.clone()); self.x.landing = c.path.spot.is_some() }
        }
        None
    }
    /// The first chamber of a law that is still unsolved.
    fn enter(&self, law: usize, solved: &[String]) -> Go {
        let i = LAWS[law].rooms.iter().copied().find(|i| !solved.iter().any(|s| s == crate::levels::STAGES[*i].id)).unwrap_or(LAWS[law].rooms[0]);
        Go::Push(Box::new(Play::new(crate::levels::build(&crate::levels::STAGES[i]), Origin::Law { law, stage: i })))
    }
    fn names(&self, p: &mut Pen) {
        // Names beside the bodies of a system.
        let Some(s) = self.x.here.system.as_ref().filter(|_| matches!(self.stage, Stage::System | Stage::Planet) && !self.dial.open) else { return };
        let (w, h, u) = (p.w, p.h, p.u);
        let mut taken = self.gem.to_vec();
        let focus = self.x.here.path.body;
        let mut list = self.c.sights(&self.x);
        list.sort_by(|a, b| (b.path.body == focus).cmp(&(a.path.body == focus)).then(b.pull.total_cmp(&a.pull)));
        for q in list {
            let Some(b) = q.path.body else { continue };
            let Some(t) = q.spot() else { continue };
            let (x, y) = (0.5 * w * (1.0 + (t[0] / self.tan[0]) as f32), 0.5 * h * (1.0 - (t[1] / self.tan[1]) as f32));
            let r = (q.size / self.tan[1]) as f32 * 0.5 * h;
            if r > 0.2 * w || x < 0.0 || x > w - 80.0 * u || y < 90.0 * u || y > h - 60.0 * u { continue }
            // Moons only when their planet is near, and nothing on top of something else.
            if matches!(b, Where::Moon(..)) && self.stage != Stage::Planet { continue }
            let r = r.max(4.0 * u) + 6.0 * u;
            let at = [x + r * 0.72 + 10.0 * u, y - r * 0.72 - 10.0 * u];
            if taken.iter().any(|o| (o[0] - at[0]).abs() < 50.0 * u && (o[1] - at[1]).abs() < 15.0 * u) { continue }
            taken.push(at);
            let name = match b { Where::Star(i) => s.stars[i as usize].name.clone(), _ => s.planet(b).map_or(String::new(), |p| p.name.clone()) };
            p.ui.line(x + r * 0.72, y - r * 0.72, x + r * 0.72 + 7.0 * u, y - r * 0.72 - 7.0 * u, 0.8, of(IVORY, 0.35));
            p.text(x + r * 0.72 + 10.0 * u, y - r * 0.72 - 6.0 * u, 11.5 * u, &name, Align::Left, of(if focus == Some(b) { BRASS } else { IVORY }, 0.8));
        }
    }

    // ---- sheets ----------------------------------------------------------------------------------------
    fn sheets(&mut self, cx: &mut Cx) -> Go {
        let known: Vec<(usize, usize)> = (0..7).map(|l| quest::walked(l, &|s| cx.profile.has(s).is_some())).collect();
        let marks = cx.profile.marks.clone();
        let solved: Vec<String> = cx.profile.solved.iter().map(|s| s.id.clone()).collect();
        let (mut go, mut note, mut share, mut forget, mut open, mut other, mut apply) = (Go::Stay, false, false, None, None, None, false);
        let mut table = false;
        let mut p = cx.pen();
        let (w, h, u) = (p.w, p.h, p.u);
        let [_, st, _, sb] = p.safe;
        p.dim(id("sheet"), 0.52);
        if p.touch.clicked(id("sheet")) { self.sheet = Sheet::None }
        let flat = h < 480.0 * u && w > 640.0 * u;
        let (bw, bh) = ((w - 28.0 * u).min(if flat { 680.0 } else { 420.0 } * u), (h - st - sb - 40.0 * u).min(560.0 * u));
        let (x, y) = (0.5 * (w - bw), st + 0.5 * (h - st - sb - bh));
        p.touch.area(id("body"), x, y, bw, bh);
        p.panel(x, y, bw, bh);
        let tab = match self.sheet { Sheet::Laws => 0, Sheet::Places => 1, _ => 2 };
        if let Some(i) = p.choice(id("tab"), x + 18.0 * u, y + 16.0 * u, bw - 36.0 * u, 34.0 * u, &["律核", "地点", "宇宙"], tab) { self.sheet = [Sheet::Laws, Sheet::Places, Sheet::World][i]; self.page = 0 }
        let (l, r, top) = (x + 24.0 * u, x + bw - 24.0 * u, y + 66.0 * u);
        match self.sheet {
            Sheet::Laws => {
                let row = ((bh - 84.0 * u) / 7.0).min(66.0 * u);
                for (i, law) in LAWS.iter().enumerate() {
                    let cy = top + (i as f32 + 0.5) * row;
                    let (a, b) = known[i];
                    let done = a == b;
                    if i > 0 { p.ui.line(l, cy - 0.5 * row, r, cy - 0.5 * row, 0.7, of(BRASS, 0.12)) }
                    let q = p.press(nth(id("law"), i), l - 8.0 * u, cy - 0.5 * row, r - l + 16.0 * u, row);
                    if q.down { p.ui.rect(l - 8.0 * u, cy - 0.5 * row, r - l + 16.0 * u, row, 8.0 * u, of(BRASS, 0.10)) }
                    let rr = 15.0 * u;
                    p.ui.ring(l + rr, cy, rr, 1.1, of(BRASS, 0.35));
                    if a > 0 { p.ui.arc(l + rr, cy, rr, 2.0, -std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * a as f32 / b as f32, of(BRASS, 0.95)) }
                    if done { p.ui.disc(l + rr, cy, rr * 0.8, of(BRASS, 0.92)) }
                    p.text(l + rr, cy + 5.0 * u, 14.0 * u, law.sign, Align::Center, if done { of(INK, 1.0) } else { of(IVORY, 0.9) });
                    p.text(l + 44.0 * u, cy - 2.0 * u, 15.0 * u, law.name, Align::Left, of(IVORY, 0.95));
                    p.text(l + 44.0 * u, cy + 15.0 * u, 11.0 * u, if done { law.gift } else { law.line }, Align::Left, of(if done { BRASS } else { IVORY }, 0.7));
                    p.text(r, cy + 4.0 * u, 11.5 * u, &if done { "已领会".into() } else { format!("{a} / {b}") }, Align::Right, of(BRASS, 0.85));
                    if q.clicked { p.play(Kind::Choose, 1.0, 0.9 + 0.05 * i as f32); let c = self.cores[i].clone(); let land = c.path.spot.is_some(); self.seek(c); self.x.landing = land; self.sheet = Sheet::None }
                }
            }
            Sheet::Places => {
                note = p.pill(id("note"), l, top, 0.48 * (r - l), 36.0 * u, "记下此处", false);
                share = p.pill(id("share"), r - 0.48 * (r - l), top, 0.48 * (r - l), 36.0 * u, "分享此处", false);
                // Where there is a star, all that belongs to it can be taken along and played with.
                let mut top = top;
                if self.x.here.system.is_some() { table = p.pill(id("table"), l, top + 46.0 * u, r - l, 36.0 * u, "把这个恒星系放上沙盘", true); top += 46.0 * u }
                let rows = ((y + bh - top - 84.0 * u) / (42.0 * u)).floor().max(1.0) as usize;
                let pages = marks.len().div_ceil(rows).max(1);
                self.page = self.page.min(pages - 1);
                if marks.is_empty() { p.para(0.5 * w, top + 0.4 * bh - 30.0 * u, bw - 90.0 * u, 13.5 * u, 1.7, "你还没有记下任何地方。\n记下的地方可以随时回去，也可以送给别人。", Align::Center, of(IVORY, 0.6)); }
                for (i, k) in marks.iter().enumerate().skip(self.page * rows).take(rows) {
                    let cy = top + 58.0 * u + (i % rows) as f32 * 42.0 * u;
                    let q = p.press(nth(id("mark"), i), l, cy - 14.0 * u, r - l - 40.0 * u, 36.0 * u);
                    gem(&mut p, l + 6.0 * u, cy + 1.0 * u, 3.6 * u, 0.9);
                    p.text(l + 20.0 * u, cy + 5.0 * u, 14.0 * u, &k.name, Align::Left, of(if q.down { BRASS } else { IVORY }, 0.92));
                    if q.clicked { open = Some(i) }
                    if p.orb(nth(id("drop"), i), r - 12.0 * u, cy, 11.0 * u, Icon::Trash, 0.0).clicked { forget = Some(i) }
                }
                if pages > 1 {
                    let cy = y + bh - 24.0 * u;
                    if self.page > 0 && p.orb(id("prev"), 0.5 * w - 44.0 * u, cy, 13.0 * u, Icon::Back, 0.0).clicked { self.page -= 1 }
                    p.text(0.5 * w, cy + 4.0 * u, 12.0 * u, &format!("{} / {pages}", self.page + 1), Align::Center, of(IVORY, 0.7));
                    if self.page + 1 < pages && p.orb(id("more"), 0.5 * w + 44.0 * u, cy, 13.0 * u, Icon::Next, 0.0).clicked { self.page += 1 }
                }
            }
            _ => {
                let verse = poem::poem(self.x.home as u32);
                p.para(0.5 * w, top + 14.0 * u, bw - 60.0 * u, 15.0 * u, 1.6, &verse, Align::Center, of(IVORY, 0.95));
                p.text(0.5 * w, top + 38.0 * u, 11.0 * u, "这句话就是你的宇宙。它的一切都从中长出。", Align::Center, of(BRASS, 0.75));
                let has = |l: usize| known[l].0 == known[l].1;
                let q = &mut self.rules;
                let rows: [(&str, &str, usize, f64, f64, f64); 7] = [("g", "引力", 0, m::ln(q.g), -1.8, 1.8), ("pow", "引力的形状", 0, q.power, 1.5, 2.5), ("tw", "旋臂", 1, q.twist, 0.0, 3.0), ("w", "第四坐标", 3, q.w, -3.0, 3.0), ("c", "光速", 4, m::ln(q.c), -3.0, 1.4), ("hue", "光的颜色", 4, q.hue * q.tint, 0.0, 1.0), ("life", "生命", 5, m::ln(q.life.max(0.02)), -3.0, 1.6)];
                // Side by side where there is no height: a finger needs room.
                let (per, wide) = if flat { (4, 0.5 * (r - l) - 14.0 * u) } else { (7, r - l) };
                let step = ((bh - 190.0 * u) / per as f32).min(42.0 * u);
                let mut busy = false;
                let (l0, r0) = (l, r);
                for (i, (key, name, law, mut v, lo, hi)) in rows.into_iter().enumerate() {
                    let l = l0 + (i / per) as f32 * (wide + 28.0 * u);
                    let r = l + wide;
                    let cy = top + 72.0 * u + (i % per) as f32 * step;
                    p.text(l, cy + 5.0 * u, 13.0 * u, name, Align::Left, of(IVORY, if has(law) { 0.9 } else { 0.4 }));
                    if !has(law) { p.text(r, cy + 4.0 * u, 11.0 * u, &format!("领会「{}」之后", LAWS[law].name), Align::Right, of(BRASS, 0.45)); continue }
                    let rest = match key { "pow" => 2.0, "tw" => 1.0, _ => 0.0 };
                    if p.slider(id(key), l + 92.0 * u, cy, r - l - 146.0 * u, &mut v, lo, hi, Some(rest)) {
                        match key { "g" => q.g = m::exp(v), "pow" => q.power = v, "tw" => q.twist = v, "w" => q.w = v, "c" => q.c = m::exp(v), "hue" => { (q.hue, q.tint) = (v, if v > 0.0 { 1.0 } else { 0.0 }) } _ => q.life = m::exp(v) }
                    }
                    busy |= p.touch.held(id(key));
                    let s = match key { "g" => format!("{:.2}", q.g), "pow" => format!("{:.2}", q.power), "tw" => format!("{:.2}", q.twist), "w" => format!("{:.2}", q.w), "c" => format!("{:.2}", q.c), "hue" => format!("{:.0}°", q.hue * 360.0), _ => format!("{:.2}", q.life) };
                    p.text(r, cy + 4.5 * u, 11.5 * u, &s, Align::Right, of(BRASS, 0.9));
                }
                // The universe is made anew when the hand lets go.
                apply = !busy && self.rules != self.x.own.unwrap_or(Rules::home());
                let by = y + bh - 54.0 * u;
                let (l, r) = (l0, r0);
                if p.pill(id("words"), l, by, 0.48 * (r - l), 34.0 * u, "用一句话创世", false) { other = Some(true) }
                if p.pill(id("chance"), r - 0.48 * (r - l), by, 0.48 * (r - l), 34.0 * u, "随便去一个", false) { other = Some(false) }
            }
        }
        if p.orb(id("shut"), x + bw - 4.0 * u, y + 4.0 * u, 14.0 * u, Icon::Close, 0.0).clicked || p.touch.struck(Key::Escape) || p.touch.back { self.sheet = Sheet::None }
        let time = p.time;
        if note {
            let name = self.about().0;
            let c = self.here();
            if marks.iter().all(|m| m.code != c) { cx.profile.marks.insert(0, super::profile::Mark { name: format!("{name} · {}", length(self.x.d())), code: c }); cx.profile.marks.truncate(200); cx.keep() }
            cx.play(Kind::Bell, 0.8, 1.2);
        }
        if table && let Some(q) = &self.x.here.system { let (seed, rules, tier) = (q.seed, self.x.here.rules, cx.gov.tier); self.sheet = Sheet::None; self.keep(cx); go = Go::Push(Box::new(super::sandbox::Sandbox::found(seed, rules, tier))) }
        if share { let t = self.about().0; let l = cx.host.link(&self.here()); let ok = cx.host.share(&format!("掌中无限 · {t}"), &l); self.sheet = Sheet::None; self.say(if ok { "地址已经交到你手上，谁拿着它都能站到这里。" } else { "这台设备不让我把地址交出去。" }) }
        if let Some(i) = forget { cx.profile.marks.remove(i); cx.keep() }
        if let Some((a, era, other)) = open.and_then(|i| read(&marks[i].code)) {
            self.sheet = Sheet::None;
            // Within the same universe one flies there, anywhere else is a jump.
            if era.is_none() && a.seed == self.x.home && a.rules == self.x.own && a.path.ring == self.x.ring() && a.path.knot.is_some() { let t = self.small(); self.x.travel(a.path.clone(), Some(a.lg), t); self.way = None } else { go = Go::Swap(Box::new(self.onward(Explore::visit(&a, era, other)))) }
        }
        match other { Some(true) => cx.host.ask("用一句话创造一个宇宙", "", false), Some(false) => go = Go::Swap(Box::new(self.onward(Explore::born(hash::seed(time.to_bits(), self.x.home))))), None => {} }
        if apply { let mut a = self.x.address(); a.rules = (self.rules != Rules::home()).then_some(self.rules); a.path.star = a.path.star.filter(|_| true); let (loops, crossed) = (self.x.loops, self.x.crossed); self.x = Explorer::at(&a); (self.x.loops, self.x.crossed) = (loops, crossed); self.c.forget(cx.r); self.cores = quest::cores(self.x.home, self.x.own); cx.play(Kind::Boom, 0.4, 1.0) }
        let _ = solved;
        go
    }
    /// A new universe, seen from outside.
    pub fn born(seed: u64) -> Explore { let mut e = Explore::of(Explorer::new(seed, None)); e.say("又一片宇宙，在你掌中展开。"); e }

    // ---- sounds ----------------------------------------------------------------------------------------
    fn sounds(&mut self, cx: &mut Cx) {
        for c in self.c.beasts.cries() { if let Some(v) = self.hear(&c) { cx.sound.push(Cmd::Call(v)) } }
        self.ears -= cx.dt;
        if self.ears <= 0.0 { self.ears = 0.7; let n = self.weather(); if n != self.around { self.around = n; cx.sound.push(Cmd::Nature(n)) } }
        let lg = self.x.lg;
        cx.sound.push(Cmd::Dive { at: (-lg * 0.5) as f32, gain: (self.x.vel.abs() * 0.16).min(0.7) as f32 });
        self.sing -= cx.dt;
        if self.sing > 0.0 { return }
        self.sing = 0.4;
        // Worlds sing: the period of each orbit, lifted by octaves until it can be heard.
        let mut v = vec![];
        if let Some(s) = self.x.here.system.as_ref().filter(|_| matches!(self.stage, Stage::System | Stage::Planet)) {
            for q in self.c.sights(&self.x) {
                let Some(Where::Planet(i)) = q.path.body else { continue };
                let p = &s.planets[i as usize];
                let turn = (p.a * p.a * p.a).sqrt().max(1e-6);
                let f = 1.0 / turn;
                let f = 110.0 * m::pow(2.0, m::log2(f).rem_euclid(1.0) + if turn < 0.6 { 2.0 } else if turn < 12.0 { 1.0 } else { 0.0 });
                let near = (0.012 / (0.02 + q.at.len() / p.a.max(1e-3))).min(0.09);
                let pan = q.spot().map_or(0.0, |t| (t[0] / self.tan[0]).clamp(-1.0, 1.0) * 0.8);
                v.push(Tone { freq: f as f32, gain: near as f32, pan: pan as f32 });
            }
            v.sort_by(|a, b| b.gain.total_cmp(&a.gain));
            v.truncate(5);
        }
        cx.sound.push(Cmd::Choir(v));
    }
    /// What the air carries here: nothing where there is none, wind on open heights, leaves under
    /// trees, surf near the water, and at night whatever sings in warm grass.
    fn weather(&self) -> Nature {
        let (Some(l), Some(t)) = (&self.x.here.land, &self.x.feet) else { return Nature::default() };
        let air = (l.air.dense.min(2.0) / 1.2).min(1.0) * if self.x.pace == 0.0 { 0.0 } else { 1.0 };
        let lg = self.x.lg;
        if air < 0.02 || !(-1.5..=4.6).contains(&lg) { return Nature::default() }
        let high = smooth(((lg - 1.0) / 2.4) as f32);
        let near = 1.0 - smooth(((lg - 1.6) / 1.4) as f32);
        let (e, n) = (t.dir.any_perp(), t.dir.any_perp().cross(t.dir));
        let sun = beasts::sun_of(&self.x).dot(t.dir);
        let (mut green, mut trees, mut waves) = (0.0f64, 0.0f64, 0.0f64);
        let garden = l.climate == Climate::Garden;
        if garden || l.has_sea() {
            for i in 0..9 {
                let (s, c) = m::sincos(i as f64 * 2.4);
                let d = 26.0 * (i as f64).sqrt() * if i > 4 { 1.8 } else { 1.0 };
                let q = (t.dir + (e * c + n * s) * (d / l.radius)).norm();
                match inf_life::grove::soil(l, q, 4.0) { Some(q) => { green += q.green / 9.0; trees += q.trees / 9.0 } None if l.has_sea() && l.height(q, 4.0) < 0.5 => waves = waves.max(1.0 - 0.10 * i as f64), None => {} }
            }
        }
        // Small singers beat their wings the faster the warmer it is: Dolbear counted them in 1897.
        let warm = l.temp - 273.0;
        let beat = ((4.0 * (warm * 1.8 + 32.0 - 50.0) + 40.0) / 60.0).clamp(0.0, 7.0);
        let night = 1.0 - smooth(((sun + 0.10) / 0.22) as f32);
        Nature { wind: air as f32 * (0.35 + 0.65 * high) * (1.0 - 0.45 * trees as f32), leaves: air as f32 * near * trees as f32, waves: near * waves as f32, grass: if garden && beat > 0.6 { near * (0.15 + 0.85 * night) * green as f32 } else { 0.0 }, beat: beat as f32 }
    }
    fn music(&self) -> Cmd {
        let c = self.x.here.land.as_ref().map(|l| l.climate);
        let (root, scale, bright, gain) = match self.stage {
            Stage::Web => (41.2, 4, 0.45, 0.55), Stage::Galaxy => (49.0, 0, 0.5, 0.5), Stage::Stars => (55.0, 2, 0.35, 0.45), Stage::System => (65.4, 0, 0.4, 0.4),
            Stage::Planet | Stage::Ground => match c { Some(Climate::Garden) => (73.4, 0, 0.55, 0.42), Some(Climate::Ice) => (82.4, 2, 0.6, 0.4), Some(Climate::Lava | Climate::Steam) => (61.7, 3, 0.35, 0.45), _ => (69.3, 1, 0.4, 0.42) },
            Stage::Crystal => (98.0, 5, 0.7, 0.4), Stage::Atom => (82.4, 2, 0.5, 0.42), Stage::Core => (36.7, 3, 0.3, 0.6),
        };
        Cmd::Pad { root, scale, bright, gain }
    }
}
/// A small golden stone.
pub(super) fn gem(p: &mut Pen, x: f32, y: f32, r: f32, a: f32) {
    p.ui.glow(x, y, r * 3.4, of(BRASS, 0.45 * a));
    let c = of([1.0, 0.86, 0.56], a);
    for k in 0..5 { let s = r * (1.0 - k as f32 * 0.2); p.ui.line(x, y - s, x + s, y, 1.2, c); p.ui.line(x + s, y, x, y + s, 1.2, c); p.ui.line(x, y + s, x - s, y, 1.2, c); p.ui.line(x - s, y, x, y - s, 1.2, c) }
}
pub(super) fn read(c: &str) -> Option<(Address, Option<Era>, Option<Era>)> {
    let s = Save::from_code(c, &[]).ok()?;
    if s.kind != Kept::World { return None }
    let main = s.get::<Era>(b"FOLK").ok()?;
    let alt = s.get::<Era>(b"FORK").ok()?;
    if main.as_ref().is_some_and(|a| !a.sane())
        || alt.as_ref().is_some_and(|b| !b.sane() || main.as_ref().is_none_or(|a| a.world != b.world)) {
        return None
    }
    Some((s.get::<Address>(b"ADDR").ok()?.filter(|a| a.sane())?, main, alt))
}

impl Screen for Explore {
    fn name(&self) -> &'static str { "explore" }
    fn chapter(&self) -> String {
        if self.day.as_ref().is_some_and(|d|d.open) {"dayfall"}
        else if let Some(g) = &self.glass { g.chapter() }
        else if self.delivery.is_some() { "letter" }
        else if self.here_in_town().is_some() { "city" }
        else { "land" }.into()
    }
    fn checkpoint(&self) -> Option<&'static str> { if self.survey || self.delivery.is_some() {None} else {Some("explore")} }
    fn peek(&self) -> String {
        let p = &self.x.here.path;
        let surface=self.x.here.land.as_ref().map_or(0,|l|l.seed);
        let stance = self.x.feet.zip(self.x.here.land.as_ref()).map_or([0.; 6], |(f, l)| {
            let q = f.dir * l.radius;
            [q.x, q.y, q.z, f.fwd.x, f.fwd.y, f.fwd.z]
        });
        let water = self.x.here.tide(self.x.years).zip(self.x.feet).map(|(t,f)| t.height(f.dir)).unwrap_or_default();
        format!("{{\"surface\":\"{surface:016x}\",\"streaming\":{:?},\"stance\":{stance:?},\"tide\":{water:.5},\"beacon\":{},\"ring\":{},\"lg\":{:.4},\"stage\":\"{}\",\"name\":\"{}\",\"flying\":{},\"following\":{},\"landing\":{},\"solid\":{},\"feet\":{},\"loops\":{},\"crossed\":{},\"knot\":{},\"star\":{},\"body\":{},\"years\":{:.6},{},{}}}", self.c.streaming(), self.c.beacon_lit, self.x.ring(), self.x.lg, self.stage.name(), self.about().0, self.x.goal.is_some(), self.way.is_some(), self.x.landing, self.c.solid, self.x.feet.is_some(), self.x.loops, self.x.crossed, p.knot.is_some(), p.star.is_some(), p.body.is_some(), self.x.years, self.about_beasts(), self.about_folk() + self.glass.as_deref().map_or_else(String::new,glass::Scope::peek).as_str() + &self.day.as_ref().map_or_else(String::new,|d|d.peek(&self.x)))
    }
    fn hide(&mut self, cx: &mut Cx) { if let Some(d)=&mut self.day {d.run=false} self.keep(cx) }
    fn probe(&mut self, cx: &mut Cx, what: &str) -> bool {
        // `be:3` becomes the nearest animal with that way of life.
        let Some(k) = what.strip_prefix("be:").and_then(|k| k.parse::<u8>().ok()) else { return false };
        let (Some(h), Some(f)) = (&self.c.beasts.herd, &self.x.feet) else { return false };
        let me = h.map(f.dir);
        let Some(id) = h.beasts.iter().filter(|b| h.habits[b.kind as usize].role as u8 == k && b.grown > 0.8 && b.mood != Mood::Dead).min_by(|a, b| { let d = |p: [f64; 2]| (p[0] - me[0]).hypot(p[1] - me[1]); d(a.at).total_cmp(&d(b.at)) }).map(|b| b.id) else { return false };
        self.become_it(cx, id);
        true
    }
    fn back(&mut self, cx: &mut Cx, r: &Reply) {
        self.heard = false;
        self.c.lent();
        if let Reply::Ancestor(q) = r
            && self.pet.as_ref().is_some_and(|p| (p.id,p.kind) == (q.id,q.kind))
            && self.x.here.land.as_ref().is_some_and(|l| l.seed == q.seed)
            && self.c.beasts.borrow(cx.r, q.id, q.kind, q.body, q.generation, q.source)
        {
            self.become_it(cx, q.id);
        }
    }
    fn done(&mut self, cx: &mut Cx, id: u64, d: &mut Done) -> bool { self.c.done(&mut self.x, cx.r, id, d) }
    fn event(&mut self, cx: &mut Cx, e: &Event) { if let Event::Text(Some(s)) = e && !s.trim().is_empty() { let seed = poem::seed_from_text(s.trim()) as u64; self.keep(cx); *self = self.onward(Explore::born(seed)) } }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if cx.profile.gyro && cx.host.caps().motion { cx.touch.motion.watch(super::motion::SPIN); }
        let ty = if cx.h > cx.w { 0.62 } else { 0.42 };
        self.tan = [ty * (cx.w / cx.h) as f64, ty];
        let (dt, tan) = (cx.dt as f64, self.tan);
        self.open += cx.dt;
        self.since += cx.dt;
        if !self.heard { self.heard = true; cx.sound.push(self.music()); cx.sound.push(Cmd::Space(0.9)); cx.gov.reset() }
        // ---- the hand moves the traveller ----
        let mut tap = None;
        if let Some(d) = &mut self.day {d.tick(&mut self.x,cx.dt);}
        let observing=self.day.as_ref().is_some_and(|d|d.open);
        let mut s = if !observing && self.glass.is_none() && self.sheet == Sheet::None { self.hands(cx, &mut tap) } else { Steer::default() };
        if self.delivery.is_some() {
            // Pinching also imparts inertia directly in hands(). Keep the
            // player on the ground while a delivery is in progress.
            self.x.vel=0.;
            s=Steer{walk:s.walk,look:s.look,..Default::default()};
            tap=None;
        }
        if self.open < 0.4 { s.push = 0.0 }
        if let Some((at, px)) = tap && !self.riding() { self.point(cx, at, px) }
        if let Some(mut instrument) = self.glass.take() {
            instrument.sync(self,cx.dt);
            self.glass=Some(instrument);
        }
        self.drive(cx, &s);
        self.x.step(dt, &s);
        // Animals live at the pace of their world, as far as a machine can follow.
        self.c.live(&self.x, if self.will.back { -2.0 * dt } else { dt * self.x.pace.clamp(-4.0, 6.0) });
        self.c.beasts.follow(&mut self.x, dt);
        if self.c.beasts.ride.as_ref().is_some_and(|r| r.gone > 12.0) { self.leave_it(cx) }
        if self.pet.is_some() && self.stage != Stage::Ground { self.pet = None }
        self.grow(cx);
        if let Some(c) = self.way.clone() && self.x.goal.is_none() && self.x.route.is_empty() { if c.path.ring != self.x.ring() || self.x.lg > LW - 0.5 && c.path.knot.is_some() { let l = c.path.spot.is_some(); self.seek(c); self.x.landing = l } else { self.way = None } }
        // An atom that has swallowed light sways between two states and gives it back.
        if let Some(t) = &mut self.photon {
            let was = *t;
            *t += cx.dt;
            self.c.atom.mix = (smooth(*t / 0.35) * (1.0 - smooth((*t - 1.5) / 0.9))) as f64 * 0.62;
            self.c.atom.phase += dt * 7.0;
            if was < 1.6 && *t >= 1.6 { cx.play(Kind::Bell, 0.7, (700.0 / self.x.here.grain.light().max(80.0)).clamp(0.5, 3.0) as f32) }
            if *t > 2.6 { self.photon = None }
        }
        // ---- what that changes ----
        let stage = self.x.stage();
        if stage != self.stage {
            self.stage = stage;
            self.since = 0.0;
            cx.sound.push(self.music());
            if stage != Stage::Atom { self.photon = None; self.c.atom.mix = 0.0 }
            self.said.retain(|s| s.2.is_none());
            if self.glass.is_none() && cx.profile.once(8 + stage as u8) { cx.keep(); self.said.push((WORDS[stage as usize].into(), 0.0, Some(stage))) }
        }
        if self.x.loops > self.loops {
            self.loops = self.x.loops;
            cx.profile.loops += 1;
            cx.keep();
            cx.play(Kind::Goal, 1.0, 1.0);
            self.say("三重宇宙之后，你回到了出发的地方。\n最小的里面，就是最大的。");
        }
        // Who is already falling need not be told how.
        if self.x.vel.abs() > 1.2 && let Some(s) = self.said.first_mut() && s.2.is_none() && s.1 > 0.6 { s.1 += cx.dt * 6.0 }
        self.recall(cx);
        if self.glass.is_none() && self.delivery.is_none() && !self.riding() && self.pet.is_none() {
        if self.stage == Stage::Planet && self.since > 1.5 && self.said.is_empty() && self.peopled() && cx.profile.once(26) { cx.keep(); self.say("这里有人。\n轻点「年」，看他们从哪里来，往哪里去。") }
        if self.here_in_town().is_some() && !self.dial.open && self.said.is_empty() && self.subject.is_none()
            && self.c.wild.town.as_ref().is_some_and(|v| v.plan.homes > 0) && cx.profile.once(28) {
            cx.keep(); self.say("轻点房屋或行人，听听这座城的故事。\n打开「城史」，看它怎样变成今天的样子。")
        }
        if self.dial.open && cx.profile.once(27) {
            cx.keep();
            self.said.clear();
            self.say(if self.here_in_town().is_some() {
                "拖动曲线，让街道回到从前。\n按「留征兆」，改写这座城的历史。"
            } else { "拖动曲线，回看他们的历史。\n轻点大地，选择留下征兆的地方。" })
        }
        if self.open > 1.6 && cx.profile.once(0) { cx.keep(); self.say("双指张开，落进去。\n也可以按住右边的尺。"); self.say("金色的光是路标。轻点它，它会带你去。") }
        if self.stage == Stage::Ground && self.x.lg < 1.2 && self.x.seed.is_some() && self.since > 5.0 && cx.profile.once(1) { cx.keep(); self.say("左手行走，右手环视。\n脚边的晶体，是通往更小世界的路。") }
        if self.stage == Stage::Ground && self.x.lg < 1.6 && self.since > 14.0 && self.said.is_empty() && self.c.beasts.seen.len() > 2 && cx.profile.once(20) { cx.keep(); self.say("站着不动，它们会慢慢不再怕你。\n轻点一只，看它是怎样变成这样的。") }
        }
        self.kept += cx.dt;
        // A sign or a switch is a save point, even if its history is still being
        // calculated. A continuous slide along the curve writes only on release.
        if self.kept > 20.0 || (self.c.folk.changed && !self.dial.run && !cx.touch.held(id("years"))) { self.keep(cx) }
        self.sounds(cx);
        let tier = cx.gov.tier;
        { let Cx { r, host, next_task, .. } = cx; self.c.tend(&mut self.x, r, tier, tan, &mut |t| { **next_task += 1; host.submit(**next_task, t); **next_task }) }

        // ---- the interface ----
        let mut go = Go::Stay;
        let next = self.next(cx);
        let laws = |l: usize, cx: &Cx| quest::known(l, &|s| cx.profile.has(s).is_some());
        let time = laws(2, cx);
        let (title, facts) = self.about();
        let riding = self.riding();
        let (mut become_, mut leave) = (None, false);
        let sheet = self.sheet != Sheet::None;
        let here=self.here_in_town();
        if let Some(mut instrument)=self.glass.take() {
            if let Some(next)=instrument.frame(self,cx) {
                self.glass=Some(instrument);
                go=next;
            }
        } else if let Some(m)=&mut self.delivery {
            go=m.frame(cx,&mut self.c,&mut self.x,here);
        } else if let Some(d)=self.day.as_mut().filter(|d|d.open) {
            go=d.frame(cx,&self.x,self.c.solid);
        } else if !self.photo {
            let mut p = cx.pen();
            let (w, h, u) = (p.w, p.h, p.u);
            let [sl, st, sr, sb] = p.safe;
            let tall = p.portrait();
            let a = smooth((self.open - 0.3) / 0.8) * if sheet { 0.25 } else { 1.0 };
            p.ui.alpha = a;
            p.ui.grad(0.0, 0.0, w, 104.0 * u, 0.0, of(INK, 0.50), of(INK, 0.0));
            let me = self.who();
            let body = self.c.beasts.ancestor().map(|[age,slot]| format!("第{age}世 · {slot}号"));
            let (over, head, under) = me.as_ref().map_or((self.stage.name(), &title, &facts), |m| (body.as_deref().unwrap_or("你现在是"), &m.0, &m.1));
            p.spaced(0.5 * w, st + 24.0 * u, 10.5 * u, 0.5, over, Align::Center, of(BRASS, 0.9));
            p.spaced(0.5 * w, st + 47.0 * u, 19.0 * u, 0.12, head, Align::Center, of(IVORY, 1.0));
            p.text(0.5 * w, st + 67.0 * u, 11.5 * u, under, Align::Center, of(IVORY, 0.68));
            if !riding { self.ruler(&mut p, next.as_ref()) }
            self.gem = [[-1e3;2];2];
            if let Some(c) = &next && !sheet && !riding && !self.dial.open && self.subject.is_none() && let Some(g) = self.guide(&mut p, c) { go = g }
            self.names(&mut p);
            self.annals(&mut p, sheet);
            if !sheet && !self.clock && let Some(paper) = self.street(&mut p) { go = Go::Push(Box::new(super::studio::Studio::guest(paper))) }
            if !sheet { become_ = self.card(&mut p, &mut go); leave = self.body(&mut p) }
            // ---- time ----
            let (cx0, cy0) = (sl + 32.0 * u, h - sb - 34.0 * u);
            let still = self.x.pace == 0.0;
            if self.dial.room > 0.0 { self.clock = false }
            // Who lives here, and since when.
            if self.peopled() && self.dial.room <= 0.0 && !sheet && p.sign(id("annals-on"), cx0 + 46.0 * u, cy0, 18.0 * u, "年", 0.0).clicked { self.dial.begin(); self.clock = false; self.pet = None; self.subject = None }
            if self.dial.room <= 0.0 && p.orb(id("time"), cx0, cy0, 18.0 * u, if still { Icon::Play } else { Icon::Hourglass }, ((self.x.pace - 1.0).abs() / 8.0) as f32).clicked { self.clock = !self.clock; self.subject = None }
            let k = { let dt = p.dt; p.touch.ease(id("clock"), if self.clock { 1.0 } else { 0.0 }, 12.0, dt) };
            let bw = if tall { w - 150.0 * u } else { 0.34 * w };
            if k > 0.01 {
                p.ui.alpha = a * k;
                let x0 = cx0 + if self.peopled() { 86.0 } else { 40.0 } * u;
                p.ui.shade(x0 - 20.0 * u, cy0 - 34.0 * u, bw + 40.0 * u, 60.0 * u, 20.0 * u, 16.0 * u, of(INK, 0.55));
                let far = if time { 64.0 } else { 8.0 };
                // Small speeds get as much room as great ones.
                let bend = |v: f64| v.signum() * (v.abs() + 1.0).ln() / (far + 1.0f64).ln();
                let mut v = bend(self.x.pace);
                if p.slider(id("pace"), x0, cy0 + 4.0 * u, bw, &mut v, if time { -1.0 } else { 0.0 }, 1.0, Some(bend(1.0))) { let q = v.signum() * (((far + 1.0).ln() * v.abs()).exp() - 1.0); self.x.pace = if v == bend(1.0) { 1.0 } else if q.abs() < 0.12 { 0.0 } else { q } }
                let word = if self.x.pace == 0.0 { "时间静止".into() } else { format!("一秒 = {}", span(self.x.rate())) };
                p.text(x0 + 0.5 * bw, cy0 - 14.0 * u, 11.5 * u, &word, Align::Center, of(BRASS, 0.95));
                p.ui.alpha = a;
            }
            // ---- buttons ----
            if p.orb(id("back"), sl + 30.0 * u, st + 32.0 * u, 18.0 * u, Icon::Back, 0.0).clicked || (!sheet && (p.touch.struck(Key::Escape) || p.touch.back)) {
                if self.dial.open { self.dial.close() } else if riding { leave = true } else if self.subject.take().is_none() { go = Go::Pop(Reply::Left) }
            }
            if p.orb(id("menu"), w - sr - 30.0 * u, st + 32.0 * u, 18.0 * u, Icon::Rings, 0.0).clicked { self.sheet = Sheet::Laws }
            if !sheet && !riding && !self.clock && self.dial.room<=0. && !self.dial.open && self.subject.is_none() && self.pet.is_none() && self.way.is_none()
                && let Some(d)=&mut self.day && d.can_open(&self.x)
                && p.sign(id("sun-open"),sl+30.*u,st+78.*u,19.*u,"日",0.0).clicked {
                    d.activate(); self.spin=[0.;2];self.pull=0.;self.stick=None;
            }
            if p.orb(id("photo"), w - sr - 30.0 * u, st + 78.0 * u, 14.0 * u, Icon::Eye, 0.0).clicked { self.photo = true }
            if let Some((_, b)) = self.stick {
                let q = p.touch.free().find(|q| self.stick.is_some_and(|s| s.0 == q.id)).map_or(b, |q| q.pos);
                let d = [q[0] - b[0], q[1] - b[1]];
                let l = d[0].hypot(d[1]).max(1e-3);
                let r = 50.0 * u;
                p.ui.ring(b[0], b[1], r, 1.0, of(IVORY, 0.28));
                p.ui.disc(b[0] + d[0] / l * l.min(r), b[1] + d[1] / l * l.min(r), 17.0 * u, of(BRASS, 0.45));
            }
            if let Some((at, t)) = &mut self.ping { *t += p.dt; let k = *t / 0.6; p.ui.ring(at[0], at[1], 8.0 * u + 26.0 * u * smooth(k), 1.4, of(BRASS, 0.9 * (1.0 - k).max(0.0))); if k >= 1.0 { self.ping = None } }
            if let Some(t) = self.photon && (1.5..2.6).contains(&t) { let c = atom::wavelength(self.x.here.grain.light()); let k = (t - 1.5) / 1.1; let l = c.iter().cloned().fold(0.05, f32::max); p.ui.ring(0.5 * w, 0.5 * h, k * 0.7 * h, 3.0 * u, of(if l > 0.1 { c.map(|v| v / l) } else { [0.7, 0.6, 1.0] }, 0.8 * (1.0 - k))) }
            if !sheet && self.subject.is_none() && self.dial.pick.is_none() && let Some((s, t, _)) = self.said.first_mut() {
                *t += p.dt;
                let stay = 2.2 + 0.13 * s.chars().count() as f32;
                let k = swell(*t, 0.5, stay, 0.7);
                let (px, max) = if self.dial.room > 0.0 { (14.5 * u, w - sl - sr - 74.0 * u) } else { (15.5 * u, w - sl - sr - 120.0 * u) };
                let extra = p.lines(s, px, max).saturating_sub(1) as f32 * 1.7 * px;
                let bottom = if self.dial.room > 0.0 { self.dial.room + 34.0 * u } else if tall { 146.0 * u } else { 76.0 * u };
                let y = h - sb - bottom - extra;
                if y > st + 83.0 * u { p.caption(0.5 * (w + sl - sr), y, px, max, s, k); }
                if *t > stay + 1.2 { self.said.remove(0); }
            }
            p.ui.alpha = 1.0;
        }
        if let Some(i) = become_ { self.become_it(cx, i) }
        if leave { self.leave_it(cx) }
        if let Go::Push(q) = &go && q.name() == "chamber" && let Some(c) = &next { let v: Vec<String> = cx.profile.solved.iter().map(|s| s.id.clone()).collect(); self.keep(cx); go = self.enter(c.law, &v) }
        if sheet { let g = self.sheets(cx); if !matches!(g, Go::Stay) { go = g } }
        if self.flash > 0.0 { self.flash -= cx.dt * 2.2; let f = self.flash.max(0.0); let (w, h) = (cx.w, cx.h); cx.r.ui().rect(-2.0, -2.0, w + 4.0, h + 4.0, 0.0, of(IVORY, 0.8 * f * f)) }
        if matches!(go, Go::Pop(_) | Go::Swap(_)) || matches!(&go, Go::Push(doc) if doc.name() == "studio") { self.keep(cx); cx.sound.push(Cmd::Choir(vec![])); cx.sound.push(Cmd::Dive { at: 0.0, gain: 0.0 }); cx.sound.push(Cmd::Nature(Nature::default())); self.around = Nature::default() }
        // ---- the picture ----
        let warm = smooth(self.open / 0.9);
        let calm = cx.profile.calm;
        let t = cx.time;
        // A step without a picture (between two touches of the same frame) is no moment for a photo.
        let photo = self.photo && cx.draw;
        if photo {
            cx.photo(format!("掌中无限-{title}"));
            // Only the world, and a line that says where it was taken.
            let mut p = cx.pen();
            let (w, h, u) = (p.w, p.h, p.u);
            p.ui.clear();
            p.ui.grad(0.0, h - 90.0 * u, w, 90.0 * u, 0.0, of(INK, 0.0), of(INK, 0.6));
            p.spaced(0.5 * w, h - 38.0 * u, 15.0 * u, 0.2, &title, Align::Center, of(IVORY, 0.95));
            p.spaced(0.5 * w, h - 19.0 * u, 9.5 * u, 0.3, &format!("掌中无限 · {}", length(self.x.d())), Align::Center, of(BRASS, 0.9));
        }
        let (mut layers, mut look) = self.c.layers(&self.x, cx.r, tier, tan, t);
        if observing && let Some(d)=&self.day {d.aim(&mut layers,&mut look,cx.w,cx.h);}
        look.exposure *= warm;
        // Time that runs backwards looks and sounds like it.
        if self.will.back != self.undone { self.undone = self.will.back; cx.sound.push(Cmd::Back(if self.undone { 1.0 } else { 0.0 })) }
        if self.will.back { (look.fringe, look.color) = (look.fringe + 0.7, look.color * 0.55) }
        if calm { (look.warp, look.fringe) = (0.0, 0.0) }
        look.time = t as f32;
        cx.show(&layers, Look { ..look }, false);
        if photo { self.photo = false; self.flash = 1.0; cx.play(Kind::Tick, 1.0, 1.6) }
        let _ = AU;
        go
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_life::folk::Sign;

    #[test]
    fn approaching_a_law_at_eye_level_still_has_a_walk_and_a_turn() {
        let target = quest::cores(6, None)[0].clone();
        let mut address = Explorer::new(6, None).address();
        address.path = target.path.clone();
        address.lg = target.lg;
        address.fwd = address.path.spot.unwrap().cross(V3::Y).norm();
        for dt in [1. / 60., 1. / 30., 0.1] {
            let mut scene = Explore::of(Explorer::at(&address));
            scene.seek(target.clone());
            let x = &mut scene.x;
            x.step(dt, &Steer::default());
            assert!(x.goal.is_none() && x.landing);
            for _ in 0..300 {
                if !x.landing { break }
                x.step(dt, &Steer::default());
            }
            let v = x.toward(&target.path).unwrap();
            assert!(!x.landing && x.feet.is_some());
            assert!((8.0..9.0).contains(&v.len()) && v.z > 8.);
            assert!(v.x.abs() < 0.25 * v.z && v.y.abs() < 0.25 * v.z);
        }
    }

    #[test]
    fn a_detour_keeps_its_save_boundary_across_jumps() {
        let own = Explore::born(10);
        let visit = Explore::outing(Explorer::new(12, None), "岸");
        let elsewhere = visit.onward(Explore::born(11));
        assert!(elsewhere.checkpoint().is_none());
        let mark = || Explore::visit(&own.x.address(), None, None);
        assert!(elsewhere.onward(mark()).checkpoint().is_none());
        assert_eq!(own.onward(mark()).checkpoint(), Some("explore"));
    }
    #[test] fn old_addresses_and_both_sides_of_a_fork() {
        let mut a = Explorer::new(7,None).address();
        a.path = cradle(7,&Rules::home());
        a.lg = 0.23;
        let world = Place::new(7,None,a.path.clone()).land.unwrap().seed;
        let plain = Era { world, year: 5665.0, signs: vec![] };
        let hit = Era { signs: vec![Sign { year:plain.year,place:0,kind:4 }], ..plain.clone() };
        assert_eq!(read(&code(&a,None)),Some((a.clone(),None,None)));
        assert_eq!(read(&code(&a,Some(&plain))),Some((a.clone(),Some(plain.clone()),None)));
        let link = address(&a,Some(&hit),Some(&plain));
        let (where_,e,b) = read(&link).unwrap();
        assert_eq!(a,where_);
        assert_eq!(Explore::visit(&where_,e,b).guest, Some((hit.clone(),Some(plain.clone()))));
        // An unrelated world in a stray chunk cannot overwrite the one in focus.
        let foreign = Era { world:world.wrapping_add(1),..hit.clone() };
        assert!(Explore::visit(&a,Some(foreign.clone()),None).guest.is_none());
        assert_eq!(Explore::visit(&a,Some(hit.clone()),Some(foreign)).guest,Some((hit,None)));
    }
}
