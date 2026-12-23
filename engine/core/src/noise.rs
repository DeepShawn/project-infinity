//! Gradient noise in three and four dimensions, plus fractal combinations.
//!
//! Terrain is sampled in 4D: a planet's surface is the slice w = const of a four-dimensional
//! landscape, so moving along w morphs the continents instead of cutting to another planet.

use crate::{math::{V3, V4, m}, mix64};

#[inline] fn fade(t: f64) -> f64 { t * t * t * (t * (t * 6.0 - 15.0) + 10.0) }
#[inline] fn corner(seed: u64, x: i64, y: i64, z: i64, w: i64) -> u64 {
    let h = seed ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (z as u64).wrapping_mul(0x1656_67B1_9E37_79F9) ^ (w as u64).wrapping_mul(0x27D4_EB2F_1656_67C5);
    mix64(h)
}
#[inline] fn grad3(h: u64, x: f64, y: f64, z: f64) -> f64 {
    // The twelve edge directions of a cube (Perlin 2002), four repeated.
    let h = (h & 15) as u8;
    let u = if h < 8 { x } else { y };
    let v = if h < 4 { y } else if h == 12 || h == 14 { x } else { z };
    (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
}
#[inline] fn grad4(h: u64, x: f64, y: f64, z: f64, w: f64) -> f64 {
    // The 32 edge directions of a tesseract.
    let h = (h & 31) as u8;
    let a = if h < 24 { x } else { y };
    let b = if h < 16 { y } else { z };
    let c = if h < 8 { z } else { w };
    (if h & 1 == 0 { a } else { -a }) + (if h & 2 == 0 { b } else { -b }) + (if h & 4 == 0 { c } else { -c })
}

/// Perlin noise, about -1..1.
pub fn noise3(seed: u64, p: V3) -> f64 {
    let (fx, fy, fz) = (m::floor(p.x), m::floor(p.y), m::floor(p.z));
    let (x, y, z) = (p.x - fx, p.y - fy, p.z - fz);
    let (ix, iy, iz) = (fx as i64, fy as i64, fz as i64);
    let (u, v, w) = (fade(x), fade(y), fade(z));
    let g = |dx: i64, dy: i64, dz: i64| grad3(corner(seed, ix + dx, iy + dy, iz + dz, 0), x - dx as f64, y - dy as f64, z - dz as f64);
    let l = |a: f64, b: f64, t: f64| a + (b - a) * t;
    l(
        l(l(g(0, 0, 0), g(1, 0, 0), u), l(g(0, 1, 0), g(1, 1, 0), u), v),
        l(l(g(0, 0, 1), g(1, 0, 1), u), l(g(0, 1, 1), g(1, 1, 1), u), v),
        w,
    )
}
pub fn noise4(seed: u64, p: V4) -> f64 {
    let f = [m::floor(p.x), m::floor(p.y), m::floor(p.z), m::floor(p.w)];
    let d = [p.x - f[0], p.y - f[1], p.z - f[2], p.w - f[3]];
    let i = f.map(|v| v as i64);
    let t = d.map(fade);
    let mut acc = 0.0;
    for k in 0..16u32 {
        let o = [(k & 1) as i64, (k >> 1 & 1) as i64, (k >> 2 & 1) as i64, (k >> 3 & 1) as i64];
        let mut wt = 1.0;
        for a in 0..4 { wt *= if o[a] == 1 { t[a] } else { 1.0 - t[a] } }
        if wt == 0.0 { continue }
        let h = corner(seed, i[0] + o[0], i[1] + o[1], i[2] + o[2], i[3] + o[3]);
        acc += wt * grad4(h, d[0] - o[0] as f64, d[1] - o[1] as f64, d[2] - o[2] as f64, d[3] - o[3] as f64);
    }
    acc * 0.87
}
pub fn fbm3(seed: u64, mut p: V3, oct: u32, gain: f64) -> f64 {
    let (mut a, mut s, mut n) = (1.0, 0.0, 0.0);
    for i in 0..oct {
        s += a * noise3(seed.wrapping_add(i as u64 * 1013), p);
        n += a;
        a *= gain;
        p = p * 2.03;
    }
    s / n
}
pub fn fbm4(seed: u64, mut p: V4, oct: u32, gain: f64) -> f64 {
    let (mut a, mut s, mut n) = (1.0, 0.0, 0.0);
    for i in 0..oct {
        s += a * noise4(seed.wrapping_add(i as u64 * 1013), p);
        n += a;
        a *= gain;
        p = v4_scale_xyz(p, 2.03);
    }
    s / n
}
// w keeps its rate, so that a step along w changes every octave by a comparable amount.
#[inline] fn v4_scale_xyz(p: V4, s: f64) -> V4 { V4 { x: p.x * s, y: p.y * s, z: p.z * s, w: p.w * 1.3 } }
/// Ridged multifractal: sharp mountain crests, 0..1.
pub fn ridged4(seed: u64, mut p: V4, oct: u32, gain: f64) -> f64 {
    let (mut a, mut s, mut n, mut prev) = (0.5, 0.0, 0.0, 1.0);
    for i in 0..oct {
        let v = 1.0 - noise4(seed.wrapping_add(i as u64 * 7919), p).abs();
        let v = v * v;
        s += v * a * prev;
        n += a;
        prev = v;
        a *= gain;
        p = v4_scale_xyz(p, 2.07);
    }
    s / n
}
/// Distances to the nearest and second-nearest feature point (Worley), and the nearest cell's hash.
pub fn cellular3(seed: u64, p: V3) -> (f64, f64, u64) {
    let (ix, iy, iz) = (m::floor(p.x) as i64, m::floor(p.y) as i64, m::floor(p.z) as i64);
    let (mut a, mut b, mut id) = (1e9, 1e9, 0);
    for dz in -1..=1 { for dy in -1..=1 { for dx in -1..=1 {
        let h = corner(seed, ix + dx, iy + dy, iz + dz, 1);
        let f = |s: u32| ((h >> s) & 0x1F_FFFF) as f64 / 2_097_152.0;
        let q = V3 { x: (ix + dx) as f64 + f(0), y: (iy + dy) as f64 + f(21), z: (iz + dz) as f64 + f(42) };
        let d = (q - p).len2();
        if d < a { b = a; a = d; id = h } else if d < b { b = d }
    } } }
    (a.sqrt(), b.sqrt(), id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rng, v3, v4};
    #[test] fn noise_is_bounded_smooth_and_zero_on_the_lattice() {
        let mut r = Rng::new(1);
        for _ in 0..5000 {
            let p = v4(r.range(-50.0, 50.0), r.range(-50.0, 50.0), r.range(-50.0, 50.0), r.range(-50.0, 50.0));
            let (a, b) = (noise3(3, p.xyz()), noise4(3, p));
            assert!(a.abs() <= 1.05 && b.abs() <= 1.3, "{a} {b}");
            let q = p + v4(1e-5, 0.0, 0.0, 1e-5);
            assert!((noise4(3, q) - b).abs() < 1e-3);
        }
        assert_eq!(noise3(3, v3(4.0, -2.0, 7.0)), 0.0);
        assert_eq!(noise4(3, v4(4.0, -2.0, 7.0, 1.0)), 0.0);
    }
    #[test] fn sampling_order_does_not_matter() {
        // Chunks may be generated in any order, on any thread: noise must be a pure function.
        let p = v4(1234.5, -0.25, 99.125, 0.5);
        let a = fbm4(77, p, 6, 0.5);
        for i in 0..100 { let _ = fbm4(77, v4(i as f64, 0.0, 0.0, 0.0), 6, 0.5); }
        assert_eq!(a.to_bits(), fbm4(77, p, 6, 0.5).to_bits());
    }
    #[test] fn cellular_orders_its_distances() {
        let mut r = Rng::new(2);
        for _ in 0..500 { let (a, b, _) = cellular3(5, v3(r.range(-9.0, 9.0), r.range(-9.0, 9.0), r.range(-9.0, 9.0))); assert!(a <= b && a < 1.8) }
    }
}
