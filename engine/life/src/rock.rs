//! What stands where nothing lives: stones, and for every kind of world a landmark that its own
//! weather or fire has made. All meshes are about one metre high and grow with their size.

use inf_core::{Rng, V3, clamp01, hash::seed, lerp, m, mesh::{Mesh, Paint}, noise, smoothstep, v3};
use inf_universe::planet::{Climate, Land};

/// Shapes of loose stones, and of landmarks.
pub const STONES: u8 = 3;
pub const MARKS: u8 = 2;

fn gamma(c: [f64; 3]) -> [f64; 3] { c.map(|v| m::pow(v, 1.0 / 2.2)) }
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] { [0, 1, 2].map(|i| lerp(a[i], b[i], t)) }
fn tone(c: [f64; 3], k: f64) -> [f64; 3] { c.map(|v| (v * k).clamp(0.0, 1.0)) }

/// A boulder about one metre across; `fine` is how often its faces are split.
pub fn stone(l: &Land, which: u64, fine: usize) -> Mesh {
    let mut r = Rng::new(seed(l.seed ^ 0x570e, which));
    let sd = r.next_u64();
    let flat = v3(r.range(0.8, 1.2), r.range(0.45, 0.85), r.range(0.7, 1.1));
    let c = gamma(l.stone);
    let mut o = Mesh::default();
    boulder(&mut o, &mut r, sd, V3::ZERO, flat * 0.5, fine, &|p, e| tone(c, 0.95 + 0.5 * e + 0.2 * p.y));
    o
}
/// Broken along planes, then worn.
fn boulder(o: &mut Mesh, r: &mut Rng, sd: u64, at: V3, half: V3, fine: usize, col: &dyn Fn(V3, f64) -> [f64; 3]) {
    let cuts: Vec<(V3, f64)> = (0..7).map(|_| (r.unit3(), r.range(0.55, 0.9))).collect();
    o.ball(fine, |d| {
        let mut k = 1.0f64;
        for (n, h) in &cuts { let q = d.dot(*n); if q > 0.05 { k = k.min(h / q) } }
        let e = noise::noise3(sd, d * 2.3) * 0.16 + noise::noise3(sd ^ 1, d * 6.1) * 0.06;
        let p = at + d.mul_v(half) * (k * (1.0 + e));
        (p, Paint { open: 0.55 + 0.45 * smoothstep(-0.5, 0.4, d.y), ..Paint::of(col(p, e)) })
    });
}
/// A crystal or a column: straight sides, and a flat or pointed end.
fn prism(o: &mut Mesh, foot: V3, top: V3, wide: f64, sides: usize, tip: f64, turn: f64, low: Paint, high: Paint) {
    if !o.room(7 * sides) { return }
    let d = (top - foot).norm();
    let (u, w) = { let u = d.any_perp(); (u, d.cross(u)) };
    let rim = |i: usize, k: f64| { let (s, c) = m::sincos(turn + m::TAU * i as f64 / sides as f64); (u * c + w * s) * k };
    for i in 0..sides {
        let (a, b) = (rim(i, 1.0), rim(i + 1, 1.0));
        let n = (a + b).norm();
        let k = [(foot + a * wide, low), (foot + b * wide, low), (top + b * (wide * 0.92), high), (top + a * (wide * 0.92), high)].map(|q| o.push(q.0, n, q.1));
        o.index.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
        let end = top + d * tip;
        o.tri([top + a * (wide * 0.92), top + b * (wide * 0.92), end], (n * tip.max(0.001) + d * wide).norm(), high);
    }
}
/// The landmark of a world.
pub fn mark(l: &Land, which: u64, fine: usize) -> Mesh {
    let mut r = Rng::new(seed(l.seed ^ 0x7a11, which));
    let sd = r.next_u64();
    let (rock, soil) = (gamma(l.stone), gamma(l.soil));
    let mut o = Mesh::default();
    let few = |n: usize, less: usize| if fine >= 2 { n } else if fine == 1 { n - n / 3 } else { less };
    match l.climate {
        Climate::Ice => {
            // Spires of ice that let the light through.
            let (deep, pale) = ([0.46, 0.66, 0.80], [0.90, 0.96, 1.0]);
            let n = 7 + which as usize * 2;
            for i in 0..few(n, 3) {
                let a = m::TAU * (i as f64 * 0.382 + r.range(-0.05, 0.05));
                let (s, c) = m::sincos(a);
                let lean = if i == 0 { 0.06 } else { r.range(0.18, 0.62) };
                let h = if i == 0 { 0.86 } else { r.range(0.28, 0.72) };
                let foot = v3(c, 0.0, s) * (0.10 * m::sqrt(i as f64) * lean.max(0.2)) - V3::Y * 0.12;
                let top = foot + v3(c * lean, 1.0, s * lean).norm() * h;
                let wide = r.range(0.045, 0.085) * (0.6 + h);
                prism(&mut o, foot, top, wide, if fine > 0 { 6 } else { 4 }, wide * r.range(1.4, 2.6), a, Paint { glow: 0.5, open: 0.7, ..Paint::of(deep) }, Paint { glow: 0.8, ..Paint::of(pale) });
            }
        }
        Climate::Lava => {
            // Columns of basalt: a lava flow that cooled slowly and cracked into hexagons.
            let c = tone(rock, 0.72);
            let e = 0.115;
            let ring: Vec<(f64, f64)> = (-3i32..=3).flat_map(|q| (-3i32..=3).map(move |p| (q as f64, p as f64))).map(|(q, p)| (e * 1.732 * (q + 0.5 * p), e * 1.5 * p)).filter(|p| p.0.hypot(p.1) < 0.36).collect();
            for (i, (x, z)) in ring.iter().enumerate() {
                if fine == 0 && i % 2 == 1 { continue }
                let k = 1.0 - (x.hypot(*z) / 0.42).powi(2);
                let h = (k * 0.85 + 0.35 * noise::noise3(sd, v3(*x, 0.0, *z) * 4.0)).clamp(0.10, 1.0);
                let h = if which == 0 { h } else { (h * 0.42).max(0.08) };
                prism(&mut o, v3(*x, -0.15, *z), v3(x + 0.02 * h, h, z + 0.05 * h), e * 0.97, 6, 0.012, m::PI / 6.0, Paint { open: 0.45, ..Paint::of(tone(c, r.range(0.8, 1.1))) }, Paint::of(tone(c, r.range(1.05, 1.35))));
            }
        }
        Climate::Desert if which == 1 => {
            // An arch the wind has cut.
            let n = few(16, 7);
            let (a, h) = (r.range(0.36, 0.50), 0.88);
            let at = |t: f64| { let (s, c) = m::sincos(m::PI * t); v3(-a * c * (1.0 + 0.10 * s), h * m::pow(s, 0.72) - 0.10, 0.06 * m::sin(5.0 * t)) };
            let wide = |t: f64| 0.105 + 0.09 * (2.0 * t - 1.0).abs().powi(2) + 0.035 * noise::noise3(sd, v3(t * 5.0, 0.0, 0.0));
            let paint = |p: V3| Paint { open: 0.72, ..Paint::of(band(rock, soil, p.y, sd)) };
            for i in 0..n { let (s, t) = (i as f64 / n as f64, (i + 1) as f64 / n as f64); let (p, q) = (at(s), at(t)); o.tube(p, q, wide(s), wide(t), if fine > 1 { 9 } else { 5 }, paint(p), paint(q)) }
        }
        Climate::Desert | Climate::Steam => {
            // Hard layers that kept what is below them, or lime that grew where hot springs rise.
            let steam = l.climate == Climate::Steam;
            let n = few(11, 5);
            let paint = |y: f64| { let c = if steam { mix(tone(rock, 1.25), [0.93, 0.72 + 0.1 * m::sin(9.0 * y), 0.36], 0.55 + 0.35 * m::sin(23.0 * y + sd as f64 % 7.0)) } else { band(rock, soil, y, sd) }; Paint { open: 0.75, ..Paint::of(c) } };
            let wide = |t: f64| if steam { lerp(0.30, 0.085, m::pow(t, 0.7)) * (1.0 + 0.16 * m::sin(31.0 * t)) } else { 0.13 + 0.15 * (1.0 - t).powi(3) + 0.075 * noise::noise3(sd, V3::Y * (t * 7.0)) + 0.10 * smoothstep(0.80, 0.92, t) * (1.0 - smoothstep(0.96, 1.05, t)) };
            let lean = v3(r.range(-0.07, 0.07), 0.0, r.range(-0.07, 0.07));
            let mid = |t: f64| lean * (t * t) + V3::Y * (1.1 * t - 0.12);
            for i in 0..n { let (s, t) = (i as f64 / n as f64, (i + 1) as f64 / n as f64); o.tube(mid(s), mid(t), wide(s), wide(t), if fine > 1 { 9 } else { 5 }, paint(s), paint(t)) }
            let top = mid(1.0);
            let rim = wide(1.0);
            o.ball(fine.min(1), |d| (top + d.mul_v(v3(rim, 0.35 * rim, rim)), Paint { col: if steam { [0.28, 0.42, 0.46] } else { paint(1.0).col }, ..paint(1.0) }));
        }
        // Blocks as large as houses, thrown out where something fell from the sky.
        _ => for i in 0..few(3 + which as usize, 1) {
            let k = if i == 0 { 1.0 } else { r.range(0.3, 0.6) };
            let a = r.range(0.0, m::TAU);
            let at = if i == 0 { V3::Y * 0.34 } else { v3(m::cos(a) * r.range(0.5, 0.8), 0.26 * k, m::sin(a) * r.range(0.5, 0.8)) };
            let half = v3(r.range(0.40, 0.62), r.range(0.42, 0.62), r.range(0.36, 0.55)) * k;
            boulder(&mut o, &mut r, sd ^ i as u64, at, half, fine.clamp(1, 2), &|p, e| tone(rock, 0.92 + 0.6 * e + 0.12 * p.y));
        },
    }
    o
}
/// Layers of sandstone, each of another age.
fn band(rock: [f64; 3], soil: [f64; 3], y: f64, sd: u64) -> [f64; 3] { let k = clamp01(0.5 + 0.9 * noise::noise3(sd ^ 5, V3::Y * (y * 9.0)) + 0.3 * m::sin(40.0 * y)); mix(tone(rock, 0.85), tone(soil, 1.18), k) }

#[cfg(test)]
mod tests {
    use super::*;
    use inf_universe::planet::Air;
    #[test] fn every_world_has_sound_landmarks_that_stand_on_the_ground() {
        for c in [Climate::Garden, Climate::Desert, Climate::Rock, Climate::Ice, Climate::Lava, Climate::Steam] {
            let mut r = Rng::new(c as u64);
            let l = Land::new(9 + c as u64, "试".into(), c, 5.0e6, 260.0, 0.4, Air::new(c, 0.5, 260.0, &mut r));
            for which in 0..MARKS as u64 {
                let n: Vec<usize> = (0..4).map(|f| { let q = mark(&l, which, f); assert!(q.sound()); q.tris() }).collect();
                assert!(n[0] > 10 && n[0] <= n[1] && n[1] <= n[2] && n[2] < 1400 && n[3] < 1400, "{c:?} {which}: {n:?}");
                let q = mark(&l, which, 2);
                let (low, high) = q.verts.iter().fold((1e9f64, -1e9f64), |a, v| (a.0.min(v.at().y), a.1.max(v.at().y)));
                assert!(low < 0.0 && high > 0.35 && high < 1.5, "{c:?} {which}: {low} to {high}");
            }
            for which in 0..STONES as u64 { assert!(stone(&l, which, 1).sound()) }
        }
    }
}
