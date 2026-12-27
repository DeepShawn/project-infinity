//! Standing on a planet, or hanging above it: which pieces of ground to draw, and the site where
//! something has been built.

use inf_core::{Quat, V3, m, smoothstep};
use inf_universe::planet::{Land, TileId};
use std::collections::HashSet;

/// Where one is above a planet, in the frame that turns with it.
#[derive(Clone, Copy, Debug)]
pub struct Feet { /** Straight up. */ pub dir: V3, /** Ahead, level. */ pub fwd: V3, /** What the player adds to the angle of the gaze. */ pub pitch: f64, /** Height of the ground below, metres, smoothed. */ pub ground: f64 }
impl Feet {
    /// Takes over from a camera that looks at the planet's centre. `rot` is in the planet's frame.
    pub fn land(rot: Quat) -> Feet { let dir = rot.rot(V3::Z); let up = rot.rot(V3::Y); let fwd = (up - dir * up.dot(dir)).norm(); Feet { dir, fwd: if fwd.len2() < 0.5 { dir.any_perp() } else { fwd }, pitch: 0.0, ground: 0.0 } }
    /// Angle of the gaze above the horizon: straight down from orbit, level on the ground.
    pub fn gaze(&self, h: f64, radius: f64) -> f64 {
        let t = smoothstep(m::ln(12.0), m::ln(0.8 * radius), m::ln(h.max(1.0)));
        let own = 1.0 - smoothstep(0.55, 0.95, t);
        (-(0.02 + (0.5 * m::PI - 0.02) * t) + self.pitch * own).clamp(-0.5 * m::PI, 1.45)
    }
    /// Right, up and back of the camera in the planet's frame.
    pub fn axes(&self, h: f64, radius: f64) -> [V3; 3] {
        let (s, c) = m::sincos(self.gaze(h, radius));
        let look = self.fwd * c + self.dir * s;
        let up = self.dir * c - self.fwd * s;
        [look.cross(up).norm(), up, look * -1.0]
    }
    /// Moves over the surface by so many radians, right and ahead.
    pub fn go(&mut self, right: f64, ahead: f64) {
        let l = right.hypot(ahead);
        if l < 1e-14 { return }
        let r = self.fwd.cross(self.dir);
        let to = (r * right + self.fwd * ahead) / l;
        let q = Quat::axis_angle(self.dir.cross(to).norm(), l);
        self.dir = q.rot(self.dir).norm();
        self.fwd = q.rot(self.fwd);
        self.fwd = (self.fwd - self.dir * self.fwd.dot(self.dir)).norm();
    }
    pub fn turn(&mut self, a: f64) { self.fwd = Quat::axis_angle(self.dir, a).rot(self.fwd); }
    /// Glides towards a place; returns the angle that is left.
    pub fn approach(&mut self, to: V3, share: f64) -> f64 {
        let c = self.dir.cross(to);
        let a = m::atan2(c.len(), self.dir.dot(to));
        if a < 1e-12 { return 0.0 }
        let q = Quat::axis_angle(c.norm(), a * share);
        self.dir = q.rot(self.dir).norm();
        self.fwd = q.rot(self.fwd);
        self.fwd = (self.fwd - self.dir * self.fwd.dot(self.dir)).norm();
        a * (1.0 - share)
    }
    /// Turns towards a place by a share of the way; returns the angle that is left.
    pub fn face(&mut self, to: V3, share: f64) -> f64 {
        let t = to - self.dir * to.dot(self.dir);
        if t.len2() < 1e-24 { return 0.0 }
        let t = t.norm();
        let a = m::atan2(self.fwd.cross(t).dot(self.dir), self.fwd.dot(t));
        self.turn(a * share);
        a.abs() * (1.0 - share)
    }
}

/// Which tiles to draw, and which to ask for, most urgent first.
#[derive(Default)]
pub struct Choice { pub draw: Vec<TileId>, pub want: Vec<(f64, TileId)> }
impl Choice {
    pub fn solid(&self) -> bool { self.want.iter().all(|w| w.0 < URGENT) }
}
/// Tiles whose absence keeps the ground layer from taking over from orbit.
const URGENT: f64 = 100.0;
pub(crate) const IN_FLIGHT: usize = 16;
/// Edge of the smallest tiles, metres.
pub const FINEST: f64 = 14.0;
/// `fine` is how large, in radians, a tile may look before it is split; `under` is the height of the
/// ground below the eye, for one may stand on a mountain and still look at one's feet.
pub fn choose(land: &Land, eye: V3, under: f64, look: V3, fine: f64, has: &dyn Fn(TileId) -> bool) -> Choice {
    plan(land, eye, under, look, fine, has, true)
}

/// A batch can include children of a tile that is itself in flight. Only
/// consider scales that already breach the near detail budget. Never draw
/// these descendants until the original sibling coverage test admits them.
pub(crate) fn plan(land: &Land, eye: V3, under: f64, look: V3, fine: f64, has: &dyn Fn(TileId) -> bool, ahead: bool) -> Choice {
    let mut c = Choice::default();
    let r = land.radius;
    let l = eye.len();
    let up = eye / l;
    let alt = (l - r).max(2.0);
    let (low, near) = (eye - up * under, (l - r - under).max(1.5));
    let ahead = ahead && near < 4096.0;
    let deepest = inf_life::grove::level(r, FINEST);
    // Beyond the horizon only what rises above it can be seen.
    let rim = m::acos(r / (r + alt)) + m::acos(r / (r + 1.4 * land.relief));
    let hidden = |t: TileId| {
        let d = t.dir(0.5, 0.5);
        let half = t.span() * 0.8;
        if t.level == 0 { return false }
        let reach = rim + half;
        if d.dot(up) < m::cos(reach.min(m::PI)) { return true }
        let v = d * r - low;
        let s = half * r * 1.6;
        v.dot(look) < -s && v.len() > s
    };
    let mut todo: Vec<_> = (0..6).map(|i| (TileId::root(i), true)).collect();
    while let Some((t, visible)) = todo.pop() {
        if hidden(t) { continue }
        let size = t.span() * r;
        let d = ((t.dir(0.5, 0.5) * r - low).len() - size * 0.75).max(near * 0.7);
        let big = size / d;
        if !visible && big < URGENT { continue }
        if big > fine && t.level < deepest {
            let kids = t.kids();
            let mut complete = true;
            for k in kids {
                if !hidden(k) && !has(k) {
                    complete = false;
                    c.want.push((big, k));
                }
            }
            if complete {
                todo.extend(kids.map(|k| (k, visible)));
                continue
            }
            // The speculative path is request-only. No new root or
            // sibling is submitted for drawing until all are resident.
            if ahead && big >= URGENT {
                todo.extend(kids.map(|k| (k, false)));
            }
        }
        if !visible { continue }
        if has(t) { c.draw.push(t) } else { c.want.push((big * 4.0 + URGENT * (t.level == 0) as u8 as f64, t)) }
    }
    c.want.sort_by(|a, b| {
        (ahead && a.1.level != 0).cmp(&(ahead && b.1.level != 0))
            .then_with(|| b.0.total_cmp(&a.0))
    });
    let mut seen = HashSet::new();
    c.want.retain(|w| seen.insert(w.1));
    c
}

/// Whether any part of a tile can be in the picture. Hills reach as high as their tile is wide, or
/// as high as the highest on this world.
pub fn in_view(land: &Land, t: TileId, eye: V3, under: f64, axes: &[V3; 3], tan: &[f64; 2]) -> bool {
    let size = t.span() * land.radius;
    let q = t.dir(0.5, 0.5) * (land.radius + if size < 3000.0 { under } else { 0.0 }) - eye;
    let r = 0.78 * size + (1.6 * land.relief).min(1.3 * size) + 2.0;
    let z = -q.dot(axes[2]);
    let side = |v: f64, t: f64| v.abs() < z * t + r * (1.0 + t * t).sqrt();
    z > -r && side(q.dot(axes[0]), tan[0]) && side(q.dot(axes[1]), tan[1])
}

/// The frame of a building site: east, up, and towards the viewer when facing north.
pub fn frame(dir: V3) -> [V3; 3] { let e = V3::Y.cross(dir); let e = if e.len2() < 1e-9 { V3::X } else { e.norm() }; [e, dir, e.cross(dir)] }

#[cfg(test)]
mod lift;

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::Rng;
    use inf_universe::planet::{Air, Climate};
    #[test] fn walking_round_the_world_leads_back() {
        let mut f = Feet { dir: V3::X, fwd: V3::Y, pitch: 0.0, ground: 0.0 };
        for _ in 0..1000 { f.go(0.0, m::TAU / 1000.0) }
        assert!((f.dir - V3::X).len() < 1e-9 && (f.fwd - V3::Y).len() < 1e-9);
        // From orbit the gaze goes straight down, on the ground it is level.
        assert!((f.gaze(9.0e6, 6.0e6) + 0.5 * m::PI).abs() < 1e-9 && f.gaze(1.7, 6.0e6).abs() < 0.03);
        let [r, u, b] = f.axes(1.7, 6.0e6);
        assert!((r.cross(u) - b).len() < 1e-9 && b.dot(f.fwd) < -0.99);
    }
    #[test] fn the_ground_is_covered_without_gaps() {
        let mut r = Rng::new(3);
        let l = Land::new(3, "试".into(), Climate::Rock, 5.0e6, 250.0, 0.2, Air::new(Climate::Rock, 0.0, 250.0, &mut r));
        for alt in [2.0, 900.0, 4.0e5] {
            let eye = V3::Z * (l.radius + alt);
            let have = std::cell::RefCell::new(HashSet::new());
            // Ask, receive, ask again: the picture settles and then needs nothing more.
            let mut rounds = 0;
            let c = loop { let c = choose(&l, eye, 0.0, V3::Y, 0.8, &|t| have.borrow().contains(&t)); if c.want.is_empty() { break c } rounds += 1; assert!(rounds < 40); for w in &c.want { have.borrow_mut().insert(w.1); } };
            assert!(c.draw.len() < 420, "{} tiles from {alt} m", c.draw.len());
            // On top of a mountain the ground is as fine as by the sea, and what is in the picture is drawn.
            let high = choose(&l, eye + V3::Z * 700.0, 700.0, V3::Y, 0.8, &|_| true);
            let finest = |c: &Choice| c.draw.iter().map(|t| t.level).max();
            assert_eq!(finest(&high), finest(&choose(&l, eye, 0.0, V3::Y, 0.8, &|_| true)));
            let (axes, tan) = ([V3::X, V3::Z, V3::Y * -1.0], [0.4, 0.7]);
            let seen: Vec<TileId> = c.draw.iter().filter(|t| in_view(&l, **t, eye, 0.0, &axes, &tan)).copied().collect();
            assert!(seen.len() * 3 < c.draw.len() * 2);
            // Looking up a little from the top of the mountain does not make the ground below go away.
            let up = choose(&l, eye + V3::Z * 700.0, 700.0, (V3::Y + V3::Z * 0.1).norm(), 0.8, &|_| true);
            assert!(up.draw.iter().any(|t| holds(*t, V3::Z)));
            for _ in 0..300 {
                let v = (axes[2] * -1.0 + axes[0] * (r.range(-1.0, 1.0) * tan[0]) + axes[1] * (r.range(-1.0, 0.0) * tan[1])).norm();
                // Where a ray through the picture meets the globe.
                let b = eye.dot(v);
                let h = b * b - eye.len2() + l.radius * l.radius;
                if h > 0.0 { let d = (eye + v * (-b - h.sqrt())).norm(); assert!(seen.iter().any(|t| holds(*t, d)), "from {alt} m") }
            }
            // Any spot in view lies in exactly one tile.
            for _ in 0..200 {
                let d = (V3::Z + V3::Y * (r.f64() * 0.7 * (2.0 * alt / l.radius).sqrt().min(1.0)) + V3::X * ((r.f64() - 0.5) * 0.3 * (2.0 * alt / l.radius).sqrt().min(1.0))).norm();
                let n = c.draw.iter().filter(|t| holds(**t, d)).count();
                assert_eq!(n, 1, "from {alt} m");
            }
        }
    }
    fn holds(t: TileId, d: V3) -> bool {
        let n = (1u64 << t.level) as f64;
        // Finds the tile's own coordinates by bisection along both edges.
        let f = |u: f64, v: f64| TileId { face: t.face, level: 0, x: 0, y: 0 }.dir(u, v);
        let (mut u, mut v) = (0.5, 0.5);
        for _ in 0..60 { let c = f(u, v); let (a, b) = ((f(u + 1e-4, v) - c) / 1e-4, (f(u, v + 1e-4) - c) / 1e-4); let e = d - c * d.dot(c); u += (e.dot(a) / a.len2()).clamp(-0.2, 0.2); v += (e.dot(b) / b.len2()).clamp(-0.2, 0.2); if !(-0.5..=1.5).contains(&u) || !(-0.5..=1.5).contains(&v) { return false } }
        if (f(u, v) - d).len() > 1e-6 { return false }
        let (x, y) = (u * n - t.x as f64, v * n - t.y as f64);
        (0.0..1.0).contains(&x) && (0.0..1.0).contains(&y)
    }
}
