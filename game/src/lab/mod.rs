//! The laboratory: what the engine promises, as experiments that anyone can repeat on their own
//! device. Each one checks itself against theory and ends in a number that has to be the same
//! everywhere, to the last bit: in a browser, on a telephone, on a computer.

mod bench;
mod trials;
mod views;

pub use bench::{BENCHES, Bench};
pub use views::{meadow, ready, square, views};
use inf_core::hash::StateHasher;

/// What was seen, for drawing.
#[derive(Clone, Debug, Default)]
pub struct Plot {
    pub x: &'static str, pub y: &'static str,
    /// Name, points, and whether they are single dots.
    pub lines: Vec<(&'static str, Vec<[f64; 2]>, bool)>,
    /// Both axes have the same scale: a picture of space and not a curve.
    pub even: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Report { pub ok: bool, pub hash: u64, pub facts: Vec<(&'static str, String)>, pub plot: Option<Plot> }

pub struct Trial { pub id: &'static str, pub group: &'static str, pub name: &'static str, pub about: &'static str, pub run: fn() -> Report }
pub use trials::TRIALS;

/// The numbers that came out on the machine where the engine is developed.
pub const GOLDEN: &str = include_str!("../../../tests/golden.txt");
pub fn golden(id: &str) -> Option<u64> { GOLDEN.lines().filter_map(|l| l.split_once(' ')).find(|l| l.0 == id).and_then(|l| u64::from_str_radix(l.1.trim(), 16).ok()) }
pub fn trial(id: &str) -> Option<&'static Trial> { TRIALS.iter().find(|t| t.id == id) }

fn quote(s: &str) -> String { format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")) }
/// All experiments, measurements and views, as JSON.
pub fn index() -> String {
    let t: Vec<String> = TRIALS.iter().map(|t| format!("{{\"id\":{},\"group\":{},\"name\":{},\"about\":{}}}", quote(t.id), quote(t.group), quote(t.name), quote(t.about))).collect();
    let b: Vec<String> = BENCHES.iter().map(|b| format!("{{\"id\":{},\"name\":{},\"unit\":{},\"scale\":{}}}", quote(b.id), quote(b.name), quote(b.unit), b.scale)).collect();
    let v: Vec<String> = views().iter().map(|v| format!("{{\"name\":{},\"screen\":{},\"code\":{},\"ready\":{}}}", quote(v.0), quote(v.1), quote(&v.2), ready(v.0).map_or("null".into(),quote))).collect();
    format!("{{\"trials\":[{}],\"benches\":[{}],\"views\":[{}]}}", t.join(","), b.join(","), v.join(","))
}
/// Runs one experiment. `same` says whether its number is the one it should be.
pub fn run(id: &str) -> Option<String> {
    let t = trial(id)?;
    let r = (t.run)();
    let same = golden(id).map_or("null".into(), |g| (g == r.hash).to_string());
    let facts: Vec<String> = r.facts.iter().map(|(k, v)| format!("[{},{}]", quote(k), quote(v))).collect();
    let plot = r.plot.as_ref().map_or("null".into(), |p| {
        let l: Vec<String> = p.lines.iter().map(|(n, v, dots)| format!("{{\"name\":{},\"dots\":{dots},\"at\":[{}]}}", quote(n), v.iter().filter(|p| p[0].is_finite() && p[1].is_finite()).map(|p| format!("[{:.5e},{:.5e}]", p[0], p[1])).collect::<Vec<_>>().join(","))).collect();
        format!("{{\"x\":{},\"y\":{},\"even\":{},\"lines\":[{}]}}", quote(p.x), quote(p.y), p.even, l.join(","))
    });
    Some(format!("{{\"id\":{},\"ok\":{},\"same\":{same},\"hash\":\"{:016x}\",\"facts\":[{}],\"plot\":{plot}}}", quote(id), r.ok, r.hash, facts.join(",")))
}

/// Collects what a trial finds out.
struct Notes { r: Report, h: StateHasher }
impl Notes {
    fn new() -> Notes { Notes { r: Report { ok: true, ..Report::default() }, h: StateHasher::new() } }
    /// Something that was measured, whether or not it is right.
    fn fact(&mut self, name: &'static str, v: impl Into<String>) -> &mut Self { self.r.facts.push((name, v.into())); self }
    fn must(&mut self, ok: bool) -> &mut Self { self.r.ok &= ok; self }
    /// An error that has to stay below a limit.
    fn below(&mut self, name: &'static str, v: f64, limit: f64) -> &mut Self { self.h.f64(v); self.must(v.abs() <= limit).fact(name, format!("{}（容许 {}）", brief(v.abs()), brief(limit))) }
    fn plot(&mut self, x: &'static str, y: &'static str, even: bool, lines: Vec<(&'static str, Vec<[f64; 2]>, bool)>) -> &mut Self { self.r.plot = Some(Plot { x, y, even, lines }); self }
    fn done(mut self) -> Report { self.r.hash = self.h.finish(); self.r }
}
/// A number as short as it can be read.
fn brief(v: f64) -> String {
    let a = v.abs();
    if a == 0.0 { return "0".into() }
    if (0.01..10_000.0).contains(&a) { let s = format!("{v:.3}"); return s.trim_end_matches('0').trim_end_matches('.').into() }
    let s = format!("{v:.1e}");
    let (k, n) = s.split_once('e').expect("an exponent");
    let up = |c: char| match c { '-' => '⁻', c => ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][c.to_digit(10).unwrap_or(0) as usize] };
    let n: String = n.chars().map(up).collect();
    if k == "1.0" { format!("10{n}") } else { format!("{} × 10{n}", k.trim_end_matches(".0")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_trial_holds_and_gives_the_same_number_as_everywhere() {
        let mut bad = vec![];
        for t in TRIALS {
            let r = (t.run)();
            println!("{:10} {} {:016x} {:?}", t.id, r.ok, r.hash, r.facts);
            if !r.ok { bad.push(format!("{} does not hold: {:?}", t.id, r.facts)) }
            // To write these numbers down anew: cargo run -p inf-game --release --example lab -- write
            if golden(t.id) != Some(r.hash) { bad.push(format!("{} gave {:016x} instead of {:x?}", t.id, r.hash, golden(t.id))) }
        }
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
        assert!(TRIALS.iter().enumerate().all(|(i, t)| TRIALS[..i].iter().all(|o| o.id != t.id)));
        assert_eq!(GOLDEN.lines().count(), TRIALS.len());
    }
    #[test] fn measurements_do_work_and_the_index_is_complete() {
        for b in BENCHES { let mut w = (b.make)(); assert!(w() > 0.0, "{}", b.id) }
        let i = index();
        assert!(TRIALS.iter().all(|t| i.contains(t.name)) && BENCHES.iter().all(|b| i.contains(b.name)));
        assert_eq!([brief(0.0), brief(1.0e-10), brief(-2.21e-13), brief(5.0e7), brief(0.032)], ["0", "10⁻¹⁰", "-2.2 × 10⁻¹³", "5 × 10⁷", "0.032"]);
        assert!(run("bits").unwrap().contains("\"same\":") && run("nothing").is_none());
    }
}
