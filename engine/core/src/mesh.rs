//! Plain geometry, shared by those who make things and those who draw them.

use crate::{V3, m, v3};

/// A corner of a surface, 20 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Point {
    /** Half floats, metres; the fourth: how far a wind moves it. */ pub pos: [u16; 4],
    /** The fourth: how much light shines through from behind. */ pub nrm: [i8; 4],
    /** Colour as the eye sees it; the fourth: how open it lies to the sky. */ pub col: [u8; 4],
    /** Where on its pattern: across, along, which pattern, and a number that makes this piece different. */ pub mark: [i8; 4],
}
/// Patterns that surfaces are drawn with. A leaf's number also tells how many leaflets a side has.
pub mod look {
    pub const PLAIN: i8 = 0; pub const LEAF: i8 = 1; pub const FROND: i8 = 2; pub const NEEDLES: i8 = 3; pub const PETAL: i8 = 4; pub const WALL: i8 = 5; pub const BARK: i8 = 6; pub const LAMP: i8 = 7;
    /// Kind and count in one number.
    pub fn with(kind: i8, many: usize) -> i8 { kind + 8 * many.min(15) as i8 }
}
/// One thing in the landscape: a mesh, turned, stretched and tinted. 32 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Prop {
    pub pos: [f32; 3], /** The fourth: how much of it is there; below one it dissolves. */ pub tint: [u8; 4],
    /** A quaternion in 1/32767. */ pub turn: [i16; 4],
    /** Half floats; the fourth: light it gives off by night. */ pub size: [u16; 4],
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh { pub verts: Vec<Point>, pub index: Vec<u16> }

/// Nearest half float; what is too large becomes the largest.
pub fn f16(v: f64) -> u16 {
    let b = (v as f32).to_bits();
    let sign = (b >> 16 & 0x8000) as u16;
    let e = (b >> 23 & 255) as i32 - 112;
    let f = b & 0x7f_ffff;
    if e <= 0 { if e < -10 { return sign } let k = 14 - e; return sign | (((f | 0x80_0000) + (1 << (k - 1))) >> k) as u16 }
    if e >= 31 { return sign | 0x7bff }
    sign | ((((e as u32) << 10) | f >> 13) + (f >> 12 & 1)).min(0x7bff) as u16
}
pub fn from_f16(h: u16) -> f64 {
    let (s, e, f) = (if h & 0x8000 != 0 { -1.0 } else { 1.0 }, (h >> 10 & 31) as i32, (h & 0x3ff) as f64);
    if e == 0 { s * f * m::pow(2.0, -24.0) } else { s * (1.0 + f / 1024.0) * m::pow(2.0, (e - 15) as f64) }
}
fn i8n(v: f64) -> i8 { (v.clamp(-1.0, 1.0) * 127.0).round() as i8 }

impl Point {
    /// `open` and `glow` run from 0 to 1.
    pub fn new(p: V3, n: V3, col: [f64; 3], sway: f64, glow: f64, open: f64) -> Point {
        Point { pos: [f16(p.x), f16(p.y), f16(p.z), f16(sway)], nrm: [i8n(n.x), i8n(n.y), i8n(n.z), i8n(glow)], col: [byte(col[0]), byte(col[1]), byte(col[2]), byte(open)], mark: [0; 4] }
    }
    pub fn at(&self) -> V3 { v3(from_f16(self.pos[0]), from_f16(self.pos[1]), from_f16(self.pos[2])) }
    pub fn normal(&self) -> V3 { v3(self.nrm[0] as f64, self.nrm[1] as f64, self.nrm[2] as f64) / 127.0 }
}
/// 0..1 as a byte.
pub fn byte(v: f64) -> u8 { (v.clamp(0.0, 1.0) * 255.0).round() as u8 }

/// Marks on a surface that all its corners share.
#[derive(Clone, Copy, Debug)]
pub struct Paint { pub col: [f64; 3], pub sway: f64, pub glow: f64, pub open: f64, pub mark: [i8; 4] }
impl Paint { pub fn of(col: [f64; 3]) -> Paint { Paint { col, sway: 0.0, glow: 0.0, open: 1.0, mark: [0; 4] } } }

impl Mesh {
    pub fn push(&mut self, p: V3, n: V3, c: Paint) -> u16 { self.verts.push(Point { mark: c.mark, ..Point::new(p, n, c.col, c.sway, c.glow, c.open) }); (self.verts.len() - 1) as u16 }
    /// Whether so many more corners can still be named by 16 bits.
    pub fn room(&self, n: usize) -> bool { self.verts.len() + n < 65_000 }
    pub fn tris(&self) -> usize { self.index.len() / 3 }
    /// Farthest corner from the origin.
    pub fn reach(&self) -> f64 { self.verts.iter().map(|v| v.at().len2()).fold(0.0, f64::max).sqrt() }
    /// A cone or cylinder without ends. Corners are shared, so it looks round. If it has a pattern,
    /// that runs once around it and once along it.
    pub fn tube(&mut self, a: V3, b: V3, ra: f64, rb: f64, sides: usize, pa: Paint, pb: Paint) {
        if !self.room(2 * sides + 2) { return }
        let seam = (pa.mark[2] != 0) as usize;
        let d = (b - a).norm();
        let (u, w) = { let u = d.any_perp(); (u, d.cross(u)) };
        let base = self.verts.len() as u16;
        for i in 0..sides + seam {
            let (s, c) = m::sincos(m::TAU * i as f64 / sides as f64);
            let n = u * c + w * s;
            let x = (127 * i / sides) as i8;
            let on = |p: Paint, y: i8| if seam > 0 { Paint { mark: [x, y, p.mark[2], p.mark[3]], ..p } } else { p };
            self.push(a + n * ra, n, on(pa, 0));
            self.push(b + n * rb, n, on(pb, 127));
        }
        let k = sides as u16;
        for i in 0..k { let j = if seam > 0 { i + 1 } else { (i + 1) % k }; let (p, q, r, s) = (base + 2 * i, base + 2 * j, base + 2 * i + 1, base + 2 * j + 1); self.index.extend([p, q, r, q, s, r]) }
    }
    /// A flat four-cornered piece, its corners in order around it.
    pub fn quad(&mut self, p: [V3; 4], n: V3, c: Paint) {
        if !self.room(4) { return }
        let k = p.map(|q| self.push(q, n, c));
        self.index.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
    }
    /// A leaf: foot, one side, tip, other side.
    pub fn leaf(&mut self, p: [V3; 4], n: V3, c: Paint) {
        if !self.room(4) { return }
        let at = [[0, 0], [-127, 58], [0, 127], [127, 58]];
        let k: [u16; 4] = core::array::from_fn(|i| self.push(p[i], n, Paint { mark: [at[i][0], at[i][1], c.mark[2], c.mark[3]], ..c }));
        self.index.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
    }
    pub fn tri(&mut self, p: [V3; 3], n: V3, c: Paint) {
        if !self.room(3) { return }
        let k = p.map(|q| self.push(q, n, c));
        self.index.extend(k);
    }
    /// A box from its middle and halves of its sides, without its bottom if `open`.
    pub fn block(&mut self, c: V3, h: V3, bottom: bool, paint: Paint) {
        for (n, u, w) in [(V3::X, V3::Y, V3::Z), (V3::X * -1.0, V3::Z, V3::Y), (V3::Y, V3::Z, V3::X), (V3::Y * -1.0, V3::X, V3::Z), (V3::Z, V3::X, V3::Y), (V3::Z * -1.0, V3::Y, V3::X)] {
            if n.y < 0.0 && !bottom { continue }
            let (n1, u1, w1) = (n.mul_v(h), u.mul_v(h), w.mul_v(h));
            self.quad([c + n1 - u1 - w1, c + n1 + u1 - w1, c + n1 + u1 + w1, c + n1 - u1 + w1], n, paint);
        }
    }
    /// A ball of twenty triangles, each split `n` times, with a say in where its corners go and how they look.
    pub fn ball(&mut self, n: usize, mut f: impl FnMut(V3) -> (V3, Paint)) {
        let g = 0.5 * (1.0 + 5f64.sqrt());
        let mut v: Vec<V3> = [(-1.0, g, 0.0), (1.0, g, 0.0), (-1.0, -g, 0.0), (1.0, -g, 0.0), (0.0, -1.0, g), (0.0, 1.0, g), (0.0, -1.0, -g), (0.0, 1.0, -g), (g, 0.0, -1.0), (g, 0.0, 1.0), (-g, 0.0, -1.0), (-g, 0.0, 1.0)].iter().map(|p| v3(p.0, p.1, p.2).norm()).collect();
        let mut t: Vec<[usize; 3]> = vec![[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
        for _ in 0..n {
            let mut mid = std::collections::BTreeMap::new();
            let mut half = |a: usize, b: usize, v: &mut Vec<V3>| *mid.entry((a.min(b), a.max(b))).or_insert_with(|| { v.push(((v[a] + v[b]) * 0.5).norm()); v.len() - 1 });
            t = t.iter().flat_map(|q| { let (a, b, c) = (half(q[0], q[1], &mut v), half(q[1], q[2], &mut v), half(q[2], q[0], &mut v)); [[q[0], a, c], [q[1], b, a], [q[2], c, b], [a, b, c]] }).collect();
        }
        if !self.room(v.len()) { return }
        let made: Vec<(V3, Paint)> = v.iter().map(|p| f(*p)).collect();
        let mut nrm = vec![V3::ZERO; v.len()];
        for q in &t { let n = (made[q[1]].0 - made[q[0]].0).cross(made[q[2]].0 - made[q[0]].0); for i in q { nrm[*i] += n } }
        let base = self.verts.len() as u16;
        for (p, n) in made.iter().zip(&nrm) { self.push(p.0, n.norm(), p.1); }
        self.index.extend(t.iter().flatten().map(|i| base + *i as u16));
    }
    /// Whether every triangle names corners that exist.
    pub fn sound(&self) -> bool { self.index.len() % 3 == 0 && self.index.iter().all(|i| (*i as usize) < self.verts.len()) && self.verts.iter().all(|v| v.pos.iter().all(|p| p & 0x7c00 != 0x7c00)) }
}
impl Prop {
    pub fn new(pos: V3, turn: crate::Quat, size: V3, tint: [u8; 4]) -> Prop {
        let q = |v: f64| (v.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        Prop { pos: pos.f32(), tint, turn: [q(turn.x), q(turn.y), q(turn.z), q(turn.w)], size: [f16(size.x), f16(size.y), f16(size.z), 0] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn half_floats_round_and_come_back() {
        for v in [0.0, 1.0, -1.0, 0.1, 31.7, -2047.5, 6.1e-5, 1e-6, 65504.0] { let b = from_f16(f16(v)); assert!((b - v).abs() <= v.abs() * 0.0005 + 3.1e-8, "{v} {b}") }
        assert_eq!(from_f16(f16(1e9)), 65504.0);
        assert_eq!(f16(1e-12), 0);
    }
    /// Volume enclosed by a mesh whose faces all point outwards.
    fn volume(m: &Mesh) -> f64 { m.index.chunks(3).map(|t| { let p = [0, 1, 2].map(|k| m.verts[t[k] as usize].at()); p[0].dot(p[1].cross(p[2])) / 6.0 }).sum() }
    #[test] fn bodies_are_closed_and_face_outwards() {
        let mut b = Mesh::default();
        b.block(v3(0.3, 0.1, -2.0), v3(1.0, 2.0, 0.5), true, Paint::of([1.0; 3]));
        assert!(b.sound() && (volume(&b) - 8.0).abs() < 0.01, "{}", volume(&b));
        let mut s = Mesh::default();
        s.ball(2, |p| (p * 2.0, Paint::of([1.0; 3])));
        let whole = 4.0 / 3.0 * m::PI * 8.0;
        assert!(s.sound() && s.tris() == 320 && volume(&s) > 0.93 * whole && volume(&s) < whole);
        for v in &s.verts { assert!(v.normal().dot(v.at().norm()) > 0.99) }
        // The side of a cone faces away from its axis.
        let mut t = Mesh::default();
        t.tube(V3::ZERO, V3::Y * 3.0, 1.0, 0.5, 8, Paint::of([1.0; 3]), Paint::of([1.0; 3]));
        for q in t.index.chunks(3) { let p = [0, 1, 2].map(|k| t.verts[q[k] as usize].at()); let n = (p[1] - p[0]).cross(p[2] - p[0]); let c = (p[0] + p[1] + p[2]) / 3.0; assert!(n.dot(v3(c.x, 0.0, c.z)) > 0.0) }
    }
}
