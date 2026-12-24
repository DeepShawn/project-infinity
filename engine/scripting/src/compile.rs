//! From words to steps of a simple stack machine, in a single pass.

use std::sync::Arc;
use crate::{Fault, lex::{Key, Tok, Token, scan}, vm::{Api, NAMES, NATIVES}};

/// One step. Numbers behind a name point into tables, at slots of the stack, or at other steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Num(f64), Str(u32), Nil, True, False,
    Global(u32), SetGlobal(u32), Local(u32), SetLocal(u32),
    Pop(u32), Add, Sub, Mul, Div, Mod, Pow, Neg, Not, Eq, Ne, Lt, Le, Gt, Ge,
    Jump(u32), /** Takes the value away. */ Unless(u32), /** Leaves it if it jumps. */ And(u32), Or(u32),
    Call { f: u32, n: u8 }, Native { f: u16, n: u8 }, Host { f: u16, n: u8 }, Return,
    List(u32), Index, SetIndex, Prop(u32), SetProp(u32), Twice, Twice2,
    /** `slot` holds the counter, the two behind it the end and the stride. */ ForTest { slot: u32, out: u32 }, ForNext { slot: u32, back: u32 },
    /** `slot` holds what is walked through, then the position, then the thing itself. */ Each { slot: u32, out: u32 },
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Function { pub name: String, pub args: u8, pub start: u32, /** The step after its last one. */ pub end: u32, /** The names of the arguments. */ pub takes: Vec<String> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program { pub source: String, pub code: Vec<Op>, pub lines: Vec<u32>, pub texts: Vec<Arc<str>>, pub functions: Vec<Function>, pub globals: Vec<String> }
impl Program {
    pub fn find(&self, name: &str) -> Option<u32> { self.functions.iter().position(|f| f.name == name).map(|i| i as u32) }
    /// What happens before the first moment: the lines outside of all laws, and the laws they call.
    /// Programs that begin alike have left the same world behind, however they go on.
    pub fn beginning(&self) -> Vec<String> {
        let mut out = self.globals.clone();
        let mut calls = vec![0usize];
        let mut at = 0;
        while at < calls.len() {
            let f = &self.functions[calls[at]];
            out.push(format!("{}/{}", f.name, f.args));
            // The top level is everything that lies in no law.
            let mine: Vec<usize> = if calls[at] == 0 { (0..self.code.len()).filter(|k| !self.functions.iter().skip(1).any(|g| (g.start as usize..g.end as usize).contains(k))).collect() } else { (f.start as usize..f.end as usize).collect() };
            let to = |k: u32| mine.partition_point(|m| *m < k as usize);
            for &k in &mine {
                let word = |k: u32| self.texts[k as usize].to_string();
                out.push(match self.code[k] {
                    Op::Str(k) => format!("\"{}", word(k)), Op::Prop(k) => format!(".{}", word(k)), Op::SetProp(k) => format!("={}", word(k)),
                    Op::Jump(k) => format!("j{}", to(k)), Op::Unless(k) => format!("u{}", to(k)), Op::And(k) => format!("a{}", to(k)), Op::Or(k) => format!("o{}", to(k)),
                    Op::ForTest { slot, out } => format!("t{slot} {}", to(out)), Op::ForNext { slot, back } => format!("n{slot} {}", to(back)), Op::Each { slot, out } => format!("e{slot} {}", to(out)),
                    Op::Call { f, n } => { if !calls.contains(&(f as usize)) { calls.push(f as usize) } format!("c{} {n}", self.functions[f as usize].name) }
                    // The names of the top level lie in the order in which they were first written.
                    o => format!("{o:?}"),
                });
            }
            at += 1;
        }
        out
    }
}

struct Loop { depth: usize, breaks: Vec<usize>, nexts: Vec<usize> }
struct Comp<'a> { t: Vec<Token>, i: usize, p: Program, locals: Vec<String>, loops: Vec<Loop>, api: &'a [Api], inside: bool, deep: u32 }
type R<T> = Result<T, Fault>;

/// Reads a program. `api` lists what the world around it offers.
pub fn compile(source: &str, api: &[Api]) -> R<Program> {
    let mut c = Comp { t: scan(source)?, i: 0, p: Program { source: source.into(), ..Default::default() }, locals: vec![], loops: vec![], api, inside: false, deep: 0 };
    c.p.functions.push(Function { name: String::new(), ..Default::default() });
    // Names of the top level may be used before the line that brings them.
    let mut d = 0;
    for k in 0..c.t.len() {
        match (&c.t[k].tok, c.t.get(k + 1).map(|t| &t.tok)) {
            (Tok::Op("{"), _) => d += 1,
            (Tok::Op("}"), _) => d -= 1,
            (Tok::Key(Key::Let), Some(Tok::Name(n))) if d == 0 => if !c.p.globals.contains(n) { let n = n.clone(); c.p.globals.push(n) },
            (Tok::Key(Key::Fn), Some(Tok::Name(n))) if d == 0 => {
                let line = c.t[k].line;
                if c.p.find(n).is_some() { return Err(Fault { line, text: format!("「{n}」已经写过一次了。") }) }
                let mut takes = vec![];
                let mut j = k + 3;
                while let Some(Tok::Name(a)) = c.t.get(j).map(|t| &t.tok) { takes.push(a.clone()); j += 1; if c.t.get(j).map(|t| &t.tok) == Some(&Tok::Op(",")) { j += 1 } }
                let f = Function { name: n.clone(), args: takes.len().min(255) as u8, start: 0, end: 0, takes };
                c.p.functions.push(f);
            }
            _ => {}
        }
    }
    while !c.at(&Tok::End) { c.statement()? }
    c.emit(Op::Nil);
    c.emit(Op::Return);
    if c.p.code.len() > 40_000 { return Err(Fault { line: 1, text: "太长了，写短一些。".into() }) }
    Ok(c.p)
}
/// How many letters have to change to make one word from the other.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 0..a.len() { let mut last = row[0]; row[0] = i + 1; for j in 0..b.len() { let up = row[j + 1]; row[j + 1] = (up + 1).min(row[j] + 1).min(last + (a[i] != b[j]) as usize); last = up } }
    row[b.len()]
}

impl Comp<'_> {
    fn tok(&self) -> &Tok { &self.t[self.i].tok }
    fn at(&self, t: &Tok) -> bool { self.tok() == t }
    fn line(&self) -> u32 { self.t[self.i].line }
    fn fail<T>(&self, s: impl Into<String>) -> R<T> { Err(Fault { line: self.line(), text: s.into() }) }
    fn next(&mut self) -> Tok { let t = self.t[self.i].tok.clone(); if self.i + 1 < self.t.len() { self.i += 1 } t }
    fn take(&mut self, op: &'static str) -> bool { let y = self.at(&Tok::Op(op)); if y { self.next(); } y }
    fn key(&mut self, k: Key) -> bool { let y = self.at(&Tok::Key(k)); if y { self.next(); } y }
    fn want(&mut self, op: &'static str) -> R<()> { if self.take(op) { Ok(()) } else { let s = self.seen(); self.fail(format!("这里应该是「{op}」，却是{s}。")) } }
    fn seen(&self) -> String { match self.tok() { Tok::End => "结尾".into(), Tok::Line => "行尾".into(), Tok::Num(v) => format!("「{v}」"), Tok::Str(s) | Tok::Name(s) => format!("「{s}」"), Tok::Key(k) => format!("「{}」", k.word()), Tok::Op(o) => format!("「{o}」") } }
    fn name(&mut self) -> R<String> { match self.next() { Tok::Name(n) => Ok(n), _ => { self.i -= 1; let s = self.seen(); self.fail(format!("这里应该是一个名字，却是{s}。")) } } }
    fn blank(&mut self) { while self.at(&Tok::Line) { self.next(); } }
    fn emit(&mut self, o: Op) -> usize { self.p.code.push(o); let l = self.t[self.i.saturating_sub(1)].line; self.p.lines.push(l); self.p.code.len() - 1 }
    fn here(&self) -> u32 { self.p.code.len() as u32 }
    /// Lets an earlier jump lead to this place.
    fn land(&mut self, at: usize) {
        let h = self.here();
        match &mut self.p.code[at] { Op::Jump(t) | Op::Unless(t) | Op::And(t) | Op::Or(t) | Op::ForTest { out: t, .. } | Op::Each { out: t, .. } => *t = h, _ => {} }
    }
    fn text(&mut self, s: &str) -> u32 { if let Some(i) = self.p.texts.iter().position(|t| **t == *s) { return i as u32 } self.p.texts.push(s.into()); self.p.texts.len() as u32 - 1 }

    fn block(&mut self) -> R<()> {
        self.blank();
        self.want("{")?;
        self.deep += 1;
        if self.deep > 40 { return self.fail("一层套一层，套得太深了。") }
        let n = self.locals.len();
        loop { self.blank(); if self.take("}") { break } else if self.at(&Tok::End) { return self.fail("少了一个「}」。") } self.statement()? }
        self.forget(n);
        self.deep -= 1;
        Ok(())
    }
    fn forget(&mut self, n: usize) { let k = self.locals.len() - n; if k > 0 { self.emit(Op::Pop(k as u32)); self.locals.truncate(n) } }
    fn local(&mut self, n: &str) -> R<u32> { if self.locals.len() > 200 { return self.fail("名字太多了。") } self.locals.push(n.into()); Ok(self.locals.len() as u32 - 1) }

    fn statement(&mut self) -> R<()> {
        self.blank();
        let line = self.line();
        match self.tok().clone() {
            Tok::End => return Ok(()),
            Tok::Key(Key::Let) => {
                self.next();
                let n = self.name()?;
                if self.take("=") { self.expr(0)? } else { self.emit(Op::Nil); }
                if !self.inside && self.deep == 0 { let g = self.p.globals.iter().position(|g| *g == n).unwrap_or(0); self.emit(Op::SetGlobal(g as u32)); } else { self.local(&n)?; }
            }
            Tok::Key(Key::Fn) => {
                if self.inside || self.deep > 0 { return self.fail("「律」只能写在最外层。") }
                self.next();
                let n = self.name()?;
                self.want("(")?;
                let f = self.p.find(&n).unwrap_or(0) as usize;
                let takes = self.p.functions[f].takes.clone();
                for (k, _) in takes.iter().enumerate() { self.name()?; if k + 1 < takes.len() { self.want(",")? } }
                self.want(")")?;
                let over = self.emit(Op::Jump(0));
                self.p.functions[f].start = self.here();
                self.inside = true;
                for a in &takes { self.local(a)?; }
                self.block()?;
                self.locals.clear();
                self.inside = false;
                self.emit(Op::Nil);
                self.emit(Op::Return);
                self.p.functions[f].end = self.here();
                self.land(over);
            }
            Tok::Key(Key::Return) => {
                if !self.inside { return self.fail("「返回」只能写在「律」里面。") }
                self.next();
                if matches!(self.tok(), Tok::Line | Tok::End | Tok::Op("}")) { self.emit(Op::Nil); } else { self.expr(0)? }
                self.emit(Op::Return);
            }
            Tok::Key(Key::If) => {
                self.next();
                let mut ends = vec![];
                loop {
                    self.expr(0)?;
                    let no = self.emit(Op::Unless(0));
                    self.block()?;
                    // Another line may follow before the 否则.
                    let mark = self.i;
                    self.blank();
                    if !self.key(Key::Else) { self.i = mark; self.land(no); break }
                    ends.push(self.emit(Op::Jump(0)));
                    self.land(no);
                    if !self.key(Key::If) { self.block()?; break }
                }
                for e in ends { self.land(e) }
            }
            Tok::Key(Key::While) => {
                self.next();
                let top = self.here();
                self.expr(0)?;
                let out = self.emit(Op::Unless(0));
                self.body(top)?;
                self.emit(Op::Jump(top));
                self.land(out);
                self.leave();
            }
            Tok::Key(Key::For) => {
                self.next();
                let n = self.name()?;
                self.want("=")?;
                self.expr(0)?;
                let had = self.locals.len();
                if !self.key(Key::To) { return self.fail("写成：从 i = 1 到 10 { … }") }
                // The counter is on the stack already, but its name counts only from here.
                let slot = self.local("")?;
                self.expr(0)?;
                self.local("")?;
                if self.key(Key::Step) { self.expr(0)? } else { self.emit(Op::Num(1.0)); }
                self.local("")?;
                self.locals[slot as usize] = n;
                let top = self.here();
                let out = self.emit(Op::ForTest { slot, out: 0 });
                self.loops.push(Loop { depth: self.locals.len(), breaks: vec![], nexts: vec![] });
                self.block()?;
                let l = self.loops.pop().unwrap();
                for k in l.nexts { self.land(k) }
                self.emit(Op::ForNext { slot, back: top });
                self.land(out);
                for k in l.breaks { self.land(k) }
                self.forget(had);
            }
            Tok::Key(Key::Each) | Tok::Key(Key::Repeat) => {
                let each = self.next() == Tok::Key(Key::Each);
                let n = if each { let n = self.name()?; if !self.key(Key::In) { return self.fail("写成：遍历 x 于 列表 { … }") } n } else { String::new() };
                self.expr(0)?;
                let had = self.locals.len();
                let slot = self.local("")?;
                self.emit(Op::Num(0.0));
                self.local("")?;
                self.emit(Op::Nil);
                self.local(&n)?;
                let top = self.here();
                let out = self.emit(Op::Each { slot, out: 0 });
                self.body(top)?;
                self.emit(Op::Jump(top));
                self.land(out);
                self.leave();
                self.forget(had);
            }
            Tok::Key(k @ (Key::Break | Key::Continue)) => {
                let Some(l) = self.loops.last() else { return self.fail(format!("「{}」只能写在循环里面。", k.word())) };
                let more = self.locals.len() - l.depth;
                self.next();
                if more > 0 { self.emit(Op::Pop(more as u32)); }
                let j = self.emit(Op::Jump(0));
                let l = self.loops.last_mut().unwrap();
                if k == Key::Break { l.breaks.push(j) } else { l.nexts.push(j) }
            }
            _ => self.assign()?,
        }
        if !matches!(self.tok(), Tok::Line | Tok::End | Tok::Op("}")) {
            // Two sentences may share a line when it is clear where the second begins.
            let fresh = matches!(self.tok(), Tok::Name(_) | Tok::Key(Key::Let | Key::Return | Key::If | Key::While | Key::For | Key::Each | Key::Repeat | Key::Break | Key::Continue));
            if !fresh { let s = self.seen(); return Err(Fault { line, text: format!("到{s}这里就看不懂了。") }) }
        }
        Ok(())
    }
    fn body(&mut self, top: u32) -> R<()> {
        self.loops.push(Loop { depth: self.locals.len(), breaks: vec![], nexts: vec![] });
        self.block()?;
        let l = self.loops.last_mut().unwrap();
        for k in std::mem::take(&mut l.nexts) { if let Op::Jump(t) = &mut self.p.code[k] { *t = top } }
        Ok(())
    }
    /// The loop ends here: this is where 跳出 leads.
    fn leave(&mut self) { let l = self.loops.pop().unwrap(); for k in l.breaks { self.land(k) } }

    /// Something is done, or something gets another value.
    fn assign(&mut self) -> R<()> {
        let from = self.p.code.len();
        self.expr(90)?;
        let op = match self.tok() { Tok::Op(o @ ("=" | "+=" | "-=" | "*=" | "/=")) => *o, _ => {
            // A condition or a sum that nobody uses is a mistake more often than not.
            if !matches!(self.p.code.last(), Some(Op::Call { .. } | Op::Native { .. } | Op::Host { .. })) || self.p.code.len() == from { let s = self.seen(); return self.fail(format!("这一句没有做任何事（在{s}之前）。")) }
            self.emit(Op::Pop(1));
            return Ok(());
        } };
        self.next();
        let last = self.p.code.pop().unwrap();
        self.p.lines.pop();
        let math = match op { "+=" => Some(Op::Add), "-=" => Some(Op::Sub), "*=" => Some(Op::Mul), "/=" => Some(Op::Div), _ => None };
        match last {
            Op::Local(_) | Op::Global(_) => {
                if math.is_some() { self.emit(last); }
                self.expr(0)?;
                if let Some(m) = math { self.emit(m); }
                self.emit(match last { Op::Local(k) => Op::SetLocal(k), Op::Global(k) => Op::SetGlobal(k), _ => last });
            }
            Op::Index => { if math.is_some() { self.emit(Op::Twice2); self.emit(Op::Index); } self.expr(0)?; if let Some(m) = math { self.emit(m); } self.emit(Op::SetIndex); }
            Op::Prop(k) => {
                // A vector is a value, not a place: changing one part of it means putting back the whole.
                let part = matches!(&*self.p.texts[k as usize], "x" | "y" | "z" | "w" | "横" | "高" | "深" | "外");
                let place = self.p.code.last().copied();
                if part && matches!(place, Some(Op::Local(_) | Op::Global(_) | Op::Prop(_) | Op::Index)) {
                    let place = place.unwrap();
                    if let Op::Prop(_) | Op::Index = place { self.p.code.pop(); self.p.lines.pop(); self.emit(if let Op::Index = place { Op::Twice2 } else { Op::Twice }); self.emit(place); }
                    if math.is_some() { self.emit(Op::Twice); self.emit(Op::Prop(k)); }
                    self.expr(0)?;
                    if let Some(m) = math { self.emit(m); }
                    self.emit(Op::SetProp(k));
                    self.emit(match place { Op::Local(k) => Op::SetLocal(k), Op::Global(k) => Op::SetGlobal(k), Op::Prop(j) => Op::SetProp(j), _ => Op::SetIndex });
                    if let Op::Prop(_) = place { self.emit(Op::Pop(1)); }
                } else {
                    if math.is_some() { self.emit(Op::Twice); self.emit(Op::Prop(k)); }
                    self.expr(0)?;
                    if let Some(m) = math { self.emit(m); }
                    self.emit(Op::SetProp(k));
                    self.emit(Op::Pop(1));
                }
            }
            _ => return self.fail("等号左边不是可以改变的东西。"),
        }
        Ok(())
    }

    /// An expression whose operators bind at least as tightly as `min`.
    fn expr(&mut self, min: u8) -> R<()> {
        self.deep += 1;
        if self.deep > 60 { return self.fail("一层套一层，套得太深了。") }
        let line = self.line();
        match self.next() {
            Tok::Num(v) => { self.emit(Op::Num(v)); }
            Tok::Str(s) => { let k = self.text(&s); self.emit(Op::Str(k)); }
            Tok::Key(Key::True) => { self.emit(Op::True); }
            Tok::Key(Key::False) => { self.emit(Op::False); }
            Tok::Key(Key::Nil) => { self.emit(Op::Nil); }
            Tok::Key(Key::Not) | Tok::Op("!") => { self.expr(30)?; self.emit(Op::Not); }
            Tok::Op("-") => { self.expr(70)?; if let Some(Op::Num(v)) = self.p.code.last_mut() { *v = -*v } else { self.emit(Op::Neg); } }
            Tok::Op("(") => { self.expr(0)?; self.want(")")? }
            Tok::Op("[") => { let mut n = 0; while !self.take("]") { self.expr(0)?; n += 1; if !self.take(",") { self.want("]")?; break } } self.emit(Op::List(n)); }
            Tok::Name(n) => if self.at(&Tok::Op("(")) { self.call(&n, line, 0)? } else { self.load(&n, line)? },
            _ => { self.i -= 1; let s = self.seen(); return self.fail(format!("这里应该是一个值，却是{s}。")) }
        }
        loop {
            // What clings to a value.
            if self.take(".") {
                let n = match self.next() { Tok::Name(n) => n, Tok::Key(k) => k.word().into(), _ => { self.i -= 1; return self.fail("「.」后面应该是一个名字。") } };
                // `x.加入(y)` is `加入(x, y)`.
                if self.at(&Tok::Op("(")) { self.call(&n, line, 1)?; continue }
                let k = self.text(&n);
                self.emit(Op::Prop(k));
                continue;
            }
            if self.at(&Tok::Op("[")) { self.next(); self.expr(0)?; self.want("]")?; self.emit(Op::Index); continue }
            let (p, op) = match self.tok() {
                Tok::Key(Key::Or) | Tok::Op("||") => (10, None), Tok::Key(Key::And) | Tok::Op("&&") => (20, None),
                Tok::Op("==") => (40, Some(Op::Eq)), Tok::Op("!=") => (40, Some(Op::Ne)), Tok::Op("<") => (40, Some(Op::Lt)), Tok::Op("<=") => (40, Some(Op::Le)), Tok::Op(">") => (40, Some(Op::Gt)), Tok::Op(">=") => (40, Some(Op::Ge)),
                Tok::Op("+") => (50, Some(Op::Add)), Tok::Op("-") => (50, Some(Op::Sub)), Tok::Op("*") => (60, Some(Op::Mul)), Tok::Op("/") => (60, Some(Op::Div)), Tok::Op("%") => (60, Some(Op::Mod)), Tok::Op("^") => (80, Some(Op::Pow)),
                _ => break,
            };
            if p < min { break }
            self.next();
            self.blank();
            match op {
                // Powers stand on each other's shoulders: 2^3^2 is 2^9.
                Some(Op::Pow) => { self.expr(80)?; self.emit(Op::Pow); }
                Some(o) => { self.expr(p + 1)?; self.emit(o); }
                None => { let j = self.emit(if p == 10 { Op::Or(0) } else { Op::And(0) }); self.expr(p + 1)?; self.land(j) }
            }
        }
        self.deep -= 1;
        Ok(())
    }
    fn load(&mut self, n: &str, line: u32) -> R<()> {
        if let Some(k) = self.locals.iter().rposition(|l| l == n) { self.emit(Op::Local(k as u32)); return Ok(()) }
        if let Some(k) = self.p.globals.iter().position(|g| g == n) { self.emit(Op::Global(k as u32)); return Ok(()) }
        // Constants that the world around offers are functions without arguments.
        if let Some(k) = self.api.iter().position(|a| a.takes == (0, 0) && (a.name == n || a.word == n)) { self.emit(Op::Host { f: k as u16, n: 0 }); return Ok(()) }
        if let Some(c) = NAMES.iter().find(|c| c.0 == n || c.1 == n) { self.emit(Op::Num(c.2)); return Ok(()) }
        if self.p.find(n).is_some() || self.api.iter().any(|a| a.name == n || a.word == n) || NATIVES.iter().any(|a| a.name == n || a.word == n) { return Err(Fault { line, text: format!("「{n}」后面要有括号，里面写给它的东西。") }) }
        let near = self.near(n);
        Err(Fault { line, text: format!("没有「{n}」。{}", near.map_or("先用「令」给它一个值。".into(), |s| format!("是不是「{s}」？"))) })
    }
    fn near(&self, n: &str) -> Option<String> {
        let all = self.locals.iter().chain(&self.p.globals).map(String::as_str).chain(self.p.functions.iter().map(|f| f.name.as_str())).chain(self.api.iter().chain(NATIVES).flat_map(|a| [a.name, a.word])).chain(NAMES.iter().map(|c| c.0));
        let most = (n.chars().count() / 2).max(1);
        all.filter(|s| !s.is_empty()).map(|s| (distance(s, n), s)).filter(|d| d.0 <= most && d.0 < n.chars().count().max(2)).min_by_key(|d| d.0).map(|d| d.1.into())
    }
    fn call(&mut self, name: &str, line: u32, had: usize) -> R<()> {
        self.want("(")?;
        let mut n = had;
        while !self.take(")") { self.expr(0)?; n += 1; if !self.take(",") { self.want(")")?; break } }
        let wrong = |lo: usize, hi: usize| Fault { line, text: if lo == hi { format!("「{name}」要 {lo} 个值，这里给了 {n} 个。") } else { format!("「{name}」要 {lo} 到 {hi} 个值，这里给了 {n} 个。") } };
        if let Some(f) = self.p.find(name).filter(|f| *f > 0) { let k = self.p.functions[f as usize].args as usize; if n != k { return Err(wrong(k, k)) } self.emit(Op::Call { f, n: n as u8 }); return Ok(()) }
        if let Some(f) = self.api.iter().position(|a| a.name == name || a.word == name) { let (a, b) = self.api[f].takes; if n < a as usize || n > b as usize { return Err(wrong(a as usize, b as usize)) } self.emit(Op::Host { f: f as u16, n: n as u8 }); return Ok(()) }
        if let Some(f) = NATIVES.iter().position(|a| a.name == name || a.word == name) { let (a, b) = NATIVES[f].takes; if n < a as usize || n > b as usize { return Err(wrong(a as usize, b as usize)) } self.emit(Op::Native { f: f as u16, n: n as u8 }); return Ok(()) }
        let near = self.near(name);
        Err(Fault { line, text: format!("没有叫「{name}」的律。{}", near.map_or(String::new(), |s| format!("是不是「{s}」？"))) })
    }
}
