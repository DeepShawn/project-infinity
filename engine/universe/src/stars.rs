//! The stars of a galaxy, all of them, without storing any.
//!
//! Space is cut into cells of 6 light years, 12, 24 … Every cell of every size holds at most one
//! star, decided by its address alone; the larger the cell, the brighter the star it favours. So a
//! handful of cells around any point is enough to draw what can be seen from there at any scale,
//! and a star met on the way in is still there on the way out.

use crate::{galaxy::{Form, Galaxy}, system::System};
use inf_core::{Rng, V3, codec_struct, hash::seed, m, v3};

/// Side of the smallest cell in light years.
pub const CELL: f64 = 6.0;
pub const OCTAVES: u8 = 14;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StarId { pub k: u8, pub x: i32, pub y: i32, pub z: i32 }
codec_struct!(StarId { k, x, y, z });
#[derive(Clone, Copy, Debug)]
pub struct Point { pub id: StarId, /** Galactic radii, in the frame of the disc. */ pub pos: V3, pub temp: f64, /** Luminosity in suns. */ pub lum: f64 }

impl StarId {
    fn size(self) -> f64 { CELL * (1u64 << self.k.min(OCTAVES)) as f64 }
    /// What orbits there is generated from this.
    pub fn seed(self, g: &Galaxy) -> u64 { self.pick(g).0 }
    fn base(self, g: &Galaxy) -> u64 { seed(seed(g.seed ^ 0x57a5 ^ (self.k as u64) << 32, (self.x as u32 as u64) << 32 | self.y as u32 as u64), self.z as u32 as u64) }
    /// Large cells choose the brightest of several candidates.
    fn pick(self, g: &Galaxy) -> (u64, f64, f64) {
        let b = self.base(g);
        (0..=self.k as u64).map(|i| { let s = seed(b, i); let q = System::glance(s); (s, q.0, q.1) }).max_by(|a, b| a.2.total_cmp(&b.2)).unwrap()
    }
    /// Where the star is, in galactic radii, seen in the frame of the disc at time `t`; `None` if
    /// this cell is empty.
    pub fn place(self, g: &Galaxy, t: f64) -> Option<V3> {
        let mut r = Rng::new(self.base(g) ^ 0x9e1);
        let s = self.size() / g.radius;
        let p = v3((self.x as f64 + r.f64()) * s, (self.y as f64 + r.f64()) * s, (self.z as f64 + r.f64()) * s);
        if r.f64() > crowd(g, p) { return None }
        Some(turned(p, t))
    }
    pub fn point(self, g: &Galaxy, t: f64) -> Option<Point> { let pos = self.place(g, t)?; let (_, temp, lum) = self.pick(g); Some(Point { id: self, pos, temp, lum }) }
    /// The cell of size `k` around a point given at time `t`.
    pub fn around(g: &Galaxy, k: u8, p: V3, t: f64) -> StarId { let q = turned(p, -t); let s = CELL * (1u64 << k.min(OCTAVES)) as f64 / g.radius; let f = |v: f64| (v / s).floor().clamp(-2e9, 2e9) as i32; StarId { k, x: f(q.x), y: f(q.y), z: f(q.z) } }
}
/// Angular speed in the disc: a flat rotation curve, softened at the centre.
pub fn speed(a: f64) -> f64 { 1.1 / (a * a + 0.0036).sqrt() }
fn turned(p: V3, t: f64) -> V3 { let a = (p.x * p.x + p.z * p.z).sqrt(); let (s, c) = m::sincos(speed(a) * t); v3(p.x * c - p.z * s, p.y, p.x * s + p.z * c) }
/// Share of cells that hold a star.
fn crowd(g: &Galaxy, p: V3) -> f64 {
    let a = (p.x * p.x + p.z * p.z).sqrt();
    if g.form == Form::Elliptic { return (1.2 - 1.1 * p.len()).clamp(0.0, 0.95) }
    let thick = 0.35 * g.bulge * m::exp(-a * 9.0) + g.thick * (0.5 + a);
    let q = p.y / thick;
    m::exp(-0.5 * q * q) * (1.0 - inf_core::smoothstep(0.85, 1.15, a)) * 0.92
}
/// Every star of size class `k` within `reach` cells of a point.
pub fn near(g: &Galaxy, k: u8, p: V3, t: f64, reach: i32, mut f: impl FnMut(Point)) {
    let c = StarId::around(g, k, p, t);
    for x in -reach..=reach { for y in -reach..=reach { for z in -reach..=reach {
        if let Some(s) = (StarId { k, x: c.x + x, y: c.y + y, z: c.z + z }).point(g, t) { f(s) }
    } } }
}
/// The star closest to a point among those of about the given size class.
pub fn nearest(g: &Galaxy, k: u8, p: V3, t: f64) -> Option<Point> {
    for reach in [1, 3, 6] { let mut best: Option<(f64, Point)> = None; near(g, k, p, t, reach, |s| { let d = (s.pos - p).len2(); if best.as_ref().is_none_or(|b| d < b.0) { best = Some((d, s)) } }); if let Some(b) = best { return Some(b.1) } }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Rules;
    #[test] fn a_star_stays_the_same_star() {
        let g = Galaxy::new(11, &Rules::home());
        let p = v3(0.4, 0.0, 0.2);
        let s = nearest(&g, 3, p, 0.0).expect("the disc is full of stars");
        assert_eq!(s.id.place(&g, 0.0), Some(s.pos));
        // Seen again later, somewhere else along its orbit, found from its new place.
        let q = s.id.place(&g, 0.7).unwrap();
        assert!((q.len() - s.pos.len()).abs() < 1e-12 && (q - s.pos).len() > 1e-3);
        assert_eq!(nearest(&g, 3, q, 0.7).unwrap().id, s.id);
        let y = System::new(s.id.seed(&g), &Rules::home());
        let lum: f64 = y.stars.iter().map(|s| s.lum).sum();
        assert!((y.stars[0].temp - s.temp).abs() < 1.0 && lum >= s.lum * 0.999, "what is seen from afar is what is there");
    }
    #[test] fn large_cells_hold_bright_stars() {
        let g = Galaxy::new(4, &Rules::home());
        let mean = |k| { let (mut n, mut l) = (0, 0.0); near(&g, k, v3(0.3, 0.0, 0.0), 0.0, 3, |s| { n += 1; l += m::ln(s.lum.max(1e-4)) }); assert!(n > 20); l / n as f64 };
        assert!(mean(8) > mean(0) + 1.5);
        // Far outside the disc there is nothing.
        assert!(nearest(&g, 2, v3(0.3, 0.9, 0.0), 0.0).is_none());
    }
}
