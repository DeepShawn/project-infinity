//! Pedestrians follow the same paths that are drawn on the ground. Distance along the
//! path, not a succession of animation frames, sets the stride. A stopped or reversed
//! clock stops or reverses everyone, including the foot which is on the ground.

use super::{FIRST, PITCH, Town};
use inf_core::{
    Quat, Rng, V3, hash, m,
    mesh::{Mesh, Paint},
    v3,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Walker {
    pub seed: u64,
    pub at: V3,
    pub turn: Quat,
    pub height: f64,
    pub cloth: [f64; 3],
    pub skin: [f64; 3],
    pub phase: f64,
}

impl Town {
    pub fn walkers(&self, time: f64, night: bool) -> Vec<Walker> {
        if self.homes == 0 {
            return vec![];
        }
        let many = (5 + self.homes / 2).min(72);
        let many = if night { (many / 4).max(2) } else { many };
        (0..many)
            .map(|i| {
                let seed = hash::seed(self.seed ^ 0x7065, i as u64);
                let mut r = Rng::new(seed);
                let height = r.range(0.91, 1.10);
                let speed = r.range(0.81, 1.49) * height;
                let dist = time * speed + r.range(0.0, 130.0);
                let first = FIRST - 0.5 * PITCH;
                let outer = ((self.radius - first) / PITCH).round() as u32;
                let ring = if i < 6 { 0 } else { r.below(outer.max(1)) };
                // Follow the inner kerb of the ring, away from the lampposts just outside it.
                let radius = if i < 4 { 4.7 + i as f64 * 0.70 } else { first + ring as f64 * PITCH + r.range(-1.03, -0.64) };
                // Some are on their way to the square, others go around a block.
                let (at, face) = if i >= 5 && i % 3 == 2 {
                    let a = (i % 4) as f64 * m::PI * 0.5;
                    let turn = Quat::axis_angle(V3::Y, a);
                    let span = self.radius - 6.5;
                    let u = dist.rem_euclid(span * 2.0);
                    let z = 4.0 + span - (span - u).abs();
                    let x = r.range(-1.68, 1.68);
                    (turn.rot(v3(x, 0.0, z)), a + if u < span { 0.0 } else { m::PI })
                } else {
                    let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let a = dist * sign / radius;
                    let (s, c) = m::sincos(a);
                    (v3(s, 0.0, c) * radius, a + sign * m::PI * 0.5)
                };
                let cloth = *r.pick(&[
                    [0.92, 0.44, 0.18],
                    [0.37, 0.58, 0.86],
                    [0.76, 0.24, 0.14],
                    [0.89, 0.74, 0.42],
                    [0.35, 0.64, 0.57],
                    [0.58, 0.39, 0.68],
                    [0.90, 0.83, 0.68],
                ]);
                let skin = *r.pick(&[[0.88, 0.64, 0.46], [0.62, 0.40, 0.28], [0.77, 0.51, 0.35], [0.48, 0.31, 0.23]]);
                Walker {
                    seed,
                    at,
                    turn: Quat::axis_angle(V3::Y, face),
                    height,
                    cloth,
                    skin,
                    phase: (dist / (1.24 * height)).rem_euclid(1.0),
                }
            })
            .collect()
    }
}

// Compact bone layout shared with the animal pipeline. Head is attached to the torso.
// For each side, thigh, shin, shoe, upper arm, and forearm follow.
const HIP: f64 = 0.91;
const LEG: f64 = 0.43;
const ANKLE: f64 = 0.09;
fn side(i: usize) -> f64 {
    if i == 0 { 1.0 } else { -1.0 }
}
fn hip(i: usize) -> V3 {
    v3(side(i) * 0.092, HIP, 0.0)
}
fn shoulder(i: usize) -> V3 {
    v3(side(i) * 0.212, 1.38, 0.0)
}

impl Walker {
    /// One bone is a rotation and a translation. The knees are solved for two equal
    /// lengths from the hips to the moving targets at the ankles.
    pub fn pose(&self) -> [(Quat, V3); 11] {
        let mut bones = [(Quat::ID, V3::ZERO); 11];
        let lift = V3::Y * (-0.033 * m::cos(self.phase * m::TAU * 2.0));
        let twist = Quat::axis_angle(V3::Y, -0.09 * m::cos(self.phase * m::TAU));
        let lean = Quat::axis_angle(V3::X, 0.065);
        let body = twist * lean;
        let at = V3::Y * HIP;
        bones[0] = (body, at + lift - body.rot(at));
        for i in 0..2 {
            let t = (self.phase + 0.5 * i as f64).fract();
            let f = if t < 0.5 { 0.31 - 1.24 * t } else { 0.31 * m::cos(t * m::TAU) };
            let up = if t < 0.5 { 0.0 } else { -0.14 * m::sin(t * m::TAU) };
            let a = hip(i);
            let origin = a + lift;
            let foot = v3(a.x, ANKLE + up, f);
            let to = foot - origin;
            let bend = m::acos(to.len() / (LEG * 2.0));
            let angle = -m::atan2(to.z, -to.y);
            let thigh = Quat::axis_angle(V3::X, angle - bend);
            let shin = Quat::axis_angle(V3::X, angle + bend);
            let knee = origin - thigh.rot(V3::Y * LEG);
            let k = 1 + i * 5;
            bones[k] = (thigh, origin - thigh.rot(a));
            bones[k + 1] = (shin, knee - shin.rot(a - V3::Y * LEG));
            bones[k + 2] = (Quat::ID, foot - v3(a.x, ANKLE, 0.0));
            let arm = Quat::axis_angle(V3::X, 0.32 * m::cos(t * m::TAU) + 0.13);
            let hand = arm * Quat::axis_angle(V3::X, -0.48);
            let s = shoulder(i);
            let top = body.rot(s) + bones[0].1;
            let elbow = top - arm.rot(V3::Y * 0.29);
            bones[k + 3] = (arm, top - arm.rot(s));
            bones[k + 4] = (hand, elbow - hand.rot(s - V3::Y * 0.29));
        }
        bones
    }
}

/// A short tunic, sash, shoes and a traveller's scarf. Part 5 keeps its own colour,
/// 6 takes the dye of a coat, and 7 the skin tone of the individual.
pub fn mesh(detail: bool) -> Mesh {
    let mut m = Mesh::default();
    let dark = [0.20, 0.16, 0.15];
    let linen = [0.98, 0.88, 0.66];
    let dye = [1.0; 3];
    let p = |b: usize, part: i8, col| Paint { mark: [b as i8, b as i8, 0, part], ..Paint::of(col) };
    let y = V3::Y;
    let ball = |m: &mut Mesh, c: V3, s: V3, k: Paint| m.ball(detail as usize, |n| (c + n.mul_v(s), k));
    let n = if detail { 10 } else { 5 };
    let coat = p(0, 6, dye);
    let skin = p(0, 7, dye);
    let hair = p(0, 5, dark);
    ball(&mut m, y * 1.244, v3(0.221, 0.246, 0.148), coat);
    m.tube(y * 0.794, y * 1.24, 0.215, 0.155, n, p(0, 6, [0.74; 3]), coat);
    m.tube(y * 1.43, y * 1.6, 0.076, 0.071, n, skin, skin);
    ball(&mut m, y * 1.619, v3(0.117, 0.151, 0.121), skin);
    ball(&mut m, v3(0.0, 1.699, -0.021), v3(0.136, 0.103, 0.128), hair);
    if detail {
        let band = p(0, 5, linen);
        m.tube(y * 1.393, y * 1.51, 0.178, 0.11, n, band, band);
        m.tube(y * 1.041, y * 1.112, 0.192, 0.189, n, hair, hair);
        for s in [-1.0, 1.0] {
            ball(&mut m, v3(s * 0.047, 1.633, 0.106), v3(0.012, 0.014, 0.012), hair);
            ball(&mut m, v3(s * 0.113, 1.61, 0.0), v3(0.023, 0.031, 0.02), skin);
        }
        ball(&mut m, v3(0.0, 1.601, 0.116), v3(0.019, 0.025, 0.024), skin);
        ball(&mut m, v3(0.0, 1.73, -0.106), V3::splat(0.068), hair);
        ball(&mut m, v3(0.0, 1.236, -0.133), v3(0.132, 0.16, 0.065), p(0, 5, [0.53, 0.32, 0.19]));
    }
    for i in 0..2 {
        let k = 1 + 5 * i;
        let a = hip(i);
        let knee = a - y * LEG;
        let ankle = knee - y * LEG;
        let pants = p(k, 5, [0.23, 0.24, 0.29]);
        let boot = p(k + 1, 5, dark);
        m.tube(knee - y * 0.032, a, 0.068, 0.095, n, pants, pants);
        m.tube(ankle, knee + y * 0.032, 0.047, 0.071, n, boot, boot);
        let foot = v3(a.x, ANKLE - 0.018, 0.052);
        ball(&mut m, foot, v3(0.066, 0.072, 0.142), p(k + 2, 5, dark));
        let s = shoulder(i);
        let elbow = s - y * 0.29;
        let wrist = s - y * 0.56;
        let sleeve = p(k + 3, 6, dye);
        let hand = p(k + 4, 7, dye);
        ball(&mut m, s, V3::splat(0.085), sleeve);
        m.tube(elbow - y * 0.035, s, 0.064, 0.086, n, sleeve, sleeve);
        m.tube(wrist, elbow + y * 0.03, 0.041, 0.055, n, hand, hand);
        ball(&mut m, wrist - y * 0.041, v3(0.045, 0.074, 0.053), hand);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn feet_land_and_bones_stay_connected() {
        let mut walker =
            Walker { seed: 7, at: V3::ZERO, turn: Quat::ID, height: 1.0, cloth: [1.0; 3], skin: [1.0; 3], phase: 0.0 };
        for i in 0..200 {
            walker.phase = i as f64 / 200.0;
            let bones = walker.pose();
            let at = |j: usize, p: V3| bones[j].0.rot(p) + bones[j].1;
            for j in 0..2 {
                let k = j * 5 + 1;
                let knee = hip(j) - V3::Y * LEG;
                let ankle = knee - V3::Y * LEG;
                let heel = v3(hip(j).x, ANKLE, 0.0);
                assert!((at(k, knee) - at(k + 1, knee)).len() < 1e-8);
                assert!((at(k + 1, ankle) - at(k + 2, heel)).len() < 1e-8);
                let height = at(k + 2, heel).y;
                assert!((ANKLE - 1e-8..=ANKLE + 0.141).contains(&height));
                if i / 100 == j {
                    assert!((height - ANKLE).abs() < 1e-9)
                }
            }
        }
        for v in [mesh(true), mesh(false)] {
            assert!(v.sound() && v.tris() <= 1800);
            assert!(v.verts.iter().all(|v| (0..11).contains(&v.mark[0]) && (5..=7).contains(&v.mark[3])));
        }
    }
}
