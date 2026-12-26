//! A universe with a will of its own: beside the laws of physics stand those its owner has written.
//!
//! The program is part of the state. It is copied, saved and turned back in time together with the
//! stars, so a game written in five lines can be rewound, forked and sent as a link like
//! everything else.

use super::{Tool, scenes::Unit};
use inf_core::{Codec, DecodeError, Reader, V3, V4, Writer, codec_struct, hash, m, v4};
use inf_physics::{cosmos::*, force::{Force, ForceTable}};
use inf_script::{Api, Fault, Heap, Host, Machine, Program, Value, compile, vm::{num, vector}};
use std::{cell::RefCell, ops::Deref, sync::Arc};

/// What a finger does to a universe that listens: 0 taps, 1 holds, 2 lets go. 3 lies on the little
/// screen and 4 has just come down on it; there `at` counts in dots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finger { pub what: u8, pub at: V4, /** Where it came down. */ pub from: V4, /** The body under it, or 0. */ pub on: u32 }
codec_struct!(Finger { what, at, from, on });
/// A new program, told as what has changed in the old one: so many bytes of its beginning and its
/// end stay as they are. Turning a number while the world runs then costs a few bytes each time.
#[derive(Clone, Debug, PartialEq)]
pub struct Scroll { pub head: u32, pub tail: u32, pub text: String, /** It goes on with the memory of the one before. */ pub go_on: bool }
codec_struct!(Scroll { head, tail, text, go_on });
impl Scroll {
    pub fn new(old: &str, new: &str, go_on: bool) -> Scroll {
        let mut a = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
        while !old.is_char_boundary(a) || !new.is_char_boundary(a) { a -= 1 }
        let mut z = old[a..].bytes().rev().zip(new[a..].bytes().rev()).take_while(|(a, b)| a == b).count();
        while !old.is_char_boundary(old.len() - z) || !new.is_char_boundary(new.len() - z) { z -= 1 }
        Scroll { head: a as u32, tail: z as u32, text: new[a..new.len() - z].into(), go_on }
    }
    /// The new program, unless this belongs to another old one.
    pub fn read(&self, old: &str) -> Option<String> {
        let (a, z) = (self.head as usize, old.len().checked_sub(self.tail as usize)?);
        if a > z || a + self.text.len() + self.tail as usize > 64 << 10 { return None }
        Some([old.get(..a)?, &self.text, old.get(z..)?].concat())
    }
}

/// Everything that comes from outside in one tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn { pub matter: Input, pub fingers: Vec<Finger>, pub law: Option<Scroll>, /** Which way is down, when the device was turned. */ pub lean: Option<V3> }
impl Turn { pub fn of(cmd: Cmd) -> Turn { Turn { matter: Input { dt: 0.0, cmds: vec![cmd] }, ..Turn::default() } } }
impl Codec for Turn {
    fn enc(&self, w: &mut Writer) {
        w.u8(!self.fingers.is_empty() as u8 | (self.law.is_some() as u8) << 1 | (self.lean.is_some() as u8) << 2);
        self.matter.enc(w);
        if !self.fingers.is_empty() { self.fingers.enc(w) }
        if let Some(l) = &self.law { l.enc(w) }
        if let Some(l) = &self.lean { l.enc(w) }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        let k = r.u8()?;
        Ok(Turn { matter: Codec::dec(r)?, fingers: if k & 1 != 0 { Codec::dec(r)? } else { vec![] }, law: if k & 2 != 0 { Some(Codec::dec(r)?) } else { None }, lean: if k & 4 != 0 { Some(Codec::dec(r)?) } else { None } })
    }
}

/// Something a program draws into space.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark { Word { at: V4, text: String, tint: u8 }, Line { from: V4, to: V4, tint: u8 }, Ring { at: V4, radius: f64, tint: u8 } }
impl Codec for Mark {
    fn enc(&self, w: &mut Writer) { match self { Mark::Word { at, text, tint } => { w.u8(0); at.enc(w); w.str(text); w.u8(*tint) } Mark::Line { from, to, tint } => { w.u8(1); from.enc(w); to.enc(w); w.u8(*tint) } Mark::Ring { at, radius, tint } => { w.u8(2); at.enc(w); w.f64(*radius); w.u8(*tint) } } }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> { Ok(match r.u8()? { 0 => Mark::Word { at: V4::dec(r)?, text: r.str()?, tint: r.u8()? }, 1 => Mark::Line { from: V4::dec(r)?, to: V4::dec(r)?, tint: r.u8()? }, 2 => Mark::Ring { at: V4::dec(r)?, radius: r.finite()?, tint: r.u8()? }, _ => return Err(DecodeError::BadValue("标记")) }) }
}
/// What a program wants to be seen. `notes` and `buzz` last for one tick only.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Show { pub title: Option<String>, pub marks: Vec<Mark>, /** Won or lost, and what it says. */ pub over: Option<(bool, String)>, /** What to look at, how far around it, and from how many degrees above. */ pub look: Option<(V4, Option<f64>, Option<f64>)>, pub notes: Vec<(f64, f64)>, pub buzz: u32 }

/// The laws of a program that the universe calls by itself.
#[derive(Clone, Copy, Debug, Default)]
struct Calls { tick: Option<u32>, tap: Option<u32>, hold: Option<u32>, lift: Option<u32>, dots: Option<u32>, hit: Option<u32>, force: Option<u32> }
/// A program ready to run.
#[derive(Debug)]
pub struct Law { pub program: Program, calls: Calls, begins: Vec<String>, /** Whether it asks how the device is held. */ pub leans: bool }
impl Law {
    pub fn read(text: &str) -> Result<Law, Fault> {
        let program = compile(text, API)?;
        let f = |n: [&str; 2]| n.iter().find_map(|n| program.find(n));
        let calls = Calls { tick: f(["每刻", "tick"]), tap: f(["触碰", "tap"]), hold: f(["按住", "hold"]), lift: f(["松开", "lift"]), dots: f(["触屏", "press"]), hit: f(["相撞", "hit"]), force: f(["引力", "gravity"]) };
        let lean = API.iter().position(|a| a.word == "lean").unwrap() as u16;
        let leans = program.code.iter().any(|o| matches!(o, inf_script::compile::Op::Host { f, .. } if *f == lean));
        Ok(Law { begins: program.beginning(), program, calls, leans })
    }
    /// Whether a single finger belongs to the program and not to the camera.
    pub fn takes_finger(&self) -> bool { self.calls.hold.is_some() || self.calls.lift.is_some() }
    pub fn takes_tap(&self) -> bool { self.calls.tap.is_some() }
    pub fn takes_dots(&self) -> bool { self.calls.dots.is_some() }
    /// Whether both leave the same world behind before their first moment.
    pub fn starts_like(&self, other: &Law) -> bool { self.calls.force.is_some() == other.calls.force.is_some() && self.begins == other.begins }
}
/// The name and the sentence that a program gives itself in its first line: `// 名字：一句话`.
pub fn title(text: &str) -> (&str, &str) { let l = text.trim_start().lines().next().and_then(|l| l.strip_prefix("//")).map_or("", |l| l.trim()); l.split_once(['：', ':']).map_or((l, ""), |(a, b)| (a.trim(), b.trim())) }
/// A program at work.
#[derive(Clone, Debug)]
pub struct Mind { pub law: Arc<Law>, pub machine: Machine, /** Seconds since it began, at the pace of the scene. */ pub time: f64, pub ticks: u64, /** The tick of the universe at which it began. */ pub since: u64, pub show: Show, pub(super) lean: V3 }

#[derive(Clone, Debug)]
pub struct Realm {
    pub cosmos: Cosmos, pub mind: Option<Mind>,
    /// Ticks since the beginning.
    pub age: u64,
    /// What a program calls one: a tenth of the way from the middle to the nearest edge of the first view.
    pub step: f64, /** Units of time in a second. */ pub rate: f64, pub unit: Unit,
}
impl Deref for Realm { type Target = Cosmos; fn deref(&self) -> &Cosmos { &self.cosmos } }

impl Realm {
    pub fn new(cosmos: Cosmos, far: f64, rate: f64, unit: Unit) -> Realm { Realm { cosmos, mind: None, age: 0, step: far * 0.04, rate, unit } }
    fn begin(&mut self, s: &Scroll) {
        let old = self.mind.take();
        let Some(text) = s.read(old.as_ref().map_or("", |m| &m.law.program.source)) else { self.mind = old; return };
        if text.trim().is_empty() { self.mend(); return }
        let law = match old.as_ref().filter(|m| m.law.program.source == text) { Some(m) => m.law.clone(), None => match Law::read(&text) { Ok(l) => Arc::new(l), Err(_) => { self.mind = old; return } } };
        let keep = old.filter(|m| s.go_on && m.machine.broken.is_none() && m.law.program.globals == law.program.globals);
        let fresh = keep.is_none();
        let mut m = match keep { Some(m) => Mind { law, ..m }, None => Mind { machine: Machine::new(&law.program, hash::seed(self.age, self.cosmos.rng.state)), law, time: 0.0, ticks: 0, since: self.age, show: Show::default(), lean: V3::ZERO } };
        // Whoever writes a law of gravity gets it, over all distances at once. It may need names of
        // the top level, and the top level may already ask for orbits: so once in a dream, then in earnest.
        if m.law.calls.force.is_some() {
            let mut d = m.clone();
            if fresh { d.with(&mut self.clone(), |mc, p, h| { mc.refresh(); mc.begin(p, h) }) }
            if d.machine.broken.is_none() {
                let t = d.pull(self.step);
                if d.machine.broken.is_some() { m.machine.broken = d.machine.broken } else { self.cosmos.laws.force = Force::Custom { text: "律".into(), table: Arc::new(t), made: true } }
            }
        }
        if fresh { m.with(self, |mc, p, h| { mc.refresh(); mc.begin(p, h) }) }
        self.mind = Some(m);
        self.mend();
    }
    /// A law of force that came without its table gets it back from the program that wrote it.
    fn mend(&mut self) {
        if let Force::Custom { table, made: true, .. } = &self.cosmos.laws.force {
            if let Some(m) = self.mind.as_mut().filter(|m| m.law.calls.force.is_some()) { if table.is_empty() { let t = m.pull(self.step); self.cosmos.laws.force = Force::Custom { text: "律".into(), table: Arc::new(t), made: true } } }
            else { self.cosmos.laws.force = Force::Power(self.cosmos.laws.dim as f64 - 1.0) }
        }
    }
}

impl Mind {
    fn with<T>(&mut self, r: &mut Realm, f: impl FnOnce(&mut Machine, &Program, &mut Sky) -> T) -> T {
        let law = self.law.clone();
        let mut sky = Sky { c: &mut r.cosmos, show: &mut self.show, time: self.time, ticks: self.ticks, lean: self.lean, step: r.step, rate: r.rate, unit: r.unit };
        f(&mut self.machine, &law.program, &mut sky)
    }
    fn call(&mut self, r: &mut Realm, f: Option<u32>, args: &[Value]) {
        let Some(f) = f else { return };
        self.with(r, |mc, p, h| { let n = p.functions[f as usize].args as usize; let mut a = args[..n.min(args.len())].to_vec(); a.resize(n, Value::Nil); let _ = mc.run(p, f, &a, h); })
    }
    /// The player's `引力(r)` for all distances. Written in the lengths of the program, so that
    /// 1/r² is the gravity one knows.
    fn pull(&mut self, step: f64) -> ForceTable {
        let (law, f) = (self.law.clone(), self.law.calls.force.unwrap());
        let mc = RefCell::new(&mut self.machine);
        let t = ForceTable::from_fn(|r| {
            let mut mc = mc.borrow_mut();
            mc.gas = 600;
            match mc.run(&law.program, f, &[Value::Num(r / step)], &mut inf_script::Quiet) { Ok(Value::Num(v)) => v / (step * step), _ => 0.0 }
        });
        self.machine.refresh();
        t
    }
}

impl inf_spacetime::World for Realm {
    type Input = Turn;
    fn tick(&mut self, t: &Turn) {
        if let Some(s) = &t.law { self.begin(s) }
        // First what the hand does, then matter, then what follows from both.
        let mut mind = self.mind.take();
        if let Some(d) = &mut mind {
            d.show.notes.clear();
            d.show.buzz = 0;
            // When all is over the last picture stays.
            if t.matter.dt > 0.0 && d.show.over.is_none() { d.show.marks.clear() }
            d.machine.refresh();
            if let Some(l) = t.lean { d.lean = l }
            if d.show.over.is_none() {
                for f in &t.fingers {
                    let at = |p: V4| Value::Vec(p * (1.0 / self.step));
                    let on = if f.on > 0 { Value::Thing(f.on) } else { Value::Nil };
                    match f.what {
                        0 => d.call(self, d.law.calls.tap, &[at(f.at), on]), 1 => d.call(self, d.law.calls.hold, &[at(f.at), at(f.from), on]), 2 => d.call(self, d.law.calls.lift, &[at(f.at), at(f.from), on]),
                        k => d.call(self, d.law.calls.dots, &[Value::Num(f.at.x), Value::Num(f.at.y), Value::Bool(k == 4)]),
                    }
                }
            }
        }
        inf_spacetime::World::tick(&mut self.cosmos, &t.matter);
        self.mind = mind;
        self.mend();
        if t.matter.dt > 0.0 && let Some(mut d) = self.mind.take() {
            let sec = t.matter.dt / self.rate;
            d.time += sec;
            d.ticks += 1;
            if d.show.over.is_none() {
                if d.law.calls.hit.is_some() {
                    let k = 1.0 / self.step;
                    let met: Vec<(u32, u32, V4)> = self.cosmos.events.iter().filter_map(|e| match e { Event::Impact { pos, of, .. } | Event::Bounce { pos, of, .. } | Event::HolesMerge { pos, of, .. } => Some((of[0], of[1], *pos)), Event::Absorb { pos, by, what, .. } => Some((*by, *what, *pos)), _ => None }).take(40).collect();
                    let who = |i: u32| if i > 0 { Value::Thing(i) } else { Value::Nil };
                    for (a, b, p) in met { d.call(self, d.law.calls.hit, &[who(a), who(b), Value::Vec(p * k)]) }
                }
                d.call(self, d.law.calls.tick, &[Value::Num(sec)]);
            }
            self.mind = Some(d);
        }
        self.age += 1;
    }
    fn save(&self, w: &mut Writer) {
        self.cosmos.save(w);
        w.uint(self.age);
        w.bool(self.mind.is_some());
        let Some(m) = &self.mind else { return };
        w.str(&m.law.program.source);
        m.machine.save(w);
        w.f64(m.time); w.uint(m.ticks); w.uint(m.since); m.lean.enc(w);
        m.show.title.enc(w); m.show.marks.enc(w); m.show.over.enc(w); m.show.look.enc(w);
    }
    fn load(&self, r: &mut Reader) -> Result<Self, DecodeError> {
        let cosmos = self.cosmos.load(r)?;
        let age = r.uint()?;
        let mut q = Realm { cosmos, mind: None, age, step: self.step, rate: self.rate, unit: self.unit };
        if !r.bool()? { return Ok(q) }
        let text = r.str()?;
        let law = match self.mind.as_ref().filter(|m| m.law.program.source == text) { Some(m) => m.law.clone(), None => Arc::new(Law::read(&text).map_err(|_| DecodeError::BadValue("律文"))?) };
        let machine = Machine::load(r)?;
        if machine.globals.len() != law.program.globals.len() { return Err(DecodeError::BadValue("律文")) }
        let (time, ticks, since, lean) = (r.finite()?, r.uint()?, r.uint()?, V3::dec(r)?);
        let show = Show { title: Codec::dec(r)?, marks: Codec::dec(r)?, over: Codec::dec(r)?, look: Codec::dec(r)?, ..Show::default() };
        q.mind = Some(Mind { law, machine, time, ticks, since, show, lean });
        // The table of forces of the same program is still at hand most of the time.
        if let (Force::Custom { table, made: true, .. }, Force::Custom { table: old, made: true, .. }) = (&q.cosmos.laws.force, &self.cosmos.laws.force) && table.is_empty() && self.mind.as_ref().zip(q.mind.as_ref()).is_some_and(|(a, b)| Arc::ptr_eq(&a.law, &b.law)) { q.cosmos.laws.force = Force::Custom { text: "律".into(), table: old.clone(), made: true } }
        q.mend();
        Ok(q)
    }
    fn hash(&self) -> u64 { let h = inf_spacetime::World::hash(&self.cosmos); match &self.mind { None => h, Some(m) => hash::seed(h, m.machine.hash()) } }
    fn weight(&self) -> usize { self.cosmos.weight() + self.mind.as_ref().map_or(0, |m| m.machine.weight()) }
}

/// The universe as a program sees it. Lengths count in steps of the scene, times in seconds, and
/// masses in suns (in the realm of galaxies, in billions of them).
struct Sky<'a> { c: &'a mut Cosmos, show: &'a mut Show, time: f64, ticks: u64, lean: V3, step: f64, rate: f64, unit: Unit }

macro_rules! api { ($($id:ident $zh:literal $en:literal ($lo:literal $hi:literal) $help:literal),+ $(,)?) => {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum F { $($id),+ }
    const ALL: &[F] = &[$(F::$id),+];
    /// What a universe offers to the programs in it.
    pub const API: &[Api] = &[$(Api { name: $zh, word: $en, takes: ($lo, $hi), help: $help }),+];
} }
api! {
    Time "时" "time" (0 0) "从开始到现在，过了多少秒", Tick "刻" "ticks" (0 0) "从开始到现在，过了多少刻", Lean "倾斜" "lean" (0 0) "手机朝哪边斜，一个向量", Laws "法则" "laws" (0 0) "法则.引力，法则.次方，法则.光速，法则.阻力，法则.膨胀，法则.向下，法则.维度，法则.碰撞，法则.环",
    Star "恒星" "star" (0 0) "一种天体", Gas "巨星" "giant" (0 0) "一种天体：气态巨行星", Ocean "海洋" "ocean" (0 0) "一种天体：海洋行星", Rock "岩石" "rock" (0 0) "一种天体：岩石行星", Ice "冰" "ice" (0 0) "一种天体：冰冻行星", Hole "黑洞" "hole" (0 0) "一种天体", Neutron "中子星" "neutron" (0 0) "一种天体", Shard "碎块" "shard" (0 0) "一种天体",
    Natural "自然" "natural" (0 0) "法则.碰撞 = 自然：该碎就碎，该散就散", Merge "相融" "merge" (0 0) "法则.碰撞 = 相融：碰到一起就成为一颗", Bounce "弹开" "bounce" (0 0) "法则.碰撞 = 弹开", Pass "穿过" "pass" (0 0) "法则.碰撞 = 穿过：谁也碰不到谁",
    Make "造" "make" (2 5) "造(种类, 处, 速, 质量, 半径) 从中间到画面边上是十", Drop "删" "remove" (1 1) "删(星) 它消失了", Burst "炸" "burst" (1 1) "炸(星) 碎成许多块",
    Dust "尘" "dust" (3 5) "尘(处, 半径, 几粒, 速, 色)", Ring "尘环" "rings" (4 5) "尘环(星, 内, 外, 几粒, 色)",
    Around "环绕" "orbit" (1 2) "环绕(处, 星) 在那里绕着它走，要多快", Field "引力场" "field" (1 1) "引力场(处) 那里往哪边落，有多快",
    All "众星" "bodies" (0 1) "众星(种类) 所有的星，或某一种", Near "最近" "nearest" (1 2) "最近(处, 除了) 离那里最近的星", Path "预见" "foresee" (3 3) "预见(处, 速, 秒) 从那里抛出去会走过哪些地方",
    Stretch "拉伸" "stretch" (2 2) "拉伸(处, 几倍) 空间本身变大或变小",
    Title "题" "title" (1 1) "题(文) 写在最上面", Word "标" "label" (2 3) "标(处, 文, 色) 写在那个地方", Link "连" "link" (3 3) "连(甲处, 乙处, 色) 画一条线", Round "绕圈" "circle" (3 3) "绕圈(处, 半径, 色) 画一个圈",
    Note "响" "note" (1 2) "响(第几个音, 多响) 怎么弹都好听", Buzz "震" "buzz" (1 1) "震(毫秒)", Eye "看向" "watch" (1 3) "看向(处, 多远, 俯角) 九十度就是从正上方看", Win "胜" "win" (0 1) "胜(文) 赢了", Lose "败" "lose" (0 1) "败(文) 输了",
}
/// The name of a number that stands for a kind of body.
const KINDS: [BodyKind; 8] = [BodyKind::Star, BodyKind::Gas, BodyKind::Ocean, BodyKind::Rock, BodyKind::Ice, BodyKind::Hole, BodyKind::Neutron, BodyKind::Fragment];
fn kind_number(k: BodyKind) -> f64 { KINDS.iter().position(|q| *q == k).map_or(0.0, |i| i as f64 + 1.0) }
/// The laws are a thing like the bodies; no body has this number.
const LAWS: u32 = u32::MAX;
const TINTS: [u32; 16] = [0x0140_4050, 0x0160_70B0, 0x01B0_5080, 0x0140_B0A0, 0x01C0_8050, 0x0180_8898, 0x01C8_CCD4, 0x01FF_F4E0, 0x01FF_6850, 0x01FF_A050, 0x01FF_D880, 0x0180_E078, 0x0170_B0FF, 0x01B0_A0F0, 0x01FF_A0B8, 0x01FF_D8B0];

impl Sky<'_> {
    fn place(&self, a: &[Value], i: usize) -> Result<V4, String> { Ok(vector(a, i)? * self.step) }
    fn who(&self, a: &[Value], i: usize) -> Result<Option<u32>, String> { match a.get(i) { Some(Value::Thing(t)) => Ok(Some(*t)), Some(Value::Nil) | None => Ok(None), Some(v) => Err(format!("第 {} 个值应该是一颗星，却是{}。", i + 1, v.kind())) } }
    fn tint(a: &[Value], i: usize) -> Result<u8, String> { if i < a.len() { Ok(num(a, i)? as i64 as u8 & 15) } else { Ok(7) } }
    fn speed(&self) -> f64 { self.step / self.rate }
}
impl Host for Sky<'_> {
    fn api(&self) -> &'static [Api] { API }
    fn call(&mut self, f: u16, a: &[Value], heap: &mut Heap) -> Result<Value, String> {
        let nil = Ok(Value::Nil);
        let f = ALL[f as usize];
        match f {
            F::Time => Ok(Value::Num(self.time)),
            F::Tick => Ok(Value::Num(self.ticks as f64)),
            F::Lean => Ok(Value::Vec(self.lean.ext(0.0))),
            F::Laws => Ok(Value::Thing(LAWS)),
            F::Star | F::Gas | F::Ocean | F::Rock | F::Ice | F::Hole | F::Neutron | F::Shard => Ok(Value::Num((f as usize - F::Star as usize) as f64 + 1.0)),
            F::Natural | F::Merge | F::Bounce | F::Pass => Ok(Value::Num((f as usize - F::Natural as usize) as f64)),
            F::Make => {
                let k = *KINDS.get((num(a, 0)? - 1.0).max(-1.0) as i64 as usize).ok_or("没有这种天体。")?;
                let pos = self.place(a, 1)?;
                let vel = if a.len() > 2 { vector(a, 2)? * self.speed() } else { V4::ZERO };
                let far = self.step * 10.0;
                let mass = if a.len() > 3 { num(a, 3)? } else { Tool::Make(if k == BodyKind::Fragment { BodyKind::Rock } else { k }).range(far, &self.unit).1 };
                if !(1e-15..1e12).contains(&mass) { return Err("质量要大于零，也不能大得没有边际。".into()) }
                if self.c.bodies.len() >= self.c.max_bodies { return nil }
                let mut b = Body::new(k, mass, self.c.scale.max(1.0)).at(pos, vel);
                if k == BodyKind::Hole { b.radius = self.c.laws.schwarzschild(mass) }
                if a.len() > 4 { let r = num(a, 4)?; if !(1e-9..1e3).contains(&r) { return Err("半径要大于零。".into()) } b.radius = r * self.step }
                b.look = hash::seed(self.ticks, self.c.next_id as u64) as u32 | 1;
                b.spin = m::TAU / (self.rate * 9.0);
                Ok(Value::Thing(self.c.add(b)))
            }
            F::Drop => { if let Some(i) = self.who(a, 0)? { self.c.bodies.retain(|b| b.id != i) } nil }
            F::Burst => { if let Some(i) = self.who(a, 0)? { self.c.obey(&Cmd::Burst(i)) } nil }
            F::Dust => {
                let (pos, radius, n) = (self.place(a, 0)?, num(a, 1)?.clamp(1e-3, 1e3) * self.step, num(a, 2)?.clamp(0.0, 4000.0) as u32);
                let vel = if a.len() > 3 { vector(a, 3)? * self.speed() } else { V4::ZERO };
                self.c.obey(&Cmd::Cloud { pos, vel, radius, spin: V4::ZERO, count: n, tint: TINTS[Self::tint(a, 4)? as usize], seed: hash::seed(self.ticks, self.c.dust.len() as u64) });
                nil
            }
            F::Ring => { if let Some(id) = self.who(a, 0)? { let (i, o, n) = (num(a, 1)?.max(1e-3) * self.step, num(a, 2)?.max(1e-3) * self.step, num(a, 3)?.clamp(0.0, 4000.0) as u32); self.c.obey(&Cmd::Ring { id, inner: i, outer: o.max(i), count: n, tint: TINTS[Self::tint(a, 4)? as usize], seed: self.ticks ^ id as u64, tilt: 0.0 }) } nil }
            F::Around => {
                let p = self.place(a, 0)?;
                let v = match self.who(a, 1)? {
                    // Level with the plane of the scene, unless one stands right above.
                    Some(i) => match self.c.get(i) { Some(b) => { let d = self.c.laws.shape.nearest(p - b.pos); let l = d.len(); if l > 0.0 { let mu = self.c.laws.big_g() * b.mass * self.c.laws.force.at(l) * l; let side = V3::Y.cross(d.xyz()); let side = if side.len() > 1e-6 * l { side.norm() } else { V3::X }; b.vel + (side * mu.max(0.0).sqrt()).ext(0.0) } else { b.vel } } None => V4::ZERO },
                    None => self.c.circular(p, 0.0),
                };
                Ok(Value::Vec(v * (1.0 / self.speed())))
            }
            F::Field => { let v = self.c.field(self.place(a, 0)?, None) * (self.rate * self.rate / self.step); if v.is_finite() { Ok(Value::Vec(v)) } else { Ok(Value::Vec(V4::ZERO)) } }
            F::All => { let k = if a.is_empty() { None } else { Some(num(a, 0)?) }; let l = self.c.bodies.iter().filter(|b| k.is_none_or(|k| kind_number(b.kind) == k)).map(|b| Value::Thing(b.id)).collect(); Ok(heap.list(l)) }
            F::Near => { let (p, but) = (self.place(a, 0)?, self.who(a, 1)?); Ok(self.c.bodies.iter().filter(|b| Some(b.id) != but).map(|b| (self.c.laws.shape.nearest(b.pos - p).len2(), b.id)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(Value::Nil, |b| Value::Thing(b.1))) }
            F::Path => {
                let (p, v, s) = (self.place(a, 0)?, vector(a, 1)? * self.speed(), num(a, 2)?.clamp(0.0, 60.0));
                let n = 48;
                // What is thrown from where a body is, is that body.
                let own = self.c.bodies.iter().filter(|b| (b.pos - p).len() < b.radius).min_by(|a, b| a.radius.total_cmp(&b.radius)).map(|b| b.id);
                let l = self.c.predict_beside(p, v, n, s * self.rate / n as f64, own, None).into_iter().map(|p| Value::Vec(p * (1.0 / self.step))).collect();
                Ok(heap.list(l))
            }
            F::Stretch => { let (about, by) = (self.place(a, 0)?, num(a, 1)?); if !(0.2..=5.0).contains(&by) { return Err("一次只能拉伸到五倍，或缩到五分之一。".into()) } self.c.obey(&Cmd::Stretch { about, by }); nil }
            F::Title => { self.show.title = Some(text(a, 0, 80)); nil }
            F::Word => { if self.show.marks.len() < 200 { let at = self.place(a, 0)?; self.show.marks.push(Mark::Word { at, text: text(a, 1, 40), tint: Self::tint(a, 2)? }) } nil }
            F::Link => { if self.show.marks.len() < 200 { let (from, to) = (self.place(a, 0)?, self.place(a, 1)?); self.show.marks.push(Mark::Line { from, to, tint: Self::tint(a, 2)? }) } nil }
            F::Round => { if self.show.marks.len() < 200 { let at = self.place(a, 0)?; self.show.marks.push(Mark::Ring { at, radius: num(a, 1)?.abs() * self.step, tint: Self::tint(a, 2)? }) } nil }
            F::Note => { if self.show.notes.len() < 6 { self.show.notes.push((num(a, 0)?.clamp(-20.0, 30.0), if a.len() > 1 { num(a, 1)?.clamp(0.0, 1.0) } else { 0.6 })) } nil }
            F::Buzz => { self.show.buzz = self.show.buzz.max(num(a, 0)?.clamp(0.0, 200.0) as u32); nil }
            F::Eye => { self.show.look = Some((self.place(a, 0)?, if a.len() > 1 { Some(num(a, 1)?.clamp(1e-3, 1e4) * self.step) } else { None }, if a.len() > 2 { Some(num(a, 2)?.clamp(-90.0, 90.0)) } else { None })); nil }
            F::Win | F::Lose => { if self.show.over.is_none() { self.show.over = Some((f == F::Win, if a.is_empty() { if f == F::Win { "你赢了" } else { "再试一次" }.into() } else { text(a, 0, 80) })) } nil }
        }
    }
    fn get(&mut self, id: u32, name: &str) -> Result<Value, String> {
        let l = &self.c.laws;
        if id == LAWS {
            return Ok(match name {
                "引力" | "g" => Value::Num(l.g),
                "次方" | "power" => if let Force::Power(p) = l.force { Value::Num(p) } else { Value::Nil },
                "光速" | "c" => Value::Num(l.c / Laws::default().c),
                "阻力" | "drag" => Value::Num(l.drag * self.rate),
                "膨胀" | "growth" => Value::Num(l.expansion * self.rate),
                "向下" | "pull" => Value::Vec(l.pull * (self.rate * self.rate / self.step)),
                "维度" | "dim" => Value::Num(l.dim as f64),
                "碰撞" | "collide" => Value::Num(Collide::ALL.iter().position(|c| *c == l.collide).unwrap_or(0) as f64),
                "环" | "loop" => Value::Num(if let Shape::Torus(l) = l.shape { l / self.step } else { 0.0 }),
                _ => return Err(format!("法则里没有「{name}」。")),
            });
        }
        let b = self.c.get(id);
        if matches!(name, "在" | "alive") { return Ok(Value::Bool(b.is_some())) }
        let known = matches!(name, "处" | "pos" | "速" | "vel" | "质量" | "mass" | "半径" | "radius" | "温度" | "heat" | "种类" | "kind");
        if !known { return Err(format!("星没有「{name}」。它有处、速、质量、半径、温度、种类、在。")) }
        // What is no more has no place and no speed.
        let Some(b) = b else { return Ok(Value::Nil) };
        Ok(match name {
            "处" | "pos" => Value::Vec(b.pos * (1.0 / self.step)),
            "速" | "vel" => Value::Vec(b.vel * (1.0 / self.speed())),
            "质量" | "mass" => Value::Num(b.mass),
            "半径" | "radius" => Value::Num(b.radius / self.step),
            "温度" | "heat" => Value::Num(b.temp),
            _ => Value::Num(kind_number(b.kind)),
        })
    }
    fn set(&mut self, id: u32, name: &str, v: &Value) -> Result<(), String> {
        let one = std::slice::from_ref(v);
        let n = |lo: f64, hi: f64| num(one, 0).map_err(|_| format!("「{name}」应该是一个数。")).map(|v| v.clamp(lo, hi));
        let vec = || vector(one, 0).map_err(|_| format!("「{name}」应该是一个向量。"));
        let (step, rate, speed) = (self.step, self.rate, self.speed());
        if id == LAWS {
            let l = &mut self.c.laws;
            match name {
                "引力" | "g" => l.g = n(-1e4, 1e4)?,
                "次方" | "power" => l.force = Force::Power(n(-2.0, 6.0)?),
                "光速" | "c" => l.c = n(1e-4, 1e4)? * Laws::default().c,
                "阻力" | "drag" => l.drag = n(0.0, 1e3)? / rate,
                "膨胀" | "growth" => l.expansion = n(-10.0, 10.0)? / rate,
                "向下" | "pull" => l.pull = vec()? * (step / (rate * rate)),
                "维度" | "dim" => { let d = n(2.0, 4.0)? as u8; if d != l.dim { l.dim = d; if let Force::Power(_) = l.force { l.force = Force::Power(d as f64 - 1.0) } } }
                "碰撞" | "collide" => l.collide = Collide::ALL[n(0.0, 3.0)? as usize],
                "环" | "loop" => l.shape = { let k = n(0.0, 1e4)?; if k > 0.0 { Shape::Torus(k * step) } else { Shape::Open } },
                _ => return Err(format!("法则里没有「{name}」。")),
            }
            return Ok(());
        }
        let light = self.c.laws.schwarzschild(1.0);
        let Some(b) = self.c.get_mut(id) else { return Ok(()) };
        match name {
            "处" | "pos" => b.pos = vec()? * step,
            "速" | "vel" => b.vel = vec()? * speed,
            "质量" | "mass" => { let k = n(1e-15, 1e12)?; if b.kind == BodyKind::Hole { b.radius = light * k } b.mass = k }
            "半径" | "radius" => b.radius = n(1e-9, 1e3)? * step,
            "温度" | "heat" => b.temp = n(0.0, 1e8)?,
            "种类" | "kind" => { if let Some(k) = KINDS.get((n(0.0, 99.0)? - 1.0).max(-1.0) as i64 as usize) { b.kind = *k } }
            _ => return Err(format!("星的「{name}」不能改。它有处、速、质量、半径、温度、种类。")),
        }
        Ok(())
    }
}
/// A value as words, no longer than `most` characters.
fn text(a: &[Value], i: usize, most: usize) -> String { let s = match a.get(i) { Some(Value::Text(t)) => t.to_string(), Some(Value::Num(v)) => inf_script::vm::number(*v), Some(Value::Bool(b)) => if *b { "真" } else { "假" }.into(), Some(Value::Vec(v)) => { let a = v.arr(); format!("({}, {}, {})", inf_script::vm::number(a[0]), inf_script::vm::number(a[1]), inf_script::vm::number(a[2])) } _ => "空".into() }; s.chars().take(most).collect() }
/// Rounded, so that a finger at rest writes the same line again and again.
pub fn round(p: V4, step: f64) -> V4 { let k = 64.0 / step; let q = p.arr().map(|x| (x * k).round() / k); v4(q[0], q[1], q[2], q[3]) }

#[cfg(test)]
mod tests {
    use super::{super::{*, scenes::*}, title};
    use inf_spacetime::World as _;

    fn world(id: &str) -> super::super::World { super::super::World::new(Recipe::new(find(id).unwrap(), 3, 300), 0) }
    fn go(w: &mut super::super::World, n: usize) { for _ in 0..n { w.live(1.0 / 60.0) } }
    fn sane(w: &super::super::World) { if let Some(f) = w.mind().and_then(|m| m.machine.broken.clone()) { panic!("第 {} 行：{}", f.line, f.text) } }

    #[test] fn what_is_foreseen_happens() {
        let mut w = World::new(Recipe::new(find("void").unwrap(), 3, 0), 0);
        w.live(1.0 / 60.0);
        w.teach("法则.碰撞 = 相融\n造(恒星, 向量(0, 0, 0))\n令 球 = 造(冰, 向量(6, 0, 0), 向量(0, 0, 9), 0.0000001, 0.4)\n令 路 = 预见(向量(6, 0, 0), 向量(0, 0, 9), 2)\n令 末 = 路[长(路) - 1]", false).unwrap();
        for _ in 0..120 { w.live(1.0 / 60.0) }
        let m = w.mind().unwrap();
        assert!(m.machine.broken.is_none(), "{:?}", m.machine.broken);
        let get = |n: &str| m.machine.globals[m.law.program.globals.iter().position(|g| g == n).unwrap()].clone();
        use inf_script::Value;
        let (Value::Vec(a), Value::Thing(b)) = (get("末"), get("球")) else { panic!() };
        let b = w.now().get(b).unwrap().pos * (1.0 / w.many.cur().now.step);
        assert!((a - b).len() < 0.05 && (a - inf_core::math::v4(6.0, 0.0, 0.0, 0.0)).len() > 1.0, "{a:?} {b:?}");
    }
    #[test] fn a_program_is_turned_back_with_the_stars() {
        let mut w = world("void");
        w.teach("令 日 = 造(恒星, 向量(0, 0, 0))\n令 数 = 0\n令 地 = 造(岩石, 向量(5, 0, 0), 环绕(向量(5, 0, 0), 日))\n律 每刻(秒) { 数 += 1 若 数 % 20 == 0 { 造(冰, 向量(随机(-8, 8), 0, 随机(-8, 8))) } 题(数) }", false).unwrap();
        sane(&w);
        assert_eq!(w.now().bodies.len(), 2);
        let mut seen = vec![];
        for _ in 0..150 { go(&mut w, 1); seen.push((w.many.cur().now.hash(), w.mind().unwrap().show.title.clone())) }
        sane(&w);
        // Seven were made, and most of them are still there.
        assert!(w.now().bodies.len() > 5 && w.mind().unwrap().show.title.as_deref() == Some("150"));
        // The second goes round the first at the distance it was given.
        let d = (w.now().bodies[1].pos - w.now().bodies[0].pos).len() / w.many.cur().now.step;
        assert!((d - 5.0).abs() < 0.2, "{d}");
        for k in (0..149).rev() { w.look_at(k as u64 + 2); while w.goal.is_some() { w.live(0.0) } assert_eq!((w.many.cur().now.hash(), &w.mind().unwrap().show.title), (seen[k].0, &seen[k].1), "{k}") }
    }
    #[test] fn a_written_law_of_gravity_rules_everything() {
        let far = |law: &str| {
            let mut w = world("void");
            w.teach(&format!("{law}\n令 日 = 造(恒星, 向量(0, 0, 0), 向量(0, 0, 0), 1)\n造(岩石, 向量(4, 0, 0), 环绕(向量(4, 0, 0), 日), 0.000001)"), false).unwrap();
            sane(&w);
            go(&mut w, 300);
            let p = w.now().bodies[1].pos - w.now().bodies[0].pos;
            (p * (1.0 / w.many.cur().now.step), w)
        };
        let (a, _) = far("");
        let (b, _) = far("律 引力(r) { 返回 1 / r ^ 2 }");
        assert!((a - b).len() < 0.02 && (a - V4::X * 4.0).len() > 1.0, "{a:?} {b:?}");
        // With a force that grows with the distance, circles are still circles, but all take the same time.
        let (c, mut w) = far("律 引力(r) { 返回 r / 50 }");
        assert!((c.len() - 4.0).abs() < 0.1 && (c - a).len() > 0.3, "{c:?}");
        // It survives being saved, sent and turned back.
        let end = w.many.cur().now.hash();
        let eye = Eye::new(&w.recipe, w.now());
        let (mut q, _) = super::super::World::load(&w.save(&eye), 0).unwrap();
        assert_eq!(q.many.cur().now.hash(), end);
        let (code, told) = w.code(&eye, 9000);
        assert!(told && code.len() < 900, "{}", code.len());
        let (mut z, _) = super::super::World::from_save(&inf_core::save::Save::from_code(&code, &[]).unwrap(), 0).unwrap();
        while z.tick() < w.tick() { go(&mut z, 1) }
        assert_eq!((z.tick(), z.many.cur().now.hash()), (w.tick(), end));
        go(&mut w, 40);
        w.look_at(301); go(&mut w, 3);
        q.lever = DETENT;
        w.lever = DETENT;
        while q.tick() < 370 { go(&mut q, 1) }
        while w.tick() < 370 { go(&mut w, 1) }
        assert_eq!(w.many.cur().now.hash(), q.many.cur().now.hash());
    }
    #[test] fn a_finger_in_the_past_grows_another_future() {
        let mut w = world("void");
        w.teach("令 分 = 0\n律 触碰(处, 星) { 分 += 1 造(岩石, 处) }\n律 松开(处, 起) { 分 += 10 造(冰, 起, (起 - 处) * 0.5) }\n律 每刻() { 若 分 >= 21 { 胜(\"好\") } }", false).unwrap();
        assert!(w.mind().unwrap().law.takes_tap() && w.mind().unwrap().law.takes_finger());
        let s = w.many.cur().now.step;
        let f = |what, x: f64| Finger { what, at: V4::X * x * s, from: V4::ZERO, on: 0 };
        go(&mut w, 10);
        w.touch(f(0, 3.0)); go(&mut w, 30);
        w.touch(f(2, -2.0)); go(&mut w, 30);
        sane(&w);
        let b = &w.now().bodies;
        assert_eq!((b.len(), w.mind().unwrap().machine.globals[0].clone()), (2, inf_script::Value::Num(11.0)));
        // Pulled to the left and let go: it flies to the right.
        assert!(b[1].vel.x > 0.0);
        w.look_at(20); go(&mut w, 1);
        assert_eq!(w.touch(f(2, 2.0)), Acted::Forked);
        go(&mut w, 5);
        assert_eq!((w.many.lines.len(), w.mind().unwrap().machine.globals[0].clone()), (2, inf_script::Value::Num(11.0)));
        w.touch(f(2, 2.0)); go(&mut w, 2);
        assert_eq!(w.mind().unwrap().show.over, Some((true, "好".into())));
        // Once more from the beginning of the game, in the same history.
        w.again();
        assert_eq!((w.now().bodies.len(), w.past(), w.mind().unwrap().show.over.is_none()), (0, false, true));
        go(&mut w, 5);
        assert_eq!(w.many.lines.len(), 2);
    }
    #[test] fn a_broken_program_does_not_break_the_world() {
        let mut w = world("eight");
        assert!(w.teach("律 每刻() { 造( }", false).is_err() && w.mind().is_none());
        w.teach("令 a = 众星()\n律 每刻() { a[长(a)] = a[0].没有 }", false).unwrap();
        go(&mut w, 30);
        assert_eq!(w.mind().unwrap().machine.broken.as_ref().map(|f| f.line), Some(2));
        assert_eq!((w.now().bodies.len(), w.tick()), (3, 31));
        // A better one takes its place and may keep the memory; an empty one ends it.
        w.teach("令 a = 众星()\n令 n = 5\n律 每刻() { n += 1 }", false).unwrap();
        go(&mut w, 10);
        w.teach("令 a = 众星()\n令 n = 5\n律 每刻() { n += 100 }", true).unwrap();
        go(&mut w, 1);
        sane(&w);
        assert_eq!(w.mind().unwrap().machine.globals[1], inf_script::Value::Num(115.0));
        w.teach("", false).unwrap();
        assert!(w.mind().is_none());
    }
    #[test] fn another_law_from_the_beginning_is_another_history_of_the_same_touches() {
        let text = |v: &str, n: &str| format!("令 日 = 造(恒星, 向量(0, 0, 0))\n令 地 = 空\n律 摆() {{ 地 = 造(岩石, 向量(5, 0, 0), 环绕(向量(5, 0, 0), 日) * {v}) }}\n摆()\n律 触碰(处) {{ 造(冰, 处, 环绕(处, 日)) }}\n律 每刻() {{ 地.温度 = {n} }}");
        let play = |w: &mut super::super::World| { let s = w.many.cur().now.step; go(w, 60); w.touch(Finger { what: 0, at: V4::Z * 7.0 * s, from: V4::ZERO, on: 0 }); go(w, 90) };
        let (mut a, mut b) = (world("void"), world("void"));
        go(&mut a, 20); go(&mut b, 20);
        a.teach(&text("0.8", "1"), false).unwrap();
        b.teach(&text("1.1", "2"), false).unwrap();
        play(&mut a); play(&mut b);
        sane(&a); sane(&b);
        assert!(a.now().bodies.len() == 3 && a.many.cur().now.hash() != b.many.cur().now.hash());
        // While it ran, a line was changed that says nothing about the beginning.
        assert!(a.mind().unwrap().law.starts_like(&Law::read(&text("0.8", "2")).unwrap()));
        assert!(!a.mind().unwrap().law.starts_like(&Law::read(&text("1.1", "1")).unwrap()));
        a.seek_for_tests(100);
        a.revise(&text("1.1", "2")).unwrap();
        while a.goal.is_some() { a.live(0.0) }
        a.look_at(b.tick());
        while a.goal.is_some() { a.live(0.0) }
        assert_eq!((a.many.lines.len(), a.tick(), a.many.cur().now.hash()), (1, b.tick(), b.many.cur().now.hash()));
        // What had been written in between does not come back.
        a.teach(&text("1.1", "3"), true).unwrap();
        go(&mut a, 20);
        assert_eq!(a.now().bodies[1].temp, 3.0);
        a.revise(&text("1.1", "2")).unwrap();
        while a.goal.is_some() { a.live(0.0) }
        go(&mut b, 20);
        assert_eq!((a.now().bodies[1].temp, a.now().bodies.len()), (2.0, 3));
        assert!((a.now().bodies[2].pos - b.now().bodies[2].pos).len() < 1e-9);
    }
    #[test] fn a_game_is_sent_as_it_begins() {
        // By hand first, then a program that puts more into the same universe.
        for full in [true, false] {
            let mut w = world("void");
            go(&mut w, 5);
            w.act(Cmd::Add(Body::new(BodyKind::Star, 1.0, 1.0)));
            w.teach("令 分 = 0\n令 日 = 最近(向量(0, 0, 0))\n造(岩石, 向量(3, 0, 0), 环绕(向量(3, 0, 0), 日))\n律 触碰() { 分 += 1 }", false).unwrap();
            go(&mut w, 30);
            w.touch(Finger { what: 0, at: V4::ZERO, from: V4::ZERO, on: 0 });
            go(&mut w, 30);
            let eye = Eye::new(&w.recipe, w.now());
            let (code, told) = w.game(&eye, if full { 9000 } else { 0 });
            assert_eq!(told, full);
            let (mut q, _) = super::super::World::from_save(&inf_core::save::Save::from_code(&code, &[]).unwrap(), 0).unwrap();
            while q.past() { q.live(1.0 / 60.0) }
            assert_eq!((q.now().bodies.len(), q.mind().map(|m| (m.ticks, m.machine.globals[0].clone()))), (2, Some((0, inf_script::Value::Num(0.0)))));
            // The same beginning again, and another one with something else in it.
            go(&mut q, 20);
            assert!(q.again() && q.mind().unwrap().ticks == 0 && q.now().bodies.len() == 2);
            go(&mut q, 20);
            q.revise("令 分 = 0\n令 日 = 最近(向量(0, 0, 0))\n遍历 x 于 [3, -3] { 造(冰, 向量(x, 0, 0), 环绕(向量(x, 0, 0), 日)) }").unwrap();
            while q.goal.is_some() { q.live(0.0) }
            assert_eq!((q.now().bodies.len(), q.now().bodies[1].kind), (3, BodyKind::Ice));
        }
    }
    #[test] fn a_change_is_told_in_a_few_bytes() {
        let (a, b) = ("令 数 = 0.25 // 好\n题(数)", "令 数 = 0.75 // 好\n题(数)");
        let s = Scroll::new(a, b, true);
        assert_eq!((s.text.as_str(), s.read(a).as_deref(), s.read("短")), ("7", Some(b), None));
        for (a, b) in [("", "新的"), ("旧的", ""), ("日月", "日日月"), ("日", "旦"), ("一二三", "一三"), ("a", "a")] { assert_eq!(Scroll::new(a, b, false).read(a).as_deref(), Some(b)) }
        // Letters that share their first bytes are not cut in half.
        assert_eq!(Scroll::new("旦", "日", false).text, "日");
        assert_eq!(title("// 名字：一句话\n令"), ("名字", "一句话"));
        assert_eq!((title("//只有名字"), title("令 a = 1")), (("只有名字", ""), ("", "")));
    }
    #[test] fn laws_and_collisions_can_be_read_and_changed() {
        let mut w = world("void");
        w.teach("令 碰 = 0\n法则.碰撞 = 2\n法则.引力 = 0\n令 甲 = 造(岩石, 向量(-3, 0, 0), 向量(4, 0, 0), 0.001, 0.5)\n令 乙 = 造(岩石, 向量(3, 0, 0), 向量(-4, 0, 0), 0.001, 0.5)\n律 相撞(a, b, 处) { 若 a == 甲 或 b == 甲 { 碰 += 1 响(碰) 标(处, \"碰\", 红) } }\n律 每刻() { 甲.半径 = 0.5 + 时 / 10 若 非 乙.在 { 题(\"没了\") } }", false).unwrap();
        go(&mut w, 120);
        sane(&w);
        assert_eq!((w.now().laws.g, w.now().laws.collide, w.mind().unwrap().machine.globals[0].clone()), (0.0, Collide::Bounce, inf_script::Value::Num(1.0)));
        assert!(w.now().bodies[0].vel.x < 0.0 && w.now().bodies[1].vel.x > 0.0);
        w.act(Cmd::Remove(w.now().bodies[1].id));
        go(&mut w, 2);
        assert_eq!(w.mind().unwrap().show.title.as_deref(), Some("没了"));
    }
}
