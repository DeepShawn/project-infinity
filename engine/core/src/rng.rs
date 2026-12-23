//! PCG-XSH-RR 64/32: small, fast, reproducible; its whole state fits in a snapshot.

use crate::{math::{V3, V4, m, v3, v4}, mix64};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng { pub state: u64, pub inc: u64 }
impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut r = Rng { state: 0, inc: (mix64(seed ^ 0xDA3E_39CB_94B9_5BDB) << 1) | 1 };
        r.next_u32();
        r.state = r.state.wrapping_add(mix64(seed));
        r.next_u32();
        r
    }
    #[inline] pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(self.inc);
        let x = (((old >> 18) ^ old) >> 27) as u32;
        x.rotate_right((old >> 59) as u32)
    }
    #[inline] pub fn next_u64(&mut self) -> u64 { ((self.next_u32() as u64) << 32) | self.next_u32() as u64 }
    /// Uniform in [0, 1) with 53 random bits.
    #[inline] pub fn f64(&mut self) -> f64 { (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64) }
    #[inline] pub fn range(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.f64() }
    /// Uniform integer in [0, n), without modulo bias.
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 { return 0 }
        let t = n.wrapping_neg() % n;
        loop {
            let m = self.next_u32() as u64 * n as u64;
            if (m as u32) >= t { return (m >> 32) as u32 }
        }
    }
    pub fn chance(&mut self, p: f64) -> bool { self.f64() < p }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T { &v[self.below(v.len() as u32) as usize] }
    pub fn shuffle<T>(&mut self, v: &mut [T]) { for i in (1..v.len()).rev() { v.swap(i, self.below(i as u32 + 1) as usize) } }
    pub fn gauss(&mut self) -> f64 {
        let u = 1.0 - self.f64();
        m::sqrt(-2.0 * m::ln(u)) * m::cos(m::TAU * self.f64())
    }
    pub fn unit3(&mut self) -> V3 {
        let z = self.range(-1.0, 1.0);
        let (s, c) = m::sincos(m::TAU * self.f64());
        let r = (1.0 - z * z).max(0.0).sqrt();
        v3(r * c, z, r * s)
    }
    pub fn unit4(&mut self) -> V4 {
        loop {
            let v = v4(self.gauss(), self.gauss(), self.gauss(), self.gauss());
            if v.len2() > 1e-12 { return v.norm() }
        }
    }
    pub fn poisson(&mut self, mean: f64) -> u32 {
        if mean > 30.0 { return (mean + self.gauss() * mean.sqrt()).round().max(0.0) as u32 }
        let l = m::exp(-mean);
        let (mut k, mut p) = (0, self.f64());
        while p > l { k += 1; p *= self.f64() }
        k
    }
    /// Index drawn in proportion to `w`.
    pub fn weighted(&mut self, w: &[f64]) -> usize {
        let t: f64 = w.iter().sum();
        let mut x = self.f64() * t;
        for (i, v) in w.iter().enumerate() { x -= v; if x < 0.0 { return i } }
        w.len().saturating_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn same_seed_same_stream() {
        let (mut a, mut b) = (Rng::new(42), Rng::new(42));
        for _ in 0..1000 { assert_eq!(a.next_u32(), b.next_u32()) }
        assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
    }
    #[test] fn moments_are_right() {
        let mut r = Rng::new(9);
        let n = 100_000;
        let (mut s, mut g, mut g2) = (0.0, 0.0, 0.0);
        for _ in 0..n { s += r.f64(); let x = r.gauss(); g += x; g2 += x * x }
        let n = n as f64;
        assert!((s / n - 0.5).abs() < 0.005);
        assert!((g / n).abs() < 0.015);
        assert!((g2 / n - 1.0).abs() < 0.02);
    }
    #[test] fn below_is_unbiased() {
        let mut r = Rng::new(5);
        let mut c = [0u32; 6];
        for _ in 0..60_000 { c[r.below(6) as usize] += 1 }
        for v in c { assert!((v as f64 - 10_000.0).abs() < 400.0, "{c:?}") }
    }
    #[test] fn poisson_mean() {
        let mut r = Rng::new(6);
        for mean in [0.5, 4.0, 60.0] {
            let s: u32 = (0..20_000).map(|_| r.poisson(mean)).sum();
            assert!((s as f64 / 20_000.0 - mean).abs() < 0.03 * mean + 0.02);
        }
    }
}
