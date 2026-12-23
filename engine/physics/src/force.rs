//! The law of force as data.
//!
//! A radial law gives the pull `f(r)` of a unit mass at distance `r`. Nature's choice in D
//! dimensions follows from Gauss's theorem, `f = 1/r^(D−1)`; players may write any other
//! formula. Arbitrary laws are tabulated once in `k(r²) = f(r)/r` over log-spaced nodes, so the
//! inner loop costs the same whatever was written.

use inf_core::{Codec, DecodeError, Reader, Writer, m};
use std::sync::Arc;

const SUB: u32 = 6; // 2^6 nodes per octave of r²
const LO: i32 = -64;
const HI: i32 = 70;
const N: usize = ((HI - LO) as usize) << SUB;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForceTable { k: Vec<f64> }
impl ForceTable {
    /// Not worked out yet: nothing pulls.
    pub fn is_empty(&self) -> bool { self.k.is_empty() }
    pub fn from_fn(f: impl Fn(f64) -> f64) -> ForceTable {
        let k = (0..=N).map(|i| {
            // Exact node positions: a power of two times 1 + j/64.
            let r2 = f64::from_bits(((1023 + LO + (i >> SUB) as i32) as u64) << 52) * (1.0 + (i & ((1 << SUB) - 1)) as f64 / (1u64 << SUB) as f64);
            let r = r2.sqrt();
            let v = f(r) / r;
            if v.is_finite() { v.clamp(-1e30, 1e30) } else { 0.0 }
        }).collect();
        ForceTable { k }
    }
    /// `f(r)/r` at squared distance `r2`, by linear interpolation between nodes.
    #[inline] pub fn eval(&self, r2: f64) -> f64 {
        if self.k.is_empty() { return 0.0 }
        let b = r2.to_bits();
        let e = (b >> 52) as i32 - 1023 - LO;
        if e < 0 { return self.k[0] }
        if e >= HI - LO { return self.k[N] }
        let m = b & ((1 << 52) - 1);
        let i = ((e as usize) << SUB) | (m >> (52 - SUB)) as usize;
        let t = (m & ((1 << (52 - SUB)) - 1)) as f64 * (1.0 / (1u64 << (52 - SUB)) as f64);
        self.k[i] + (self.k[i + 1] - self.k[i]) * t
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Force {
    /// `1/r^p`. Gravity in D dimensions has p = D − 1.
    Power(f64),
    /// A formula written by the player, with its source text so that it can be shown and saved.
    /// `made` says that a program brought it: then only the text is kept, and whoever runs the
    /// program works the table out again.
    Custom { text: String, table: Arc<ForceTable>, made: bool },
}
impl Default for Force { fn default() -> Self { Force::Power(2.0) } }
impl Force {
    /// The law `f(r)`, for plotting.
    pub fn at(&self, r: f64) -> f64 { self.k(r * r) * r }
    #[inline] pub fn k(&self, r2: f64) -> f64 {
        match self {
            Force::Power(p) if *p == 2.0 => 1.0 / (r2 * r2.sqrt()),
            Force::Power(p) if *p == 3.0 => 1.0 / (r2 * r2),
            Force::Power(p) if *p == 1.0 => 1.0 / r2,
            Force::Power(p) => m::pow(r2, -0.5 * (p + 1.0)),
            Force::Custom { table, .. } => table.eval(r2),
        }
    }
}
impl Codec for Force {
    fn enc(&self, w: &mut Writer) {
        match self {
            Force::Power(p) => { w.u8(0); w.f64(*p) }
            Force::Custom { text, table, made: false } => { w.u8(1); w.str(text); table.k.enc(w) }
            Force::Custom { text, .. } => { w.u8(2); w.str(text) }
        }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        match r.u8()? {
            0 => Ok(Force::Power(r.finite()?)),
            1 => {
                let text = r.str()?;
                let k: Vec<f64> = Codec::dec(r)?;
                if k.len() != N + 1 || k.iter().any(|v| !v.is_finite()) { return Err(DecodeError::BadValue("力律表")) }
                Ok(Force::Custom { text, table: Arc::new(ForceTable { k }), made: false })
            }
            2 => Ok(Force::Custom { text: r.str()?, table: Arc::default(), made: true }),
            _ => Err(DecodeError::BadValue("力律")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_tabulated_inverse_square_is_an_inverse_square() {
        let t = ForceTable::from_fn(|r| 1.0 / (r * r));
        for i in 0..2000 {
            let r2 = m::exp((i as f64 / 2000.0 - 0.4) * 40.0);
            let want = 1.0 / (r2 * r2.sqrt());
            assert!((t.eval(r2) / want - 1.0).abs() < 1.5e-4, "r2={r2}");
        }
    }
    #[test] fn odd_formulas_and_extreme_distances_are_safe() {
        let t = ForceTable::from_fn(|r| (1.0 / r - 2.0) / (r - 1.0));
        for r2 in [0.0, 1e-300, 1e-20, 1.0, 1e20, 1e300, f64::INFINITY] { assert!(t.eval(r2).is_finite()) }
        let f = Force::Custom { text: "x".into(), table: Arc::new(t), made: false };
        assert_eq!(Force::from_bytes(&f.to_bytes()).unwrap(), f);
    }
}
