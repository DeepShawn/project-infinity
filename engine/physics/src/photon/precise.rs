//! Compensated evaluation of the launch direction near the critical cone.
//! Only this difference needs more precision than the orbit integration.
use inf_core::m;

#[derive(Clone, Copy)]
struct Pair(f64, f64);
impl Pair {
    fn of(x: f64) -> Self {
        Self(x, 0.)
    }
    fn add(self, y: Self) -> Self {
        let x = self.0 + y.0;
        let t = x - self.0;
        let e = ((self.0 - (x - t)) + (y.0 - t)) + (self.1 + y.1);
        let a = x + e;
        Self(a, (x - a) + e)
    }
    fn neg(self) -> Self {
        Self(-self.0, -self.1)
    }
    fn mul(self, y: Self) -> Self {
        let high = self.0 * y.0;
        let low = self.0.mul_add(y.0, -high) + (self.0 * y.1 + self.1 * y.0);
        let a = high + low;
        Self(a, (high - a) + low)
    }
    fn divided(self, d: f64) -> Self {
        let q = self.0 / d;
        Self(q, ((-q).mul_add(d, self.0) + self.1) / d)
    }
    fn sqrt(self) -> Self {
        let hi = m::sqrt(self.0);
        Self(hi, ((-hi).mul_add(hi, self.0) + self.1) / (2. * hi))
    }
}

/// Return sin(rim-angle). Evaluate the determinant directly. The two
/// unnormalised cone components are 3/2 sqrt(3 (r-1)) and
/// (r-3/2) sqrt(r+3), sharing the same r^(3/2) divisor.
pub(super) fn difference(r: f64, a: f64) -> f64 {
    let x = Pair::of(a / 1024.);
    let xx = x.mul(x).neg();
    let (mut s, mut c) = (x, Pair::of(1.));
    let (mut u, mut v) = (s, c);
    for i in 1..=5 {
        let n = (2 * i) as f64;
        u = u.mul(xx).divided(n * (n + 1.));
        v = v.mul(xx).divided(n * (n - 1.));
        s = s.add(u);
        c = c.add(v);
    }
    for _ in 0..10 {
        (s, c) = (s.mul(c).mul(Pair::of(2.)), c.mul(c).add(s.mul(s).neg()));
    }
    let radius = Pair::of(r);
    let sn = radius
        .add(Pair::of(-1.))
        .mul(Pair::of(3.))
        .sqrt()
        .mul(Pair::of(1.5));
    let cs = radius
        .add(Pair::of(-1.5))
        .mul(radius.add(Pair::of(3.)).sqrt());
    sn.mul(c).add(cs.mul(s).neg()).0 / (r * m::sqrt(r))
}
