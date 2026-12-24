//! From characters to words. Full-width punctuation, which Chinese keyboards write, counts as well.

use crate::Fault;

macro_rules! keys { ($($k:ident $zh:literal $en:literal),+ $(,)?) => {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Key { $($k),+ }
    pub const KEYS: &[(Key, &str, &str)] = &[$((Key::$k, $zh, $en)),+];
} }
keys! {
    Let "令" "let", Fn "律" "fn", Return "返回" "return", If "若" "if", Else "否则" "else", While "当" "while", For "从" "for", To "到" "to", Step "步" "step",
    Each "遍历" "each", In "于" "in", Repeat "重复" "repeat", Break "跳出" "break", Continue "继续" "continue",
    True "真" "true", False "假" "false", Nil "空" "nil", And "且" "and", Or "或" "or", Not "非" "not",
}
impl Key { pub fn word(self) -> &'static str { KEYS.iter().find(|k| k.0 == self).map_or("", |k| k.1) } }

#[derive(Clone, Debug, PartialEq)]
pub enum Tok { Num(f64), Str(String), Name(String), Key(Key), Op(&'static str), Line, End }
/// A word, its line from one, and where it stands in the text, in bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Token { pub tok: Tok, pub line: u32, pub from: usize, pub to: usize }

/// Longer ones first.
const OPS: [&str; 27] = ["==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "&&", "||", "+", "-", "*", "/", "%", "^", "=", "<", ">", "!", "(", ")", "[", "]", "{", "}", ","];

/// What a character is meant to be.
pub(crate) fn narrow(c: char) -> char {
    match c {
        '，' | '、' => ',', '。' | '．' => '.', '；' => ';', '：' => ':', '　' => ' ', '×' => '*', '÷' => '/', '−' | '–' | '—' => '-', '“' | '”' | '「' | '」' => '"', '【' => '[', '】' => ']',
        c if ('\u{FF01}'..='\u{FF5E}').contains(&c) => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        c => c,
    }
}
pub(crate) fn letter(c: char) -> bool { c.is_alphabetic() || c == '_' || matches!(c, '°' | 'π') }

pub fn scan(src: &str) -> Result<Vec<Token>, Fault> {
    if src.len() > 64 << 10 { return Err(Fault { line: 1, text: "太长了，写短一些。".into() }) }
    // Every character with its place; two marks stand for two characters each.
    let mut s: Vec<(char, usize)> = Vec::with_capacity(src.len());
    for (i, c) in src.char_indices() { match c { '≤' => s.extend([('<', i), ('=', i)]), '≥' => s.extend([('>', i), ('=', i)]), '≠' => s.extend([('!', i), ('=', i)]), c => s.push((narrow(c), i)) } }
    let end = |k: usize| s.get(k).map_or(src.len(), |c| c.1);
    let (mut o, mut i, mut line) = (Vec::new(), 0, 1u32);
    // Inside brackets a new line means nothing.
    let mut deep = 0i32;
    while i < s.len() {
        let (c, at) = s[i];
        let start = i;
        let tok = if c == '\n' { i += 1; line += 1; if deep > 0 { continue } let t = Token { tok: Tok::Line, line: line - 1, from: at, to: at + 1 }; o.push(t); continue }
        else if c == ';' { i += 1; Tok::Line }
        else if c.is_whitespace() { i += 1; continue }
        else if c == '/' && s.get(i + 1).is_some_and(|c| c.0 == '/') { while i < s.len() && s[i].0 != '\n' { i += 1 } continue }
        else if c.is_ascii_digit() || c == '.' && s.get(i + 1).is_some_and(|c| c.0.is_ascii_digit()) {
            let mut t = String::new();
            while i < s.len() && (s[i].0.is_ascii_digit() || s[i].0 == '.') { t.push(s[i].0); i += 1 }
            if i < s.len() && matches!(s[i].0, 'e' | 'E') { let k = i + 1 + s.get(i + 1).is_some_and(|c| matches!(c.0, '+' | '-')) as usize; if s.get(k).is_some_and(|c| c.0.is_ascii_digit()) { while i < k { t.push(s[i].0); i += 1 } while i < s.len() && s[i].0.is_ascii_digit() { t.push(s[i].0); i += 1 } } }
            // 三万 is written 3万.
            let mut v: f64 = t.parse().map_err(|_| Fault { line, text: format!("「{t}」不是一个数。") })?;
            if i < s.len() && s[i].0 == '万' { v *= 1e4; i += 1 } else if i < s.len() && s[i].0 == '亿' { v *= 1e8; i += 1 }
            if !v.is_finite() { return Err(Fault { line, text: format!("「{t}」太大了。") }) }
            Tok::Num(v)
        }
        else if c == '"' {
            i += 1;
            let from = i;
            while i < s.len() && s[i].0 != '"' { if s[i].0 == '\n' { return Err(Fault { line, text: "这一行的引号没有合上。".into() }) } i += 1 }
            if i >= s.len() { return Err(Fault { line, text: "这一行的引号没有合上。".into() }) }
            i += 1;
            // Text keeps the characters as they were written.
            Tok::Str(src[end(from)..end(i - 1)].to_string())
        }
        else if letter(c) {
            while i < s.len() && (letter(s[i].0) || s[i].0.is_alphanumeric()) { i += 1 }
            let w = &src[at..end(i)];
            KEYS.iter().find(|k| k.1 == w || k.2 == w).map_or_else(|| Tok::Name(w.into()), |k| Tok::Key(k.0))
        }
        else if c == '.' { i += 1; Tok::Op(".") }
        else {
            let two = |t: &str| t.chars().enumerate().all(|(k, c)| s.get(i + k).is_some_and(|q| q.0 == c));
            let Some(t) = OPS.iter().find(|t| two(t)) else { return Err(Fault { line, text: if c == crate::HOLE { "这里还空着，填上它。".into() } else { format!("看不懂「{c}」。") } }) };
            i += t.len();
            match *t { "(" | "[" => deep += 1, ")" | "]" => deep = (deep - 1).max(0), "{" | "}" => deep = 0, _ => {} }
            Tok::Op(t)
        };
        o.push(Token { tok, line, from: at, to: end(i).max(end(start + 1).min(src.len())) });
    }
    o.push(Token { tok: Tok::End, line, from: src.len(), to: src.len() });
    Ok(o)
}
