//! A small radix-2 FFT, enough for the 64³ boxes that become cosmic webs.

use inf_core::m;

pub type C = [f32; 2];
#[inline] fn mul(a: C, b: C) -> C { [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]] }

pub struct Fft { n: usize, tw: Vec<C>, rev: Vec<u32> }
impl Fft {
    pub fn new(n: usize) -> Fft {
        assert!(n.is_power_of_two() && n > 1);
        let bits = n.trailing_zeros();
        Fft {
            n,
            tw: (0..n / 2).map(|i| { let (s, c) = m::sincos(-m::TAU * i as f64 / n as f64); [c as f32, s as f32] }).collect(),
            rev: (0..n as u32).map(|i| i.reverse_bits() >> (32 - bits)).collect(),
        }
    }
    /// Unnormalised transform, in place. The inverse is the forward transform of the conjugate.
    pub fn run(&self, a: &mut [C], inverse: bool) {
        for i in 0..self.n { let j = self.rev[i] as usize; if i < j { a.swap(i, j) } }
        let mut half = 1;
        while half < self.n {
            let stride = self.n / (2 * half);
            for block in a.chunks_exact_mut(2 * half) {
                let (lo, hi) = block.split_at_mut(half);
                for k in 0..half {
                    let mut w = self.tw[k * stride];
                    if inverse { w[1] = -w[1] }
                    let t = mul(hi[k], w);
                    let u = lo[k];
                    lo[k] = [u[0] + t[0], u[1] + t[1]];
                    hi[k] = [u[0] - t[0], u[1] - t[1]];
                }
            }
            half *= 2;
        }
    }
    /// Transforms an n³ box stored x-fastest.
    pub fn cube(&self, a: &mut [C], inverse: bool) {
        let n = self.n;
        for line in a.chunks_exact_mut(n) { self.run(line, inverse) }
        let mut buf = vec![[0.0; 2]; n * 8];
        for (step, count) in [(n, 1), (n * n, 0)] {
            // Lines along y start at every x of every z; lines along z at every (x, y).
            for block in 0..if count == 1 { n } else { 1 } {
                let base = block * n * n;
                let starts = if count == 1 { n } else { n * n };
                for s in (0..starts).step_by(8) {
                    for i in 0..n { for k in 0..8 { buf[k * n + i] = a[base + s + k + i * step] } }
                    for k in 0..8 { self.run(&mut buf[k * n..(k + 1) * n], inverse) }
                    for i in 0..n { for k in 0..8 { a[base + s + k + i * step] = buf[k * n + i] } }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::Rng;
    #[test] fn matches_the_definition() {
        let mut r = Rng::new(1);
        let x: Vec<C> = (0..16).map(|_| [r.f64() as f32, r.f64() as f32]).collect();
        let mut y = x.clone();
        Fft::new(16).run(&mut y, false);
        for (k, y) in y.iter().enumerate() {
            let mut s = [0.0f64; 2];
            for (i, v) in x.iter().enumerate() { let (sn, c) = m::sincos(-m::TAU * (k * i) as f64 / 16.0); s[0] += v[0] as f64 * c - v[1] as f64 * sn; s[1] += v[0] as f64 * sn + v[1] as f64 * c }
            assert!((s[0] - y[0] as f64).abs() < 1e-5 && (s[1] - y[1] as f64).abs() < 1e-5);
        }
    }
    #[test] fn a_plane_wave_in_a_box_is_one_spike() {
        let n = 16;
        let f = Fft::new(n);
        let mut a: Vec<C> = (0..n * n * n).map(|i| { let (x, y, z) = (i % n, i / n % n, i / (n * n)); let (s, c) = m::sincos(m::TAU * (3 * x + 5 * y + 2 * z) as f64 / n as f64); [c as f32, s as f32] }).collect();
        let orig = a.clone();
        f.cube(&mut a, false);
        for (i, v) in a.iter().enumerate() { let want = if i == 3 + 5 * n + 2 * n * n { (n * n * n) as f32 } else { 0.0 }; assert!((v[0] - want).abs() < 0.01 && v[1].abs() < 0.01, "{i}") }
        f.cube(&mut a, true);
        for (a, o) in a.iter().zip(&orig) { assert!((a[0] / (n * n * n) as f32 - o[0]).abs() < 1e-5) }
    }
}
