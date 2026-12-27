//! Cross-sections: what a three-dimensional observer sees of a four-dimensional body.
//!
//! A convex body is an intersection of half-spaces `n·x ≤ d`. Restricted to the hyperplane
//! `x = o + B p` each one becomes an ordinary half-space of p-space, so the section is a convex
//! polyhedron and every face of it lies in one cell of the 4D body.

use inf_core::{M4, V3, V4, v3};

/// The observer's three-dimensional world inside R⁴.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hyperplane {
    pub origin: V4,
    /// Columns: the three visible axes, then *ana*, the invisible one.
    pub frame: M4,
}
impl Hyperplane {
    /// Ordinary space at height `w` along the fourth axis.
    pub fn at_w(w: f64) -> Hyperplane { Hyperplane { origin: V4::W * w, frame: M4::ID } }
    #[inline] pub fn ana(&self) -> V4 { self.frame.c[3] }
    /// Signed distance along ana.
    #[inline] pub fn depth(&self, p: V4) -> f64 { (p - self.origin).dot(self.ana()) }
    /// Orthogonal projection into visible coordinates.
    #[inline] pub fn project(&self, p: V4) -> V3 { let d = p - self.origin; v3(self.frame.c[0].dot(d), self.frame.c[1].dot(d), self.frame.c[2].dot(d)) }
    #[inline] pub fn lift(&self, p: V3) -> V4 { self.origin + self.frame.c[0] * p.x + self.frame.c[1] * p.y + self.frame.c[2] * p.z }
    #[inline] pub fn dir(&self, v: V4) -> V3 { v3(self.frame.c[0].dot(v), self.frame.c[1].dot(v), self.frame.c[2].dot(v)) }
    pub fn shifted(&self, ana: f64) -> Hyperplane { Hyperplane { origin: self.origin + self.ana() * ana, frame: self.frame } }
}

const MAX: usize = 40;
#[derive(Clone, Copy)]
struct Poly { n: usize, v: [V3; MAX] }
impl Poly {
    /// Keeps the part with `m·p ≤ e`.
    fn clip(&mut self, m: V3, e: f64, tolerance: f64) {
        // A whole edge may lie on two cell boundaries. Opposite rounding
        // errors at its endpoints are not a crossing. In that case
        // interpolating creates a spurious corner halfway along the edge.
        let distance = |p: V3| {
            let d = m.dot(p) - e;
            if d.abs() <= tolerance { 0.0 } else { d }
        };
        let mut o = Poly { n: 0, v: [V3::ZERO; MAX] };
        for i in 0..self.n {
            let (a, b) = (self.v[i], self.v[(i + 1) % self.n]);
            let (da, db) = (distance(a), distance(b));
            if da <= 0.0 && o.n < MAX { o.v[o.n] = a; o.n += 1 }
            if ((da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0)) && o.n < MAX { o.v[o.n] = a.lerp(b, da / (da - db)); o.n += 1 }
        }
        *self = o;
    }
}

/// One face of a cross-section.
#[derive(Clone, Copy, Debug)]
pub struct Face { /// Which bounding half-space (cell) of the body this face belongs to.
    pub cell: u16, pub normal: V3, pub start: u32, pub len: u32 }
#[derive(Clone, Debug, Default)]
pub struct Section { pub verts: Vec<V3>, pub faces: Vec<Face> }

impl Section {
    pub fn clear(&mut self) { self.verts.clear(); self.faces.clear() }
    pub fn face(&self, f: &Face) -> &[V3] { &self.verts[f.start as usize..(f.start + f.len) as usize] }
    /// Adds the section of the body `{x : nᵢ·x ≤ dᵢ}`; `bound` is any radius around `center` that
    /// contains it. Returns false when the hyperplane misses the body.
    pub fn add_convex(&mut self, h: &Hyperplane, planes: &[(V4, f64)], center: V4, bound: f64) -> bool {
        if h.depth(center).abs() >= bound { return false }
        let c = h.project(center);
        let r = bound * 2.0;
        let mut m = [(V3::ZERO, 0.0f64); 128];
        let k = planes.len().min(128);
        let mut used = 0;
        for (i, (n, d)) in planes[..k].iter().enumerate() {
            let q = h.dir(*n);
            let e = d - n.dot(h.origin);
            let l = q.len();
            if l < 1e-9 {
                // This cell is parallel to our world: it either allows everything or nothing.
                if e < 0.0 { return false }
                m[i] = (V3::ZERO, 1.0);
            } else { m[i] = (q / l, e / l); used += 1 }
        }
        if used < 4 { return false }
        let before = self.faces.len();
        for i in 0..k {
            let (n, e) = m[i];
            if n == V3::ZERO { continue }
            // Skip exact duplicates, so coincident cells do not z-fight.
            if m[..i].iter().any(|q| q.0.dot(n) > 1.0 - 1e-12 && (q.1 - e).abs() < 1e-12) { continue }
            let p0 = c - n * (n.dot(c) - e);
            let (u, v) = { let u = n.any_perp(); (u, n.cross(u)) };
            let mut p = Poly { n: 4, v: [V3::ZERO; MAX] };
            p.v[0] = p0 + (u + v) * r;
            p.v[1] = p0 + (v - u) * r;
            p.v[2] = p0 - (u + v) * r;
            p.v[3] = p0 + (u - v) * r;
            for (j, (q, f)) in m[..k].iter().enumerate() {
                if j == i || *q == V3::ZERO { continue }
                p.clip(*q, *f, bound * (96. * f64::EPSILON));
                if p.n < 3 { break }
            }
            self.push(i as u16, n, &p.v[..p.n], bound);
        }
        self.faces.len() > before
    }
    fn push(&mut self, cell: u16, n: V3, v: &[V3], scale: f64) {
        // Drop repeated corners and slivers left by clipping through a vertex.
        let eps = scale * 1e-9;
        let start = self.verts.len();
        for i in 0..v.len() { if (v[i] - v[(i + 1) % v.len()]).len() > eps { self.verts.push(v[i]) } }
        let k = self.verts.len() - start;
        if k < 3 { self.verts.truncate(start); return }
        self.faces.push(Face { cell, normal: n, start: start as u32, len: k as u32 });
    }
    /// Section of a box with half extents `half` along the columns of `rot`.
    /// Cells are numbered `2·axis + (positive side)`.
    pub fn add_box(&mut self, h: &Hyperplane, center: V4, half: V4, rot: &M4) -> bool {
        let ana = h.ana();
        let reach: f64 = (0..4).map(|i| half[i] * rot.c[i].dot(ana).abs()).sum();
        let off = h.depth(center);
        if off.abs() >= reach { return false }
        // The common case: the box has an axis along ana, so its section is a plain 3D box.
        for k in 0..4 {
            if rot.c[k].dot(ana).abs() < 1.0 - 1e-12 { continue }
            let ax: [usize; 3] = match k { 0 => [1, 2, 3], 1 => [0, 2, 3], 2 => [0, 1, 3], _ => [0, 1, 2] };
            let c = h.project(center);
            let e = ax.map(|a| h.dir(rot.c[a]));
            let l = ax.map(|a| half[a]);
            for i in 0..3 {
                let (j, q) = ((i + 1) % 3, (i + 2) % 3);
                // Wind counter-clockwise seen from outside, whatever the handedness of e.
                let hand = if e[i].dot(e[j].cross(e[q])) > 0.0 { 1.0 } else { -1.0 };
                for s in [-1.0, 1.0] {
                    let n = e[i] * s;
                    let (a, b) = (e[j] * l[j], e[q] * (l[q] * s * hand));
                    let o = c + n * l[i];
                    let st = self.verts.len() as u32;
                    self.verts.extend_from_slice(&[o + a + b, o - a + b, o - a - b, o + a - b]);
                    self.faces.push(Face { cell: (2 * ax[i] + (s > 0.0) as usize) as u16, normal: n, start: st, len: 4 });
                }
            }
            return true;
        }
        let mut p = [(V4::ZERO, 0.0); 8];
        for i in 0..4 {
            let d = rot.c[i].dot(center);
            p[2 * i] = (rot.c[i] * -1.0, half[i] - d);
            p[2 * i + 1] = (rot.c[i], half[i] + d);
        }
        self.add_convex(h, &p, center, half.len() * 1.000_001)
    }
    pub fn volume(&self) -> f64 {
        self.faces.iter().map(|f| {
            let v = self.face(f);
            (1..v.len() - 1).map(|i| v[0].dot(v[i].cross(v[i + 1]))).sum::<f64>() / 6.0
        }).sum()
    }
    /// Number of distinct corners, of sides per face, and the spread of face areas: enough to
    /// recognise a regular solid whichever way it is turned.
    pub fn signature(&self) -> Signature {
        let mut corners: Vec<V3> = Vec::new();
        let scale = self.verts.iter().map(|v| v.len()).fold(1e-12, f64::max);
        for v in &self.verts { if !corners.iter().any(|c| (*c - *v).len() < scale * 1e-5) { corners.push(*v) } }
        let area = |f: &Face| { let v = self.face(f); (1..v.len() - 1).map(|i| (v[i] - v[0]).cross(v[i + 1] - v[0]).len() * 0.5).sum::<f64>() };
        let a: Vec<f64> = self.faces.iter().map(area).collect();
        let (lo, hi) = a.iter().fold((f64::MAX, 0.0f64), |(l, h), x| (l.min(*x), h.max(*x)));
        Signature { faces: self.faces.len(), corners: corners.len(), evenness: if hi > 0.0 { lo / hi } else { 0.0 }, volume: self.volume() }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Signature { pub faces: usize, pub corners: usize, /** Smallest face area over largest: 1 for a regular solid. */ pub evenness: f64, pub volume: f64 }

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::{Biv4, Rng, Rot4, v4};
    fn rand_rot(r: &mut Rng) -> M4 { Rot4::exp(Biv4::from_arr(core::array::from_fn(|_| r.range(-3.0, 3.0)))).mat() }

    #[test] fn a_box_across_our_world_looks_like_a_box() {
        let mut s = Section::default();
        assert!(s.add_box(&Hyperplane::at_w(0.5), v4(1.0, 2.0, 3.0, 0.0), v4(1.0, 2.0, 3.0, 1.0), &M4::ID));
        assert_eq!(s.faces.len(), 6);
        assert!((s.volume() - 48.0).abs() < 1e-12);
        assert!(!Section::default().add_box(&Hyperplane::at_w(1.5), V4::ZERO, V4::splat(1.0), &M4::ID));
    }
    #[test] fn fast_and_general_paths_agree() {
        let mut r = Rng::new(1);
        for _ in 0..100 {
            let q = rand_rot(&mut r);
            let half = v4(r.range(0.2, 2.0), r.range(0.2, 2.0), r.range(0.2, 2.0), r.range(0.2, 2.0));
            // A frame whose ana is one of the box's own axes takes the fast path.
            let f = M4 { c: [q.c[2], q.c[0], q.c[1], q.c[3]] };
            let h = Hyperplane { origin: V4::ZERO, frame: f };
            let mut a = Section::default();
            assert!(a.add_box(&h, V4::ZERO, half, &q));
            assert!((a.volume() - 8.0 * half.x * half.y * half.z).abs() < 1e-9);
            // A tiny tilt takes the general path and must give almost the same solid.
            let h2 = Hyperplane { origin: V4::ZERO, frame: Rot4::plane(0, 3, 1e-5).mat().mul_m(&f) };
            let mut b = Section::default();
            assert!(b.add_box(&h2, V4::ZERO, half, &q));
            assert!((a.volume() - b.volume()).abs() < 1e-2 * a.volume());
        }
    }
    #[test] fn cavalieri_sections_of_any_box_add_up_to_its_hypervolume() {
        let mut r = Rng::new(2);
        for _ in 0..12 {
            let (q, f) = (rand_rot(&mut r), rand_rot(&mut r));
            let half = v4(r.range(0.4, 1.5), r.range(0.4, 1.5), r.range(0.4, 1.5), r.range(0.4, 1.5));
            let (n, span) = (400, half.len());
            let mut sum = 0.0;
            for i in 0..n {
                let t = -span + 2.0 * span * (i as f64 + 0.5) / n as f64;
                let mut s = Section::default();
                s.add_box(&Hyperplane { origin: V4::ZERO, frame: f }.shifted(t), V4::ZERO, half, &q);
                sum += s.volume();
            }
            let hv = sum * 2.0 * span / n as f64;
            let want = 16.0 * half.x * half.y * half.z * half.w;
            assert!((hv / want - 1.0).abs() < 2e-3, "{hv} {want}");
        }
    }
    #[test] fn a_tesseract_cut_across_its_long_diagonal_is_an_octahedron() {
        // The key of the third lock: the only way to turn eight cubes into an octahedron.
        let d = V4::splat(0.5);
        let (a, b, c) = (v4(0.5, 0.5, -0.5, -0.5), v4(0.5, -0.5, 0.5, -0.5), v4(0.5, -0.5, -0.5, 0.5));
        let mut s = Section::default();
        assert!(s.add_box(&Hyperplane { origin: V4::ZERO, frame: M4 { c: [a, b, c, d] } }, V4::ZERO, V4::splat(1.0), &M4::ID));
        let g = s.signature();
        assert_eq!((g.faces, g.corners), (8, 6));
        assert!(g.evenness > 1.0 - 1e-9);
        assert!((g.volume - 32.0 / 3.0).abs() < 1e-9);
    }
    #[test] fn faces_wind_outwards() {
        let mut r = Rng::new(6);
        for i in 0..60 {
            let mut s = Section::default();
            let f = if i % 2 == 0 { M4::ID } else { rand_rot(&mut r) };
            s.add_box(&Hyperplane { origin: V4::ZERO, frame: f }, v4(0.1, 0.2, 0.0, 0.1), v4(1.0, 0.7, 0.9, 1.1), &if i % 3 == 0 { M4::ID } else { rand_rot(&mut r) });
            for f in &s.faces { let v = s.face(f); assert!((v[1] - v[0]).cross(v[2] - v[0]).dot(f.normal) > 0.0) }
        }
    }
}
