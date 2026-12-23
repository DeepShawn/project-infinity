//! Atoms: exact solutions of the Schrödinger equation for one electron.

use inf_core::{V3, m};

/// Quantum numbers of a stationary state, with real angular functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Orbital { pub n: u8, pub l: u8, pub m: i8 }

fn fact(n: u32) -> f64 { (1..=n).map(|v| v as f64).product() }
/// Associated Laguerre polynomial.
fn laguerre(k: u32, a: f64, x: f64) -> f64 {
    let (mut p, mut q) = (1.0, 1.0 + a - x);
    if k == 0 { return p }
    for i in 1..k { let i = i as f64; let r = ((2.0 * i + 1.0 + a - x) * q - (i + a) * p) / (i + 1.0); p = q; q = r }
    q
}
/// Associated Legendre function without the alternating sign.
fn legendre(l: u32, m: u32, x: f64) -> f64 {
    let s = (1.0 - x * x).max(0.0).sqrt();
    let mut pmm = (0..m).map(|i| (2 * i + 1) as f64 * s).product::<f64>();
    if l == m { return pmm }
    let mut p1 = x * (2 * m + 1) as f64 * pmm;
    for k in m + 2..=l { let k = k as f64; let p2 = ((2.0 * k - 1.0) * x * p1 - (k + m as f64 - 1.0) * pmm) / (k - m as f64); pmm = p1; p1 = p2 }
    p1
}
impl Orbital {
    pub const fn new(n: u8, l: u8, m: i8) -> Orbital { Orbital { n, l, m } }
    pub fn valid(&self) -> bool { self.n >= 1 && self.l < self.n && self.m.unsigned_abs() <= self.l }
    /// Factors in front of the radial and angular parts for nuclear charge `z`.
    pub fn norms(&self, z: f64) -> (f64, f64) {
        let (n, l, k) = (self.n as u32, self.l as u32, self.m.unsigned_abs() as u32);
        let a = 2.0 * z / n as f64;
        ((a.powi(3) * fact(n - l - 1) / (2.0 * n as f64 * fact(n + l))).sqrt(), ((2 * l + 1) as f64 / (4.0 * m::PI) * fact(l - k) / fact(l + k)).sqrt() * if k > 0 { m::sqrt(2.0) } else { 1.0 })
    }
    /// Wave function at `p`, in Bohr radii; the axis of the atom is y.
    pub fn psi(&self, z: f64, p: V3) -> f64 {
        let r = p.len().max(1e-12);
        let (nr, na) = self.norms(z);
        let q = 2.0 * z * r / self.n as f64;
        let radial = nr * m::exp(-0.5 * q) * q.powi(self.l as i32) * laguerre((self.n - self.l - 1) as u32, (2 * self.l + 1) as f64, q);
        let k = self.m.unsigned_abs() as u32;
        let ph = m::atan2(p.z, p.x) * k as f64;
        radial * na * legendre(self.l as u32, k, p.y / r) * if self.m >= 0 { m::cos(ph) } else { m::sin(ph) }
    }
    /// Energy in electronvolts.
    pub fn energy(&self, z: f64) -> f64 { -13.605_693 * z * z / (self.n as f64 * self.n as f64) }
    /// Radius that contains nearly everything, in Bohr radii.
    pub fn extent(&self, z: f64) -> f64 { let n = self.n as f64; (1.6 * n * n + 5.0 * n) / z }
}
/// Wavelength in nanometres of the light given off between two levels.
pub fn line(z: f64, from: u8, to: u8) -> f64 { 1_239.841_98 / (13.605_693 * z * z * (1.0 / (to as f64 * to as f64) - 1.0 / (from as f64 * from as f64)).abs()) }
/// Approximate linear RGB of a spectral colour; ultraviolet and infrared become faint violet and red.
pub fn wavelength(nm: f64) -> [f32; 3] {
    let g = |c: f64, w: f64| m::exp(-((nm - c) / w).powi(2));
    let v = [g(610.0, 45.0) + 0.35 * g(430.0, 22.0) + if nm > 660.0 { 0.35 } else { 0.0 }, g(540.0, 42.0), g(452.0, 30.0) + if nm < 420.0 { 0.45 } else { 0.0 }];
    v.map(|c| c as f32)
}
/// Chemical elements by atomic number, 1 to 36.
pub const ELEMENTS: [&str; 36] = ["氢", "氦", "锂", "铍", "硼", "碳", "氮", "氧", "氟", "氖", "钠", "镁", "铝", "硅", "磷", "硫", "氯", "氩", "钾", "钙", "钪", "钛", "钒", "铬", "锰", "铁", "钴", "镍", "铜", "锌", "镓", "锗", "砷", "硒", "溴", "氪"];
/// Atoms per element in different kinds of ground, by number of protons.
pub fn common(climate: crate::planet::Climate) -> &'static [u8] {
    use crate::planet::Climate::*;
    match climate { Garden => &[6, 8, 7, 1, 15], Desert => &[14, 8, 26, 13], Rock => &[14, 12, 26, 8], Ice => &[1, 8, 6, 7], Lava => &[26, 14, 16, 12], Steam => &[6, 8, 16], Gas => &[1, 2] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::v3;
    fn integral(f: impl Fn(V3) -> f64, size: f64, n: i32) -> f64 { let h = 2.0 * size / n as f64; let mut s = 0.0; for x in 0..n { for y in 0..n { for z in 0..n { s += f(v3(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5) * h - V3::splat(size)) } } } s * h * h * h }
    #[test] fn states_are_normalised_and_orthogonal() {
        let all = [Orbital::new(1, 0, 0), Orbital::new(2, 0, 0), Orbital::new(2, 1, 0), Orbital::new(3, 2, 1), Orbital::new(3, 1, -1), Orbital::new(4, 3, -2)];
        for a in all { let e = a.extent(1.0); let v = integral(|p| a.psi(1.0, p).powi(2), e, 72); assert!((v - 1.0).abs() < 0.03, "{a:?}: {v}") }
        for (a, b) in [(0, 1), (2, 1), (3, 4), (4, 2)] { let v = integral(|p| all[a].psi(1.0, p) * all[b].psi(1.0, p), 26.0, 64); assert!(v.abs() < 0.03, "{a}{b}: {v}") }
    }
    #[test] fn psi_solves_the_wave_equation() {
        // −½∇²ψ − ψ/r = Eψ in atomic units.
        for a in [Orbital::new(2, 1, 1), Orbital::new(3, 0, 0), Orbital::new(4, 2, -2)] {
            let p = v3(1.7, 2.1, -1.2);
            let h = 1e-3;
            let f = |q: V3| a.psi(1.0, q);
            let lap = (f(p + V3::X * h) + f(p - V3::X * h) + f(p + V3::Y * h) + f(p - V3::Y * h) + f(p + V3::Z * h) + f(p - V3::Z * h) - 6.0 * f(p)) / (h * h);
            let e = (-0.5 * lap - f(p) / p.len()) / f(p);
            assert!((e * 27.211_386 - a.energy(1.0)).abs() < 1e-2, "{a:?} {e}");
        }
    }
    #[test] fn hydrogen_glows_in_the_right_colours() {
        assert!((line(1.0, 3, 2) - 656.1).abs() < 0.5, "H-alpha: {}", line(1.0, 3, 2));
        assert!((line(1.0, 2, 1) - 121.5).abs() < 0.2);
        let c = wavelength(656.0);
        assert!(c[0] > c[1] && c[0] > c[2]);
    }
}
