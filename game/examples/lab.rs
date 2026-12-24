//! Runs every experiment of the laboratory and times it: `lab [write | bench | <id>]`.
use inf_game::lab::{BENCHES, TRIALS, golden};
use std::time::Instant;

fn main() {
    let what = std::env::args().nth(1).unwrap_or_default();
    if what == "bench" {
        for b in BENCHES {
            let mut f = (b.make)();
            f();
            let (t, mut n) = (Instant::now(), 0.0);
            while t.elapsed().as_secs_f64() < 0.5 { n += f() }
            println!("{:8} {:>10.1} {}  {}", b.id, n / t.elapsed().as_secs_f64() / b.scale, b.unit, b.name);
        }
        return;
    }
    let mut lines = String::new();
    for t in TRIALS.iter().filter(|t| what.is_empty() || what == "write" || what == t.id) {
        let from = Instant::now();
        let r = (t.run)();
        let ms = from.elapsed().as_secs_f64() * 1000.0;
        println!("{} {:8} {:7.1} ms  {:016x} {}  {}", if r.ok { "✓" } else { "✗" }, t.id, ms, r.hash, match golden(t.id) { Some(g) if g == r.hash => "=", Some(_) => "≠", None => "?" }, t.name);
        for (k, v) in &r.facts { println!("      {k}：{v}") }
        lines += &format!("{} {:016x}\n", t.id, r.hash);
    }
    if what == "write" { std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/golden.txt"), lines).unwrap() }
}
