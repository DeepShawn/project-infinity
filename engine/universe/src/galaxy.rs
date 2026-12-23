//! Galaxies as density waves.
//!
//! Arms are not made of a fixed set of stars. Every star runs on its own slightly squashed orbit,
//! and the orbits are turned a little more the farther out they lie, so that they crowd together
//! along a spiral. Stars pass through the crowd and leave it again. The formula has a closed form
//! and is evaluated per vertex on the GPU; [`Galaxy::place`] is the same formula for the CPU.

use crate::{names, rules::Rules};
use inf_core::{Rng, V3, hash::seed, lerp, m, smoothstep, v3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form { Spiral, Barred, Elliptic, Irregular, Ring }

/// One light source. Lengths are in galactic radii, angles in radians.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Mote {
    /// Semi-major axis of the orbit and its height above the disc.
    pub a: f32, pub h: f32,
    /// Phase along the orbit at t = 0, and orbital speed in radians per unit time.
    pub phase: f32, pub speed: f32,
    /// Temperature in kelvin and relative brightness.
    pub temp: f32, pub lum: f32,
    /// Radius of the sprite; negative for dark dust.
    pub size: f32,
    /// Axis ratio of the orbit.
    pub squash: f32,
}

#[derive(Clone, Debug)]
pub struct Galaxy {
    pub seed: u64, pub name: String, pub form: Form,
    /// Radius of the disc in light years.
    pub radius: f64,
    pub twist: f64, pub squash: f64, pub bulge: f64, pub thick: f64, pub gas: f64,
    /// Mass of the central black hole in suns.
    pub hole: f64,
    pub tilt: V3,
}
impl Galaxy {
    pub fn new(sd: u64, rules: &Rules) -> Galaxy {
        let mut r = Rng::new(sd ^ 0x6a1);
        let form = [Form::Spiral, Form::Barred, Form::Elliptic, Form::Irregular, Form::Ring][r.weighted(&[0.45, 0.25, 0.14, 0.08, 0.08])];
        let radius = 50_000.0 * m::exp(0.45 * r.gauss()).clamp(0.3, 3.5);
        Galaxy {
            seed: sd, name: names::galaxy(sd), form, radius,
            twist: r.range(4.2, 7.0) * if r.chance(0.5) { 1.0 } else { -1.0 } * rules.twist,
            squash: match form { Form::Barred => r.range(0.6, 0.7), Form::Elliptic => r.range(0.75, 0.95), _ => r.range(0.74, 0.84) },
            bulge: match form { Form::Elliptic => 0.95, Form::Irregular => 0.05, _ => r.range(0.14, 0.26) },
            thick: match form { Form::Elliptic => 0.55, Form::Irregular => 0.12, _ => 0.02 },
            gas: match form { Form::Elliptic => 0.03, Form::Irregular => 0.9, _ => r.range(0.5, 0.9) },
            hole: 4.0e6 * m::exp(1.2 * r.gauss()),
            tilt: r.unit3(),
        }
    }
    /// How far the orbit of size `a` is turned.
    #[inline] pub fn turn(&self, a: f64) -> f64 { match self.form { Form::Barred => self.twist * (a - 0.32).max(0.0) * 1.35, Form::Spiral => self.twist * a, Form::Ring => 0.6 * self.twist * a, _ => 0.0 } }
    /// Position in galactic radii at time `t` (one unit is about ten million years).
    pub fn place(&self, s: &Mote, t: f64) -> V3 {
        let (sn, c) = m::sincos(s.phase as f64 + s.speed as f64 * t);
        let (x, y) = (s.a as f64 * c, s.a as f64 * s.squash as f64 * sn);
        let (ts, tc) = m::sincos(self.turn(s.a as f64));
        v3(x * tc - y * ts, s.h as f64, x * ts + y * tc)
    }
    fn mote(&self, r: &mut Rng) -> Mote {
        let core = r.chance(self.bulge);
        let a = if core { (0.5 * m::pow(r.f64(), 1.9) + 0.004) * if self.form == Form::Elliptic { 2.0 } else { 0.62 } } else if self.form == Form::Ring && r.chance(0.75) { 0.72 + 0.09 * r.gauss() } else { let e = -0.30 * m::ln(1.0 - 0.965 * r.f64()); e.max(0.02) };
        let a = a.clamp(0.003, 1.15);
        let round = smoothstep(0.02, 0.3, a);
        let squash = if core && self.form != Form::Elliptic { lerp(0.96, self.squash, round) } else { lerp(self.squash, 0.97, smoothstep(0.75, 1.15, a)) };
        let up = if core { a * 0.55 * r.gauss() * if self.form == Form::Elliptic { 1.0 } else { 0.8 } * (1.0 - 0.5 * a) } else { self.thick * r.gauss() * (0.35 + a) };
        // A flat rotation curve, softened at the centre.
        let speed = 1.1 / (a * a + 0.0036).sqrt();
        Mote { a: a as f32, h: up as f32, phase: r.range(0.0, m::TAU) as f32, speed: speed as f32, temp: 0.0, lum: 0.0, size: 0.0, squash: squash as f32 }
    }
    /// Light gathered along `v` from the point `p`, both in the frame of the disc (y is its axis):
    /// the smooth part of what the painted sky shows. Used to choose its exposure.
    pub fn glow(&self, p: V3, v: V3) -> f64 {
        let round = if self.form == Form::Elliptic { 1.0 } else { 0.0 };
        let (mut t, mut sum) = (0.002, 0.0);
        while t < 2.4 {
            let dt = 0.005 + t * 0.12;
            let q = p + v * (t + dt * 0.5);
            let r = (q.x * q.x + q.z * q.z).sqrt();
            let disc = m::exp(-r * 3.1) * m::exp(-q.y.abs() / (self.thick * 0.62 * (0.6 + r))) * 2.4 * (1.0 - round);
            let core = v3(q.x, q.y * lerp(1.7, 1.1, round), q.z).len();
            sum += (disc + self.bulge * m::exp(-core * lerp(13.0, 5.0, round)) * lerp(9.0, 3.5, round)) * dt;
            t += dt;
        }
        sum
    }
    /// Factor that turns `glow` into brightness, as eyes would adapt to it: a dark sky with a band
    /// in it, wherever one stands.
    pub fn exposure(&self, p: V3) -> f64 {
        let mut r = Rng::new(7);
        let (mut mean, mut top) = (0.0, self.glow(p, -p.norm()));
        for _ in 0..48 { let g = self.glow(p, r.unit3()); mean += g / 48.0; top = top.max(g); }
        for i in 0..12 { let (s, c) = m::sincos(m::TAU * i as f64 / 12.0); top = top.max(self.glow(p, v3(c, 0.0, s))) }
        (0.17 / mean).min(1.2 / top)
    }
    /// Stars, gas and dust, in that order. Returns the motes and how many of each.
    pub fn motes(&self, stars: usize) -> (Vec<Mote>, [usize; 3]) {
        let mut r = Rng::new(self.seed ^ 0x307e);
        let mut v = Vec::with_capacity(stars * 5 / 4);
        for _ in 0..stars {
            let mut s = self.mote(&mut r);
            // Old yellow stars in the middle, young blue ones in the disc. Bright stars are rare.
            let young = smoothstep(0.08, 0.6, s.a as f64) * self.gas;
            let hot = r.chance(0.22 * young);
            s.temp = if hot { r.range(9000.0, 22000.0) } else { r.range(3200.0, 6200.0) } as f32;
            s.lum = ((if hot { 2.6 } else { 1.0 }) * (0.25 + 0.6 * m::pow(r.f64(), 6.0) * 6.0)) as f32;
            s.size = 0.0;
            v.push(s);
        }
        // Clouds follow the arms more strictly than stars do.
        let clouds = (stars as f64 * 0.045 * self.gas) as usize + stars / 200;
        for _ in 0..clouds {
            let mut s = self.mote(&mut r);
            let pink = r.chance(0.12) && s.a > 0.15;
            s.temp = if pink { -1.0 } else { lerp(4600.0, 9800.0, smoothstep(0.05, 0.6, s.a as f64)) as f32 };
            s.lum = r.range(0.25, 1.0) as f32 * if pink { 1.6 } else { 1.0 };
            s.size = if pink { r.range(0.008, 0.022) } else { r.range(0.04, 0.13) } as f32;
            s.h *= 0.4;
            v.push(s);
        }
        let dust = if self.form == Form::Elliptic { 0 } else { clouds / 2 };
        for _ in 0..dust {
            let mut s = self.mote(&mut r);
            s.a = s.a.max(0.12);
            // Lanes lie along the inner edge of an arm: a little ahead in phase.
            let q = if r.chance(0.5) { 0.0 } else { m::PI };
            s.phase = (q + 0.5 * r.gauss() - 0.25) as f32;
            s.speed = 0.0;
            s.lum = r.range(0.2, 0.8) as f32;
            s.size = -(r.range(0.018, 0.06) as f32);
            s.h *= 0.25;
            v.push(s);
        }
        (v, [stars, clouds, dust])
    }
    /// The `i`-th charted star system: a mote of its own, with the seed of what orbits there.
    pub fn system(&self, i: u32) -> (Mote, u64) {
        let sd = seed(self.seed ^ 0x5751, i as u64);
        let mut r = Rng::new(sd);
        let mut s = loop { let s = self.mote(&mut r); if s.a > 0.12 && s.a < 0.95 && s.h.abs() < 0.05 { break s } };
        s.temp = 0.0;
        s.lum = 1.0;
        (s, sd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn home(sd: u64) -> Galaxy { Galaxy::new(sd, &Rules::home()) }
    #[test] fn arms_are_waves_not_bodies() {
        // Stars move through the pattern: after a while everyone is elsewhere, the shape is not.
        let g = (0..).map(home).find(|g| g.form == Form::Spiral).unwrap();
        let (v, n) = g.motes(30_000);
        let map = |t: f64| { let mut h = vec![0.0f64; 24 * 8]; for s in &v[..n[0]] { let p = g.place(s, t); let r = m::sqrt(p.x * p.x + p.z * p.z); if (0.2..0.8).contains(&r) { let a = (m::atan2(p.z, p.x) / m::TAU + 0.5) * 23.999; h[((r - 0.2) / 0.6 * 7.999) as usize * 24 + a as usize] += 1.0 } } h };
        let (a, b) = (map(0.0), map(9.0));
        let cor = |x: &[f64], y: &[f64]| { let mut s = 0.0; for (x, y) in x.chunks(24).zip(y.chunks(24)) { let (mx, my) = (x.iter().sum::<f64>() / 24.0, y.iter().sum::<f64>() / 24.0); let (mut c, mut vx, mut vy) = (0.0, 0.0, 0.0); for (x, y) in x.iter().zip(y) { c += (x - mx) * (y - my); vx += (x - mx) * (x - mx); vy += (y - my) * (y - my) } s += c / (vx * vy).sqrt() / 8.0 } s };
        assert!(cor(&a, &b) > 0.5, "pattern persists: {}", cor(&a, &b));
        let moved = v[..n[0]].iter().filter(|s| (g.place(s, 0.0) - g.place(s, 9.0)).len() > 0.1 * s.a as f64).count();
        assert!(moved * 10 > n[0] * 9);
    }
    #[test] fn the_sky_from_inside_is_a_band() {
        for sd in 0..40 {
            let g = home(sd);
            let p = v3(0.45, 0.0, 0.1);
            let k = g.exposure(p);
            let (centre, pole) = (g.glow(p, -p.norm()) * k, g.glow(p, V3::Y) * k);
            assert!(centre <= 1.2001 && centre > 0.08, "{:?} {centre}", g.form);
            if matches!(g.form, Form::Spiral | Form::Barred) { assert!(centre > pole * 6.0, "{sd}: {centre} {pole}") }
        }
    }
    #[test] fn systems_are_charted_inside_the_disc_and_repeat() {
        for sd in 0..12 { let g = home(sd); for i in 0..20 { let (s, k) = g.system(i); assert_eq!(k, g.system(i).1); let p = g.place(&s, 3.0); assert!(p.len() < 1.05 && p.is_finite()) } }
    }
}
