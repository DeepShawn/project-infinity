//! Gates: the seams of non-Euclidean space.
//!
//! A gate is a rectangular opening in a hyperplane of R⁴. Its frame has columns *right, up,
//! out, ana*: things enter by moving against *out*. Passing through gate A comes out of gate B
//! under the similarity
//!
//! ```text
//! p ↦ B.pos + s · B.rot · F · A.rotᵀ · (p − A.pos),   F = diag(−1, 1, −1, 1),   s = B.size / A.size
//! ```
//!
//! `F` is the half turn that makes walking into one opening the same as walking out of the other.
//! With `s ≠ 1` the traveller changes size; with a frame tilted out of xyz the traveller changes
//! which three of the four dimensions it sees.

use inf_core::{M4, Sim4, V3, V4, codec_struct, v4};

pub type SpaceId = u16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    pub space: SpaceId,
    pub pos: V4,
    /// Columns: right, up, out, ana. Orthonormal with determinant +1.
    pub rot: M4,
    /// Half extents along right, up and ana.
    pub half: V3,
    /// The gate this one leads to, if it is connected.
    pub link: Option<u16>,
}
codec_struct!(Gate { space, pos, rot, half, link });

/// Where a moving point went through a gate.
#[derive(Clone, Copy, Debug)]
pub struct Crossing { pub gate: u16, pub t: f64, pub map: Sim4, pub space: SpaceId }

const FLIP: M4 = M4 { c: [v4(-1.0, 0.0, 0.0, 0.0), v4(0.0, 1.0, 0.0, 0.0), v4(0.0, 0.0, -1.0, 0.0), v4(0.0, 0.0, 0.0, 1.0)] };

impl Gate {
    /// An upright gate at `pos` (centre of the opening) facing `out`, spanning all of w.
    pub fn upright(space: SpaceId, pos: V4, out: V4, half: V3) -> Gate {
        let out = out.norm();
        let up = V4::Y;
        // right × up = out in the slice perpendicular to ana.
        let ana = if out.w.abs() > 0.5 { v4(1.0, 0.0, 0.0, 0.0) * out.w.signum() } else { V4::W };
        let right = V4::cross3(ana, up, out);
        Gate { space, pos, rot: M4 { c: [right, up, out, ana] }, half, link: None }
    }
    /// Coordinates in the gate's own frame: (right, up, out, ana).
    #[inline] pub fn local(&self, p: V4) -> V4 { self.rot.tmul_v(p - self.pos) }
    #[inline] pub fn out(&self) -> V4 { self.rot.c[2] }
    #[inline] pub fn inside(&self, l: V4, margin: f64) -> bool {
        l.x.abs() <= self.half.x + margin && l.y.abs() <= self.half.y + margin && l.w.abs() <= self.half.z + margin
    }
    /// The map applied to something that goes in here and comes out of `b`.
    pub fn map_to(&self, b: &Gate) -> Sim4 {
        let s = b.half.x / self.half.x;
        let r = b.rot.mul_m(&FLIP).mul_m(&self.rot.t());
        Sim4 { s, r, t: b.pos - r.mul_v(self.pos) * s }
    }
    /// If the segment `a → b` enters the opening from the front, the fraction of it travelled.
    pub fn enter(&self, a: V4, b: V4) -> Option<f64> {
        let (la, lb) = (self.local(a), self.local(b));
        if la.z < 0.0 || lb.z >= 0.0 { return None }
        let t = la.z / (la.z - lb.z);
        self.inside(la.lerp(lb, t), 0.0).then_some(t)
    }
}

/// All gates of a chamber, with the lookups physics, rays and the renderer share.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GateNet { pub gates: Vec<Gate> }
impl GateNet {
    pub fn map(&self, i: u16) -> Option<(Sim4, SpaceId)> {
        let g = self.gates.get(i as usize)?;
        let d = self.gates.get(g.link? as usize)?;
        Some((g.map_to(d), d.space))
    }
    /// Sews two gates together, both ways. Each gate has one partner, so old seams come undone.
    pub fn connect(&mut self, a: u16, b: u16) {
        self.disconnect(a);
        self.disconnect(b);
        self.gates[a as usize].link = Some(b);
        self.gates[b as usize].link = Some(a);
    }
    pub fn disconnect(&mut self, a: u16) {
        if let Some(b) = self.gates[a as usize].link.take() {
            let g = &mut self.gates[b as usize];
            if g.link == Some(a) { g.link = None }
        }
    }
    /// The first gate a straight segment goes through.
    pub fn first_crossing(&self, space: SpaceId, a: V4, b: V4) -> Option<Crossing> {
        let mut best: Option<Crossing> = None;
        for (i, g) in self.gates.iter().enumerate() {
            if g.space != space || g.link.is_none() { continue }
            if let Some(t) = g.enter(a, b) && best.is_none_or(|c| t < c.t) && let Some((map, sp)) = self.map(i as u16) {
                best = Some(Crossing { gate: i as u16, t, map, space: sp });
            }
        }
        best
    }
    /// Follows a segment through every gate on its way. Returns the final space and point, and
    /// the total map from the starting frame to the final one.
    pub fn travel(&self, mut space: SpaceId, mut a: V4, mut b: V4) -> (SpaceId, V4, Sim4, u32) {
        let (mut total, mut n) = (Sim4::ID, 0);
        while n < 16 {
            let Some(c) = self.first_crossing(space, a, b) else { break };
            let out = c.map.dir(self.gates[c.gate as usize].out()) * -1.0;
            // Start a hair beyond the far opening, so that rounding cannot make us re-enter it.
            a = c.map.point(a.lerp(b, c.t)) + out * 1e-9;
            b = c.map.point(b);
            space = c.space;
            total = c.map.then_after(&total);
            n += 1;
        }
        (space, b, total, n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::{Rng, Rot4, v3};
    fn close(a: V4, b: V4, e: f64) { assert!((a - b).len() < e, "{a:?} != {b:?}") }
    fn random_gate(r: &mut Rng, space: SpaceId) -> Gate {
        let b = inf_core::Biv4::from_arr(core::array::from_fn(|_| r.range(-3.0, 3.0)));
        let k = r.range(0.2, 4.0);
        Gate { space, pos: v4(r.range(-9.0, 9.0), r.range(-9.0, 9.0), r.range(-9.0, 9.0), r.range(-2.0, 2.0)), rot: Rot4::exp(b).mat(), half: v3(k, k * 1.5, k), link: None }
    }

    #[test] fn upright_gates_have_right_handed_frames() {
        for out in [V4::X, V4::Z, V4::X * -1.0, V4::Z * -1.0, v4(1.0, 0.0, 1.0, 0.0), V4::W, V4::W * -1.0] {
            let g = Gate::upright(0, V4::ZERO, out, v3(1.0, 1.0, 1.0));
            assert!((g.rot.det() - 1.0).abs() < 1e-12, "{out:?}: {}", g.rot.det());
            close(g.out(), out.norm(), 1e-12);
            close(g.rot.c[1], V4::Y, 1e-12);
        }
    }
    #[test] fn entering_one_gate_leaves_the_other_moving_outwards() {
        let mut r = Rng::new(3);
        for _ in 0..200 {
            let (a, b) = (random_gate(&mut r, 0), random_gate(&mut r, 1));
            let m = a.map_to(&b);
            close(m.point(a.pos), b.pos, 1e-9);
            close(m.dir(a.out() * -1.0), b.out(), 1e-9);
            close(m.dir(a.rot.c[1]), b.rot.c[1], 1e-9);
            assert!((m.r.det() - 1.0).abs() < 1e-9, "a gate must not mirror you");
        }
    }
    #[test] fn going_back_undoes_going_through() {
        let mut r = Rng::new(4);
        for _ in 0..200 {
            let (a, b) = (random_gate(&mut r, 0), random_gate(&mut r, 1));
            let p = v4(0.3, 1.0, -2.0, 0.5);
            close(b.map_to(&a).point(a.map_to(&b).point(p)), p, 1e-9);
        }
    }
    #[test] fn a_segment_only_enters_from_the_front_and_through_the_opening() {
        let g = Gate::upright(0, v4(0.0, 1.0, 0.0, 0.0), V4::Z, v3(1.0, 1.0, 5.0));
        let (f, b) = (v4(0.0, 1.0, 1.0, 0.0), v4(0.0, 1.0, -1.0, 0.0));
        assert_eq!(g.enter(f, b), Some(0.5));
        assert_eq!(g.enter(b, f), None);
        let o = v4(3.0, 0.0, 0.0, 0.0);
        assert_eq!(g.enter(f + o, b + o), None);
        let w = v4(0.0, 0.0, 0.0, 6.0);
        assert_eq!(g.enter(f + w, b + w), None, "beside the gate along w");
    }
    #[test] fn an_endless_corridor_returns_you_to_where_you_were() {
        // Two gates facing each other 10 m apart: walking 37 m goes through four times (after 5, 15,
        // 25 and 35 m) and ends 2 m past the last one.
        let mut n = GateNet::default();
        n.gates.push(Gate::upright(0, v4(0.0, 1.0, -5.0, 0.0), V4::Z, v3(1.0, 1.0, 9.0)));
        n.gates.push(Gate::upright(0, v4(0.0, 1.0, 5.0, 0.0), V4::Z * -1.0, v3(1.0, 1.0, 9.0)));
        n.connect(0, 1);
        let (s, p, _, k) = n.travel(0, v4(0.2, 1.0, 0.0, 0.0), v4(0.2, 1.0, -37.0, 0.0));
        assert_eq!((s, k), (0, 4));
        close(p, v4(0.2, 1.0, 3.0, 0.0), 1e-6);
    }
    #[test] fn scale_gates_multiply() {
        // The small door of a model house leads out of the full-size door: a round trip is a net
        // factor of one, but going the same way twice shrinks you twice.
        let mut n = GateNet::default();
        n.gates.push(Gate::upright(0, v4(0.0, 1.0, 0.0, 0.0), V4::Z, v3(0.8, 1.0, 9.0)));
        n.gates.push(Gate::upright(0, v4(5.0, 0.125, 3.0, 0.0), V4::Z, v3(0.1, 0.125, 9.0)));
        n.connect(0, 1);
        let (m, _) = n.map(0).unwrap();
        assert!((m.s - 0.125).abs() < 1e-12);
        assert!((m.then_after(&m).s - 1.0 / 64.0).abs() < 1e-12);
        assert!((n.map(1).unwrap().0.s - 8.0).abs() < 1e-9);
    }
    #[test] fn reconnecting_leaves_no_dangling_links() {
        let mut n = GateNet { gates: (0..4).map(|i| Gate::upright(i, V4::ZERO, V4::Z, v3(1.0, 1.0, 1.0))).collect() };
        n.connect(0, 1);
        n.connect(2, 3);
        n.connect(1, 2);
        let l: Vec<_> = n.gates.iter().map(|g| g.link).collect();
        assert_eq!(l, [None, Some(2), Some(1), None]);
    }
}
