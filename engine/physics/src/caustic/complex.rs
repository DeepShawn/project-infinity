//! Complex arithmetic confined to the thin lens. No machine-specific
//! transcendental operations or polynomial libraries enter the save path.
use core::ops::{Add, Div, Mul, Neg, Sub};
use inf_core::m;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(super) struct C(pub f64, pub f64);
impl C {
    pub const ONE: C = C(1., 0.);
    pub const ZERO: C = C(0., 0.);
    pub fn conj(self) -> Self {
        Self(self.0, -self.1)
    }
    pub fn norm2(self) -> f64 {
        self.0 * self.0 + self.1 * self.1
    }
    pub fn polar(angle: f64) -> Self {
        let (s, c) = m::sincos(angle);
        C(c, s)
    }
}
impl Add for C {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        C(self.0 + b.0, self.1 + b.1)
    }
}
impl Sub for C {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        C(self.0 - b.0, self.1 - b.1)
    }
}
impl Neg for C {
    type Output = Self;
    fn neg(self) -> Self {
        C(-self.0, -self.1)
    }
}
impl Mul<f64> for C {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        C(self.0 * k, self.1 * k)
    }
}
impl Mul for C {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        C(self.0 * b.0 - self.1 * b.1, self.0 * b.1 + self.1 * b.0)
    }
}
impl Div for C {
    type Output = Self;
    fn div(self, b: Self) -> Self {
        let d = b.norm2();
        C(
            (self.0 * b.0 + self.1 * b.1) / d,
            (self.1 * b.0 - self.0 * b.1) / d,
        )
    }
}

/// Add scale * p(z) * q(z) to coefficients in ascending order.
pub(super) fn product(out: &mut [C], p: &[C], q: &[C], scale: C) {
    for (i, &x) in p.iter().enumerate() {
        for (j, &y) in q.iter().enumerate() {
            out[i + j] = out[i + j] + (x * y) * scale;
        }
    }
}

/// Aberth–Ehrlich, updating the roots simultaneously, without deflation.
/// Accept a set only after reconstructing every coefficient. Returning
/// fewer candidates on a convergence failure could turn five images into
/// a convincing but incorrect three-image result.
pub(super) fn roots<const N: usize>(poly: &[C]) -> Option<[C; N]> {
    debug_assert_eq!(poly.len(), N + 1);
    for phase in [0.303, 0.677, 0.127] {
        let mut z: [C; N] = std::array::from_fn(|i| {
            C::polar((i as f64 + phase) * m::TAU / N as f64) * (1.11 + i as f64 * 0.149)
        });
        for _ in 0..55 {
            let prev = z;
            let mut ready = true;
            for (i, next) in z.iter_mut().enumerate() {
                let x = prev[i];
                let mut p = poly[N];
                let mut dp = C::ZERO;
                for &v in poly[..N].iter().rev() {
                    dp = dp * x + p;
                    p = p * x + v;
                }
                let mut repel = C::ZERO;
                for (j, &r) in prev.iter().enumerate() {
                    if i != j {
                        repel = repel + C::ONE / (x - r);
                    }
                }
                let step = p / (dp - p * repel);
                *next = x - step;
                if step.norm2() > 2e-28 * (1. + x.norm2()) {
                    ready = false
                }
            }
            if ready || z.iter().any(|x| !x.norm2().is_finite()) {
                break;
            }
        }
        let mut back = [C::ZERO; 6];
        back[0] = poly[N];
        for (i, &r) in z.iter().enumerate() {
            for j in (1..=i + 1).rev() {
                back[j] = back[j - 1] - r * back[j];
            }
            back[0] = -r * back[0];
        }
        if back
            .iter()
            .zip(poly)
            .all(|(&q, &p)| (q - p).norm2() < 1e-20 * (1. + p.norm2()))
        {
            return Some(z);
        }
    }
    None
}
