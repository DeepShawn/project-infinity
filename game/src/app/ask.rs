//! A question with a line to write on, for systems that have no such dialog of their own.

use super::{pen::*, touch::*};
use inf_audio::Kind;
use inf_renderer::Align;

/// What was asked: the title, the text to begin with, and whether it may have many lines.
pub type Question = (String, String, bool);
pub struct Ask { title: String, text: Vec<char>, at: usize, long: bool, t: f32, heard: Vec<char>, paste: bool, pub wants_paste: bool, answer: Option<Option<String>> }
/// Longer texts do not come from hands.
const MOST: usize = 400_000;
impl Ask {
    /// `paste`: whether text can be taken from other programs.
    pub fn new((title, text, long): Question, paste: bool) -> Ask { let text: Vec<char> = text.chars().collect(); Ask { title, at: text.len(), text, long, t: 0.0, heard: vec![], paste, wants_paste: false, answer: None } }
    /// Takes the keyboard away from the screen that lies below.
    pub fn listen(&mut self, t: &mut Touch) {
        self.heard.append(&mut t.typed);
        if t.back || t.struck(Key::Escape) { self.answer = Some(None) }
        t.back = false;
        t.struck.clear();
        t.keys.clear();
    }
    pub fn write(&mut self, s: &str) { for c in s.chars() { self.put(if c == '\r' { '\n' } else { c }) } }
    fn put(&mut self, c: char) {
        match c {
            '\u{8}' => if self.at > 0 { self.at -= 1; self.text.remove(self.at); }
            '\u{11}' => self.at = self.at.saturating_sub(1),
            '\u{12}' => self.at = (self.at + 1).min(self.text.len()),
            // Up and down keep the column as far as the other line goes.
            '\u{13}' => { let (a, _) = self.line(self.at); self.at = if a == 0 { 0 } else { let (b, e) = self.line(a - 1); (b + self.at - a).min(e) } }
            '\u{14}' => { let (a, e) = self.line(self.at); self.at = if e == self.text.len() { e } else { let (b, f) = self.line(e + 1); (b + self.at - a).min(f) } }
            '\n' if !self.long => {}
            '\t' => for _ in 0..2 { self.put(' ') },
            c if (c == '\n' || !c.is_control()) && self.text.len() < MOST => { self.text.insert(self.at, c); self.at += 1 }
            _ => {}
        }
    }
    /// First and last place of the line that holds a place.
    fn line(&self, at: usize) -> (usize, usize) { (self.text[..at].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1), self.text[at..].iter().position(|c| *c == '\n').map_or(self.text.len(), |i| at + i)) }
    pub fn answer(&mut self) -> Option<Option<String>> { self.answer.take() }

    pub fn draw(&mut self, p: &mut Pen) {
        self.t += p.dt;
        let enter = !self.long && self.heard.contains(&'\n');
        for c in std::mem::take(&mut self.heard) { self.put(c) }
        let (w, h, u) = (p.w, p.h, p.u);
        let k = smooth(self.t / 0.25);
        p.dim(id("ask"), 0.72 * k);
        let bw = (w - 32.0 * u).min(if self.long { 640.0 } else { 440.0 } * u);
        let bh = if self.long { (h * 0.66).max(220.0 * u).min(h - 24.0 * u) } else { 176.0 * u };
        let (x, y) = (0.5 * (w - bw), ((h - bh) * if self.long { 0.5 } else { 0.36 }) + 10.0 * u * (1.0 - k));
        p.panel(x, y, bw, bh);
        p.spaced(0.5 * w, y + 34.0 * u, 15.0 * u, 0.2, &self.title, Align::Center, of(IVORY, k));
        let px = if self.long { 13.0 } else { 17.0 } * u;
        let (fx, fy, fw, fh) = (x + 20.0 * u, y + 54.0 * u, bw - 40.0 * u, bh - 118.0 * u);
        p.ui.rect(fx, fy, fw, fh, 2.0, of(IVORY, 0.05 * k));
        p.ui.line(fx, fy + fh, fx + fw, fy + fh, 1.0, of(BRASS, 0.55 * k));
        let blink = (self.t * 1.1).fract() < 0.62;
        let inner = fw - 16.0 * u;
        p.ui.clip = [fx, fy - 2.0, fx + fw, fy + fh + 2.0];
        let step = px * 1.6;
        let rows = ((fh - 6.0 * u) / step).floor().max(1.0) as usize;
        // Lines around the cursor; each of them slides so that the cursor stays in sight.
        let mut lines = vec![(0usize, 0usize)];
        for (i, c) in self.text.iter().enumerate() { if *c == '\n' { lines.last_mut().unwrap().1 = i; lines.push((i + 1, i + 1)) } }
        lines.last_mut().unwrap().1 = self.text.len();
        let here = lines.iter().position(|l| self.at >= l.0 && self.at <= l.1).unwrap_or(0);
        let from = here.saturating_sub(rows / 2).min(lines.len().saturating_sub(rows));
        for (n, l) in lines.iter().enumerate().skip(from).take(rows) {
            let ty = if self.long { fy + 6.0 * u + step * ((n - from) as f32 + 0.72) } else { fy + 0.5 * fh + px * 0.36 };
            // Only what can be seen is measured: a shared universe is one line of 50 000 letters.
            let (mut a, on) = (l.0, n == here);
            if on { let s: String = self.text[self.at.saturating_sub(400).max(l.0)..self.at].iter().collect(); let over = p.width(&s, px) - inner; if over > 0.0 { let mut gone = 0.0; a = self.at.saturating_sub(400).max(l.0); while gone < over { gone += p.width(&self.text[a].to_string(), px); a += 1 } } }
            let s: String = self.text[a..l.1.min(a + 300)].iter().collect();
            p.text(fx + 8.0 * u, ty, px, &s, Align::Left, of(IVORY, 0.95 * k));
            if on && blink { let s: String = self.text[a..self.at].iter().collect(); let cx = fx + 8.0 * u + p.width(&s, px); p.ui.line(cx, ty - px * 0.95, cx, ty + px * 0.25, 1.4, of(BRASS, k)) }
        }
        p.ui.clip = [-1e6, -1e6, 1e6, 1e6];
        let by = y + bh - 24.0 * u;
        let row = |i: f32| x + bw * i;
        if p.word(id("ask-no"), row(0.2), by, 15.0 * u, 0.25, "取消", of(IVORY, 0.8 * k)) { self.answer = Some(None) }
        if self.paste && p.word(id("ask-paste"), row(0.5), by, 15.0 * u, 0.25, "粘贴", of(IVORY, 0.8 * k)) { self.wants_paste = true }
        if p.word(id("ask-yes"), row(0.8), by, 15.0 * u, 0.25, "确定", of(BRASS, k)) || enter { p.play(Kind::Choose, 0.8, 1.2); self.answer = Some(Some(self.text.iter().collect())) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn one_can_write_erase_and_move() {
        let mut a = Ask::new(("名".into(), "星".into(), false), false);
        a.write("空\u{11}\u{11}夜");
        assert_eq!(a.text.iter().collect::<String>(), "夜星空");
        a.write("\u{8}\n");
        assert_eq!(a.text.iter().collect::<String>(), "星空");
        let mut a = Ask::new(("文".into(), "一\n二三".into(), true), false);
        a.write("\u{13}四\u{14}五\r六");
        assert_eq!(a.text.iter().collect::<String>(), "一四\n二三五\n六");
    }
    #[test] fn the_screen_below_hears_nothing() {
        let mut t = Touch::default();
        let mut a = Ask::new(("名".into(), String::new(), false), false);
        for e in [Event::Char('w'), Event::Key { key: Key::W, down: true }, Event::Key { key: Key::Escape, down: true }] { t.event(&e) }
        a.listen(&mut t);
        assert!(t.typed.is_empty() && t.struck.is_empty() && !t.key(Key::W) && a.answer() == Some(None) && a.heard == ['w']);
    }
}
