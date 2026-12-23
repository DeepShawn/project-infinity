//! From a grain of sand to a proton: where everything is, and which element it is.

use inf_core::{Quat, Rng, V3, hash, m, v3};
use inf_renderer::micro::{Bead, Tone};
use inf_universe::{atom::{self, Orbital}, planet::Land};

/// Metres between neighbouring atoms, in a Bohr radius, and in a femtometre.
pub const LATTICE: f64 = 2.7e-10;
pub const BOHR: f64 = 5.291_77e-11;
pub const FM: f64 = 1e-15;
/// Turn of the crystal per level, about its diagonal.
pub const TURN: f64 = 0.35;

#[derive(Clone, Debug)]
pub struct Grain { pub z: u8, pub other: u8, pub tone: Tone, pub state: Orbital, pub charge: f64, pub core: Vec<(V3, bool)>, /** The proton that lies nearest. */ pub gate: usize, pub atoms: Vec<Bead> }
impl Grain {
    /// Matter picked up from a kind of ground.
    pub fn new(seed: u64, land: Option<&Land>) -> Grain {
        let mut r = Rng::new(hash::seed(seed, 0xa70));
        let list = land.map_or(&[14u8, 8, 26][..], |l| atom::common(l.climate));
        let z = *r.pick(list);
        let other = *r.pick(list);
        let (x, y) = land.map_or(([0.92, 0.84, 0.72], [1.0, 0.6, 0.25]), |l| { let k = |c: [f64; 3]| { let t = c.iter().cloned().fold(0.05, f64::max); c.map(|v| (0.25 + 0.75 * v / t) as f32) }; (k(l.soil), if l.climate == inf_universe::planet::Climate::Ice { [0.4, 0.75, 1.0] } else if l.climate == inf_universe::planet::Climate::Garden { [0.45, 1.0, 0.7] } else { [1.0, 0.55, 0.22] }) });
        let tone = Tone { x, y, light: v3(0.5, 0.8, 0.35).norm() };
        // The outermost occupied state, filled in the order 1s 2s 2p 3s 3p 4s 3d 4p.
        let (mut left, mut n, mut l) = (z as i32, 1u8, 0u8);
        for (a, b) in [(1, 0), (2, 0), (2, 1), (3, 0), (3, 1), (4, 0), (3, 2), (4, 1)] { (n, l) = (a, b); let room = 2 * (2 * b as i32 + 1); if left <= room { break } left -= room; }
        let mm = if l == 0 { 0 } else { r.below(2 * l as u32 + 1) as i8 - l as i8 };
        let state = Orbital::new(n, l, mm);
        // The inner electrons hide most of the nucleus; this keeps every atom about as wide as it is.
        let charge = state.extent(1.0) / 4.2;
        let core = nucleus(z, mass_of(z), &mut r);
        let gate = core.iter().enumerate().filter(|c| c.1.1).max_by(|a, b| (a.1.0.x + a.1.0.y + a.1.0.z).total_cmp(&(b.1.0.x + b.1.0.y + b.1.0.z))).map_or(0, |c| c.0);
        let n = 7i32;
        let mut atoms = vec![];
        for x in 0..n { for y in 0..n { for z in 0..n { let odd = (x + y + z) & 1 == 1; atoms.push(Bead { pos: v3(-x as f64, -y as f64, -z as f64), radius: if odd { 0.27 } else { 0.42 }, color: if odd { [tone.y[0] * 0.9, tone.y[1] * 0.9, tone.y[2] * 0.9, 0.35] } else { [tone.x[0] * 0.85, tone.x[1] * 0.85, tone.x[2] * 0.85, 0.05] } }) } } }
        Grain { z, other, tone, state, charge, core, gate, atoms }
    }
    pub fn name(&self) -> &'static str { atom::ELEMENTS[(self.z as usize - 1).min(35)] }
    /// Light given off when the outer electron falls back from the level above.
    pub fn light(&self) -> f64 { atom::line(1.0, self.state.n + 1, self.state.n.max(1)) }
    pub fn excited(&self) -> Orbital { let l = (self.state.l + 1).min(self.state.n); Orbital::new(self.state.n + 1, l, self.state.m) }
}
/// Nucleons in the most common isotope, from the valley of stability.
pub fn mass_of(z: u8) -> usize { const A: [u8; 36] = [1, 4, 7, 9, 11, 12, 14, 16, 19, 20, 23, 24, 27, 28, 31, 32, 35, 40, 39, 40, 45, 48, 51, 52, 55, 56, 59, 58, 63, 64, 69, 74, 75, 80, 79, 84]; A[(z as usize).clamp(1, 36) - 1] as usize }
/// Packs nucleons into a ball by letting them attract and push each other. Positions in fm.
fn nucleus(z: u8, a: usize, r: &mut Rng) -> Vec<(V3, bool)> {
    let mut p: Vec<V3> = (0..a).map(|_| r.unit3() * (1.3 * m::cbrt(a as f64) * m::cbrt(r.f64()))).collect();
    for _ in 0..90 {
        for i in 0..a {
            let mut f = p[i] * -0.05;
            for j in 0..a { if i == j { continue } let d = p[i] - p[j]; let l = d.len().max(1e-3); if l < 1.55 { f += d * ((1.55 - l) / l * 0.5) } }
            p[i] += f;
        }
    }
    let c = p.iter().fold(V3::ZERO, |s, q| s + *q) / a as f64;
    let mut kind: Vec<bool> = (0..a).map(|i| i < z as usize).collect();
    r.shuffle(&mut kind);
    p.into_iter().map(|q| q - c).zip(kind).collect()
}
/// Position of the crystal's camera for a distance in metres: the crystal repeats at a third of its
/// size, so after a while the camera is quietly set back by three, and turned to match.
pub fn wind(d: f64) -> (f64, Quat) {
    let mut e = d / super::UNIT;
    let mut n = 0;
    while e < 0.05 && n < 60 { e *= 3.0; n += 1 }
    (e, Quat::axis_angle(V3::splat(1.0).norm(), (TURN * n as f64).rem_euclid(m::TAU)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn matter_is_made_of_the_right_parts() {
        for s in 0..12 {
            let g = Grain::new(s, None);
            assert!(g.state.valid() && g.excited().valid());
            assert_eq!(g.core.iter().filter(|c| c.1).count(), g.z as usize);
            assert_eq!(g.core.len(), mass_of(g.z));
            assert!(g.core[g.gate].1, "the way in is a proton");
            let r = g.core.iter().map(|c| c.0.len()).fold(0.0, f64::max);
            let real = 1.2 * m::cbrt(g.core.len() as f64);
            assert!(r < 2.0 * real + 0.6, "{} nucleons in {r} fm", g.core.len());
            for i in 0..g.core.len() { for j in 0..i { assert!((g.core[i].0 - g.core[j].0).len() > 0.7) } }
            assert!((3.0..6.0).contains(&g.state.extent(g.charge)));
        }
    }
    #[test] fn the_crystal_never_ends() {
        let (a, q) = wind(super::super::UNIT * 0.05);
        let (b, w) = wind(super::super::UNIT * 0.0499999);
        assert!((b / a - 3.0).abs() < 1e-4 && q.dot(w).abs() < 0.9999);
        assert!(wind(1e-8).0 > 0.05 && wind(1e-8).0 < 0.151);
    }
}
