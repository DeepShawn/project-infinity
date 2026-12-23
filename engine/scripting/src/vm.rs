//! Runs programs, a ration of steps at a time.
//!
//! Every result is the same on every machine: numbers go through `inf_core::math::m`, lists are
//! found again by number and not by address, and nothing here knows the time of day.

use crate::{Fault, compile::{Op, Program}, font};
use inf_core::{codec::{Codec, DecodeError, Reader, Writer}, hash::StateHasher, math::*, rng::Rng};
use std::sync::Arc;

/// Something a program may call.
#[derive(Clone, Copy, Debug)]
pub struct Api { pub name: &'static str, pub word: &'static str, /** The fewest and the most values it takes. */ pub takes: (u8, u8), pub help: &'static str }

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value { #[default] Nil, Bool(bool), Num(f64), Vec(V4), Text(Arc<str>), List(u32), /** Something in the world outside, by its number. */ Thing(u32) }
impl Value {
    pub fn text(s: impl AsRef<str>) -> Value { Value::Text(Arc::from(s.as_ref())) }
    pub fn kind(&self) -> &'static str { match self { Value::Nil => "空", Value::Bool(_) => "真假", Value::Num(_) => "数", Value::Vec(_) => "向量", Value::Text(_) => "文字", Value::List(_) => "列表", Value::Thing(_) => "天体" } }
    pub fn truth(&self) -> bool { match self { Value::Nil => false, Value::Bool(b) => *b, Value::Num(v) => *v != 0.0, Value::Text(t) => !t.is_empty(), _ => true } }
}

/// The beginning of a text, at most `n` bytes long.
fn cut(s: &str, n: usize) -> &str { let mut n = n.min(s.len()); while !s.is_char_boundary(n) { n -= 1 } &s[..n] }
/// The steps one moment may take, the same on every device: a program that ran out of them on a
/// slow telephone only would be another program there.
pub const RATION: u32 = 120_000;
/// How deep laws may call each other, and how much of the stack they may use.
const DEEP: usize = 200;
const STACK: usize = 12_000;
/// Bytes a program may remember, and the longest single text.
const MEMORY: usize = 1 << 20;
const TEXT: usize = 2000;
/// The width and height of the little screen.
pub const SCREEN: usize = 128;
/// Its sixteen colours, red first: ink, ivory and brass, and what a small game needs besides.
pub const COLOURS: [[u8; 3]; 16] = [
    [0x0B, 0x0E, 0x17], [0x22, 0x2F, 0x55], [0x6E, 0x2B, 0x45], [0x1E, 0x66, 0x57], [0x8F, 0x55, 0x35], [0x50, 0x55, 0x65], [0xB4, 0xB6, 0xBC], [0xF4, 0xEB, 0xD9],
    [0xD9, 0x48, 0x3B], [0xE8, 0x8A, 0x3C], [0xF1, 0xC8, 0x6A], [0x6F, 0xB9, 0x62], [0x4F, 0x8F, 0xD6], [0x8A, 0x7C, 0xB5], [0xE8, 0x8F, 0xA2], [0xEE, 0xC6, 0xA0],
];
/// Numbers that have a name.
pub const NAMES: &[(&str, &str, f64)] = &[
    ("π", "pi", std::f64::consts::PI),
    ("墨", "ink", 0.0), ("夜", "night", 1.0), ("紫", "plum", 2.0), ("黛", "teal", 3.0), ("褐", "brown", 4.0), ("灰", "grey", 5.0), ("银", "silver", 6.0), ("白", "white", 7.0),
    ("红", "red", 8.0), ("橙", "orange", 9.0), ("金", "gold", 10.0), ("绿", "green", 11.0), ("蓝", "blue", 12.0), ("藕", "mauve", 13.0), ("粉", "pink", 14.0), ("杏", "peach", 15.0),
];

/// The world around a program.
pub trait Host {
    fn api(&self) -> &'static [Api] { &[] }
    /// `f` is the place in `api`.
    fn call(&mut self, _f: u16, _args: &[Value], _heap: &mut Heap) -> Result<Value, String> { Ok(Value::Nil) }
    fn get(&mut self, _thing: u32, name: &str) -> Result<Value, String> { Err(format!("它没有「{name}」。")) }
    fn set(&mut self, _thing: u32, name: &str, _v: &Value) -> Result<(), String> { Err(format!("它没有「{name}」。")) }
}
/// Nobody there.
pub struct Quiet;
impl Host for Quiet {}

/// A list. What is written behind a point — `球.速` — stands beside its members.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Object { pub items: Vec<Value>, pub fields: Vec<(Arc<str>, Value)> }
#[derive(Clone, Debug, Default)]
pub struct Heap { objects: Vec<Option<Object>>, free: Vec<u32>, /** Bytes handed out since the last sweep. */ fresh: usize }
impl Heap {
    pub fn list(&mut self, items: Vec<Value>) -> Value {
        self.fresh += 48 + items.len() * 40;
        let o = Some(Object { items, fields: vec![] });
        Value::List(if let Some(i) = self.free.pop() { self.objects[i as usize] = o; i } else { self.objects.push(o); self.objects.len() as u32 - 1 })
    }
    pub fn get(&self, id: u32) -> &Object { static NONE: Object = Object { items: Vec::new(), fields: Vec::new() }; self.objects.get(id as usize).and_then(Option::as_ref).unwrap_or(&NONE) }
    fn change(&mut self, id: u32) -> Option<&mut Object> { self.objects.get_mut(id as usize).and_then(Option::as_mut) }
    fn field(&mut self, id: u32, name: &Arc<str>, v: Value) {
        let Some(o) = self.change(id) else { return };
        if let Some(f) = o.fields.iter_mut().find(|f| f.0 == *name) { f.1 = v } else { o.fields.push((name.clone(), v)); self.fresh += 64 }
    }
    /// Keeps what can still be reached and forgets the rest. Returns the bytes in use.
    fn sweep<'a>(&mut self, roots: impl Iterator<Item = &'a Value>) -> usize {
        let mut seen = vec![false; self.objects.len()];
        let mut bytes = 0;
        let mut todo = vec![];
        let mut meet = |v: &Value, todo: &mut Vec<u32>, bytes: &mut usize| match v { Value::Text(t) => *bytes += t.len(), Value::List(i) if !std::mem::replace(&mut seen[*i as usize], true) => todo.push(*i), _ => {} };
        for v in roots { meet(v, &mut todo, &mut bytes) }
        while let Some(i) = todo.pop() {
            let o = self.get(i);
            bytes += 48 + o.items.len() * 40 + o.fields.len() * 64;
            for v in &o.items { meet(v, &mut todo, &mut bytes) }
            for (_, v) in &o.fields { meet(v, &mut todo, &mut bytes) }
        }
        for (i, s) in seen.iter().enumerate() { if !s && self.objects[i].is_some() { self.objects[i] = None; self.free.push(i as u32) } }
        self.fresh = 0;
        bytes
    }
}

/// How a number looks when it is read: whole where it is whole, else to four places.
pub fn number(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 { return format!("{}", v as i64) }
    if v.abs() >= 1e15 || v.abs() < 1e-4 { return format!("{v:.3e}") }
    let s = format!("{v:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A program at work: everything it remembers. A plain value, which can be copied and put back.
#[derive(Clone, Debug)]
pub struct Machine {
    pub globals: Vec<Value>, pub heap: Heap, rng: Rng,
    /// A number for each dot of the screen, row by row; nothing as long as nothing was drawn.
    pub screen: Vec<u8>,
    /// What it said last.
    pub said: Option<Arc<str>>,
    /// Why it stopped, if it did.
    pub broken: Option<Fault>,
    /// Steps left at this moment.
    pub gas: u32,
}

macro_rules! natives { ($($id:ident $zh:literal $en:literal ($lo:literal $hi:literal) $help:literal),+ $(,)?) => {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum N { $($id),+ }
    const ALL: &[N] = &[$(N::$id),+];
    /// What every program can call, wherever it runs.
    pub const NATIVES: &[Api] = &[$(Api { name: $zh, word: $en, takes: ($lo, $hi), help: $help }),+];
} }
natives! {
    Random "随机" "random" (0 2) "随机() 在 0 与 1 之间，随机(到)，随机(从, 到)", Pick "挑" "pick" (1 1) "挑(列表) 随便拿一个",
    Floor "取整" "floor" (1 1) "取整(数) 往小里取", Round "四舍" "round" (1 1) "四舍(数) 四舍五入", Abs "绝对" "abs" (1 1) "绝对(数) 去掉负号",
    Sqrt "根" "sqrt" (1 1) "根(数) 平方根", Sin "正弦" "sin" (1 1) "正弦(度)", Cos "余弦" "cos" (1 1) "余弦(度)", Angle "方位" "angle" (1 2) "方位(x, y) 这个方向是多少度", Ln "对数" "ln" (1 1) "对数(数)",
    Min "最小" "min" (1 9) "最小(甲, 乙…)", Max "最大" "max" (1 9) "最大(甲, 乙…)", Clamp "夹" "clamp" (3 3) "夹(数, 低, 高)", Mix "混" "mix" (3 3) "混(甲, 乙, 几成) 数与向量都行",
    Vector "向量" "vec" (2 4) "向量(x, y, z, w)", Len "长" "len" (1 1) "向量有多长，列表有几个，文字有几个字", Unit "单位" "unit" (1 1) "单位(向量) 同方向，长为一", Dot "点积" "dot" (2 2) "点积(甲, 乙)", Cross "叉积" "cross" (2 2) "叉积(甲, 乙)",
    Dist "距离" "dist" (2 2) "距离(甲, 乙)", Turn "旋转" "turn" (3 3) "旋转(向量, 轴, 度)",
    List "一列" "list" (2 2) "一列(个数, 值)", Push "加入" "push" (2 2) "加入(列表, 值)", Take "取走" "take" (1 2) "取走(列表, 第几个) 不写就是最后一个", Has "含有" "has" (2 2) "含有(列表, 值)", Find "找" "find" (2 2) "找(列表, 值) 在第几个，没有就是 -1", Sort "排序" "sort" (1 1) "排序(列表) 从小到大",
    Text "文" "text" (1 2) "文(值, 几位小数)", Number "数" "number" (1 1) "数(文字)", Say "说" "say" (1 1) "说(值) 写在底下一行",
    Clear "清屏" "clear" (0 1) "清屏(色)", Plot "点" "plot" (3 3) "点(x, y, 色)", Look "看点" "look" (2 2) "看点(x, y) 那里是什么颜色", Line "线" "line" (5 5) "线(x1, y1, x2, y2, 色)", Fill "块" "box" (5 5) "块(x, y, 宽, 高, 色)", Frame "框" "frame" (5 5) "框(x, y, 宽, 高, 色)",
    Disc "圆" "disc" (4 4) "圆(x, y, 半径, 色)", Circle "圈" "ring" (4 4) "圈(x, y, 半径, 色)", Write "字" "write" (4 5) "字(文, x, y, 色, 放大)", Image "图" "image" (3 4) "图([\"0110\", …], x, y, 放大)",
}

/// The part of a vector that goes by this name.
fn part(name: &str) -> Option<usize> { match name { "x" | "横" => Some(0), "y" | "高" => Some(1), "z" | "深" => Some(2), "w" | "外" => Some(3), _ => None } }
fn sound(v: f64) -> Result<Value, String> { if v.is_finite() { Ok(Value::Num(v)) } else { Err("这个数太大了。".into()) } }
fn sound4(v: V4) -> Result<Value, String> { if v.arr().iter().all(|x| x.is_finite()) { Ok(Value::Vec(v)) } else { Err("这个向量太大了。".into()) } }
/// Reads the `i`-th value as a number.
pub fn num(a: &[Value], i: usize) -> Result<f64, String> { match a.get(i) { Some(Value::Num(v)) => Ok(*v), v => Err(format!("第 {} 个值应该是数，却是{}。", i + 1, v.map_or("空", Value::kind))) } }
pub fn vector(a: &[Value], i: usize) -> Result<V4, String> { match a.get(i) { Some(Value::Vec(v)) => Ok(*v), v => Err(format!("第 {} 个值应该是向量，却是{}。", i + 1, v.map_or("空", Value::kind))) } }
fn list(a: &[Value], i: usize) -> Result<u32, String> { match a.get(i) { Some(Value::List(v)) => Ok(*v), v => Err(format!("第 {} 个值应该是列表，却是{}。", i + 1, v.map_or("空", Value::kind))) } }
fn dot(v: f64) -> i32 { m::floor(v.clamp(-1e6, 1e6)) as i32 }

impl Machine {
    pub fn new(p: &Program, seed: u64) -> Machine {
        Machine { globals: vec![Value::Nil; p.globals.len()], heap: Heap::default(), rng: Rng::new(seed), screen: vec![], said: None, broken: None, gas: RATION }
    }
    /// A new moment: the ration is full again.
    pub fn refresh(&mut self) { self.gas = RATION }
    /// The lines outside all laws, which bring the names of the top level to life.
    pub fn begin(&mut self, p: &Program, host: &mut dyn Host) { let _ = self.run(p, 0, &[], host); }
    /// Calls the law that goes by one of these names, if it was written. It may take fewer values than it is offered.
    pub fn call(&mut self, p: &Program, names: &[&str], args: &[Value], host: &mut dyn Host) -> Option<Value> {
        let f = names.iter().find_map(|n| p.find(n))?;
        let n = p.functions[f as usize].args as usize;
        let mut a: Vec<Value> = args.iter().take(n).cloned().collect();
        a.resize(n, Value::Nil);
        self.run(p, f, &a, host).ok()
    }
    /// Runs one law to its end. If something goes wrong the program stops for good, and says why.
    pub fn run(&mut self, p: &Program, f: u32, args: &[Value], host: &mut dyn Host) -> Result<Value, Fault> {
        if let Some(b) = &self.broken { return Err(b.clone()) }
        let r = self.go(p, f, args, host).and_then(|v| {
            // Always at the end, so that what is too much does not depend on when one last looked.
            if self.heap.fresh > 0 && self.heap.sweep(self.globals.iter().chain([&v])) > MEMORY { return Err(Fault { line: 0, text: "记不住这么多东西。".into() }) }
            Ok(v)
        });
        if let Err(f) = &r { self.broken = Some(f.clone()) }
        r
    }

    fn go(&mut self, p: &Program, f: u32, args: &[Value], host: &mut dyn Host) -> Result<Value, Fault> {
        let Some(fun) = p.functions.get(f as usize) else { return Ok(Value::Nil) };
        let mut ip = fun.start as usize;
        let mut stack: Vec<Value> = args.to_vec();
        // Where to go back to, and where the names of the caller stand.
        let mut calls: Vec<(usize, usize)> = vec![];
        let mut base = 0;
        macro_rules! bail { ($($t:tt)*) => { return Err(Fault { line: p.lines.get(ip - 1).copied().unwrap_or(0), text: format!($($t)*) }) } }
        macro_rules! check { ($e:expr) => { match $e { Ok(v) => v, Err(s) => bail!("{s}") } } }
        macro_rules! pop { () => { stack.pop().unwrap_or_default() } }
        // Two numbers are the common case, and are dealt with where they stand.
        macro_rules! numbers { ($op:ident, $f:expr) => { match &mut stack[..] {
            [.., Value::Num(a), Value::Num(b)] => { let f: fn(f64, f64) -> f64 = $f; let v = f(*a, *b); if !v.is_finite() { bail!("这个数太大了。") } *a = v; stack.pop(); }
            _ => { let (b, a) = (pop!(), pop!()); let v = check!(self.join(Op::$op, a, b)); stack.push(v) }
        } } }
        macro_rules! compare { ($f:expr, $g:expr) => { { let (b, a) = (pop!(), pop!()); stack.push(Value::Bool(match (&a, &b) {
            (Value::Num(a), Value::Num(b)) => { let f: fn(&f64, &f64) -> bool = $f; f(a, b) }
            (Value::Text(a), Value::Text(b)) => { let f: fn(&str, &str) -> bool = $g; f(a, b) }
            _ => bail!("{}和{}比不出大小。", a.kind(), b.kind()),
        })) } } }
        loop {
            ip += 1;
            if self.gas == 0 { bail!("想得太久了，这一刻做不完。") }
            self.gas -= 1;
            match p.code[ip - 1] {
                Op::Num(v) => stack.push(Value::Num(v)),
                Op::Str(k) => stack.push(Value::Text(p.texts[k as usize].clone())),
                Op::Nil => stack.push(Value::Nil),
                Op::True => stack.push(Value::Bool(true)),
                Op::False => stack.push(Value::Bool(false)),
                Op::Global(k) => stack.push(self.globals[k as usize].clone()),
                Op::SetGlobal(k) => self.globals[k as usize] = pop!(),
                Op::Local(k) => { let v = stack[base + k as usize].clone(); stack.push(v) }
                Op::SetLocal(k) => { let v = pop!(); stack[base + k as usize] = v }
                Op::Pop(n) => { let l = stack.len().saturating_sub(n as usize); stack.truncate(l) }
                Op::Add => numbers!(Add, |a, b| a + b),
                Op::Sub => numbers!(Sub, |a, b| a - b),
                Op::Mul => numbers!(Mul, |a, b| a * b),
                Op::Div => { if let Some(Value::Num(b)) = stack.last() && *b == 0.0 { bail!("不能除以零。") } numbers!(Div, |a, b| a / b) }
                // The remainder has the sign of what one divides by, so that clocks and rings go round both ways.
                Op::Mod => { if let Some(Value::Num(b)) = stack.last() && *b == 0.0 { bail!("不能除以零。") } numbers!(Mod, |a, b| { let r = a % b; if r != 0.0 && (r < 0.0) != (b < 0.0) { r + b } else { r } }) }
                Op::Pow => { let (b, a) = (pop!(), pop!()); match (a, b) { (Value::Num(a), Value::Num(b)) => { let v = m::pow(a, b); if v.is_nan() { bail!("负数没有这样的次方。") } stack.push(check!(sound(v))) } (a, b) => bail!("{}没有{}次方。", a.kind(), b.kind()) } }
                Op::Neg => match stack.last_mut() { Some(Value::Num(v)) => *v = -*v, Some(Value::Vec(v)) => *v = -*v, v => { let k = v.map_or("空", |v| v.kind()); bail!("{k}没有负的。") } },
                Op::Not => { let v = !pop!().truth(); stack.push(Value::Bool(v)) }
                Op::Eq => { let (b, a) = (pop!(), pop!()); stack.push(Value::Bool(a == b)) }
                Op::Ne => { let (b, a) = (pop!(), pop!()); stack.push(Value::Bool(a != b)) }
                Op::Lt => compare!(|a, b| a < b, |a, b| a < b),
                Op::Le => compare!(|a, b| a <= b, |a, b| a <= b),
                Op::Gt => compare!(|a, b| a > b, |a, b| a > b),
                Op::Ge => compare!(|a, b| a >= b, |a, b| a >= b),
                Op::Jump(t) => ip = t as usize,
                Op::Unless(t) => if !pop!().truth() { ip = t as usize },
                Op::And(t) => if stack.last().is_some_and(Value::truth) { stack.pop(); } else { ip = t as usize },
                Op::Or(t) => if stack.last().is_some_and(Value::truth) { ip = t as usize } else { stack.pop(); },
                Op::Call { f, n } => {
                    if calls.len() >= DEEP || stack.len() > STACK { bail!("「{}」自己叫自己，没有尽头。", p.functions[f as usize].name) }
                    calls.push((ip, base));
                    base = stack.len() - n as usize;
                    ip = p.functions[f as usize].start as usize;
                }
                Op::Return => {
                    let v = pop!();
                    let Some((back, b)) = calls.pop() else { return Ok(v) };
                    stack.truncate(base);
                    stack.push(v);
                    (ip, base) = (back, b);
                }
                Op::Native { f, n } => {
                    let at = stack.len() - n as usize;
                    let v = check!(self.native(ALL[f as usize], &stack[at..]));
                    stack.truncate(at);
                    stack.push(v);
                }
                Op::Host { f, n } => {
                    let at = stack.len() - n as usize;
                    // Reaching out into the world is dearer than counting.
                    self.gas = self.gas.saturating_sub(20);
                    let v = check!(host.call(f, &stack[at..], &mut self.heap));
                    stack.truncate(at);
                    stack.push(v);
                }
                Op::List(n) => { let at = stack.len() - n as usize; let l = stack.split_off(at); let v = self.heap.list(l); stack.push(v) }
                Op::Index => { let (i, o) = (pop!(), pop!()); let v = check!(self.index(&o, &i)); stack.push(v) }
                Op::SetIndex => { let (v, i, o) = (pop!(), pop!(), pop!()); check!(self.put(&o, &i, v)) }
                Op::Prop(k) => { let o = pop!(); let v = check!(self.prop(&o, &p.texts[k as usize], host)); stack.push(v) }
                Op::SetProp(k) => {
                    let (v, name) = (pop!(), &p.texts[k as usize]);
                    match stack.last_mut() {
                        Some(Value::Vec(o)) => { let (Some(i), Value::Num(x)) = (part(name), &v) else { bail!("向量只有 x、y、z、w，都是数。") }; let mut a = o.arr(); a[i] = *x; *o = v4(a[0], a[1], a[2], a[3]) }
                        Some(Value::List(l)) => { let l = *l; self.heap.field(l, name, v) }
                        Some(Value::Thing(t)) => { let t = *t; self.gas = self.gas.saturating_sub(20); check!(host.set(t, name, &v)) }
                        o => { let k = o.map_or("空", |v| v.kind()); bail!("{k}没有「{name}」。") }
                    }
                }
                Op::Twice => { let v = stack.last().cloned().unwrap_or_default(); stack.push(v) }
                Op::Twice2 => { let n = stack.len(); if n >= 2 { let (a, b) = (stack[n - 2].clone(), stack[n - 1].clone()); stack.push(a); stack.push(b) } }
                Op::ForTest { slot, out } => {
                    let s = base + slot as usize;
                    let [Value::Num(i), Value::Num(end), Value::Num(step)] = &stack[s..s + 3] else { bail!("「从…到…」要的是数。") };
                    if *step == 0.0 { bail!("一步走零，永远走不到。") }
                    if if *step > 0.0 { i > end } else { i < end } { ip = out as usize }
                }
                Op::ForNext { slot, back } => { let s = base + slot as usize; if let [Value::Num(i), _, Value::Num(step)] = &mut stack[s..s + 3] { *i += *step } ip = back as usize }
                Op::Each { slot, out } => {
                    let s = base + slot as usize;
                    let Value::Num(i) = stack[s + 1] else { bail!("看不懂。") };
                    let k = i as usize;
                    let v = match &stack[s] {
                        Value::List(l) => self.heap.get(*l).items.get(k).cloned(),
                        Value::Num(n) => (i < *n).then_some(Value::Num(i)),
                        Value::Text(t) => t.chars().nth(k).map(|c| Value::text(c.encode_utf8(&mut [0; 4]))),
                        v => bail!("{}不能一个一个地数。", v.kind()),
                    };
                    match v { Some(v) => { stack[s + 1] = Value::Num(i + 1.0); stack[s + 2] = v } None => ip = out as usize }
                }
            }
            if self.heap.fresh > MEMORY && self.heap.sweep(self.globals.iter().chain(&stack)) > MEMORY { bail!("记不住这么多东西。") }
        }
    }

    /// What `+ - * /` mean for anything but two numbers.
    fn join(&mut self, op: Op, a: Value, b: Value) -> Result<Value, String> {
        match (op, &a, &b) {
            (Op::Add, Value::Vec(a), Value::Vec(b)) => sound4(*a + *b),
            (Op::Sub, Value::Vec(a), Value::Vec(b)) => sound4(*a - *b),
            (Op::Mul, Value::Vec(v), Value::Num(k)) | (Op::Mul, Value::Num(k), Value::Vec(v)) => sound4(*v * *k),
            (Op::Div, Value::Vec(v), Value::Num(k)) => sound4(*v * (1.0 / *k)),
            (Op::Add, Value::Text(_), _) | (Op::Add, _, Value::Text(_)) => {
                let s = self.read(&a) + &self.read(&b);
                if s.len() > TEXT { return Err("这段文字太长了。".into()) }
                self.heap.fresh += s.len();
                Ok(Value::text(s))
            }
            (Op::Add, Value::List(x), Value::List(y)) => { let l = [self.heap.get(*x).items.as_slice(), self.heap.get(*y).items.as_slice()].concat(); self.pay(l.len()); Ok(self.heap.list(l)) }
            _ => Err(format!("不能把{}和{}{}。", a.kind(), b.kind(), match op { Op::Add => "相加", Op::Sub => "相减", Op::Mul => "相乘", _ => "相除" })),
        }
    }
    fn pay(&mut self, things: usize) { self.gas = self.gas.saturating_sub(things as u32 / 8) }
    fn read(&mut self, v: &Value) -> String { let s = self.show(v); self.pay(s.len()); s }
    /// A value the way it is read.
    pub fn show(&self, v: &Value) -> String { self.shown(v, 0) }
    fn shown(&self, v: &Value, deep: u32) -> String {
        match v {
            Value::Nil => "空".into(), Value::Bool(b) => if *b { "真" } else { "假" }.into(), Value::Num(v) => number(*v), Value::Text(t) => t.to_string(),
            Value::Vec(v) => { let a = v.arr(); let n = if a[3] != 0.0 { 4 } else { 3 }; format!("({})", a[..n].iter().map(|x| number(*x)).collect::<Vec<_>>().join(", ")) }
            Value::Thing(t) => format!("天体 {t}"),
            Value::List(_) if deep > 2 => "[…]".into(),
            Value::List(l) => {
                let o = self.heap.get(*l);
                let mut s: Vec<String> = o.items.iter().take(24).map(|v| self.shown(v, deep + 1)).collect();
                if o.items.len() > 24 { s.push("…".into()) }
                s.extend(o.fields.iter().take(12).map(|(k, v)| format!("{k} = {}", self.shown(v, deep + 1))));
                format!("[{}]", s.join(", "))
            }
        }
    }
    fn index(&mut self, o: &Value, i: &Value) -> Result<Value, String> {
        match (o, i) {
            (Value::List(l), Value::Num(i)) => { let v = &self.heap.get(*l).items; let k = if *i < 0.0 { *i + v.len() as f64 } else { *i }; v.get(k as usize).filter(|_| k >= 0.0).cloned().ok_or_else(|| format!("列表有 {} 个，从 0 数起，没有第 {}。", v.len(), number(*i))) }
            (Value::List(l), Value::Text(t)) => Ok(self.heap.get(*l).fields.iter().find(|f| f.0 == *t).map_or(Value::Nil, |f| f.1.clone())),
            (Value::Vec(v), Value::Num(i)) if (0.0..4.0).contains(i) => Ok(Value::Num(v.arr()[*i as usize])),
            (Value::Text(t), Value::Num(i)) if *i >= 0.0 => { self.pay(t.len()); t.chars().nth(*i as usize).map(|c| Value::text(c.encode_utf8(&mut [0; 4]))).ok_or_else(|| format!("这段文字没有第 {} 个字。", number(*i))) }
            _ => Err(format!("{}里不能用{}来找。", o.kind(), i.kind())),
        }
    }
    fn put(&mut self, o: &Value, i: &Value, v: Value) -> Result<(), String> {
        match (o, i) {
            (Value::List(l), Value::Num(i)) => {
                let Some(o) = self.heap.change(*l) else { return Ok(()) };
                let n = o.items.len();
                let k = if *i < 0.0 { *i + n as f64 } else { *i };
                if k >= 0.0 && (k as usize) < n { o.items[k as usize] = v; Ok(()) }
                // One behind the last makes the list longer.
                else if k as usize == n && k >= 0.0 { o.items.push(v); self.heap.fresh += 40; Ok(()) }
                else { Err(format!("列表有 {n} 个，从 0 数起，没有第 {}。", number(*i))) }
            }
            (Value::List(l), Value::Text(t)) => { self.heap.field(*l, t, v); Ok(()) }
            _ => Err(format!("{}里不能这样放东西。", o.kind())),
        }
    }
    fn prop(&mut self, o: &Value, name: &str, host: &mut dyn Host) -> Result<Value, String> {
        match o {
            Value::Vec(v) => part(name).map(|i| Value::Num(v.arr()[i])).ok_or_else(|| "向量只有 x、y、z、w。".into()),
            // Asking for what is not there gives 空, so that one can ask.
            Value::List(l) => Ok(self.heap.get(*l).fields.iter().find(|f| &*f.0 == name).map_or(Value::Nil, |f| f.1.clone())),
            Value::Thing(t) => { self.gas = self.gas.saturating_sub(10); host.get(*t, name) }
            v => Err(format!("{}没有「{name}」。", v.kind())),
        }
    }

    fn native(&mut self, f: N, a: &[Value]) -> Result<Value, String> {
        let deg = std::f64::consts::PI / 180.0;
        Ok(match f {
            N::Random => { let (lo, hi) = match a.len() { 0 => (0.0, 1.0), 1 => (0.0, num(a, 0)?), _ => (num(a, 0)?, num(a, 1)?) }; Value::Num(self.rng.range(lo, hi)) }
            N::Pick => { let l = list(a, 0)?; let n = self.heap.get(l).items.len(); if n == 0 { Value::Nil } else { let k = self.rng.below(n as u32) as usize; self.heap.get(l).items[k].clone() } }
            N::Floor => Value::Num(m::floor(num(a, 0)?)),
            N::Round => Value::Num(m::floor(num(a, 0)? + 0.5)),
            N::Abs => Value::Num(num(a, 0)?.abs()),
            N::Sqrt => { let v = num(a, 0)?; if v < 0.0 { return Err("负数没有平方根。".into()) } Value::Num(v.sqrt()) }
            // Right angles come out exactly, as one would expect of degrees.
            N::Sin | N::Cos => { let d = num(a, 0)? + if f == N::Cos { 90.0 } else { 0.0 }; let r = d - m::floor(d / 360.0) * 360.0; Value::Num(if r == 0.0 || r == 180.0 { 0.0 } else if r == 90.0 { 1.0 } else if r == 270.0 { -1.0 } else { m::sin(r * deg) }) }
            N::Angle => { let (x, y) = if a.len() == 1 { let v = vector(a, 0)?; (v.x, v.y) } else { (num(a, 0)?, num(a, 1)?) }; Value::Num(m::atan2(y, x) / deg) }
            N::Ln => { let v = num(a, 0)?; if v <= 0.0 { return Err("只有正数才有对数。".into()) } Value::Num(m::ln(v)) }
            N::Min | N::Max => {
                let l: Vec<Value> = if let [Value::List(l)] = a { self.pay(self.heap.get(*l).items.len()); self.heap.get(*l).items.clone() } else { a.to_vec() };
                if l.is_empty() { return Ok(Value::Nil) }
                let mut v = num(&l, 0)?;
                for i in 1..l.len() { let x = num(&l, i)?; v = if f == N::Min { v.min(x) } else { v.max(x) } }
                Value::Num(v)
            }
            N::Clamp => { let (v, lo, hi) = (num(a, 0)?, num(a, 1)?, num(a, 2)?); Value::Num(v.min(hi).max(lo)) }
            N::Mix => { let t = num(a, 2)?; match (&a[0], &a[1]) { (Value::Vec(x), Value::Vec(y)) => sound4(*x + (*y - *x) * t)?, _ => { let (x, y) = (num(a, 0)?, num(a, 1)?); sound(x + (y - x) * t)? } } }
            N::Vector => { let g = |i: usize| if i < a.len() { num(a, i) } else { Ok(0.0) }; Value::Vec(v4(g(0)?, g(1)?, g(2)?, g(3)?)) }
            N::Len => match &a[0] { Value::Vec(v) => sound(v.len())?, Value::List(l) => Value::Num(self.heap.get(*l).items.len() as f64), Value::Text(t) => { self.pay(t.len()); Value::Num(t.chars().count() as f64) } v => return Err(format!("{}没有长短。", v.kind())) },
            N::Unit => { let v = vector(a, 0)?; let l = v.len(); if l > 0.0 && l.is_finite() { Value::Vec(v * (1.0 / l)) } else { Value::Vec(V4::ZERO) } }
            N::Dot => sound(vector(a, 0)?.dot(vector(a, 1)?))?,
            N::Cross => sound4(vector(a, 0)?.xyz().cross(vector(a, 1)?.xyz()).ext(0.0))?,
            N::Dist => sound((vector(a, 0)? - vector(a, 1)?).len())?,
            N::Turn => { let (v, x, d) = (vector(a, 0)?, vector(a, 1)?.xyz(), num(a, 2)?); let l = x.len(); if l > 0.0 { sound4(Quat::axis_angle(x * (1.0 / l), d * deg).rot(v.xyz()).ext(v.w))? } else { Value::Vec(v) } }
            N::List => { let n = num(a, 0)?; if !(0.0..=20_000.0).contains(&n) { return Err("一列最多两万个。".into()) } self.pay(n as usize); self.heap.list(vec![a[1].clone(); n as usize]) }
            N::Push => { let l = list(a, 0)?; if let Some(o) = self.heap.change(l) { o.items.push(a[1].clone()) } self.heap.fresh += 40; a[0].clone() }
            N::Take => {
                let l = list(a, 0)?;
                let i = if a.len() > 1 { num(a, 1)? } else { -1.0 };
                let n = self.heap.get(l).items.len();
                self.pay(n);
                let k = if i < 0.0 { i + n as f64 } else { i };
                match self.heap.change(l) { Some(o) if k >= 0.0 && (k as usize) < n => o.items.remove(k as usize), _ => Value::Nil }
            }
            N::Has | N::Find => {
                let k = match &a[0] {
                    Value::Text(t) => { self.pay(t.len()); let s = self.read(&a[1]); t.find(&s).map(|b| t[..b].chars().count()) }
                    _ => { let l = list(a, 0)?; self.pay(self.heap.get(l).items.len()); self.heap.get(l).items.iter().position(|v| *v == a[1]) }
                };
                if f == N::Has { Value::Bool(k.is_some()) } else { Value::Num(k.map_or(-1.0, |k| k as f64)) }
            }
            N::Sort => {
                let l = list(a, 0)?;
                let mut v = self.heap.get(l).items.clone();
                self.pay(v.len() * 8);
                if v.iter().all(|v| matches!(v, Value::Num(_))) { v.sort_by(|a, b| if let (Value::Num(a), Value::Num(b)) = (a, b) { a.total_cmp(b) } else { std::cmp::Ordering::Equal }) }
                else if v.iter().all(|v| matches!(v, Value::Text(_))) { v.sort_by(|a, b| if let (Value::Text(a), Value::Text(b)) = (a, b) { a.cmp(b) } else { std::cmp::Ordering::Equal }) }
                else { return Err("只有全是数，或全是文字的列表能排序。".into()) }
                if let Some(o) = self.heap.change(l) { o.items = v }
                a[0].clone()
            }
            N::Text => { let s = match (&a[0], a.len()) { (Value::Num(v), 2) => format!("{:.*}", num(a, 1)?.clamp(0.0, 12.0) as usize, v), (v, _) => self.read(v) }; self.heap.fresh += s.len(); Value::text(cut(&s, TEXT)) }
            N::Number => match &a[0] { Value::Num(v) => Value::Num(*v), Value::Text(t) => t.trim().parse::<f64>().ok().filter(|v| v.is_finite()).map_or(Value::Nil, Value::Num), Value::Bool(b) => Value::Num(*b as u8 as f64), _ => Value::Nil },
            N::Say => { let s = self.read(&a[0]); self.said = Some(Arc::from(cut(&s, 240))); Value::Nil }
            N::Clear => { let c = if a.is_empty() { 0 } else { num(a, 0)? as i64 & 15 }; self.screen.clear(); self.screen.resize(SCREEN * SCREEN, c as u8); self.pay(2000); Value::Nil }
            N::Plot => { let (x, y, c) = (dot(num(a, 0)?), dot(num(a, 1)?), num(a, 2)?); self.box_(x, y, 1, 1, c); Value::Nil }
            N::Look => { let (x, y) = (dot(num(a, 0)?), dot(num(a, 1)?)); let s = SCREEN as i32; if (0..s).contains(&x) && (0..s).contains(&y) { Value::Num(self.screen.get((y * s + x) as usize).copied().unwrap_or(0) as f64) } else { Value::Nil } }
            N::Line => { let (x0, y0, x1, y1, c) = (num(a, 0)?, num(a, 1)?, num(a, 2)?, num(a, 3)?, num(a, 4)?); self.line(x0, y0, x1, y1, c); Value::Nil }
            N::Fill => { let (x, y) = (num(a, 0)?, num(a, 1)?); let (x0, y0) = (dot(x), dot(y)); self.box_(x0, y0, dot(x + num(a, 2)?) - x0, dot(y + num(a, 3)?) - y0, num(a, 4)?); Value::Nil }
            N::Frame => {
                let (x, y) = (num(a, 0)?, num(a, 1)?);
                let (x0, y0) = (dot(x), dot(y));
                let (w, h, c) = (dot(x + num(a, 2)?) - x0, dot(y + num(a, 3)?) - y0, num(a, 4)?);
                self.box_(x0, y0, w, 1, c); self.box_(x0, y0 + h - 1, w, 1, c); self.box_(x0, y0, 1, h, c); self.box_(x0 + w - 1, y0, 1, h, c);
                Value::Nil
            }
            N::Disc | N::Circle => { let (x, y, r, c) = (num(a, 0)?, num(a, 1)?, num(a, 2)?, num(a, 3)?); self.disc(x, y, r, c, f == N::Circle); Value::Nil }
            N::Write => { let s = self.read(&a[0]); let k = if a.len() > 4 { num(a, 4)?.clamp(1.0, 8.0) as i32 } else { 1 }; Value::Num(self.write(&s, dot(num(a, 1)?), dot(num(a, 2)?), num(a, 3)?, k) as f64) }
            N::Image => {
                let rows: Vec<Arc<str>> = match &a[0] { Value::Text(t) => vec![t.clone()], _ => self.heap.get(list(a, 0)?).items.iter().filter_map(|v| if let Value::Text(t) = v { Some(t.clone()) } else { None }).take(SCREEN).collect() };
                let (x, y, k) = (dot(num(a, 1)?), dot(num(a, 2)?), if a.len() > 3 { num(a, 3)?.clamp(1.0, 16.0) as i32 } else { 1 });
                for (j, r) in rows.iter().enumerate() { for (i, c) in r.chars().take(SCREEN).enumerate() { if let Some(c) = c.to_digit(16) { self.box_(x + i as i32 * k, y + j as i32 * k, k, k, c as f64) } } }
                Value::Nil
            }
        })
    }

    // The little screen.
    fn box_(&mut self, x: i32, y: i32, w: i32, h: i32, c: f64) {
        let s = SCREEN as i32;
        if self.screen.is_empty() { self.screen.resize(SCREEN * SCREEN, 0) }
        let (x0, x1, y0, y1) = (x.max(0), (x + w).min(s), y.max(0), (y + h).min(s));
        self.gas = self.gas.saturating_sub(1);
        if x1 <= x0 || y1 <= y0 { return }
        self.pay(((x1 - x0) * (y1 - y0)) as usize);
        let c = c as i64 as u8 & 15;
        for y in y0..y1 { self.screen[(y * s + x0) as usize..(y * s + x1) as usize].fill(c) }
    }
    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: f64) {
        // Cut to the screen first, so that a line to the end of the world costs no more than others.
        let (dx, dy) = (x1 - x0, y1 - y0);
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        for (p, q) in [(-dx, x0 + 1.0), (dx, SCREEN as f64 + 1.0 - x0), (-dy, y0 + 1.0), (dy, SCREEN as f64 + 1.0 - y0)] {
            if p == 0.0 { if q < 0.0 { return } } else { let t = q / p; if p < 0.0 { t0 = t0.max(t) } else { t1 = t1.min(t) } }
        }
        if t0 > t1 || !dx.is_finite() || !dy.is_finite() { return }
        let (xa, ya, xb, yb) = (x0 + dx * t0, y0 + dy * t0, x0 + dx * t1, y0 + dy * t1);
        let n = m::floor((xb - xa).abs().max((yb - ya).abs())) as i32 + 1;
        for i in 0..=n { let t = i as f64 / n as f64; self.box_(dot(xa + (xb - xa) * t), dot(ya + (yb - ya) * t), 1, 1, c) }
    }
    fn disc(&mut self, x: f64, y: f64, r: f64, c: f64, ring: bool) {
        if r < 0.0 { return }
        let (cx, cy) = (dot(x), dot(y));
        let r = r.min(400.0);
        let n = m::floor(r) as i32;
        let half = |j: i32| m::floor((r * r - (j * j) as f64).max(0.0).sqrt() + 0.35) as i32;
        for j in -n..=n {
            let w = half(j);
            if !ring { self.box_(cx - w, cy + j, 2 * w + 1, 1, c); continue }
            // As thin as it can be without holes.
            let k = if j.abs() < n { (half(j.abs() + 1) + 1).min(w) } else { 0 };
            self.box_(cx - w, cy + j, w - k + 1, 1, c);
            self.box_(cx + k, cy + j, w - k + 1, 1, c);
        }
    }
    /// Returns where the next letter would stand.
    fn write(&mut self, s: &str, x: i32, y: i32, c: f64, k: i32) -> i32 {
        let (mut px, mut py) = (x, y);
        for ch in s.chars().take(400) {
            if ch == '\n' { px = x; py += 16 * k; continue }
            let (w, rows) = font::glyph(ch);
            self.gas = self.gas.saturating_sub(8);
            if px < SCREEN as i32 && px + w * k > 0 && py < SCREEN as i32 && py + 16 * k > 0 {
                for (j, r) in rows.iter().enumerate() {
                    let mut i = 0;
                    while i < w {
                        if r >> (15 - i) & 1 == 0 { i += 1; continue }
                        let from = i;
                        while i < w && r >> (15 - i) & 1 == 1 { i += 1 }
                        self.box_(px + from * k, py + j as i32 * k, (i - from) * k, k, c);
                    }
                }
            }
            px += w * k;
        }
        px
    }

    /// Two machines with the same hash will go on doing the same things.
    pub fn hash(&self) -> u64 { let mut w = Writer::new(); self.save(&mut w); StateHasher::new().bytes(&w.buf).finish() }
    /// About how many bytes a copy takes.
    pub fn weight(&self) -> usize { 200 + self.globals.len() * 40 + self.screen.len() + self.heap.objects.iter().flatten().map(|o| 48 + o.items.len() * 40 + o.fields.len() * 64).sum::<usize>() }

    /// Writes everything that matters for what comes. Lists are numbered in the order in which one
    /// meets them, so that two machines in the same state write the same bytes.
    pub fn save(&self, w: &mut Writer) {
        let mut place = vec![u32::MAX; self.heap.objects.len()];
        let mut order: Vec<u32> = vec![];
        let mut put = |v: &Value, w: &mut Writer, order: &mut Vec<u32>| match v {
            Value::Nil => w.u8(0), Value::Bool(b) => w.u8(1 + *b as u8),
            Value::Num(v) => if *v == v.trunc() && v.abs() < 1e9 && !(*v == 0.0 && v.is_sign_negative()) { w.u8(3); w.int(*v as i64) } else { w.u8(4); w.f64(*v) },
            Value::Vec(v) => { w.u8(5); for x in v.arr() { w.f64(x) } }
            Value::Text(t) => { w.u8(6); w.str(t) }
            Value::List(l) => { let p = &mut place[*l as usize]; if *p == u32::MAX { *p = order.len() as u32; order.push(*l) } w.u8(7); w.uint(*p as u64) }
            Value::Thing(t) => { w.u8(8); w.uint(*t as u64) }
        };
        w.uint(self.globals.len() as u64);
        for g in &self.globals { put(g, w, &mut order) }
        let mut i = 0;
        while i < order.len() {
            let o = self.heap.get(order[i]);
            w.u8(1);
            w.uint(o.items.len() as u64);
            for v in &o.items { put(v, w, &mut order) }
            w.uint(o.fields.len() as u64);
            for (k, v) in &o.fields { w.str(k); put(v, w, &mut order) }
            i += 1;
        }
        w.u8(0);
        w.u64le(self.rng.state);
        w.u64le(self.rng.inc);
        // Runs of one colour: most of a screen is empty.
        w.bool(!self.screen.is_empty());
        let mut i = 0;
        while i < self.screen.len() { let c = self.screen[i]; let n = self.screen[i..].iter().take_while(|x| **x == c).count(); w.uint(((n as u64 - 1) << 4) | c as u64); i += n }
        self.said.as_ref().map(|s| s.to_string()).enc(w);
        self.broken.enc(w);
    }
    pub fn load(r: &mut Reader) -> Result<Machine, DecodeError> {
        fn get(r: &mut Reader, most: &mut u32) -> Result<Value, DecodeError> {
            Ok(match r.u8()? {
                0 => Value::Nil, 1 => Value::Bool(false), 2 => Value::Bool(true), 3 => Value::Num(r.int()? as f64), 4 => Value::Num(r.finite()?),
                5 => Value::Vec(v4(r.finite()?, r.finite()?, r.finite()?, r.finite()?)), 6 => Value::text(r.str()?),
                7 => { let k = r.uint()? as u32; *most = (*most).max(k.saturating_add(1)); Value::List(k) }
                8 => Value::Thing(r.uint()? as u32), _ => return Err(DecodeError::BadValue("值")),
            })
        }
        let mut most = 0;
        let n = r.len(1)?;
        let globals = (0..n).map(|_| get(r, &mut most)).collect::<Result<Vec<_>, _>>()?;
        let mut objects = vec![];
        while r.bool()? {
            let n = r.len(1)?;
            let items = (0..n).map(|_| get(r, &mut most)).collect::<Result<Vec<_>, _>>()?;
            let n = r.len(2)?;
            let fields = (0..n).map(|_| Ok((Arc::from(r.str()?), get(r, &mut most)?))).collect::<Result<Vec<_>, DecodeError>>()?;
            objects.push(Some(Object { items, fields }));
        }
        if most as usize > objects.len() { return Err(DecodeError::BadValue("列表")) }
        let rng = Rng { state: r.u64le()?, inc: r.u64le()? | 1 };
        let mut screen = vec![];
        if r.bool()? { while screen.len() < SCREEN * SCREEN { let v = r.uint()?; let n = (v >> 4) as usize + 1; if n > SCREEN * SCREEN - screen.len() { return Err(DecodeError::BadValue("屏")) } screen.resize(screen.len() + n, (v & 15) as u8) } }
        Ok(Machine { globals, heap: Heap { objects, free: vec![], fresh: 0 }, rng, screen, said: Option::<String>::dec(r)?.map(Arc::from), broken: Codec::dec(r)?, gas: RATION })
    }
}
