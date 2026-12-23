//! Thousands of small particles with short-range forces.
//!
//! The same machinery plays two parts. With conservative forces it is molecular dynamics: atoms
//! that melt, boil and freeze. With forces that are allowed to differ between "a feels b" and
//! "b feels a" it is particle life, where simple dislikes make creatures. Neighbours come from
//! a sorted grid, so a step costs O(n).

use inf_core::{Rng, codec_struct, m, smoothstep};

pub const KINDS: usize = 8;
pub const NODES: usize = 48;

/// Pairwise radial forces, one table per ordered pair of species. Positive pushes apart.
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub kinds: u8,
    pub cutoff: f32,
    /// `force[a][b][i]` is the force on `a` from `b` at distance `cutoff * i / (NODES - 1)`.
    pub force: Vec<f32>,
    pub mass: [f32; KINDS],
    /// Friction with the medium, per unit of time.
    pub drag: f32,
    /// Temperature the medium tries to keep; zero with zero drag gives a closed system.
    pub heat: f32,
    pub gravity: [f32; 3],
}
codec_struct!(Rules { kinds, cutoff, force, mass, drag, heat, gravity });
#[inline] fn at(a: usize, b: usize) -> usize { (a * KINDS + b) * NODES }
impl Rules {
    pub fn empty(kinds: u8, cutoff: f32) -> Rules { Rules { kinds, cutoff, force: vec![0.0; KINDS * KINDS * NODES], mass: [1.0; KINDS], drag: 0.0, heat: 0.0, gravity: [0.0; 3] } }
    pub fn set(&mut self, a: usize, b: usize, f: impl Fn(f64) -> f64) {
        for i in 0..NODES { self.force[at(a, b) + i] = f(self.cutoff as f64 * i as f64 / (NODES - 1) as f64) as f32 }
        self.force[at(a, b) + NODES - 1] = 0.0;
    }
    /// Lennard-Jones atoms: a hard core of size `sigma` and a well of depth `eps`, softened inside
    /// 0.8 σ so that no pair can explode.
    pub fn atoms(sigma: f64, eps: f64) -> Rules {
        let mut r = Rules::empty(1, (2.5 * sigma) as f32);
        r.set(0, 0, |d| { let q = sigma / d.max(0.8 * sigma); let q6 = q.powi(6); 24.0 * eps * (2.0 * q6 * q6 - q6) / d.max(0.8 * sigma) * (1.0 - smoothstep(2.2, 2.5, d / sigma)) });
        r
    }
    /// Particle life: a short core that repels everyone, then a bump of like or dislike.
    pub fn life(seed: u64, kinds: u8) -> Rules {
        let mut rng = Rng::new(seed);
        let mut r = Rules::empty(kinds, 1.0);
        for a in 0..kinds as usize { for b in 0..kinds as usize {
            let (g, c) = (rng.range(-1.0, 1.0), rng.range(0.25, 0.4));
            r.set(a, b, |d| if d < c { 3.0 * (1.0 - d / c) } else { -g * (1.0 - ((2.0 * d - 1.0 - c) / (1.0 - c)).abs()) });
        } }
        r.drag = 4.0;
        r
    }
    /// Whether every pair pushes equally in both directions; then momentum is conserved.
    pub fn mutual(&self) -> bool {
        (0..KINDS).all(|a| (0..a).all(|b| self.force[at(a, b)..at(a, b) + NODES] == self.force[at(b, a)..at(b, a) + NODES]))
    }
    #[inline] fn eval(&self, a: usize, b: usize, r: f32) -> f32 {
        let x = r / self.cutoff * (NODES - 1) as f32;
        let i = (x as usize).min(NODES - 2);
        let t = &self.force[at(a, b)..at(a, b) + NODES];
        t[i] + (t[i + 1] - t[i]) * (x - i as f32)
    }
    /// Potential energy of a pair, by integrating the table from the cutoff inwards.
    fn potential(&self, a: usize, b: usize, r: f32) -> f64 {
        let dx = self.cutoff as f64 / (NODES - 1) as f64;
        let x = (r as f64 / dx).min((NODES - 1) as f64);
        let i = (x as usize).min(NODES - 2);
        let t = &self.force[at(a, b)..at(a, b) + NODES];
        let mut e = 0.0;
        for k in i + 1..NODES - 1 { e += 0.5 * (t[k] + t[k + 1]) as f64 * dx }
        let f = (x - i as f64) * (t[i + 1] - t[i]) as f64 + t[i] as f64;
        e + 0.5 * (f + t[i + 1] as f64) * (i as f64 + 1.0 - x) * dx
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Swarm {
    pub rules: Rules,
    /// Edge lengths of the periodic (or walled) box; a zero third edge makes it flat.
    pub size: [f32; 3],
    pub walls: bool,
    pub pos: Vec<[f32; 3]>,
    pub vel: Vec<[f32; 3]>,
    pub kind: Vec<u8>,
    acc: Vec<[f32; 3]>,
    pub rng: Rng,
}
codec_struct!(Swarm { rules, size, walls, pos, vel, kind, acc, rng });
impl Swarm {
    pub fn new(rules: Rules, size: [f32; 3], n: usize, speed: f32, seed: u64) -> Swarm {
        let mut rng = Rng::new(seed);
        let mut s = Swarm { size, walls: false, pos: vec![], vel: vec![], kind: vec![], acc: vec![[0.0; 3]; n], rules, rng: Rng::new(seed ^ 0x5eed) };
        // Start on a lattice so that nobody begins inside somebody else.
        let flat = size[2] == 0.0;
        let vol = size[0] as f64 * size[1] as f64 * if flat { 1.0 } else { size[2] as f64 };
        let step = if flat { (vol / n as f64).sqrt() } else { m::cbrt(vol / n as f64) } * 0.999;
        let c = |l: f32| ((l as f64 / step).ceil() as usize).max(1);
        let (nx, ny) = (c(size[0]), c(size[1]));
        for i in 0..n {
            let g = [i % nx, i / nx % ny, i / (nx * ny)];
            let cells = [nx, ny, if flat { 1 } else { n.div_ceil(nx * ny) }];
            s.pos.push(core::array::from_fn(|k| if flat && k == 2 { 0.0 } else { ((g[k] as f32 + 0.5) / cells[k] as f32 * size[k]).min(size[k] * 0.9999) }));
            s.vel.push(core::array::from_fn(|k| if flat && k == 2 { 0.0 } else { rng.gauss() as f32 * speed }));
            s.kind.push(rng.below(s.rules.kinds.max(1) as u32) as u8);
        }
        let mut mean = [0.0f32; 3];
        for v in &s.vel { for k in 0..3 { mean[k] += v[k] / n as f32 } }
        for v in &mut s.vel { for k in 0..3 { v[k] -= mean[k] } }
        s.forces();
        s
    }
    pub fn len(&self) -> usize { self.pos.len() }
    pub fn is_empty(&self) -> bool { self.pos.is_empty() }
    #[inline] fn shortest(&self, d: &mut [f32; 3]) { if !self.walls { for k in 0..3 { let s = self.size[k]; if s > 0.0 { if d[k] > 0.5 * s { d[k] -= s } else if d[k] < -0.5 * s { d[k] += s } } } } }

    /// Calls `f(i, j, d, r)` once for every pair closer than the cutoff; `d` points from j to i.
    fn pairs(&self, mut f: impl FnMut(usize, usize, [f32; 3], f32)) {
        let rc = self.rules.cutoff;
        let g: [usize; 3] = core::array::from_fn(|k| ((self.size[k] / rc) as usize).clamp(1, 64));
        let cell = |p: &[f32; 3]| -> [usize; 3] { core::array::from_fn(|k| if self.size[k] > 0.0 { ((p[k] / self.size[k] * g[k] as f32) as usize).min(g[k] - 1) } else { 0 }) };
        let id = |c: [usize; 3]| c[0] + g[0] * (c[1] + g[1] * c[2]);
        // Counting sort into cells.
        let mut start = vec![0u32; g[0] * g[1] * g[2] + 1];
        let ids: Vec<u32> = self.pos.iter().map(|p| { let i = id(cell(p)); start[i + 1] += 1; i as u32 }).collect();
        for i in 1..start.len() { start[i] += start[i - 1] }
        let mut fill = start.clone();
        let mut order = vec![0u32; self.pos.len()];
        for (i, c) in ids.iter().enumerate() { order[fill[*c as usize] as usize] = i as u32; fill[*c as usize] += 1 }
        let r2 = rc * rc;
        let mut test = |i: usize, j: usize| {
            let (p, q) = (self.pos[i], self.pos[j]);
            let mut d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
            self.shortest(&mut d);
            let l = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if l < r2 && l > 0.0 { f(i, j, d, l.sqrt()) }
        };
        // With fewer than three cells along an axis neighbours would repeat, so test all pairs.
        if (0..3).any(|k| g[k] < 3 && self.size[k] > 0.0) { for i in 0..self.pos.len() { for j in 0..i { test(i, j) } } return }
        for z in 0..g[2] { for y in 0..g[1] { for x in 0..g[0] {
            let a = id([x, y, z]);
            let own = &order[start[a] as usize..start[a + 1] as usize];
            for (k, i) in own.iter().enumerate() { for j in &own[..k] { test(*i as usize, *j as usize) } }
            for (dx, dy, dz) in HALF {
                if g[2] == 1 && dz != 0 { continue }
                let w = |v: usize, d: i32, n: usize| -> Option<usize> { let t = v as i32 + d; if t < 0 || t >= n as i32 { (!self.walls).then_some(((t + n as i32) % n as i32) as usize) } else { Some(t as usize) } };
                let (Some(nx), Some(ny), Some(nz)) = (w(x, dx, g[0]), w(y, dy, g[1]), w(z, dz, g[2])) else { continue };
                let b = id([nx, ny, nz]);
                for i in own { for j in &order[start[b] as usize..start[b + 1] as usize] { test(*i as usize, *j as usize) } }
            }
        } } }
    }
    fn forces(&mut self) {
        let mut acc = core::mem::take(&mut self.acc);
        let g = self.rules.gravity;
        acc.clear();
        acc.resize(self.pos.len(), g);
        let r = &self.rules;
        self.pairs(|i, j, d, l| {
            let (a, b) = (self.kind[i] as usize, self.kind[j] as usize);
            let (fi, fj) = (r.eval(a, b, l) / (l * r.mass[a]), r.eval(b, a, l) / (l * r.mass[b]));
            for k in 0..3 { acc[i][k] += d[k] * fi; acc[j][k] -= d[k] * fj }
        });
        self.acc = acc;
    }
    /// One velocity-Verlet step.
    pub fn step(&mut self, dt: f32) {
        let flat = self.size[2] == 0.0;
        let h = 0.5 * dt;
        for ((p, v), a) in self.pos.iter_mut().zip(&mut self.vel).zip(&self.acc) {
            for k in 0..3 {
                v[k] += a[k] * h;
                p[k] += v[k] * dt;
                let s = self.size[k];
                if s <= 0.0 { p[k] = 0.0; v[k] = 0.0; continue }
                if self.walls {
                    if p[k] < 0.0 { p[k] = (-p[k]).min(s * 0.999); v[k] = v[k].abs() } else if p[k] >= s { p[k] = (2.0 * s - p[k]).clamp(0.0, s * 0.99999); v[k] = -v[k].abs() }
                } else {
                    if p[k] < 0.0 { p[k] += s } else if p[k] >= s { p[k] -= s }
                    // A particle that outruns the box in one step is put back rather than lost.
                    if !(p[k] >= 0.0 && p[k] < s) { p[k] = 0.5 * s; v[k] = 0.0 }
                }
            }
        }
        self.forces();
        let (c, t) = (m::exp(-(self.rules.drag * dt) as f64) as f32, self.rules.heat);
        let kick = (t * (1.0 - c * c)).max(0.0).sqrt();
        for i in 0..self.vel.len() {
            let s = kick / self.rules.mass[self.kind[i] as usize].sqrt();
            for k in 0..if flat { 2 } else { 3 } {
                self.vel[i][k] += self.acc[i][k] * h;
                if c < 1.0 { self.vel[i][k] = self.vel[i][k] * c + if s > 0.0 { self.rng.gauss() as f32 * s } else { 0.0 } }
            }
        }
    }
    pub fn kinetic(&self) -> f64 { self.vel.iter().zip(&self.kind).map(|(v, k)| 0.5 * self.rules.mass[*k as usize] as f64 * v.iter().map(|x| *x as f64 * *x as f64).sum::<f64>()).sum() }
    /// Mean kinetic energy per degree of freedom, times two.
    pub fn temperature(&self) -> f64 { 2.0 * self.kinetic() / (self.len().max(1) as f64 * if self.size[2] == 0.0 { 2.0 } else { 3.0 }) }
    pub fn energy(&self) -> f64 { let mut e = self.kinetic(); self.pairs(|i, j, _, l| e += self.rules.potential(self.kind[i] as usize, self.kind[j] as usize, l)); e }
    pub fn momentum(&self) -> [f64; 3] { let mut p = [0.0; 3]; for (v, k) in self.vel.iter().zip(&self.kind) { for a in 0..3 { p[a] += v[a] as f64 * self.rules.mass[*k as usize] as f64 } } p }
    /// Average number of neighbours within `r`: about 12 in a crystal, almost none in a gas.
    pub fn crowding(&self, r: f32) -> f64 { let mut n = 0; self.pairs(|_, _, _, l| if l < r { n += 2 }); n as f64 / self.len().max(1) as f64 }
    /// Multiplies every speed: a hot or a cold finger.
    pub fn warm(&mut self, k: f32) { for v in &mut self.vel { for x in v { *x *= k } } }
    /// Pushes particles away from (or towards) a point.
    pub fn poke(&mut self, at: [f32; 3], radius: f32, power: f32) {
        for i in 0..self.pos.len() {
            let mut d: [f32; 3] = core::array::from_fn(|k| self.pos[i][k] - at[k]);
            self.shortest(&mut d);
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if l < radius && l > 1e-6 { for k in 0..3 { self.vel[i][k] += d[k] / l * power * (1.0 - l / radius) } }
        }
    }
}
/// Half of the 26 neighbouring cells; the other half is reached from the other side.
const HALF: [(i32, i32, i32); 13] = [(1, 0, 0), (-1, 1, 0), (0, 1, 0), (1, 1, 0), (-1, -1, 1), (0, -1, 1), (1, -1, 1), (-1, 0, 1), (0, 0, 1), (1, 0, 1), (-1, 1, 1), (0, 1, 1), (1, 1, 1)];

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn a_closed_box_of_atoms_keeps_its_energy_and_momentum() {
        let mut s = Swarm::new(Rules::atoms(1.0, 1.0), [10.0; 3], 600, 0.9, 3);
        let e0 = s.energy();
        let k0 = s.kinetic();
        for _ in 0..600 { s.step(0.004) }
        assert!((s.energy() - e0).abs() < 0.02 * k0, "{e0} → {} (kinetic {k0})", s.energy());
        assert!(s.momentum().iter().all(|p| p.abs() < 0.05), "{:?}", s.momentum());
    }
    #[test] fn grid_and_all_pairs_agree() {
        let s = Swarm::new(Rules::atoms(1.0, 1.0), [11.0; 3], 500, 0.5, 9);
        let mut a = 0;
        s.pairs(|_, _, _, _| a += 1);
        let mut b = 0;
        for i in 0..s.len() { for j in 0..i { let mut d = core::array::from_fn(|k| s.pos[i][k] - s.pos[j][k]); s.shortest(&mut d); if d.iter().map(|x| x * x).sum::<f32>() < s.rules.cutoff * s.rules.cutoff { b += 1 } } }
        assert_eq!(a, b);
    }
    #[test] fn matter_freezes_and_boils() {
        let mut r = Rules::atoms(1.0, 1.0);
        r.drag = 1.0;
        let mut out = vec![];
        for t in [0.15, 3.0] {
            r.heat = t;
            let mut s = Swarm::new(r.clone(), [12.0; 3], 400, 0.5, 7);
            for _ in 0..2500 { s.step(0.006) }
            // Condensing matter keeps releasing heat, so the cold run sits a little above the bath.
            assert!((s.temperature() / t as f64 - 1.0).abs() < 0.3, "{} vs {t}", s.temperature());
            out.push(s.crowding(1.5));
        }
        assert!(out[0] > 6.0 && out[1] < 0.5 * out[0], "cold matter clumps, hot matter spreads: {out:?}");
    }
    #[test] fn one_sided_feelings_make_things_move_by_themselves() {
        let r = Rules::life(12, 5);
        assert!(!r.mutual() && Rules::atoms(1.0, 1.0).mutual());
        let mut s = Swarm::new(r, [9.0, 9.0, 0.0], 700, 0.0, 4);
        for _ in 0..400 { s.step(0.02) }
        assert!(s.kinetic() / s.len() as f64 > 1e-3, "still alive although friction eats all motion");
        assert!(s.pos.iter().all(|p| p[2] == 0.0 && (0.0..9.0).contains(&p[0])));
    }
    #[test] fn same_seed_same_swarm() {
        let run = || { let mut s = Swarm::new(Rules::life(5, 4), [6.0, 6.0, 0.0], 300, 0.1, 8); for _ in 0..100 { s.step(0.02) } inf_core::Codec::to_bytes(&s) };
        assert_eq!(run(), run());
        let s = <Swarm as inf_core::Codec>::from_bytes(&run()).unwrap();
        assert_eq!(s.len(), 300);
    }
}
