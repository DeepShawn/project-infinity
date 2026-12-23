//! What can be pointed at, and where it lies in the picture.

use super::{path::*, view::Canvas, *};
use inf_renderer::deep::in_disc;

/// Something that can be chosen.
#[derive(Clone, Debug)]
pub struct Sight { /** Right, up and ahead of the camera. Only the direction counts. */ pub at: V3, /** Radius as a tangent. */ pub size: f64, /** How readily it is taken for what was meant, 0 … 1. */ pub pull: f64, pub path: Path }
impl Sight {
    /// Position in the picture, as tangents of the view; `None` behind the camera.
    pub fn spot(&self) -> Option<[f64; 2]> { (self.at.z > 0.0).then(|| [self.at.x / self.at.z, self.at.y / self.at.z]) }
}
fn seen(v: V3, a: [V3; 3]) -> V3 { v3(v.dot(a[0]), v.dot(a[1]), -v.dot(a[2])) }

impl Explorer {
    /// Axes of the camera in space, also while it stands on a world that turns.
    pub fn gaze(&self) -> [V3; 3] { if self.feet.is_some() && self.lg > -0.35 { let q = self.spin(); self.land_axes().map(|v| q.rot(v)) } else { self.axes() } }
    /// Camera relative to the middle of the body in focus, in the frame that turns with it, metres.
    pub fn over(&self) -> Option<(V3, [V3; 3])> {
        let (s, b) = (self.here.system.as_ref()?, self.here.path.body?);
        if self.feet.is_some() { return Some((self.land_eye(), self.land_axes())) }
        let k = self.spin().conj();
        Some((k.rot((self.system_eye() - s.place(b, self.years, &self.here.rules)) * AU), self.axes().map(|a| k.rot(a))))
    }
    /// Where another place of this universe lies: right, up and ahead of the camera, in metres.
    /// How much of its address counts depends on the scale one is at.
    pub fn toward(&self, p: &Path) -> Option<V3> {
        if p.ring != self.ring() { return None }
        let h = &self.here.path;
        let (a, w) = (self.axes(), self.here.wide());
        if p.knot != h.knot || self.lg > w + 1.0 || p.star.is_none() {
            let k = p.knot?;
            let place = galaxy_place(self.here.seed, k);
            // Within one cluster the web's own coordinates would be too coarse.
            if h.knot.is_some_and(|o| o & 0xffff == k & 0xffff) { return Some(seen(place - self.cluster_eye(), a) * LY) }
            let q = *self.knots[self.ring() as usize].get(k as usize & 0xffff)?;
            return Some(seen(q + place * (LY / WEB) - self.web_eye(), a) * WEB);
        }
        let g = self.here.galaxy.as_ref()?;
        if p.star != h.star || self.lg > 15.4 || p.body.is_none() {
            let s = p.star?;
            let at = if s.k == HEART.k { V3::ZERO } else { in_disc(g, s.place(g, self.age)?) };
            return Some(seen(at - self.galaxy_eye(), a) * (g.radius * LY));
        }
        let (s, b) = (self.here.system.as_ref()?, p.body?);
        if p.body == h.body && let (Some(dir), Some(l)) = (p.spot, &self.here.land) && self.lg < m::log10(l.radius) + 1.2 {
            let (eye, axes) = self.over()?;
            return Some(seen(dir * (l.radius + level(l, dir, (self.d() * 0.03).clamp(1.0, 4000.0)) + 1.9) - eye, axes));
        }
        Some(seen(s.place(b, self.years, &self.here.rules) - self.system_eye(), self.gaze()) * AU)
    }
    /// The place on the ground that lies in this direction (tangents of the view).
    pub fn ground_at(&self, at: [f64; 2]) -> Option<V3> {
        let l = self.here.land.as_ref()?;
        let (eye, a) = self.over()?;
        let v = (a[0] * at[0] + a[1] * at[1] - a[2]).norm();
        let r = l.radius + self.feet.map_or(0.0, |f| f.ground.max(-0.3 * l.radius));
        let (b, c) = (eye.dot(v), eye.len2() - r * r);
        let q = b * b - c;
        if q < 0.0 || -b - q.sqrt() < 0.0 { return None }
        Some((eye + v * (-b - q.sqrt())).norm())
    }
    /// The star nearest to where this direction meets the disc of the galaxy.
    pub fn star_at(&self, at: [f64; 2]) -> Option<StarId> {
        let g = self.here.galaxy.as_ref()?;
        let (eye, a) = (self.galaxy_eye(), self.axes());
        let v = a[0] * at[0] + a[1] * at[1] - a[2];
        let n = v.dot(g.tilt);
        let t = -eye.dot(g.tilt) / if n.abs() < 1e-6 { return None } else { n };
        let p = eye + v * t;
        if t <= 0.0 || p.len() > 1.0 { return None }
        if p.len() < 0.035 * t.max(0.2) { return Some(HEART) }
        let (e1, e2) = (g.tilt.any_perp(), g.tilt.any_perp().cross(g.tilt));
        let p = v3(p.dot(e1), 0.0, p.dot(e2));
        // The farther the eye, the brighter must be what it can pick out.
        let k = m::log2((t * g.radius * 0.02 / stars::CELL).max(1.0)).clamp(0.0, stars::OCTAVES as f64) as u8;
        (k..=stars::OCTAVES).find_map(|k| stars::nearest(g, k, p, self.age)).map(|p| p.id)
    }
}
impl Canvas {
    /// Everything that can be chosen at this scale.
    pub fn sights(&self, x: &Explorer) -> Vec<Sight> {
        let (lg, w, a) = (x.lg, x.here.wide(), x.axes());
        let h = &x.here.path;
        let to = |knot, star, body| Path { ring: h.ring, knot, star, body, spot: None };
        let mut v = vec![];
        if lg > LW - 1.6 || h.knot.is_none() {
            let eye = x.web_eye();
            for (i, q) in x.knots[h.ring as usize].iter().enumerate() { v.push(Sight { at: seen(*q - eye, a), size: 0.0, pull: 1.0 - (i as f64 / 60.0).min(0.6), path: to(Some(i as u32), None, None) }) }
        }
        if let Some((_, k, c)) = &self.cluster && lg < LW - 0.85 && lg > w - 0.2 {
            let eye = x.cluster_eye();
            for (m, (p, g)) in c.iter().enumerate() { let q = seen(*p - eye, a); v.push(Sight { size: g.radius / q.len().max(1.0) * 0.8, at: q, pull: 0.8, path: to(Some(k | (m as u32) << 16), None, None) }) }
        }
        if let Some(g) = &x.here.galaxy && lg < w - 0.7 && lg > 13.6 {
            let eye = x.galaxy_eye();
            for (_, _, l) in self.field.iter().flatten() { for p in l { let q = p.pos - eye; v.push(Sight { at: seen(q, a), size: 0.0, pull: (0.5 * m::pow(p.lum.max(1e-4), 0.16) / (0.2 + q.len() * g.radius / 40.0)).min(0.9), path: to(h.knot, Some(p.id), None) }) } }
            if h.star != Some(HEART) { v.push(Sight { at: seen(eye * -1.0, a), size: 0.0, pull: 0.5, path: to(h.knot, Some(HEART), None) }) }
        }
        if let Some(s) = &x.here.system && lg < 16.2 && lg > 1.0 {
            let (eye, a) = (x.system_eye(), x.gaze());
            for b in s.all() { let q = s.place(b, x.years, &x.here.rules) - eye; v.push(Sight { at: seen(q, a), size: s.radius(b) / q.len().max(1e-12), pull: if matches!(b, Where::Moon(..)) { 0.7 } else { 1.0 }, path: to(h.knot, h.star, Some(b)) }) }
        }
        v
    }
}
/// The thing a finger means. `slack` is how far off it may be, as a tangent.
pub fn pick(list: &[Sight], at: [f64; 2], slack: f64) -> Option<&Sight> {
    list.iter().filter_map(|s| {
        let p = s.spot()?;
        let off = (p[0] - at[0]).hypot(p[1] - at[1]) - s.size;
        // What is hit in its middle is taken in order of nearness, everything else by how far off it is.
        (off < slack).then(|| (if off < 0.0 { -1.0 - 1.0 / (1.0 + s.at.len()) } else { off / slack - s.pull }, s))
    }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|p| p.1)
}
