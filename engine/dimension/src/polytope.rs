//! The six regular convex polytopes of four dimensions, built from their symmetry.

use crate::slice::{Hyperplane, Section};
use inf_core::{Sim4, V4, v4};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind { Cell5, Cell8, Cell16, Cell24, Cell120, Cell600 }
impl Kind {
    pub const ALL: &'static [Kind] = &[Kind::Cell5, Kind::Cell8, Kind::Cell16, Kind::Cell24, Kind::Cell120, Kind::Cell600];
    pub fn name(self) -> &'static str {
        match self { Kind::Cell5 => "正五胞体", Kind::Cell8 => "超立方体", Kind::Cell16 => "正十六胞体", Kind::Cell24 => "正二十四胞体", Kind::Cell120 => "正一百二十胞体", Kind::Cell600 => "正六百胞体" }
    }
}
inf_core::codec_enum!(Kind);

/// Unit circumradius, centred on the origin.
#[derive(Clone, Debug)]
pub struct Polytope {
    pub kind: Kind,
    pub verts: Vec<V4>,
    pub edges: Vec<[u16; 2]>,
    /// Outward unit normals of the cells; every cell lies at distance `inradius`.
    pub normals: Vec<V4>,
    pub inradius: f64,
}

fn signs(v: V4, out: &mut Vec<V4>) {
    for k in 0..16 {
        let s = |b: i32, x: f64| if k >> b & 1 == 1 { -x } else { x };
        let q = v4(s(0, v.x), s(1, v.y), s(2, v.z), s(3, v.w));
        if !out.iter().any(|o| (*o - q).len2() < 1e-18) { out.push(q) }
    }
}
fn axes() -> Vec<V4> { V4::AXES.iter().flat_map(|a| [*a, *a * -1.0]).collect() }
fn tesseract() -> Vec<V4> { let mut v = Vec::new(); signs(V4::splat(0.5), &mut v); v }
fn cell24() -> Vec<V4> {
    let mut v = Vec::new();
    for i in 0..4 { for j in i + 1..4 { let mut a = V4::ZERO; a[i] = 1.0; a[j] = 1.0; signs(a * (0.5f64).sqrt(), &mut v) } }
    v
}
fn simplex() -> Vec<V4> {
    let q = (5.0f64).sqrt();
    let s = q / 4.0;
    vec![v4(s, s, s, -0.25), v4(s, -s, -s, -0.25), v4(-s, s, -s, -0.25), v4(-s, -s, s, -0.25), V4::W]
}
fn cell600() -> Vec<V4> {
    let mut v = axes();
    v.extend(tesseract());
    let phi = (1.0 + (5.0f64).sqrt()) / 2.0;
    let b = [phi / 2.0, 0.5, 0.5 / phi, 0.0];
    // The twelve even permutations of four places.
    for p in [[0, 1, 2, 3], [0, 2, 3, 1], [0, 3, 1, 2], [1, 0, 3, 2], [1, 2, 0, 3], [1, 3, 2, 0], [2, 0, 1, 3], [2, 1, 3, 0], [2, 3, 0, 1], [3, 0, 2, 1], [3, 1, 0, 2], [3, 2, 1, 0]] {
        let mut a = V4::ZERO;
        for i in 0..4 { a[p[i]] = b[i] }
        signs(a, &mut v);
    }
    v
}
/// Cell centres of the 600-cell: every set of four mutually adjacent vertices.
fn cells_of_600(v: &[V4]) -> Vec<V4> {
    let c = ((1.0 + (5.0f64).sqrt()) / 4.0) - 1e-9; // cos 36°
    let adj: Vec<Vec<usize>> = (0..v.len()).map(|i| (i + 1..v.len()).filter(|&j| v[i].dot(v[j]) > c).collect()).collect();
    let near = |a: usize, b: usize| v[a].dot(v[b]) > c;
    let mut o = Vec::new();
    for i in 0..v.len() { for &j in &adj[i] { for &k in &adj[j] { if !near(i, k) { continue } for &l in &adj[k] { if near(i, l) && near(j, l) { o.push((v[i] + v[j] + v[k] + v[l]).norm()) } } } } }
    o
}

impl Polytope {
    pub fn new(kind: Kind) -> Polytope {
        let (verts, normals) = match kind {
            Kind::Cell5 => (simplex(), simplex().iter().map(|v| *v * -1.0).collect()),
            Kind::Cell8 => (tesseract(), axes()),
            Kind::Cell16 => (axes(), tesseract()),
            Kind::Cell24 => (cell24(), { let mut n = axes(); n.extend(tesseract()); n }),
            Kind::Cell600 => { let v = cell600(); let n = cells_of_600(&v); (v, n) }
            Kind::Cell120 => { let n = cell600(); (cells_of_600(&n), n) }
        };
        let mut best = f64::MAX;
        for i in 1..verts.len() { best = best.min((verts[i] - verts[0]).len2()) }
        let lim = best * 1.001;
        let mut edges = Vec::new();
        for i in 0..verts.len() { for j in i + 1..verts.len() { if (verts[i] - verts[j]).len2() < lim { edges.push([i as u16, j as u16]) } } }
        let inradius = verts.iter().map(|v| v.dot(normals[0])).fold(f64::MIN, f64::max);
        Polytope { kind, verts, edges, normals, inradius }
    }
    /// Section of the polytope moved by `t`.
    pub fn section(&self, h: &Hyperplane, t: &Sim4, out: &mut Section) -> bool {
        if h.depth(t.t).abs() >= t.s { return false }
        if self.normals.len() <= 128 {
            let planes: Vec<(V4, f64)> = self.normals.iter().map(|n| { let n = t.r.mul_v(*n); (n, self.inradius * t.s + n.dot(t.t)) }).collect();
            return out.add_convex(h, &planes, t.t, t.s * 1.000_001);
        }
        // Six hundred cells: cut each tetrahedral cell on its own, which is linear, not quadratic.
        self.section_by_cells(h, t, out)
    }
    fn section_by_cells(&self, h: &Hyperplane, t: &Sim4, out: &mut Section) -> bool {
        let v: Vec<V4> = self.verts.iter().map(|v| t.point(*v)).collect();
        let d: Vec<f64> = v.iter().map(|p| h.depth(*p)).collect();
        let before = out.faces.len();
        for (ci, n) in self.normals.iter().enumerate() {
            let c: Vec<usize> = (0..v.len()).filter(|&i| self.verts[i].dot(*n) > self.inradius - 1e-9).collect();
            let mut p: Vec<inf_core::V3> = Vec::with_capacity(4);
            for i in 0..c.len() { for j in i + 1..c.len() {
                let (a, b) = (c[i], c[j]);
                if (d[a] < 0.0) != (d[b] < 0.0) { p.push(h.project(v[a].lerp(v[b], d[a] / (d[a] - d[b])))) }
            } }
            if p.len() < 3 { continue }
            let m = h.dir(t.r.mul_v(*n)).norm();
            let mid = p.iter().fold(inf_core::V3::ZERO, |a, b| a + *b) / p.len() as f64;
            let (u, w) = { let u = m.any_perp(); (u, m.cross(u)) };
            p.sort_by(|a, b| {
                let f = |q: &inf_core::V3| inf_core::m::atan2((*q - mid).dot(w), (*q - mid).dot(u));
                f(a).total_cmp(&f(b))
            });
            let start = out.verts.len() as u32;
            out.verts.extend_from_slice(&p);
            out.faces.push(crate::slice::Face { cell: ci as u16, normal: m, start, len: p.len() as u32 });
        }
        out.faces.len() > before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::{Biv4, M4, Rng, Rot4};

    #[test] fn combinatorics_match_the_classical_table() {
        // (vertices, edges, cells) from Coxeter, Regular Polytopes, table I(ii).
        let want = [(5, 10, 5), (16, 32, 8), (8, 24, 16), (24, 96, 24), (600, 1200, 120), (120, 720, 600)];
        for (k, w) in Kind::ALL.iter().zip(want) {
            let p = Polytope::new(*k);
            assert_eq!((p.verts.len(), p.edges.len(), p.normals.len()), w, "{k:?}");
            for v in &p.verts { assert!((v.len() - 1.0).abs() < 1e-12) }
            for n in &p.normals {
                let m = p.verts.iter().map(|v| v.dot(*n)).fold(f64::MIN, f64::max);
                assert!((m - p.inradius).abs() < 1e-9, "{k:?}: a cell plane must touch the body");
            }
        }
    }
    #[test] fn sections_integrate_to_the_known_hypervolumes() {
        let s5 = (5.0f64).sqrt();
        // Exact hypervolumes for circumradius 1.
        let want = [
            (Kind::Cell5, 25.0 * s5 / 384.0), (Kind::Cell8, 1.0), (Kind::Cell16, 2.0 / 3.0), (Kind::Cell24, 2.0),
            (Kind::Cell120, 4.193_126_5), (Kind::Cell600, 3.862_712_4),
        ];
        let mut r = Rng::new(8);
        for (k, w) in want {
            let p = Polytope::new(k);
            let f = Rot4::exp(Biv4::from_arr(core::array::from_fn(|_| r.range(-3.0, 3.0)))).mat();
            let n = if p.normals.len() > 100 { 60 } else { 300 };
            let mut sum = 0.0;
            for i in 0..n {
                let t = -1.0 + 2.0 * (i as f64 + 0.5) / n as f64;
                let mut s = Section::default();
                p.section(&Hyperplane { origin: V4::ZERO, frame: f }.shifted(t), &Sim4::ID, &mut s);
                sum += s.volume();
            }
            let hv = sum * 2.0 / n as f64;
            assert!((hv / w - 1.0).abs() < 6e-3, "{k:?}: {hv} instead of {w}");
        }
    }
    #[test] fn central_sections_are_the_expected_solids() {
        let cut = |k| { let mut s = Section::default(); assert!(Polytope::new(k).section(&Hyperplane { origin: V4::W * 1e-7, frame: M4::ID }, &Sim4::ID, &mut s)); s.signature() };
        let o = cut(Kind::Cell16);
        assert_eq!((o.faces, o.corners), (8, 6), "16-cell: octahedron");
        let c = cut(Kind::Cell8);
        assert_eq!((c.faces, c.corners), (6, 8), "tesseract: cube");
        let i = cut(Kind::Cell120);
        assert!(i.faces >= 30, "{i:?}");
    }
    #[test] fn moving_and_scaling_the_body_scales_its_section() {
        let p = Polytope::new(Kind::Cell24);
        let t = Sim4 { s: 3.0, r: M4::ID, t: v4(5.0, 0.0, -2.0, 0.25) };
        let (mut a, mut b) = (Section::default(), Section::default());
        p.section(&Hyperplane::at_w(0.0), &t, &mut a);
        p.section(&Hyperplane::at_w(-0.25 / 3.0), &Sim4::ID, &mut b);
        assert!((a.volume() / 27.0 - b.volume()).abs() < 1e-9);
    }
}
