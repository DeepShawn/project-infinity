//! The cosmic web: how a nearly smooth universe falls together into sheets, threads and knots.
//!
//! Gaussian random ripples with a cold-dark-matter spectrum are turned into a displacement field
//! and matter moves along it in straight lines, `x(t) = q + D(t) ψ(q)`. This is Zel'dovich's
//! approximation of 1970, with the smallest ripples removed first so that threads stay thin after
//! they form. It is real structure formation, and because the motion is linear in D(t), a vertex
//! shader can run the history of the universe forwards and backwards for free.

pub mod infall;

use crate::fft::{C, Fft};
use inf_core::{Rng, V3, m, v3};

/// A parcel of matter. The unit of length is the radius of the visible ball.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Parcel { pub q: [f32; 3], /** ln(1 + density) at the present day. */ pub rho: f32, pub psi: [f32; 3], pub tint: f32 }

pub struct Web { pub parcels: Vec<Parcel>, /** Knots where threads meet, richest first: this is where galaxies are. */ pub knots: Vec<V3>, /** Growth factor today. */ pub now: f32 }

const NOW: f32 = 1.0;
/// Side of the periodic box, in radii of the visible ball.
const SIDE: f64 = 2.05;

/// Power spectrum shape: Harrison–Zel'dovich ripples through the BBKS transfer function.
fn spectrum(k: f64) -> f64 {
    let q = k / 14.0;
    let t = m::ln(1.0 + 2.34 * q) / (2.34 * q) * m::pow(1.0 + 3.89 * q + (16.1 * q) * (16.1 * q) + (5.46 * q).powi(3) + (6.71 * q).powi(4), -0.25);
    k * t * t
}

/// Grows a universe. `grid` is the FFT size (32 or 64); `count` the number of parcels aimed for.
pub fn grow(seed: u64, grid: usize, count: usize) -> Web {
    let n = grid;
    let fft = Fft::new(n);
    let mut rng = Rng::new(seed ^ 0xc051c);
    let mut white: Vec<C> = (0..n * n * n).map(|_| [rng.gauss() as f32, 0.0]).collect();
    fft.cube(&mut white, false);
    // Two real fields per complex transform: ψx + iψy, and ψz + iδ.
    let (mut a, mut b) = (vec![[0.0f32; 2]; n * n * n], vec![[0.0f32; 2]; n * n * n]);
    let wave = |i: usize| if i <= n / 2 { i as f64 } else { i as f64 - n as f64 };
    let soft = 1.5 * SIDE / n as f64;
    for z in 0..n { for y in 0..n { for x in 0..n {
        let i = x + n * (y + n * z);
        if i == 0 || x == n / 2 || y == n / 2 || z == n / 2 { continue }
        let k = v3(wave(x), wave(y), wave(z)) * (m::TAU / SIDE);
        let k2 = k.len2();
        let f = (spectrum(k2.sqrt()).sqrt() * m::exp(-0.5 * k2 * soft * soft)) as f32;
        let d = [white[i][0] * f, white[i][1] * f];
        let (kx, ky, kz) = ((k.x / k2) as f32, (k.y / k2) as f32, (k.z / k2) as f32);
        // ψ = i k δ / k²
        a[i] = [-kx * d[1] - ky * d[0], kx * d[0] - ky * d[1]];
        b[i] = [-kz * d[1] - d[1], kz * d[0] + d[0]];
    } } }
    drop(white);
    fft.cube(&mut a, true);
    fft.cube(&mut b, true);
    // Scale so that today the typical ripple would have collapsed.
    let var: f64 = b.iter().map(|v| (v[1] as f64).powi(2)).sum::<f64>() / b.len() as f64;
    let amp = (1.75 / var.sqrt()) as f32;
    for v in a.iter_mut().chain(b.iter_mut()) { v[0] *= amp; v[1] *= amp }

    let cell = SIDE / n as f64;
    let wrap = |v: f64| v.rem_euclid(n as f64);
    let sample = |p: V3| -> [f32; 3] {
        let g = [wrap(p.x / cell + 0.5 * n as f64), wrap(p.y / cell + 0.5 * n as f64), wrap(p.z / cell + 0.5 * n as f64)];
        let i0 = g.map(|v| v as usize % n);
        let f: [f32; 3] = core::array::from_fn(|k| (g[k] - i0[k] as f64) as f32);
        let mut o = [0.0f32; 3];
        for c in 0..8 {
            let d = [c & 1, c >> 1 & 1, c >> 2 & 1];
            let w = (0..3).map(|k| if d[k] == 1 { f[k] } else { 1.0 - f[k] }).product::<f32>();
            let j = (i0[0] + d[0]) % n + n * ((i0[1] + d[1]) % n + n * ((i0[2] + d[2]) % n));
            o[0] += w * a[j][0]; o[1] += w * a[j][1]; o[2] += w * b[j][0];
        }
        o
    };
    // Parcels start on a jittered lattice that fills the ball.
    let per = m::cbrt(count as f64 / (4.0 / 3.0 * m::PI));
    let step = 1.0 / per;
    let r = per.ceil() as i32;
    let mut parcels = Vec::with_capacity(count + count / 8);
    for z in -r..=r { for y in -r..=r { for x in -r..=r {
        let q = v3(x as f64 + rng.f64() - 0.5, y as f64 + rng.f64() - 0.5, z as f64 + rng.f64() - 0.5) * step;
        if q.len2() > 1.0 { continue }
        parcels.push(Parcel { q: q.f32(), rho: 0.0, psi: sample(q), tint: rng.f64() as f32 });
    } } }
    // Density today: spread every parcel over its eight nearest cells, then read it back.
    let mut rho = vec![0.0f32; n * n * n];
    let here = |p: &Parcel| v3((p.q[0] + NOW * p.psi[0]) as f64, (p.q[1] + NOW * p.psi[1]) as f64, (p.q[2] + NOW * p.psi[2]) as f64);
    let cells = |p: V3| {
        let g = [wrap(p.x / cell + 0.5 * n as f64), wrap(p.y / cell + 0.5 * n as f64), wrap(p.z / cell + 0.5 * n as f64)];
        let i0 = g.map(|v| v as usize % n);
        core::array::from_fn::<(usize, f32), 8, _>(|c| {
            let d = [c & 1, c >> 1 & 1, c >> 2 & 1];
            let w = (0..3).map(|k| { let f = (g[k] - i0[k] as f64) as f32; if d[k] == 1 { f } else { 1.0 - f } }).product::<f32>();
            ((i0[0] + d[0]) % n + n * ((i0[1] + d[1]) % n + n * ((i0[2] + d[2]) % n)), w)
        })
    };
    let mean = (cell / step).powi(3) as f32;
    for p in &parcels { for (i, w) in cells(here(p)) { rho[i] += w / mean } }
    for p in &mut parcels { let v: f32 = cells(here(p)).iter().map(|(i, w)| rho[*i] * w).sum(); p.rho = m::ln(1.0 + v as f64) as f32 }
    // Knots: cells denser than all 26 neighbours.
    let mut found: Vec<(f32, V3)> = Vec::new();
    let at = |x: usize, y: usize, z: usize| rho[x % n + n * (y % n + n * (z % n))];
    for z in 0..n { for y in 0..n { for x in 0..n {
        let c = at(x, y, z);
        if c < 6.0 { continue }
        let p = v3(x as f64, y as f64, z as f64) * cell - V3::splat(0.5 * SIDE);
        if p.len2() > 0.9 { continue }
        if (0..27).all(|k| k == 13 || at(x + n + k % 3 - 1, y + n + k / 3 % 3 - 1, z + n + k / 9 - 1) <= c) { found.push((c, p)) }
    } } }
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.x.total_cmp(&b.1.x)));
    let mut knots: Vec<V3> = Vec::new();
    for (_, p) in found { if knots.iter().all(|k| (*k - p).len2() > 0.012) { knots.push(p) } }
    Web { parcels, knots, now: NOW }
}
impl Web {
    pub fn seed_of(seed: u64, knot: usize) -> u64 { inf_core::hash::seed(seed ^ 0x6a1a7, knot as u64) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn contrast(w: &Web, d: f32) -> f64 {
        // Variance of counts in cells.
        let mut c = vec![0.0f64; 12 * 12 * 12];
        for p in &w.parcels { let i: [usize; 3] = core::array::from_fn(|k| (((p.q[k] + d * p.psi[k]) * 0.5 + 0.5) * 12.0).clamp(0.0, 11.0) as usize); c[i[0] + 12 * (i[1] + 12 * i[2])] += 1.0 }
        let inner: Vec<f64> = (0..c.len()).filter(|i| { let p = [i % 12, i / 12 % 12, i / 144].map(|v| v as f64 - 5.5); p.iter().map(|x| x * x).sum::<f64>() < 20.0 }).map(|i| c[i]).collect();
        let m = inner.iter().sum::<f64>() / inner.len() as f64;
        inner.iter().map(|v| (v / m - 1.0).powi(2)).sum::<f64>() / inner.len() as f64
    }
    #[test] fn structure_grows_from_almost_nothing() {
        let w = grow(7, 32, 20_000);
        assert!((18_000..22_500).contains(&w.parcels.len()), "{}", w.parcels.len());
        let (early, late) = (contrast(&w, 0.05), contrast(&w, w.now));
        assert!(late > 8.0 * early, "{early} → {late}");
        assert!(w.knots.len() >= 8, "{} knots", w.knots.len());
        assert!(w.knots.iter().all(|k| k.len() < 1.0));
    }
    #[test] fn displacements_stay_modest_and_repeat() {
        let (a, b) = (grow(3, 32, 4000), grow(3, 32, 4000));
        assert_eq!(bytemuck::cast_slice::<_, u8>(&a.parcels), bytemuck::cast_slice::<_, u8>(&b.parcels));
        let rms = (a.parcels.iter().map(|p| p.psi.iter().map(|v| (*v as f64).powi(2)).sum::<f64>()).sum::<f64>() / a.parcels.len() as f64).sqrt();
        assert!((0.03..0.35).contains(&rms), "{rms}");
    }
}
