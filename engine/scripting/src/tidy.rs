//! Programs as they are shown and edited. Nothing here ever fails: what is being written is wrong
//! most of the time.

use crate::lex::{KEYS, letter, narrow};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look { Key, Name, Num, Str, Op, /** From `//` to the end of the line. */ Note, /** The end of a line. */ Line, /** A place still to be filled, or something that has no meaning. */ Hole }
/// A word of a program and where it stands, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece { pub look: Look, pub from: usize, pub to: usize }
/// Stands where something is still missing.
pub const HOLE: char = '□';

/// Cuts a text into its words.
pub fn pieces(s: &str) -> Vec<Piece> {
    let c: Vec<(usize, char)> = s.char_indices().collect();
    let end = |i: usize| c.get(i).map_or(s.len(), |c| c.0);
    let at = |i: usize| c.get(i).map_or('\0', |c| narrow(c.1));
    let (mut o, mut i) = (vec![], 0);
    while i < c.len() {
        let (from, k) = (i, at(i));
        let look = if c[i].1 == '\n' { i += 1; Look::Line }
        else if k.is_whitespace() { i += 1; continue }
        else if k == '/' && at(i + 1) == '/' { while i < c.len() && c[i].1 != '\n' { i += 1 } Look::Note }
        else if k == '"' { i += 1; while i < c.len() && c[i].1 != '\n' && at(i) != '"' { i += 1 } if at(i) == '"' { i += 1 } Look::Str }
        else if k.is_ascii_digit() || k == '.' && at(i + 1).is_ascii_digit() {
            while at(i).is_ascii_digit() || at(i) == '.' { i += 1 }
            if matches!(at(i), 'e' | 'E') && (at(i + 1).is_ascii_digit() || matches!(at(i + 1), '+' | '-') && at(i + 2).is_ascii_digit()) { i += 2; while at(i).is_ascii_digit() { i += 1 } }
            if matches!(at(i), '万' | '亿') { i += 1 }
            Look::Num
        }
        else if letter(k) { while letter(at(i)) || at(i).is_alphanumeric() { i += 1 } let w = &s[end(from)..end(i)]; if KEYS.iter().any(|k| k.1 == w || k.2 == w) { Look::Key } else { Look::Name } }
        else if "=!<>+-*/&|".contains(k) && at(i + 1) == '=' && !matches!(k, '&' | '|') || matches!(k, '&' | '|') && at(i + 1) == k { i += 2; Look::Op }
        else if "+-*/%^=<>!()[]{},.;≤≥≠".contains(k) { i += 1; Look::Op }
        else { i += 1; Look::Hole };
        o.push(Piece { look, from: end(from), to: end(i) });
    }
    o
}
/// How a word is written: signs in their narrow form, everything else as it is.
fn plain(s: &str, p: &Piece) -> String {
    let t = &s[p.from..p.to];
    match p.look { Look::Op => t.chars().map(|c| match c { '≤' => "<=".into(), '≥' => ">=".into(), '≠' => "!=".into(), c => narrow(c).to_string() }).collect(), Look::Num => t.chars().map(narrow).collect(), Look::Note => t.trim_end().into(), Look::Str => { let mut c: Vec<char> = t.chars().collect(); c[0] = '"'; if c.len() > 1 && narrow(c[c.len() - 1]) == '"' { let n = c.len(); c[n - 1] = '"' } c.into_iter().collect() } _ => t.into() }
}
/// Whether a sign after this word stands for itself (`-3`) and not between two things (`a - 3`).
fn alone(before: Option<(Look, &str)>) -> bool { match before { None => true, Some((Look::Op, t)) => !matches!(t, ")" | "]"), Some((l, _)) => matches!(l, Look::Key | Look::Line) } }
/// Whether a space belongs between two words of a line. `sign`: the first one is a sign that stands for itself.
fn apart(a: (Look, &str), b: (Look, &str), sign: bool) -> bool {
    // Together they would become another word: `1 .` a number, `- =` one sign.
    if a.0 == Look::Num && b.1 == "." || a.1 == "." && b.0 == Look::Num || a.0 == Look::Op && b.0 == Look::Op && b.1.starts_with('=') && matches!(a.1, "=" | "!" | "<" | ">" | "+" | "-" | "*" | "/") { return true }
    if sign || a.0 == Look::Op && matches!(a.1, "(" | "[" | "." | "!") || b.0 == Look::Op && matches!(b.1, ")" | "]" | "," | "." | ";") { return false }
    if b.0 == Look::Op && matches!(b.1, "(" | "[") && matches!(a.0, Look::Name | Look::Str) || b.0 == Look::Op && matches!(b.1, "(" | "[") && a.0 == Look::Op && matches!(a.1, ")" | "]") { return false }
    true
}
/// The same program, neatly written: one space where one belongs, two for every level of depth.
/// Changes no word and moves none to another line.
pub fn tidy(s: &str) -> String {
    let p = pieces(s);
    let t: Vec<String> = p.iter().map(|p| plain(s, p)).collect();
    let mut o = String::with_capacity(s.len() + 64);
    let (mut deep, mut empty, mut first) = (0i32, 0, true);
    for i in 0..p.len() {
        if p[i].look == Look::Line { if !first || empty == 0 && !o.is_empty() { o.push('\n') }
            if first { empty += 1 } else { empty = 0 } first = true; continue }
        let (open, shut) = (p[i].look == Look::Op && matches!(&t[i][..], "(" | "[" | "{"), p[i].look == Look::Op && matches!(&t[i][..], ")" | "]" | "}"));
        if first {
            // A line that begins by closing something stands as far left as the one that opened it.
            let k = p[i..].iter().zip(&t[i..]).take_while(|(p, t)| p.look == Look::Op && matches!(&t[..], ")" | "]" | "}")).count() as i32;
            for _ in 0..(deep - k).max(0) { o.push_str("  ") }
            (first, empty) = (false, 0);
        } else {
            let a = (p[i - 1].look, &t[i - 1][..]);
            let sign = a.0 == Look::Op && matches!(a.1, "-" | "+" | "!") && alone((i > 1).then(|| (p[i - 2].look, &t[i - 2][..])));
            if apart(a, (p[i].look, &t[i][..]), sign) { o.push(' ') }
        }
        if open { deep += 1 } else if shut { deep = (deep - 1).max(0) }
        o.push_str(&t[i]);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lex::{Tok, scan};

    #[test] fn neat_text_means_the_same() {
        for (a, b) in [
            ("令 a=1+2*（3，4）\n\n\n\n若 a>=-3 且 非 b{\n题（“好，的”）\n}否则{ c[ 1 ].x+=- 2 }", "令 a = 1 + 2 * (3, 4)\n\n若 a >= -3 且 非 b {\n  题(\"好，的\")\n} 否则 { c[1].x += -2 }"),
            ("律 f(a,b){\n返回 [\n1,\n[2,3]\n]\n}\nf(1,2) //  说明 \n", "律 f(a, b) {\n  返回 [\n    1,\n    [2, 3]\n  ]\n}\nf(1, 2) //  说明\n"),
            ("x=□ ; y = !z", "x = □; y = !z"), ("造(恒星,向量(0,0,0))\n  标( 处 , \"a", "造(恒星, 向量(0, 0, 0))\n标(处, \"a"), ("", ""), ("\n\na", "a"),
        ] {
            assert_eq!(tidy(a), b);
            assert_eq!(tidy(b), b);
            if let (Ok(x), Ok(y)) = (scan(a), scan(b)) { let f = |t: Vec<crate::Token>| { let mut t: Vec<Tok> = t.into_iter().map(|t| t.tok).collect(); t.dedup(); while t.first() == Some(&Tok::Line) { t.remove(0); } t }; assert_eq!(f(x), f(y)) }
        }
        // Every word keeps its place among the others, whatever is written.
        let s = "令 a = [1, \"x\", 真]\n律 每刻(秒) { 若 a[0] == 1 { a[0] += 0.5e-3 } } // 完\n";
        let mut r = inf_core::Rng::new(5);
        for _ in 0..3000 {
            let mut c: Vec<char> = s.chars().collect();
            for _ in 0..r.below(5) { let i = r.below(c.len() as u32) as usize; match r.below(3) { 0 => { c.remove(i); } 1 => c.insert(i, "□{}()[]\"/.=-+ 1a令\n≥，!<"[..].chars().nth(r.below(21) as usize).unwrap()), _ => c[i] = '(' } }
            let a: String = c.into_iter().collect();
            let b = tidy(&a);
            let w = |s: &str| -> Vec<String> { pieces(s).iter().filter(|p| p.look != Look::Line).map(|p| plain(s, p)).collect() };
            assert_eq!(w(&a), w(&b), "{a:?}");
            assert_eq!(tidy(&b), b, "{a:?}");
        }
    }
}
