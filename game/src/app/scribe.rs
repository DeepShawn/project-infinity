//! The writing desk. Programs are put together from words that lie ready under the thumb: which
//! ones depends on what the program needs next. Whatever is written is always neat, a number is
//! turned like a wheel, and the universe above follows at once.

use super::{pen::*, touch::*};
use crate::sandbox::{World, realm::{self, API, Law}};
use inf_audio::Kind;
use inf_renderer::Align;
use inf_script::{Api, COLOURS, Fault, Look, NAMES, NATIVES, Piece, pieces, tidy};

/// A text with a place in it. Edits are made word by word, and the text stays neat.
#[derive(Clone, Default)]
pub struct Page {
    pub text: String, pub words: Vec<Piece>,
    /// Before which word one stands, and whether that word itself is chosen.
    pub at: usize, pub on: bool,
    past: Vec<(String, usize, bool)>, future: Vec<(String, usize, bool)>,
    /// A space was typed: the next letter begins a new word. A quote was: the next ones are text.
    open: bool, quote: bool,
}
impl Page {
    pub fn new(text: &str) -> Page { let mut p = Page::default(); p.set(tidy(text)); p.at = p.words.len(); p }
    fn set(&mut self, t: String) { self.words = pieces(&t); self.text = t; self.at = self.at.min(self.words.len()); self.on &= self.at < self.words.len() }
    pub fn word(&self, i: usize) -> &str { self.words.get(i).map_or("", |p| &self.text[p.from..p.to]) }
    fn look(&self, i: usize) -> Option<Look> { self.words.get(i).map(|p| p.look) }
    fn mark(&mut self) { self.past.push((self.text.clone(), self.at, self.on)); if self.past.len() > 120 { self.past.remove(0); } self.future.clear() }
    /// Puts words in place of `n` words from `i` on. Returns how many they are.
    fn splice(&mut self, i: usize, n: usize, s: &str) -> usize {
        let from = self.words.get(i).map_or(self.text.len(), |p| p.from);
        let to = if n == 0 { from } else { self.words[(i + n - 1).min(self.words.len() - 1)].to };
        let t = tidy(&format!("{} {s} {}", &self.text[..from], &self.text[to..]));
        self.set(t);
        pieces(s).len()
    }
    /// Writes something at the place, or instead of the chosen word. Stops at the first gap in it.
    pub fn put(&mut self, s: &str) {
        self.mark();
        let n = self.on as usize;
        // What is between brackets and has only gaps in it takes in the word it replaces.
        let i = self.at;
        let k = self.splice(i, n, s);
        self.at = (i + k).min(self.words.len());
        self.on = false;
        if let Some(g) = (i..self.at).find(|k| self.look(*k) == Some(Look::Hole)) { self.at = g; self.on = true }
    }
    /// The number at the place: chosen, or just written.
    pub fn number(&self) -> Option<usize> { if self.on { Some(self.at) } else { self.at.checked_sub(1) }.filter(|i| self.look(*i) == Some(Look::Num)) }
    /// A digit or a point: goes on with the number that was just written.
    pub fn digit(&mut self, c: char) {
        match self.at.checked_sub(1).filter(|i| !self.on && self.look(*i) == Some(Look::Num)) {
            Some(i) => { let w = self.word(i).to_string(); if c == '.' && w.contains('.') || w.len() > 14 { return } self.mark(); self.splice(i, 1, &format!("{w}{c}")); }
            None => self.put(&if c == '.' { "0.".to_string() } else { c.to_string() }),
        }
    }
    /// A letter from a keyboard.
    pub fn letter(&mut self, c: char) {
        let last = self.at.checked_sub(1).filter(|_| !self.on);
        let look = last.and_then(|i| self.look(i));
        let w = last.map_or("", |i| self.word(i)).to_string();
        // Between quotes and behind `//` everything is text.
        if self.quote && look == Some(Look::Str) { if c == '"' { self.quote = false } else { self.grow(last.unwrap(), &format!("{}{c}\"", &w[..w.len() - 1])) } return }
        self.quote = false;
        if c.is_whitespace() { self.open = true; return }
        let open = std::mem::take(&mut self.open);
        match last {
            Some(i) if look == Some(Look::Note) => self.grow(i, &format!("{w}{}{c}", if open { " " } else { "" })),
            Some(i) if !open && (c.is_alphanumeric() || c == '_') && matches!(look, Some(Look::Name | Look::Key)) => self.grow(i, &format!("{w}{c}")),
            Some(_) if !open && look == Some(Look::Num) && (c.is_ascii_digit() || c == '.') => self.digit(c),
            Some(i) if !open && ["==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "&&", "||", "//"].contains(&&*format!("{w}{c}")) => self.grow(i, &format!("{w}{c}")),
            _ if c == '"' => { self.put("\"\""); self.quote = true }
            _ => self.put(&c.to_string()),
        }
    }
    fn grow(&mut self, i: usize, w: &str) { self.mark(); let k = self.splice(i, 1, w); self.at = i + k }
    fn stand(&mut self, at: usize, on: bool) { (self.at, self.on, self.open, self.quote) = (at, on, false, false) }
    /// Takes away the chosen word, or the last letter of what was just written, or the word before.
    pub fn rub(&mut self) {
        if self.on { self.mark(); let i = self.at; self.splice(i, 1, ""); (self.at, self.on) = (i.min(self.words.len()), false); return }
        let Some(i) = self.at.checked_sub(1) else { return };
        self.mark();
        let w = self.word(i).to_string();
        if self.look(i) == Some(Look::Num) && w.chars().count() > 1 { let k = w.char_indices().last().unwrap().0; self.splice(i, 1, &w[..k]); self.at = i + 1; return }
        self.splice(i, 1, "");
        self.at = i;
    }
    /// What the same key does on a real keyboard: it takes away one letter.
    pub fn back(&mut self) {
        let Some(i) = self.at.checked_sub(1).filter(|_| !self.on) else { return self.rub() };
        if std::mem::take(&mut self.open) { return }
        let (w, look) = (self.word(i).to_string(), self.look(i));
        let less = |k: usize| w.char_indices().rev().nth(k - 1).map_or(0, |c| c.0);
        match look {
            // From behind a text back into it; and a letter less; and at last no text at all.
            Some(Look::Str) if !self.quote => self.quote = true,
            Some(Look::Str) if w.chars().count() > 2 => { self.grow(i, &format!("{}\"", &w[..less(2)])); self.quote = true }
            Some(Look::Str | Look::Line) | None => { self.quote = false; self.rub() }
            _ if w.chars().count() > 1 => self.grow(i, &w[..less(1)]),
            _ => self.rub(),
        }
    }
    pub fn go(&mut self, by: i32) { let at = if self.on && by > 0 { self.at + 1 } else { self.at.saturating_add_signed(by as isize) }; self.stand(at.min(self.words.len()), false) }
    /// The next gap, from here on and round again.
    pub fn gap(&mut self) -> bool {
        let n = self.words.len();
        let Some(k) = (1..=n).map(|k| (self.at + k - !self.on as usize) % n).find(|k| self.look(*k) == Some(Look::Hole)) else { return false };
        (self.at, self.on) = (k, true);
        true
    }
    pub fn gaps(&self) -> bool { self.words.iter().any(|p| p.look == Look::Hole) }
    pub fn undo(&mut self) -> bool { let Some(p) = self.past.pop() else { return false }; self.future.push((self.text.clone(), self.at, self.on)); self.set(p.0); (self.at, self.on) = (p.1, p.2); true }
    pub fn redo(&mut self) -> bool { let Some(p) = self.future.pop() else { return false }; self.past.push((self.text.clone(), self.at, self.on)); self.set(p.0); (self.at, self.on) = (p.1, p.2); true }
    /// Turns the number at word `i` by so many notches; `fine` adds a decimal place. Returns the new place.
    pub fn turn(&mut self, i: usize, by: i32, fine: u32) -> usize {
        let w = self.word(i).to_string();
        let Ok(v) = w.parse::<f64>() else { return i };
        // A minus that stands for itself belongs to the number.
        let less = i > 0 && self.word(i - 1) == "-" && match i.checked_sub(2) { None => true, Some(k) => match self.look(k) { Some(Look::Op) => !matches!(self.word(k), ")" | "]"), Some(l) => matches!(l, Look::Key | Look::Line), None => true } };
        let d = (w.split_once('.').map_or(0, |p| p.1.len() as u32) + fine).min(9) as i32;
        let mut notch = 10f64.powi(-d);
        while fine == 0 && v.abs() / notch > 2000.0 { notch *= 10.0 }
        let q = if less { -v } else { v } + by as f64 * notch;
        let q = (q / notch).round() * notch;
        let s = format!("{:.*}", d as usize, q.abs());
        let less2 = q < -0.5 * notch;
        let (i, n) = if less { (i - 1, 2) } else { (i, 1) };
        self.splice(i, n, &if less2 { format!("-{s}") } else { s });
        self.at = i + less2 as usize;
        self.on = true;
        self.at
    }
    /// The names a program has given: things, and laws with what they take.
    pub fn names(&self) -> (Vec<String>, Vec<(String, Vec<String>)>) {
        let (mut things, mut laws) = (vec![], vec![]);
        for i in 0..self.words.len() {
            let next = self.word(i + 1);
            match self.word(i) {
                "令" | "let" | "从" | "for" | "遍历" | "each" if self.look(i + 1) == Some(Look::Name) => if !things.iter().any(|t| t == next) { things.push(next.to_string()) },
                "律" | "fn" if self.look(i + 1) == Some(Look::Name) => {
                    let takes: Vec<String> = (i + 3..self.words.len()).step_by(2).map_while(|k| (self.look(k) == Some(Look::Name)).then(|| self.word(k).to_string())).collect();
                    for t in &takes { if !things.contains(t) { things.push(t.clone()) } }
                    laws.push((next.to_string(), takes));
                }
                _ => {}
            }
        }
        (things, laws)
    }
    /// Gives a name another name, everywhere.
    pub fn rename(&mut self, old: &str, new: &str) {
        self.mark();
        let (at, on) = (self.at, self.on);
        let mut t = String::with_capacity(self.text.len());
        let mut k = 0;
        for p in &self.words { t.push_str(&self.text[k..p.from]); t.push_str(if p.look == Look::Name && &self.text[p.from..p.to] == old { new } else { &self.text[p.from..p.to] }); k = p.to }
        t.push_str(&self.text[k..]);
        self.set(t);
        (self.at, self.on) = (at, on);
    }
    /// How many blocks are open before word `i`.
    fn depth(&self, i: usize) -> i32 { (0..i).map(|k| match self.word(k) { "{" => 1, "}" => -1, _ => 0 }).sum::<i32>().max(0) }
    /// The law or the ability whose brackets one stands in, and at which of its places.
    fn within(&self) -> Option<(&str, usize)> {
        let (mut deep, mut nth) = (0, 0);
        for k in (0..self.at).rev() {
            match self.word(k) {
                ")" | "]" => deep += 1,
                "(" if deep == 0 => return (k > 0 && self.look(k - 1) == Some(Look::Name)).then(|| (self.word(k - 1), nth)),
                "(" | "[" => { if deep == 0 { return None } deep -= 1 }
                "," if deep == 0 => nth += 1,
                "{" | "}" => return None,
                _ => {}
            }
        }
        None
    }
}

/// A word that can be put in: what it says and what it writes.
#[derive(Clone)]
struct Chip { say: String, put: String, tone: [f32; 3] }
fn chip(say: &str, put: &str, tone: [f32; 3]) -> Chip { Chip { say: say.into(), put: put.into(), tone } }
const SKY: [f32; 3] = [0.62, 0.82, 1.0];
const SAGE: [f32; 3] = [0.70, 0.90, 0.74];
const ROSE: [f32; 3] = [0.98, 0.72, 0.64];
fn known(w: &str) -> Option<&'static Api> { API.iter().chain(NATIVES).find(|a| a.name == w || a.word == w) }
/// An ability with a gap for everything it needs.
fn call(a: &Api) -> String { if a.takes == (0, 0) && API.iter().any(|b| b.name == a.name) { return a.name.into() } let n = a.takes.0; format!("{}({})", a.name, vec!["□"; n as usize].join(", ")) }
fn hook(n: &str) -> &'static str { match n { "每刻" => "律 每刻(秒) {\n□\n}", "触碰" => "律 触碰(处, 星) {\n□\n}", "按住" => "律 按住(处, 起) {\n□\n}", "松开" => "律 松开(处, 起) {\n□\n}", "触屏" => "律 触屏(x, y, 新) {\n□\n}", "相撞" => "律 相撞(甲, 乙, 处) {\n□\n}", _ => "律 引力(r) {\n返回 1 / r ^ □\n}" } }
const HOOKS: [&str; 7] = ["每刻", "触碰", "按住", "松开", "触屏", "相撞", "引力"];
const PARTS: [&str; 11] = ["处", "速", "质量", "半径", "温度", "种类", "在", "x", "y", "z", "w"];
const LAWS: [&str; 9] = ["引力", "次方", "光速", "阻力", "膨胀", "向下", "维度", "碰撞", "环"];

/// What the system was asked to let the player type.
enum Asked { Name, Rename(String), Words, All }
/// What the desk wants from the one who owns the universe.
pub enum Order { None, Close, Run, Share, Ask(&'static str, String, bool) }
/// A word on the page, or the part of a long one that fits into a row.
struct Spot { word: usize, x: f32, row: usize, w: f32, part: (usize, usize) }

pub struct Scribe {
    pub page: Page, tab: usize, fault: Option<Fault>,
    /// The text that rules the universe now, and how long the desk has been still.
    given: String, still: f32, /** Whether what was written needs a new beginning to be seen. */ pub late: bool,
    laid: Vec<Spot>, rows: Vec<(u32, bool)>, key: (String, u32, u32), scroll: f32, speed: f32, seek: bool, chips: f32,
    asked: Option<Asked>, wheel: f32, turning: Option<usize>, t: f32, shown: bool,
}
impl Scribe {
    pub fn new(text: &str, running: bool) -> Scribe {
        let mut page = Page::new(text);
        // Something long is read from its beginning.
        if page.text.lines().count() > 9 { page.at = 0 }
        Scribe { given: if running { page.text.clone() } else { String::new() }, page, tab: 0, fault: None, still: 9.0, late: false, laid: vec![], rows: vec![], key: Default::default(), scroll: 0.0, speed: 0.0, seek: false, chips: 0.0, asked: None, wheel: 0.0, turning: None, t: 0.0, shown: false }
    }
    /// To the row above or below.
    fn climb(&mut self, down: bool) {
        let at = self.page.at;
        let Some(here) = self.laid.iter().find(|s| s.word == at) else { return };
        let (x, row) = (here.x, here.row);
        let near = |r: usize| self.laid.iter().filter(|s| s.row == r).flat_map(|s| [(s.word, s.x), (s.word + (s.w > 0.0) as usize, s.x + s.w)]).filter(|(w, _)| if down { *w > at } else { *w < at }).min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()));
        let to = if down { (row + 1..self.rows.len()).find_map(near) } else { (0..row).rev().find_map(near) };
        if let Some((w, _)) = to { self.page.stand(w, false) }
    }
    pub fn typed(&mut self, t: Option<String>) {
        let (Some(a), Some(t)) = (self.asked.take(), t) else { return };
        let name = || { let s: String = t.chars().filter(|c| c.is_alphanumeric() || *c == '_').take(16).collect(); if s.chars().next().is_none_or(|c| c.is_ascii_digit()) { format!("_{s}") } else { s } };
        match a {
            Asked::Name => { let n = name(); if n != "_" { self.use_chip(&chip("", &n, IVORY)); } }
            Asked::Rename(old) => { let n = name(); if n != "_" { self.page.rename(&old, &n) } }
            Asked::Words => { let s: String = t.replace(['"', '\n', '“', '”'], "'").chars().take(120).collect(); let i = self.page.at; self.page.put(&format!("\"{s}\"")); if self.page.on { (self.page.at, self.page.on) = (i + 1, false) } }
            Asked::All => { self.page.mark(); let t = tidy(&t); self.page.set(t); }
        }
        self.touch();
    }
    fn touch(&mut self) { self.still = 0.0; self.seek = true }
    /// Gives the text to the universe as soon as it makes sense. Returns whether something changed there.
    pub fn follow(&mut self, w: &mut World, dt: f32) -> bool {
        self.still += dt;
        if self.page.text == self.given && !self.late { self.fault = None; return false }
        // While a number is being turned, the universe follows several times a second.
        if self.still < if self.turning.is_some() { 0.12 } else { 0.3 } && !(self.turning.is_some() && self.t > 0.15) { return false }
        self.t = 0.0;
        let law = match Law::read(&self.page.text) { Ok(l) => { self.fault = None; l } Err(f) => { if self.still > 0.6 || self.fault.is_some() { self.fault = Some(f) } return false } };
        let Some(m) = w.mind() else { self.late = true; return false };
        if self.page.text == m.law.program.source { self.given = self.page.text.clone(); self.late = false; return false }
        let r = if m.machine.broken.is_none() && m.law.starts_like(&law) && !w.past() { w.teach(&self.page.text, true) } else if w.toil() < 900.0 { w.revise(&self.page.text) } else { self.late = true; return false };
        self.late = false;
        match r { Ok(_) => { self.given = self.page.text.clone(); true } Err(f) => { self.fault = Some(f); false } }
    }
    /// For tests: what is on the page.
    pub fn peek(&self) -> String { format!("{{\"words\":{},\"at\":{},\"gaps\":{},\"fault\":{},\"late\":{},\"lines\":{}}}", self.page.words.len(), self.page.at, self.page.gaps(), self.fault.as_ref().map_or("null".into(), |f| f.line.to_string()), self.late, self.page.text.lines().count()) }
    /// The universe has begun anew with this text.
    pub fn begun(&mut self) { self.given = self.page.text.clone(); self.late = false; self.fault = None }

    // ---- what fits here ----------------------------------------------------------------------------------
    fn offer(&self) -> Vec<Chip> {
        let p = &self.page;
        let (things, laws) = p.names();
        let mut o: Vec<Chip> = vec![];
        let sign = |o: &mut Vec<Chip>, l: &[&str]| o.extend(l.iter().map(|s| chip(s, s, IVORY)));
        let names = |o: &mut Vec<Chip>| { o.extend(things.iter().map(|t| chip(t, t, IVORY))); o.extend(laws.iter().filter(|l| !HOOKS.contains(&&*l.0)).map(|l| chip(&format!("{}()", l.0), &format!("{}({})", l.0, vec!["□"; l.1.len()].join(", ")), IVORY))) };
        let able = |o: &mut Vec<Chip>, l: &[&str]| o.extend(l.iter().filter_map(|n| known(n)).map(|a| chip(a.name, &call(a), SKY)));
        match self.tab {
            0 => {
                let before = p.at.checked_sub(1);
                let (look, word) = (before.and_then(|i| p.look(i)), before.map_or("", |i| p.word(i)));
                let line = matches!(look, None | Some(Look::Line | Look::Note)) || matches!(word, "{" | "}" | ";");
                if line {
                    let deep = p.depth(p.at);
                    if word == "}" { o.push(chip("否则", "否则 {\n□\n}", BRASS)) }
                    if deep == 0 { o.push(chip("令", "令 □ = □", BRASS)); o.extend(HOOKS.iter().filter(|h| !laws.iter().any(|l| l.0 == **h)).map(|h| chip(&format!("律 {h}"), hook(h), BRASS))); o.push(chip("律 …", "律 □() {\n\n}", BRASS)) }
                    o.push(chip("若", "若 □ {\n□\n}", BRASS));
                    if deep > 0 { o.push(chip("令", "令 □ = □", BRASS)); o.push(chip("返回", "返回 □", BRASS)) }
                    o.push(chip("遍历", "遍历 □ 于 □ {\n□\n}", BRASS));
                    o.push(chip("从…到", "从 i = 0 到 □ {\n□\n}", BRASS));
                    o.push(chip("重复", "重复 □ {\n□\n}", BRASS));
                    names(&mut o);
                    able(&mut o, &["造", "题", "标", "响", "删", "炸", "尘", "绕圈", "连", "看向", "胜", "败", "清屏", "点", "块", "字", "加入", "说"]);
                    o.push(chip("法则", "法则.□ = □", SKY));
                } else if word == "." { o.extend(if before.and_then(|i| i.checked_sub(1)).is_some_and(|i| matches!(p.word(i), "法则" | "laws")) { &LAWS[..] } else { &PARTS[..] }.iter().map(|s| chip(s, s, SAGE))) }
                else if matches!(word, "令" | "律" | "从" | "遍历" | "let" | "fn" | "for" | "each") { o.push(chip("起个名字…", "", BRASS)); o.extend(["星", "球", "分", "数", "甲", "乙", "i", "x"].iter().filter(|n| !things.iter().any(|t| t == **n)).map(|n| chip(n, n, IVORY))) }
                else if matches!(look, Some(Look::Name | Look::Num | Look::Str)) || matches!(word, ")" | "]" | "真" | "假" | "空") {
                    if look != Some(Look::Num) { sign(&mut o, &["."]) } else { sign(&mut o, &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "."]) }
                    if p.within().is_some() { o.push(chip(",", ",", BRASS)) }
                    sign(&mut o, &["=", "+", "-", "*", "/", "+=", "-="]);
                    if p.words[..p.at].iter().rev().take_while(|q| q.look != Look::Line).any(|q| matches!(&p.text[q.from..q.to], "若" | "当" | "且" | "或" | "返回" | "非")) { sign(&mut o, &["<", ">", "==", "!=", "<=", ">="]); o.extend(["且", "或"].iter().map(|s| chip(s, s, BRASS))) }
                    o.push(chip("[ ]", "[□]", IVORY));
                    sign(&mut o, &["%", "^", ")", "]", "{", "}"]);
                } else {
                    names(&mut o);
                    sign(&mut o, &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "-", "("]);
                    able(&mut o, &["向量", "随机", "时", "造", "环绕", "众星", "最近", "距离"]);
                    if matches!(p.within(), Some(("造" | "make", 0) | ("众星" | "bodies", 0))) || word == "==" && p.at > 1 && p.word(p.at - 2) == "种类" { able(&mut o, &["恒星", "巨星", "海洋", "岩石", "冰", "黑洞", "中子星", "碎块"]) }
                    if p.at > 1 && matches!(p.word(p.at - 2), "碰撞" | "collide") { able(&mut o, &["自然", "相融", "弹开", "穿过"]) }
                    if let Some((f, n)) = p.within() && known(f).is_some_and(|a| a.takes.1 as usize == n + 1 && a.help.contains("色")) { o.extend(NAMES.iter().zip(COLOURS).map(|(n, c)| chip(n.0, n.0, tone(c)))) }
                    o.extend([chip("\"…\"", "\"", ROSE), chip("[ , ]", "[□, □]", IVORY), chip("真", "真", BRASS), chip("假", "假", BRASS), chip("空", "空", BRASS), chip("非", "非", BRASS)]);
                }
            }
            1 => { for (s, t) in [("令", "令 □ = □"), ("律", "律 □() {\n\n}"), ("若", "若 □ {\n□\n}"), ("否则", "否则 {\n□\n}"), ("遍历", "遍历 □ 于 □ {\n□\n}"), ("从…到", "从 □ = 0 到 □ {\n□\n}"), ("步", "步 □"), ("重复", "重复 □ {\n□\n}"), ("当", "当 □ {\n□\n}"), ("返回", "返回 □"), ("跳出", "跳出"), ("继续", "继续"), ("且", "且"), ("或", "或"), ("非", "非"), ("真", "真"), ("假", "假"), ("空", "空")] { o.push(chip(s, t, BRASS)) } o.extend(HOOKS.iter().map(|h| chip(&format!("律 {h}"), hook(h), BRASS))); o.push(chip("// 说明", "//", IVORY)) }
            2 => { o.extend(API.iter().map(|a| chip(a.name, &call(a), SKY))); o.extend(PARTS.iter().take(7).map(|s| chip(&format!(".{s}"), &format!(".{s}"), SAGE))) }
            3 => { sign(&mut o, &["7", "8", "9", "4", "5", "6", "1", "2", "3", "0", ".", "-", "+", "*", "/", "%", "^", "(", ")", "=", "==", "!=", "<", ">", "<=", ">=", "+=", "-=", "[", "]", "{", "}", ","]); o.extend(NATIVES.iter().take_while(|a| a.name != "清屏").map(|a| chip(a.name, &call(a), SKY))) }
            4 => { o.extend(NATIVES.iter().skip_while(|a| a.name != "清屏").map(|a| chip(a.name, &call(a), SKY))); o.extend(NAMES.iter().zip(COLOURS).map(|(n, c)| chip(n.0, n.0, tone(c)))) }
            _ => { o.push(chip("起个名字…", "", BRASS)); o.push(chip("写几个字…", "\"", ROSE)); if p.on && p.look(p.at) == Some(Look::Name) { o.push(chip("处处改名…", "\u{1}", BRASS)) } names(&mut o) }
        }
        o
    }
    fn use_chip(&mut self, c: &Chip) -> Order {
        match &*c.put {
            "" => { self.asked = Some(Asked::Name); return Order::Ask("起个名字", String::new(), false) }
            "\"" => { self.asked = Some(Asked::Words); return Order::Ask("写几个字", String::new(), false) }
            "\u{1}" => { let w = self.page.word(self.page.at).to_string(); self.asked = Some(Asked::Rename(w.clone())); return Order::Ask("处处改成", w, false) }
            s if s.len() == 1 && (s.as_bytes()[0].is_ascii_digit() || s == "." && self.page.number().is_some() && !self.page.on) => self.page.digit(s.chars().next().unwrap()),
            // What closes something is there already.
            "," | ")" | "]" | "}" if !self.page.on && self.page.word(self.page.at) == c.put => { self.page.go(1); if self.page.look(self.page.at) == Some(Look::Hole) { self.page.on = true } }
            s => {
                self.page.put(s);
                // A name that has just been given needs nothing more.
                if !self.page.on && self.page.at > 1 && matches!(self.page.word(self.page.at - 2), "令" | "律" | "从" | "遍历" | "let" | "fn" | "for" | "each") { let at = self.page.at; if !self.page.gap() || self.page.at < at { self.page.stand(at, false) } }
            }
        }
        if self.tab == 5 { self.tab = 0 }
        self.touch();
        Order::None
    }
    /// What is known about the word one stands at.
    fn hint(&self, w: &World) -> (String, [f32; 3]) {
        let p = &self.page;
        if let Some(f) = &self.fault { return (format!("第 {} 行：{}", f.line, f.text), RED) }
        if let Some(f) = w.mind().and_then(|m| m.machine.broken.as_ref()).filter(|_| !self.late) { return (format!("第 {} 行出了错：{}", f.line, f.text), RED) }
        let i = if p.on { p.at } else { p.at.saturating_sub(1) };
        let t = p.word(i);
        if p.look(i) == Some(Look::Name) {
            // The value of a name, as it is at this very moment, also of a moment in the past.
            if let Some(m) = w.mind() && let Some(k) = m.law.program.globals.iter().position(|g| g == t) && let Some(v) = m.machine.globals.get(k) { return (format!("{t} = {}", m.machine.show(v)), SAGE) }
            if let Some(a) = known(t) { return (a.help.into(), IVORY) }
        }
        if let Some((f, _)) = p.within() && let Some(a) = known(f) { return (a.help.into(), IVORY) }
        if self.late { return ("这一处要从头开始才看得见。".into(), BRASS) }
        if let Some(s) = w.mind().and_then(|m| m.machine.said.as_ref()) { return (format!("说：{s}"), SAGE) }
        (if p.gaps() { "填上空着的地方。" } else { "碰一个词就能换掉它；碰一个数，就能转动它。" }.into(), IVORY)
    }

    // ---- the picture --------------------------------------------------------------------------------------
    /// Lays the words out in rows of width `w`.
    fn lay(&mut self, p: &mut Pen, w: f32, px: f32) {
        let key = (self.page.text.clone(), w.to_bits(), px.to_bits());
        if self.key == key { return }
        self.key = key;
        self.laid.clear();
        self.rows = vec![(1, true)];
        let (left, tab) = (30.0 * p.u, 11.0 * p.u);
        let (mut x, mut deep, mut first, mut line, mut stem) = (left, 0i32, true, 1u32, left);
        for (i, q) in self.page.words.iter().enumerate() {
            let s = &self.page.text[q.from..q.to];
            if q.look == Look::Line {
                if first { x = left + deep.max(0) as f32 * tab }
                self.laid.push(Spot { word: i, x, row: self.rows.len() - 1, w: 0.0, part: (q.from, q.from) });
                line += 1;
                self.rows.push((line, true));
                (x, first) = (left, true);
                continue;
            }
            if first { let k = self.page.words[i..].iter().take_while(|q| matches!(&self.page.text[q.from..q.to], ")" | "]" | "}")).count() as i32; x = left + (deep - k).max(0) as f32 * tab; stem = x }
            else if q.from > self.page.words[i - 1].to { x += 0.34 * px }
            match s { "{" | "(" | "[" => deep += 1, "}" | ")" | "]" => deep = (deep - 1).max(0), _ => {} }
            let long = p.width(s, px);
            let end = w - 12.0 * p.u;
            if x + long > end && matches!(q.look, Look::Note | Look::Str) {
                // Words of the player go on in the next row.
                let mut from = q.from;
                while from < q.to {
                    let (mut to, mut wide) = (from, 0.0);
                    for c in self.page.text[from..q.to].chars() { let k = p.width(c.encode_utf8(&mut [0; 4]), px); if x + wide + k > end && to > from && !"，。、；：！？）》」』”’…".contains(c) { break } wide += k; to += c.len_utf8() }
                    self.laid.push(Spot { word: i, x, row: self.rows.len() - 1, w: wide, part: (from, to) });
                    x += wide;
                    from = to;
                    if from < q.to { self.rows.push((line, false)); x = stem + 2.0 * tab }
                }
                first = false;
                continue;
            }
            if x + long > end && !first { self.rows.push((line, false)); x = stem + 2.0 * tab }
            self.laid.push(Spot { word: i, x, row: self.rows.len() - 1, w: long, part: (q.from, q.to) });
            x += long;
            first = false;
        }
        let k = self.rows.len() - 1;
        let deep = if first { left + deep.max(0) as f32 * tab } else { x };
        self.laid.push(Spot { word: self.page.words.len(), x: deep, row: k, w: 0.0, part: (0, 0) });
    }
    fn colour(&self, i: usize) -> Rgb { let q = &self.page.words[i]; let s = &self.page.text[q.from..q.to]; match q.look { Look::Key => (BRASS, 1.0), Look::Name => if known(s).is_some() { (SKY, 0.95) } else if i > 0 && self.page.word(i - 1) == "." { (SAGE, 0.95) } else { (IVORY, 0.98) }, Look::Num => ([0.98, 0.84, 0.62], 1.0), Look::Str => (ROSE, 0.95), Look::Note => (IVORY, 0.42), Look::Hole => (BRASS, 0.9), _ => (IVORY, 0.62) } }

    /// Draws the desk into a rectangle and answers what was done with it.
    pub fn draw(&mut self, p: &mut Pen, w: &World, [x, y, bw, bh]: [f32; 4]) -> Order {
        let u = p.u;
        let mut order = Order::None;
        self.t += p.dt;
        p.touch.area(id("desk"), x, y, bw, bh);
        p.panel(x, y, bw, bh);
        // ---- the head ----
        let (name, _) = realm::title(&self.page.text);
        p.text(x + 18.0 * u, y + 27.0 * u, 14.5 * u, if name.is_empty() { "律文" } else { name }, Align::Left, of(IVORY, 0.95));
        let live = w.mind().is_some() && !self.late && self.fault.is_none() && w.mind().is_some_and(|m| m.machine.broken.is_none());
        let heads: [(&str, Icon, bool); 4] = [("desk-shut", Icon::Close, false), ("desk-share", Icon::Share, false), ("desk-keys", Icon::Paint, false), ("desk-run", if w.mind().is_some() { Icon::Reset } else { Icon::Play }, self.late || w.mind().is_none())];
        for (i, (n, icon, on)) in heads.into_iter().enumerate() {
            let glow = if on { 0.55 + 0.45 * (p.time as f32 * 3.0).sin() } else { 0.0 };
            if !p.orb(id(n), x + bw - (26.0 + 38.0 * i as f32) * u, y + 22.0 * u, 13.5 * u, if n == "desk-keys" { Icon::Code } else { icon }, glow).clicked { continue }
            match n { "desk-shut" => order = Order::Close, "desk-share" => order = Order::Share, "desk-run" => order = Order::Run, _ => { self.asked = Some(Asked::All); order = Order::Ask("律文", self.page.text.clone(), true) } }
        }
        if live { let k = 0.5 + 0.5 * (p.time as f32 * 4.0).sin(); p.ui.disc(x + 9.5 * u, y + 22.0 * u, 2.6 * u, of(SAGE, 0.5 + 0.5 * k)) }
        // ---- sizes, from the bottom up ----
        let flat = bh < 400.0 * u;
        let keys = y + bh - if flat { 36.0 } else { 42.0 } * u;
        let chips_h = if flat { 66.0 } else { 104.0 } * u;
        let tabs = keys - chips_h - if flat { 28.0 } else { 32.0 } * u;
        let help = tabs - if flat { 26.0 } else { 34.0 } * u;
        let (cy, ch) = (y + if flat { 40.0 } else { 44.0 } * u, help - 6.0 * u - (y + if flat { 40.0 } else { 44.0 } * u));
        // ---- the text ----
        let (px, row) = (13.0 * u, 20.0 * u);
        self.lay(p, bw, px);
        let c = id("desk-text");
        p.touch.area(c, x, cy, bw, ch);
        let tall = self.rows.len() as f32 * row + 8.0 * u;
        let most = (tall - ch).max(0.0);
        if let Some(q) = p.touch.on(c).filter(|q| !q.up) { let by = -q.by()[1]; self.scroll += by; self.speed = by / p.dt.max(4e-3) } else { self.speed *= (-5.0 * p.dt).exp(); self.scroll += self.speed * p.dt }
        if p.touch.hover(x, cy, bw, ch) { self.scroll += p.touch.wheel[1] }
        let here = self.laid.iter().find(|s| s.word == self.page.at).map_or((x, 0, 0.0), |s| (s.x, s.row, s.w));
        // What is being written stays in sight.
        if self.seek || !self.shown { let top = here.1 as f32 * row; let to = self.scroll.clamp((top + 2.6 * row - ch).min(top), (top - 1.2 * row).max(0.0)); let k = if self.shown { 1.0 - (-14.0 * p.dt).exp() } else { 1.0 }; self.scroll += (to - self.scroll) * k; if (to - self.scroll).abs() < 0.5 || self.speed.abs() > 40.0 { self.seek = false } self.shown = true }
        self.scroll = self.scroll.clamp(0.0, most);
        if p.touch.clicked(c) && let Some(q) = p.touch.on(c).filter(|q| !q.moved).copied() {
            let r = (((q.pos[1] - cy + self.scroll) / row).floor().max(0.0) as usize).min(self.rows.len() - 1);
            let tx = q.pos[0] - x;
            let hit = self.laid.iter().find(|s| s.row == r && s.w > 0.0 && tx > s.x - 5.0 * u && tx < s.x + s.w + 5.0 * u).map(|s| s.word);
            match hit {
                // Touched twice, words of one's own can be typed anew.
                Some(i) if self.page.on && self.page.at == i && matches!(self.page.look(i), Some(Look::Str | Look::Name | Look::Note)) => {
                    let s = self.page.word(i).to_string();
                    if self.page.look(i) == Some(Look::Name) { self.asked = Some(Asked::Name); order = Order::Ask("换成", s, false) } else if self.page.look(i) == Some(Look::Str) { self.asked = Some(Asked::Words); order = Order::Ask("写几个字", s.trim_matches('"').into(), false) }
                }
                Some(i) => { self.page.stand(i, true); self.tab = 0 }
                None => { let end = self.laid.iter().filter(|s| s.row == r).min_by(|a, b| { let d = |s: &Spot| (s.x + s.w * 0.5 - tx).abs(); d(a).total_cmp(&d(b)) }).map(|s| (s.word, s.w > 0.0 && tx > s.x + s.w * 0.5)); if let Some((i, after)) = end { self.page.stand(i + after as usize, false) } }
            }
            p.play(Kind::Tick, 0.7, 1.2);
            self.wheel = 0.0;
        }
        let at = |r: usize| cy + r as f32 * row - self.scroll + 14.5 * u;
        let bad = self.fault.as_ref().or(w.mind().and_then(|m| m.machine.broken.as_ref()).filter(|_| !self.late)).map(|f| f.line);
        p.ui.clip = [x, cy, x + bw, cy + ch];
        for (r, (n, head)) in self.rows.iter().enumerate() {
            let y = at(r);
            if y < cy - 8.0 * u || y > cy + ch + 16.0 * u { continue }
            if r == here.1 { p.ui.rect(x + 6.0 * u, y - 14.0 * u, bw - 12.0 * u, row, 4.0 * u, of(IVORY, 0.045)) }
            if *head { p.text(x + 23.0 * u, y, 9.5 * u, &n.to_string(), Align::Right, if bad == Some(*n) { of(RED, 1.0) } else { of(BRASS, 0.42) }); }
            if bad == Some(*n) { p.ui.rect(x + 6.0 * u, y - 14.0 * u, bw - 12.0 * u, row, 4.0 * u, of(RED, 0.13)) }
        }
        for s in &self.laid {
            let y = at(s.row);
            if y < cy - 8.0 * u || y > cy + ch + 16.0 * u { continue }
            let sx = x + s.x;
            if s.word == self.page.at {
                if self.page.on { p.ui.rect(sx - 3.0 * u, y - 13.0 * u, s.w + 6.0 * u, 18.0 * u, 4.0 * u, of(BRASS, 0.24)); p.ui.stroke(sx - 3.0 * u, y - 13.0 * u, s.w + 6.0 * u, 18.0 * u, 4.0 * u, 1.0, of(BRASS, 0.8)) }
                else if (p.time.fract() < 0.6 || self.still < 0.5) && self.page.words.get(s.word).is_none_or(|q| q.from == s.part.0) {
                    // After the word before, if that one is on the same row.
                    let k = self.laid.iter().rev().find(|q| q.word + 1 == s.word && q.row == s.row).map_or(sx - 1.0, |q| x + q.x + q.w + 1.5 * u);
                    let k = if s.w == 0.0 && k < sx { k } else if s.w > 0.0 && self.page.at > 0 && self.page.look(self.page.at - 1) == Some(Look::Line) { sx - 1.5 * u } else { k };
                    p.ui.line(k, y - 12.5 * u, k, y + 4.0 * u, 1.6, of(BRASS, 1.0));
                }
            }
            if s.word >= self.page.words.len() || s.w == 0.0 { continue }
            let (k, a) = self.colour(s.word);
            let t = &self.page.text[s.part.0..s.part.1];
            if self.page.words[s.word].look == Look::Hole { p.ui.stroke(sx + 1.0, y - 10.0 * u, s.w - 2.0, 12.0 * u, 3.0 * u, 1.0, of(BRASS, 0.55 + 0.35 * (p.time as f32 * 2.4).sin())) } else { p.text(sx, y, px, t, Align::Left, of(k, a)); }
        }
        p.ui.clip = [-1e6, -1e6, 1e6, 1e6];
        if most > 0.0 { p.ui.rect(x + bw - 7.0 * u, cy + self.scroll / tall * ch, 2.0, ch * ch / tall, 1.0, of(BRASS, 0.35)) }
        // The text comes and goes under the edges of its window.
        p.ui.line2(x + 14.0 * u, help - 4.0 * u, x + bw * 0.5, help - 4.0 * u, 0.8, of(BRASS, 0.05), of(BRASS, 0.35));
        p.ui.line2(x + bw * 0.5, help - 4.0 * u, x + bw - 14.0 * u, help - 4.0 * u, 0.8, of(BRASS, 0.35), of(BRASS, 0.05));
        // ---- a number is a wheel, everything else has a word of explanation ----
        let hh = tabs - help;
        if let Some(i) = self.page.number() {
            let (gx, gw) = (x + 14.0 * u, bw - 28.0 * u);
            let q = p.press(id("wheel"), gx, help, gw, hh);
            if q.fresh { self.page.mark(); self.wheel = 0.0; self.turning = Some(i); self.t = 1.0; p.play(Kind::Grab, 0.4, 1.3) }
            let fine = q.down && p.touch.on(id("wheel")).is_some_and(|f| f.start[1] - f.pos[1] > 44.0 * u);
            if q.down {
                self.wheel += q.by[0] / (if fine { 9.0 } else { 7.0 } * u);
                let n = self.wheel.trunc() as i32;
                if n != 0 { self.wheel -= n as f32; let at = self.page.turn(i, n, fine as u32); self.turning = Some(at); self.still = 0.0; p.play(Kind::Tick, 0.35, 1.0 + 0.02 * (n.clamp(-5, 5) as f32)) }
            } else if self.turning.take().is_some() { self.still = 1.0 }
            let s = self.page.word(self.page.number().unwrap_or(i)).to_string();
            let v: f32 = s.parse().unwrap_or(0.0);
            p.ui.rect(gx, help, gw, hh - 4.0 * u, 6.0 * u, of(INK, 0.6));
            let step = 7.0 * u;
            let turn = (self.wheel + (v * 1000.0) % 10.0).rem_euclid(5.0);
            let wide = gw * 0.5 - 58.0 * u;
            let n = (wide / step) as i32;
            for k in -n..=n {
                let dx = (k as f32 + turn.fract()) * step;
                let e = 1.0 - (dx / wide).powi(2);
                if dx.abs() < 34.0 * u || e <= 0.0 { continue }
                let big = (k - turn as i32).rem_euclid(5) == 0;
                let l = if big { 9.0 } else { 5.0 } * u;
                p.ui.line(gx + 0.5 * gw + dx, help + 0.5 * hh - 2.0 * u - l, gx + 0.5 * gw + dx, help + 0.5 * hh - 2.0 * u + l, 1.0, of(BRASS, 0.75 * e));
            }
            p.text(gx + 0.5 * gw, help + 0.5 * hh + 3.5 * u, 15.0 * u, &s, Align::Center, of([1.0, 0.88, 0.66], 1.0));
            p.text(gx + gw - 8.0 * u, help + 0.5 * hh + 2.0 * u, 9.0 * u, if fine { "细" } else if q.down { "手指上移更细" } else { "左右转" }, Align::Right, of(IVORY, 0.5));
        } else {
            self.turning = None;
            let (s, k) = self.hint(w);
            let q = if p.lines(&s, 11.5 * u, bw - 36.0 * u) > 1 { 10.0 } else { 11.5 } * u;
            let two = p.lines(&s, q, bw - 36.0 * u) > 1;
            p.para(x + 18.0 * u, help + if two { 0.36 } else { 0.55 } * hh, bw - 36.0 * u, q, 1.35, &cut(&s, 88), Align::Left, of(k, 0.9));
        }
        // ---- the words that lie ready ----
        if let Some(t) = p.choice(id("words"), x + 12.0 * u, tabs, bw - 24.0 * u, if flat { 24.0 } else { 27.0 } * u, &["此处", "句", "星空", "数", "小屏", "名字"], self.tab) { self.tab = t; self.chips = 0.0 }
        let list = self.offer();
        let top = tabs + if flat { 28.0 } else { 32.0 } * u;
        let (gap, h) = (5.0 * u, 29.0 * u);
        let mut spots = vec![];
        let (mut cx, mut line) = (x + 12.0 * u, 0);
        for c in &list { let wide = (p.width(&c.say, 13.0 * u) + 17.0 * u).max(31.0 * u); if cx + wide > x + bw - 12.0 * u { cx = x + 12.0 * u; line += 1 } spots.push((cx, line, wide)); cx += wide + gap }
        let most = ((line + 1) as f32 * (h + gap) - chips_h).max(0.0);
        p.touch.area(id("words-back"), x, top, bw, chips_h);
        let mut by = p.touch.on(id("words-back")).filter(|q| !q.up).map_or(0.0, |q| -q.by()[1]);
        if p.touch.hover(x, top, bw, chips_h) { by += p.touch.wheel[1] }
        let mut used = None;
        p.ui.clip = [x, top, x + bw, top + chips_h];
        for (i, (c, (cx, line, wide))) in list.iter().zip(&spots).enumerate() {
            let cy = top + *line as f32 * (h + gap) - self.chips;
            if cy + h < top + 2.0 * u || cy > top + chips_h - 2.0 * u { continue }
            let n = nth(id("word"), i);
            p.touch.area(n, *cx, cy.max(top), *wide, (cy + h).min(top + chips_h) - cy.max(top));
            let (down, hover) = (p.touch.held(n), p.touch.hover(*cx, cy, *wide, h));
            if let Some(q) = p.touch.on(n).filter(|q| !q.up) { by -= q.by()[1] }
            p.ui.rect(*cx, cy, *wide, h, 7.0 * u, of(mix(INK, c.tone, if down { 0.42 } else if hover { 0.24 } else { 0.13 }), 0.92));
            p.ui.stroke(*cx, cy, *wide, h, 7.0 * u, 0.8, of(c.tone, if down { 0.9 } else { 0.30 }));
            p.text(cx + 0.5 * wide, cy + 0.5 * h + 4.7 * u, 13.0 * u, &c.say, Align::Center, of(c.tone, 0.96));
            if p.touch.clicked(n) && p.touch.on(n).is_some_and(|q| !q.moved) { used = Some(i); p.play(Kind::Tick, 0.9, 1.0 + 0.01 * (i % 12) as f32) }
        }
        p.ui.clip = [-1e6, -1e6, 1e6, 1e6];
        self.chips = (self.chips + by).clamp(0.0, most);
        if most > 0.0 { p.ui.rect(x + bw - 7.0 * u, top + self.chips / (most + chips_h) * chips_h, 2.0, chips_h * chips_h / (most + chips_h), 1.0, of(BRASS, 0.35)) }
        if let Some(i) = used { order = self.use_chip(&list[i]); self.chips = 0.0 }
        // ---- the keys that are always there ----
        let marks: [(&str, &str); 7] = [("desk-undo", "撤回"), ("desk-redo", "重做"), ("desk-left", "◀"), ("desk-right", "▶"), ("desk-gap", "下一空"), ("desk-line", "换行"), ("desk-rub", "擦掉")];
        let k = (bw - 24.0 * u) / marks.len() as f32;
        for (i, (n, s)) in marks.into_iter().enumerate() {
            let off = n == "desk-gap" && !self.page.gaps() || n == "desk-undo" && self.page.past.is_empty() || n == "desk-redo" && self.page.future.is_empty();
            let q = p.press(id(n), x + 12.0 * u + i as f32 * k + 2.0 * u, keys, k - 4.0 * u, 30.0 * u);
            let lit = n == "desk-gap" && !off;
            p.ui.rect(x + 12.0 * u + i as f32 * k + 2.0 * u, keys, k - 4.0 * u, 30.0 * u, 7.0 * u, of(mix(INK, if lit { BRASS } else { IVORY }, if q.down { 0.34 } else { 0.09 }), 0.9));
            p.text(x + 12.0 * u + (i as f32 + 0.5) * k, keys + 19.5 * u, 11.5 * u, s, Align::Center, of(if lit { BRASS } else { IVORY }, if off { 0.28 } else { 0.9 }));
            // Rubbing goes on while the finger stays.
            let again = n == "desk-rub" && q.down && q.age > 0.45 && (q.age * 9.0) as i32 != ((q.age - p.dt) * 9.0) as i32;
            if !(q.clicked && q.age < 0.45 || again) || off { continue }
            p.play(Kind::Tick, 0.7, 0.9);
            match n { "desk-undo" => { self.page.undo(); } "desk-redo" => { self.page.redo(); } "desk-left" => self.page.go(-1), "desk-right" => self.page.go(1), "desk-gap" => { self.page.gap(); } "desk-line" => { self.page.on = false; self.page.put("\n") } _ => self.page.rub() }
            self.touch();
        }
        // ---- a real keyboard ----
        for c in std::mem::take(&mut p.touch.typed) {
            match c {
                '\u{8}' => self.page.back(),
                '\n' => { self.page.on = false; self.page.put("\n") }
                '\t' => { self.page.gap(); }
                '\u{11}' => self.page.go(-1),
                '\u{12}' => self.page.go(1),
                '\u{13}' | '\u{14}' => self.climb(c == '\u{14}'),
                c => self.page.letter(c),
            }
            self.touch();
        }
        order
    }
}
type Rgb = ([f32; 3], f32);
fn cut(s: &str, n: usize) -> String { if s.chars().count() <= n { s.into() } else { s.chars().take(n).chain(['…']).collect() } }
/// A colour of the little screen, bright enough to be read on ink.
pub fn tone(c: [u8; 3]) -> [f32; 3] { let v = c.map(|c| c as f32 / 255.0); let l = v[0].max(v[1]).max(v[2]).max(0.01); if l < 0.62 { v.map(|x| (x / l * 0.62).clamp(0.12, 1.0)) } else { v } }

#[cfg(test)]
mod tests {
    use super::*;
    use inf_script::HOLE;
    #[test] fn a_program_is_written_word_by_word() {
        let mut p = Page::new("");
        // What a thumb does to write a universe with one star that hears a finger.
        p.put("令 □ = □"); p.put("日"); assert!(p.gap());
        p.put("造(□, □)"); p.put("恒星"); p.gap(); p.put("向量(□, □)"); p.digit('1'); p.digit('2'); p.digit('.'); p.digit('5'); p.gap(); p.put("-"); p.digit('3');
        assert_eq!(p.text, "令 日 = 造(恒星, 向量(12.5, -3))");
        p.at = p.words.len(); p.put("\n"); p.put("律 触碰(处, 星) {\n□\n}"); p.put("删(□)"); p.put("星");
        assert_eq!(p.text, "令 日 = 造(恒星, 向量(12.5, -3))\n律 触碰(处, 星) {\n  删(星)\n}");
        assert!(Law::read(&p.text).is_ok() && !p.gaps());
        assert_eq!(p.names(), (vec!["日".into(), "处".into(), "星".into()], vec![("触碰".into(), vec!["处".into(), "星".into()])]));
        assert_eq!(p.within(), Some(("删", 0)));
        // Rubbing takes the word away, undoing brings it back.
        p.rub(); assert_eq!(p.word(p.at - 1), "("); p.undo(); assert_eq!(p.word(p.at - 1), "星"); p.redo(); p.put("日"); assert!(p.text.contains("删(日)"));
        p.rename("日", "太阳"); assert!(p.text.starts_with("令 太阳 =") && p.text.contains("删(太阳)"));
        let all = p.text.clone();
        while p.undo() {}
        assert_eq!(p.text, "");
        while p.redo() {}
        assert_eq!(p.text, all);
    }
    #[test] fn a_real_keyboard_writes_letter_by_letter() {
        let mut p = Page::new("");
        let mut write = |s: &str| for c in s.chars() { match c { '\u{8}' => p.back(), '\n' => { p.on = false; p.put("\n") } c => p.letter(c) } };
        write("fn hold(p, q) {\nlet far = p - q\u{8}q\u{8}\u{8}- q\nset(ice, p, far * 0.055\u{8})\nsay(\"one  star\u{8}\u{8}\u{8}r\")\n} // the endd\u{8}");
        assert_eq!(p.text, "fn hold(p, q) {\n  let far = p - q\n  set(ice, p, far * 0.05)\n  say(\"one  sr\")\n} // the end");
        for _ in 0..200 { p.back() }
        assert_eq!(p.text, "");
    }
    #[test] fn numbers_are_turned() {
        let mut p = Page::new("a = 0.25 - 3");
        let i = p.turn(2, 3, 0);
        assert_eq!((p.text.as_str(), i, p.on), ("a = 0.28 - 3", 2, true));
        p.turn(2, 5, 1); assert_eq!(p.text, "a = 0.285 - 3");
        let i = p.turn(2, -300, 0); assert_eq!((p.text.as_str(), i), ("a = -0.015 - 3", 3));
        let i = p.turn(3, 40, 0); assert_eq!((p.text.as_str(), i), ("a = 0.025 - 3", 2));
        // A minus between two things is no sign.
        let i = p.turn(4, -5, 0); assert_eq!((p.text.as_str(), i), ("a = 0.025 - -2", 5));
        let mut p = Page::new("x = 5000"); p.turn(2, 1, 0); assert_eq!(p.text, "x = 5010");
        assert_eq!(Page::new("x = 7").number(), Some(2));
    }
    #[test] fn a_keyboard_writes_too() {
        let mut p = Page::new("");
        for c in "let ab1=ab+=2.5//hi there \"".chars() { p.letter(c) }
        assert_eq!(p.text, "let ab1 = ab += 2.5 //hi there \"");
        let mut p = Page::new("x");
        for c in " say( \"a b!\") y".chars() { p.letter(c) }
        assert_eq!(p.text, "x say(\"a b!\") y");
        let mut p = Page::new("");
        for c in "f(x) >= 10".chars() { p.letter(c) }
        assert_eq!(p.text, "f(x) >= 10");
    }
    #[test] fn whatever_is_offered_makes_sense() {
        // Every word that lies ready can be put in, and most of what is offered at a gap compiles
        // once all gaps are filled with a number.
        for tab in 0..6 {
            let mut s = Scribe::new("令 甲 = 3\n律 每刻(秒) {\n  甲 = □\n}", false);
            s.page.gap();
            s.tab = tab;
            for c in s.offer() {
                let mut q = Scribe::new(&s.page.text, false);
                (q.page.at, q.page.on, q.tab) = (s.page.at, true, tab);
                q.use_chip(&c);
                assert_eq!(tidy(&q.page.text), q.page.text);
                if tab == 0 && !matches!(&*c.put, "" | "\"" | "(" | "-" | "非") { let t = q.page.text.replace(HOLE, "1"); assert!(Law::read(&t).is_ok(), "{}: {:?}\n{t}", c.say, Law::read(&t).err()) }
            }
        }
        for h in HOOKS { assert!(Law::read(&hook(h).replace(HOLE, if h == "引力" { "2" } else { "说(2)" })).is_ok(), "{h}") }
        for a in API.iter().chain(NATIVES) { assert!(Law::read(&format!("令 q = {}", call(a).replace(HOLE, "1"))).is_ok(), "{}", a.name) }
    }
}
