//! Deterministic f64 mathematics for three and four dimensions.
//!
//! Four-dimensional rotations are stored as a pair of unit quaternions ([`Rot4`]): with a vector
//! written as the quaternion `w + xi + yj + zk`, the rotation is `v' = l · v · r*`. A rotation of
//! ordinary space is the special case `l == r`, which is why the engine can treat a 3D world as a
//! slice of a 4D one without a second code path.

use core::ops::{Add, AddAssign, Div, Index, IndexMut, Mul, Neg, Sub, SubAssign};

/// Transcendental functions, identical on every target.
pub mod m {
    pub const PI: f64 = core::f64::consts::PI;
    pub const TAU: f64 = core::f64::consts::TAU;
    #[inline] pub fn sin(x: f64) -> f64 { libm::sin(x) }
    #[inline] pub fn cos(x: f64) -> f64 { libm::cos(x) }
    #[inline] pub fn sincos(x: f64) -> (f64, f64) { libm::sincos(x) }
    #[inline] pub fn tan(x: f64) -> f64 { libm::tan(x) }
    #[inline] pub fn asin(x: f64) -> f64 { libm::asin(x.clamp(-1.0, 1.0)) }
    #[inline] pub fn acos(x: f64) -> f64 { libm::acos(x.clamp(-1.0, 1.0)) }
    #[inline] pub fn atan2(y: f64, x: f64) -> f64 { libm::atan2(y, x) }
    #[inline] pub fn exp(x: f64) -> f64 { libm::exp(x) }
    #[inline] pub fn ln(x: f64) -> f64 { libm::log(x) }
    #[inline] pub fn log10(x: f64) -> f64 { libm::log10(x) }
    #[inline] pub fn log2(x: f64) -> f64 { libm::log2(x) }
    #[inline] pub fn pow(x: f64, y: f64) -> f64 { libm::pow(x, y) }
    #[inline] pub fn cbrt(x: f64) -> f64 { libm::cbrt(x) }
    #[inline] pub fn tanh(x: f64) -> f64 { libm::tanh(x) }
    // IEEE-754 requires correctly rounded results for these, so the hardware versions are safe.
    #[inline] pub fn sqrt(x: f64) -> f64 { x.sqrt() }
    #[inline] pub fn floor(x: f64) -> f64 { x.floor() }
}

#[inline] pub fn lerp(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }
#[inline] pub fn clamp01(x: f64) -> f64 { x.clamp(0.0, 1.0) }
#[inline] pub fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}
/// Frame-rate independent approach: the fraction of the gap closed after `dt` at `rate` per second.
#[inline] pub fn damp(rate: f64, dt: f64) -> f64 { 1.0 - m::exp(-rate * dt) }
/// Wraps an angle to (-π, π].
#[inline] pub fn wrap_angle(a: f64) -> f64 {
    let mut a = a - m::TAU * m::floor(a / m::TAU);
    if a > m::PI { a -= m::TAU }
    a
}

macro_rules! vec_ops {
    ($t:ident, $($f:ident),+) => {
        impl Add for $t { type Output = $t; #[inline] fn add(self, o: $t) -> $t { $t { $($f: self.$f + o.$f),+ } } }
        impl Sub for $t { type Output = $t; #[inline] fn sub(self, o: $t) -> $t { $t { $($f: self.$f - o.$f),+ } } }
        impl Neg for $t { type Output = $t; #[inline] fn neg(self) -> $t { $t { $($f: -self.$f),+ } } }
        impl Mul<f64> for $t { type Output = $t; #[inline] fn mul(self, s: f64) -> $t { $t { $($f: self.$f * s),+ } } }
        impl Div<f64> for $t { type Output = $t; #[inline] fn div(self, s: f64) -> $t { $t { $($f: self.$f / s),+ } } }
        impl AddAssign for $t { #[inline] fn add_assign(&mut self, o: $t) { $(self.$f += o.$f;)+ } }
        impl SubAssign for $t { #[inline] fn sub_assign(&mut self, o: $t) { $(self.$f -= o.$f;)+ } }
        impl $t {
            pub const ZERO: $t = $t { $($f: 0.0),+ };
            #[inline] pub fn dot(self, o: $t) -> f64 { let mut s = 0.0; $(s += self.$f * o.$f;)+ s }
            #[inline] pub fn len2(self) -> f64 { self.dot(self) }
            #[inline] pub fn len(self) -> f64 { self.len2().sqrt() }
            #[inline] pub fn norm(self) -> $t { let l = self.len(); if l > 1e-300 { self / l } else { $t::ZERO } }
            #[inline] pub fn lerp(self, o: $t, t: f64) -> $t { self + (o - self) * t }
            #[inline] pub fn mul_v(self, o: $t) -> $t { $t { $($f: self.$f * o.$f),+ } }
            #[inline] pub fn abs(self) -> $t { $t { $($f: self.$f.abs()),+ } }
            #[inline] pub fn min_v(self, o: $t) -> $t { $t { $($f: self.$f.min(o.$f)),+ } }
            #[inline] pub fn max_v(self, o: $t) -> $t { $t { $($f: self.$f.max(o.$f)),+ } }
            #[inline] pub fn is_finite(self) -> bool { true $(&& self.$f.is_finite())+ }
        }
    };
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct V3 { pub x: f64, pub y: f64, pub z: f64 }
vec_ops!(V3, x, y, z);
#[inline] pub const fn v3(x: f64, y: f64, z: f64) -> V3 { V3 { x, y, z } }
impl V3 {
    pub const X: V3 = v3(1.0, 0.0, 0.0);
    pub const Y: V3 = v3(0.0, 1.0, 0.0);
    pub const Z: V3 = v3(0.0, 0.0, 1.0);
    #[inline] pub const fn splat(v: f64) -> V3 { V3 { x: v, y: v, z: v } }
    #[inline] pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    #[inline] pub fn f32(self) -> [f32; 3] { [self.x as f32, self.y as f32, self.z as f32] }
    #[inline] pub fn arr(self) -> [f64; 3] { [self.x, self.y, self.z] }
    #[inline] pub fn ext(self, w: f64) -> V4 { v4(self.x, self.y, self.z, w) }
    /// Any unit vector perpendicular to `self`.
    pub fn any_perp(self) -> V3 {
        let a = if self.x.abs() < 0.7 * self.len() { V3::X } else { V3::Y };
        self.cross(a).norm()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct V4 { pub x: f64, pub y: f64, pub z: f64, pub w: f64 }
vec_ops!(V4, x, y, z, w);
#[inline] pub const fn v4(x: f64, y: f64, z: f64, w: f64) -> V4 { V4 { x, y, z, w } }
impl V4 {
    pub const X: V4 = v4(1.0, 0.0, 0.0, 0.0);
    pub const Y: V4 = v4(0.0, 1.0, 0.0, 0.0);
    pub const Z: V4 = v4(0.0, 0.0, 1.0, 0.0);
    pub const W: V4 = v4(0.0, 0.0, 0.0, 1.0);
    pub const AXES: [V4; 4] = [V4::X, V4::Y, V4::Z, V4::W];
    #[inline] pub const fn splat(s: f64) -> V4 { v4(s, s, s, s) }
    #[inline] pub fn xyz(self) -> V3 { v3(self.x, self.y, self.z) }
    #[inline] pub fn f32(self) -> [f32; 4] { [self.x as f32, self.y as f32, self.z as f32, self.w as f32] }
    #[inline] pub fn arr(self) -> [f64; 4] { [self.x, self.y, self.z, self.w] }
    #[inline] pub fn from_arr(a: [f64; 4]) -> V4 { v4(a[0], a[1], a[2], a[3]) }
    /// The wedge product `self ∧ o`: the oriented plane spanned by two vectors.
    #[inline] pub fn wedge(self, o: V4) -> Biv4 {
        Biv4 {
            xy: self.x * o.y - self.y * o.x,
            xz: self.x * o.z - self.z * o.x,
            xw: self.x * o.w - self.w * o.x,
            yz: self.y * o.z - self.z * o.y,
            yw: self.y * o.w - self.w * o.y,
            zw: self.z * o.w - self.w * o.z,
        }
    }
    /// The vector perpendicular to three others (the 4D cross product).
    pub fn cross3(a: V4, b: V4, c: V4) -> V4 {
        let p = b.wedge(c);
        v4(
            a.y * p.zw - a.z * p.yw + a.w * p.yz,
            -(a.x * p.zw - a.z * p.xw + a.w * p.xz),
            a.x * p.yw - a.y * p.xw + a.w * p.xy,
            -(a.x * p.yz - a.y * p.xz + a.z * p.xy),
        )
    }
}
impl Index<usize> for V4 {
    type Output = f64;
    #[inline] fn index(&self, i: usize) -> &f64 { match i { 0 => &self.x, 1 => &self.y, 2 => &self.z, 3 => &self.w, _ => panic!("V4 index {i}") } }
}
impl IndexMut<usize> for V4 {
    #[inline] fn index_mut(&mut self, i: usize) -> &mut f64 { match i { 0 => &mut self.x, 1 => &mut self.y, 2 => &mut self.z, 3 => &mut self.w, _ => panic!("V4 index {i}") } }
}

/// A bivector: an oriented plane, or a 4D angular velocity. Component `ij` turns axis i towards j.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Biv4 { pub xy: f64, pub xz: f64, pub xw: f64, pub yz: f64, pub yw: f64, pub zw: f64 }
vec_ops!(Biv4, xy, xz, xw, yz, yw, zw);
impl Biv4 {
    /// The angular velocity of an ordinary 3D rotation about `w`.
    pub fn from_axis3(w: V3) -> Biv4 { Biv4 { xy: w.z, xz: -w.y, yz: w.x, ..Biv4::ZERO } }
    /// The velocity this rotation gives to a point at offset `r`.
    #[inline] pub fn apply(self, r: V4) -> V4 {
        v4(
            -self.xy * r.y - self.xz * r.z - self.xw * r.w,
            self.xy * r.x - self.yz * r.z - self.yw * r.w,
            self.xz * r.x + self.yz * r.y - self.zw * r.w,
            self.xw * r.x + self.yw * r.y + self.zw * r.z,
        )
    }
    /// Expresses the bivector in the frame whose rotation is `r` (`R B Rᵀ`).
    pub fn rotate(self, r: &M4) -> Biv4 {
        // R (Σ B_ij e_i∧e_j) = Σ B_ij (R e_i)∧(R e_j)
        let c = &r.c;
        c[0].wedge(c[1]) * self.xy + c[0].wedge(c[2]) * self.xz + c[0].wedge(c[3]) * self.xw
            + c[1].wedge(c[2]) * self.yz + c[1].wedge(c[3]) * self.yw + c[2].wedge(c[3]) * self.zw
    }
    pub fn arr(self) -> [f64; 6] { [self.xy, self.xz, self.xw, self.yz, self.yw, self.zw] }
    pub fn from_arr(a: [f64; 6]) -> Biv4 { Biv4 { xy: a[0], xz: a[1], xw: a[2], yz: a[3], yw: a[4], zw: a[5] } }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Quat { pub x: f64, pub y: f64, pub z: f64, pub w: f64 }
impl Default for Quat { fn default() -> Self { Quat::ID } }
impl Quat {
    pub const ID: Quat = Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };
    pub fn axis_angle(axis: V3, a: f64) -> Quat {
        let (s, c) = m::sincos(a * 0.5);
        let v = axis.norm() * s;
        Quat { x: v.x, y: v.y, z: v.z, w: c }
    }
    #[inline] pub fn conj(self) -> Quat { Quat { x: -self.x, y: -self.y, z: -self.z, w: self.w } }
    #[inline] pub fn dot(self, o: Quat) -> f64 { self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w }
    pub fn norm(self) -> Quat {
        let l = self.dot(self).sqrt();
        if l < 1e-300 { return Quat::ID }
        Quat { x: self.x / l, y: self.y / l, z: self.z / l, w: self.w / l }
    }
    #[inline] pub fn rot(self, v: V3) -> V3 {
        let u = v3(self.x, self.y, self.z);
        let t = u.cross(v) * 2.0;
        v + t * self.w + u.cross(t)
    }
    pub fn slerp(self, o: Quat, t: f64) -> Quat {
        let mut d = self.dot(o);
        let o = if d < 0.0 { d = -d; Quat { x: -o.x, y: -o.y, z: -o.z, w: -o.w } } else { o };
        let (a, b) = if d > 0.9995 { (1.0 - t, t) } else {
            let th = m::acos(d);
            let s = m::sin(th);
            (m::sin((1.0 - t) * th) / s, m::sin(t * th) / s)
        };
        Quat { x: self.x * a + o.x * b, y: self.y * a + o.y * b, z: self.z * a + o.z * b, w: self.w * a + o.w * b }.norm()
    }
    /// The shortest rotation taking unit vector `a` to unit vector `b`.
    pub fn between(a: V3, b: V3) -> Quat {
        let d = a.dot(b);
        if d < -0.999_999 { return Quat::axis_angle(a.any_perp(), m::PI) }
        let c = a.cross(b);
        Quat { x: c.x, y: c.y, z: c.z, w: 1.0 + d }.norm()
    }
    /// `exp(v/2)` for a rotation vector `v`, accurate for small angles.
    pub fn from_rotvec(v: V3) -> Quat {
        let a = v.len();
        if a < 1e-8 { return Quat { x: v.x * 0.5, y: v.y * 0.5, z: v.z * 0.5, w: 1.0 }.norm() }
        Quat::axis_angle(v / a, a)
    }
    /// Orientation whose -Z looks along `f` with +Y as close to `up` as possible.
    pub fn look(f: V3, up: V3) -> Quat {
        let b = -f.norm();
        let mut r = up.cross(b);
        if r.len2() < 1e-12 { r = b.any_perp() }
        let r = r.norm();
        let u = b.cross(r);
        Quat::from_basis(r, u, b)
    }
    pub fn from_basis(r: V3, u: V3, b: V3) -> Quat {
        let t = r.x + u.y + b.z;
        let q = if t > 0.0 {
            let s = (t + 1.0).sqrt() * 2.0;
            Quat { w: 0.25 * s, x: (u.z - b.y) / s, y: (b.x - r.z) / s, z: (r.y - u.x) / s }
        } else if r.x > u.y && r.x > b.z {
            let s = (1.0 + r.x - u.y - b.z).sqrt() * 2.0;
            Quat { w: (u.z - b.y) / s, x: 0.25 * s, y: (u.x + r.y) / s, z: (b.x + r.z) / s }
        } else if u.y > b.z {
            let s = (1.0 + u.y - r.x - b.z).sqrt() * 2.0;
            Quat { w: (b.x - r.z) / s, x: (u.x + r.y) / s, y: 0.25 * s, z: (b.y + u.z) / s }
        } else {
            let s = (1.0 + b.z - r.x - u.y).sqrt() * 2.0;
            Quat { w: (r.y - u.x) / s, x: (b.x + r.z) / s, y: (b.y + u.z) / s, z: 0.25 * s }
        };
        q.norm()
    }
}
impl Mul for Quat {
    type Output = Quat;
    #[inline] fn mul(self, b: Quat) -> Quat {
        let a = self;
        Quat {
            x: a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            y: a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            z: a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
            w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
        }
    }
}

/// A rotation of four-dimensional space as a pair of isoclinic unit quaternions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Rot4 { pub l: Quat, pub r: Quat }
impl Rot4 {
    pub const ID: Rot4 = Rot4 { l: Quat::ID, r: Quat::ID };
    /// A rotation of ordinary space, leaving w fixed.
    #[inline] pub fn from_quat(q: Quat) -> Rot4 { Rot4 { l: q, r: q } }
    /// `exp(B)`: turning by the bivector `b` (radians in each plane, at once).
    pub fn exp(b: Biv4) -> Rot4 {
        Rot4 {
            l: Quat::from_rotvec(v3(b.yz - b.xw, -b.xz - b.yw, b.xy - b.zw)),
            r: Quat::from_rotvec(v3(b.yz + b.xw, -b.xz + b.yw, b.xy + b.zw)),
        }
    }
    /// Turns axis `i` towards axis `j` by angle `a`.
    pub fn plane(i: usize, j: usize, a: f64) -> Rot4 {
        assert!(i != j && i < 4 && j < 4);
        Rot4::exp(V4::AXES[i].wedge(V4::AXES[j]) * a)
    }
    #[inline] pub fn apply(self, v: V4) -> V4 {
        let q = self.l * Quat { x: v.x, y: v.y, z: v.z, w: v.w } * self.r.conj();
        v4(q.x, q.y, q.z, q.w)
    }
    #[inline] pub fn inv(self) -> Rot4 { Rot4 { l: self.l.conj(), r: self.r.conj() } }
    #[inline] pub fn norm(self) -> Rot4 { Rot4 { l: self.l.norm(), r: self.r.norm() } }
    pub fn mat(self) -> M4 { M4 { c: [self.apply(V4::X), self.apply(V4::Y), self.apply(V4::Z), self.apply(V4::W)] } }
    pub fn slerp(self, o: Rot4, t: f64) -> Rot4 {
        // (l, r) and (-l, -r) are the same rotation; pick the nearer representative.
        let s = if self.l.dot(o.l) + self.r.dot(o.r) < 0.0 { -1.0 } else { 1.0 };
        let f = |q: Quat| Quat { x: q.x * s, y: q.y * s, z: q.z * s, w: q.w * s };
        Rot4 { l: slerp_raw(self.l, f(o.l), t), r: slerp_raw(self.r, f(o.r), t) }
    }
    /// Recovers the quaternion pair from an orthonormal matrix with determinant +1.
    pub fn from_mat(a: &M4) -> Rot4 {
        // Van Elfrinkhof's associate matrix: a rank-one 4×4 matrix whose rows/columns are l and r.
        // Rows/columns ordered (w, x, y, z) as quaternions.
        let e = |r: usize, c: usize| -> f64 { let ix = [3, 0, 1, 2]; a.c[ix[c]][ix[r]] };
        let (a00, a01, a02, a03) = (e(0, 0), e(0, 1), e(0, 2), e(0, 3));
        let (a10, a11, a12, a13) = (e(1, 0), e(1, 1), e(1, 2), e(1, 3));
        let (a20, a21, a22, a23) = (e(2, 0), e(2, 1), e(2, 2), e(2, 3));
        let (a30, a31, a32, a33) = (e(3, 0), e(3, 1), e(3, 2), e(3, 3));
        // m[p][q] = l_p * s_q where v' = l v s and s = r*.
        let mm = [
            [a00 + a11 + a22 + a33, a10 - a01 - a32 + a23, a20 + a31 - a02 - a13, a30 - a21 + a12 - a03],
            [a10 - a01 + a32 - a23, -a00 - a11 + a22 + a33, a30 - a21 - a12 + a03, -a20 - a31 - a02 - a13],
            [a20 - a31 - a02 + a13, -a30 - a21 - a12 - a03, -a00 + a11 - a22 + a33, a10 + a01 - a32 - a23],
            [a30 + a21 - a12 - a03, a20 - a31 + a02 - a13, -a10 - a01 - a32 - a23, -a00 + a11 + a22 - a33],
        ];
        // Take the row with the largest norm as s, then read l off by projection.
        let mut best = 0;
        let mut bn = -1.0;
        for (i, r) in mm.iter().enumerate() {
            let n = r.iter().map(|x| x * x).sum::<f64>();
            if n > bn { bn = n; best = i }
        }
        let n = bn.sqrt().max(1e-300);
        let s: [f64; 4] = core::array::from_fn(|j| mm[best][j] / n);
        let l: [f64; 4] = core::array::from_fn(|i| (0..4).map(|j| mm[i][j] * s[j]).sum::<f64>());
        Rot4 {
            l: Quat { w: l[0], x: l[1], y: l[2], z: l[3] }.norm(),
            r: Quat { w: s[0], x: s[1], y: s[2], z: s[3] }.norm().conj(),
        }
    }
}
fn slerp_raw(a: Quat, b: Quat, t: f64) -> Quat {
    let d = a.dot(b).clamp(-1.0, 1.0);
    let (p, q) = if d > 0.9995 { (1.0 - t, t) } else {
        let th = m::acos(d);
        let s = m::sin(th);
        if s < 1e-9 { (1.0 - t, t) } else { (m::sin((1.0 - t) * th) / s, m::sin(t * th) / s) }
    };
    Quat { x: a.x * p + b.x * q, y: a.y * p + b.y * q, z: a.z * p + b.z * q, w: a.w * p + b.w * q }.norm()
}
impl Mul for Rot4 { type Output = Rot4; #[inline] fn mul(self, o: Rot4) -> Rot4 { Rot4 { l: self.l * o.l, r: self.r * o.r } } }

/// A 4×4 matrix stored by columns.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct M4 { pub c: [V4; 4] }
impl Default for M4 { fn default() -> Self { M4::ID } }
impl M4 {
    pub const ID: M4 = M4 { c: V4::AXES };
    #[inline] pub fn mul_v(&self, v: V4) -> V4 { self.c[0] * v.x + self.c[1] * v.y + self.c[2] * v.z + self.c[3] * v.w }
    /// `Mᵀ v`: for a rotation, the inverse.
    #[inline] pub fn tmul_v(&self, v: V4) -> V4 { v4(self.c[0].dot(v), self.c[1].dot(v), self.c[2].dot(v), self.c[3].dot(v)) }
    #[inline] pub fn mul_m(&self, o: &M4) -> M4 { M4 { c: [self.mul_v(o.c[0]), self.mul_v(o.c[1]), self.mul_v(o.c[2]), self.mul_v(o.c[3])] } }
    pub fn t(&self) -> M4 {
        let c = &self.c;
        M4 { c: [
            v4(c[0].x, c[1].x, c[2].x, c[3].x), v4(c[0].y, c[1].y, c[2].y, c[3].y),
            v4(c[0].z, c[1].z, c[2].z, c[3].z), v4(c[0].w, c[1].w, c[2].w, c[3].w),
        ] }
    }
    pub fn diag(d: V4) -> M4 { M4 { c: [V4::X * d.x, V4::Y * d.y, V4::Z * d.z, V4::W * d.w] } }
    pub fn det(&self) -> f64 { self.c[0].dot(V4::cross3(self.c[1], self.c[2], self.c[3])) }
    /// Gram–Schmidt, keeping the first axis exactly.
    pub fn ortho(&self) -> M4 {
        let mut c = self.c;
        for i in 0..4 {
            for j in 0..i { let d = c[j].dot(c[i]); c[i] -= c[j] * d }
            c[i] = c[i].norm();
        }
        M4 { c }
    }
}

/// A similarity of 4D space: `x ↦ s·R·x + t`. Every gate in the game is one of these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sim4 { pub s: f64, pub r: M4, pub t: V4 }
impl Default for Sim4 { fn default() -> Self { Sim4::ID } }
impl Sim4 {
    pub const ID: Sim4 = Sim4 { s: 1.0, r: M4::ID, t: V4::ZERO };
    #[inline] pub fn point(&self, p: V4) -> V4 { self.r.mul_v(p) * self.s + self.t }
    #[inline] pub fn vector(&self, v: V4) -> V4 { self.r.mul_v(v) * self.s }
    #[inline] pub fn dir(&self, v: V4) -> V4 { self.r.mul_v(v) }
    /// `self ∘ o`: first `o`, then `self`.
    pub fn then_after(&self, o: &Sim4) -> Sim4 { Sim4 { s: self.s * o.s, r: self.r.mul_m(&o.r), t: self.point(o.t) } }
    pub fn inv(&self) -> Sim4 {
        let r = self.r.t();
        Sim4 { s: 1.0 / self.s, r, t: r.mul_v(self.t) * (-1.0 / self.s) }
    }
}

/// Column-major f32 matrices for the GPU. Clip space is right-handed with depth in 0..1.
pub type Mat4f = [[f32; 4]; 4];
pub mod gpu {
    use super::*;
    pub const IDENT: Mat4f = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    pub fn mul(a: &Mat4f, b: &Mat4f) -> Mat4f {
        let mut o = [[0.0f32; 4]; 4];
        for (c, oc) in o.iter_mut().enumerate() {
            for (r, x) in oc.iter_mut().enumerate() { *x = (0..4).map(|k| a[k][r] * b[c][k]).sum() }
        }
        o
    }
    pub fn perspective(fovy: f64, aspect: f64, near: f64, far: f64) -> Mat4f {
        let f = 1.0 / m::tan(fovy * 0.5);
        let a = far / (near - far);
        [[(f / aspect) as f32, 0.0, 0.0, 0.0], [0.0, f as f32, 0.0, 0.0], [0.0, 0.0, a as f32, -1.0], [0.0, 0.0, (near * a) as f32, 0.0]]
    }
    /// World-to-view rotation for a camera with orientation `q` (translation is applied on the CPU).
    pub fn view_rot(q: Quat) -> Mat4f {
        let (r, u, b) = (q.rot(V3::X), q.rot(V3::Y), q.rot(V3::Z));
        [
            [r.x as f32, u.x as f32, b.x as f32, 0.0],
            [r.y as f32, u.y as f32, b.y as f32, 0.0],
            [r.z as f32, u.z as f32, b.z as f32, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rng;

    fn close(a: V4, b: V4, e: f64) { assert!((a - b).len() < e, "{a:?} != {b:?}") }
    fn rand_rot(r: &mut Rng) -> Rot4 {
        let b: [f64; 6] = core::array::from_fn(|_| r.range(-3.0, 3.0));
        Rot4::exp(Biv4::from_arr(b))
    }

    #[test]
    fn plane_rotation_moves_i_towards_j() {
        for i in 0..4 {
            for j in 0..4 {
                if i == j { continue }
                let r = Rot4::plane(i, j, 0.3);
                let v = r.apply(V4::AXES[i]);
                close(v, V4::AXES[i] * m::cos(0.3) + V4::AXES[j] * m::sin(0.3), 1e-12);
                for k in 0..4 { if k != i && k != j { close(r.apply(V4::AXES[k]), V4::AXES[k], 1e-12) } }
            }
        }
    }
    #[test]
    fn rotations_are_orthonormal_and_compose() {
        let mut r = Rng::new(7);
        for _ in 0..200 {
            let (a, b) = (rand_rot(&mut r), rand_rot(&mut r));
            let (ma, mb) = (a.mat(), b.mat());
            let id = ma.mul_m(&ma.t());
            for k in 0..4 { close(id.c[k], V4::AXES[k], 1e-12) }
            assert!((ma.det() - 1.0).abs() < 1e-12);
            let v = v4(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0));
            close((a * b).apply(v), ma.mul_m(&mb).mul_v(v), 1e-12);
            close(a.inv().apply(a.apply(v)), v, 1e-12);
        }
    }
    #[test]
    fn matrix_to_quaternion_pair_round_trips() {
        let mut r = Rng::new(11);
        for _ in 0..500 {
            let a = rand_rot(&mut r).mat();
            let b = Rot4::from_mat(&a).mat();
            for k in 0..4 { close(a.c[k], b.c[k], 1e-10) }
        }
    }
    #[test]
    fn bivector_velocity_matches_the_exponential() {
        let mut r = Rng::new(3);
        for _ in 0..100 {
            let b = Biv4::from_arr(core::array::from_fn(|_| r.range(-1.0, 1.0)));
            let v = v4(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0));
            let h = 1e-6;
            let num = (Rot4::exp(b * h).apply(v) - Rot4::exp(b * -h).apply(v)) / (2.0 * h);
            close(num, b.apply(v), 1e-8);
        }
    }
    #[test]
    fn wedge_is_the_torque_arm() {
        let mut r = Rng::new(5);
        for _ in 0..100 {
            let mut f = || v4(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0));
            let (p, n, q, s) = (f(), f(), f(), f());
            let b = q.wedge(s);
            assert!((n.dot(b.apply(p)) - b.dot(p.wedge(n))).abs() < 1e-12);
        }
    }
    #[test]
    fn cross3_is_perpendicular_and_oriented() {
        close(V4::cross3(V4::X, V4::Y, V4::Z) * -1.0, V4::W, 1e-15);
        let mut r = Rng::new(9);
        for _ in 0..50 {
            let mut f = || v4(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0));
            let (a, b, c) = (f(), f(), f());
            let n = V4::cross3(a, b, c);
            for v in [a, b, c] { assert!(n.dot(v).abs() < 1e-12) }
        }
    }
    #[test]
    fn similarity_inverse_and_composition() {
        let mut r = Rng::new(21);
        for _ in 0..100 {
            let mk = |r: &mut Rng| Sim4 { s: r.range(0.1, 8.0), r: rand_rot(r).mat(), t: v4(r.range(-9.0, 9.0), r.range(-9.0, 9.0), r.range(-9.0, 9.0), r.range(-9.0, 9.0)) };
            let (a, b) = (mk(&mut r), mk(&mut r));
            let p = v4(1.0, -2.0, 0.5, 3.0);
            close(a.inv().point(a.point(p)), p, 1e-9);
            close(a.then_after(&b).point(p), a.point(b.point(p)), 1e-9);
        }
    }
    #[test]
    fn bivector_rotation_is_conjugation() {
        let mut r = Rng::new(33);
        for _ in 0..50 {
            let rot = rand_rot(&mut r).mat();
            let b = Biv4::from_arr(core::array::from_fn(|_| r.range(-1.0, 1.0)));
            let v = v4(0.3, -0.7, 0.2, 1.1);
            close(b.rotate(&rot).apply(v), rot.mul_v(b.apply(rot.tmul_v(v))), 1e-12);
        }
    }
    #[test]
    fn look_faces_the_target() {
        let q = Quat::look(v3(1.0, -0.2, 0.4), V3::Y);
        let f = q.rot(-V3::Z);
        assert!((f - v3(1.0, -0.2, 0.4).norm()).len() < 1e-12);
        assert!(q.rot(V3::X).y.abs() < 1e-12);
    }
}
