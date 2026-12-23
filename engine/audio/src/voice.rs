//! Short sounds: struck, breathed, torn.

use crate::{Hit, Sine};
use inf_core::{Rng, codec_enum};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The interface: a touch, a choice, a refusal.
    Tick, Choose, Deny,
    Step, Land, Stone, Metal, Glass, Shatter, Bell,
    Grab, Drop, Throw, Plate, Release, Door, Lever,
    Sew, Unsew, Cross, Turn, Arrive, Vanish, Paradox, Fall, Goal, Star, Boom,
}
impl Kind { pub const ALL: &'static [Kind] = &[Kind::Tick, Kind::Choose, Kind::Deny, Kind::Step, Kind::Land, Kind::Stone, Kind::Metal, Kind::Glass, Kind::Shatter, Kind::Bell, Kind::Grab, Kind::Drop, Kind::Throw, Kind::Plate, Kind::Release, Kind::Door, Kind::Lever, Kind::Sew, Kind::Unsew, Kind::Cross, Kind::Turn, Kind::Arrive, Kind::Vanish, Kind::Paradox, Kind::Fall, Kind::Goal, Kind::Star, Kind::Boom]; }
codec_enum!(Kind);

/// Ratios of the partials of a free bar, a clamped plate and a bowl.
const BAR: [f32; 6] = [1.0, 2.756, 5.404, 8.933, 13.344, 18.64];
const PLATE: [f32; 6] = [1.0, 2.08, 3.41, 3.89, 5.00, 5.95];
const BOWL: [f32; 6] = [1.0, 2.71, 5.17, 8.14, 11.5, 15.2];
/// Pure intervals.
const PURE: [f32; 6] = [1.0, 1.5, 2.0, 2.5, 3.0, 4.0];

#[derive(Clone, Copy, Default)]
struct Partial { freq: f32, amp: f32, fall: f32, phase: f32, wait: f32 }
pub struct Voice { parts: [Partial; 8], n: usize, noise: Noise, bend: f32, t: f32, life: f32, pan: f32, send: f32, rise: f32, seed: u32 }
#[derive(Clone, Copy, Default)]
struct Noise { amp: f32, fall: f32, /** Band: centre in hertz at the start and at the end. */ from: f32, to: f32, q: f32, low: f32, band: f32 }

struct Make<'a> { v: Voice, g: f32, p: f32, r: &'a mut Rng }
impl Make<'_> {
    /// Struck: partials, base frequency, seconds until the lowest has faded, how dull it is.
    fn strike(&mut self, set: &[f32; 6], base: f32, ring: f32, dull: f32, amp: f32) -> &mut Self {
        for (i, r) in set.iter().enumerate() {
            let k = self.v.n;
            if k >= 8 { break }
            let f = base * self.p * r * (1.0 + 0.004 * self.r.gauss() as f32);
            if f > 9000.0 { continue }
            self.v.parts[k] = Partial { freq: f, amp: amp * self.g * (-(i as f32) * dull).exp() / (1.0 + i as f32 * 0.4), fall: 6.9 / (ring / (1.0 + i as f32 * (0.35 + dull))), phase: 0.0, wait: 0.0 };
            self.v.n += 1;
            self.v.life = self.v.life.max(ring);
        }
        self
    }
    /// Single tones one after another: ratio, delay, seconds.
    fn notes(&mut self, base: f32, list: &[(f32, f32, f32)], amp: f32) -> &mut Self {
        for (r, wait, ring) in list {
            let k = self.v.n;
            if k >= 8 { break }
            self.v.parts[k] = Partial { freq: base * self.p * r, amp: amp * self.g, fall: 6.9 / ring, phase: 0.0, wait: *wait };
            self.v.n += 1;
            self.v.life = self.v.life.max(wait + ring);
        }
        self
    }
    fn air(&mut self, amp: f32, from: f32, to: f32, secs: f32, q: f32) -> &mut Self { self.v.noise = Noise { amp: amp * self.g, fall: 6.9 / secs, from: from * self.p, to: to * self.p, q, low: 0.0, band: 0.0 }; self.v.life = self.v.life.max(secs); self }
    fn bend(&mut self, b: f32) -> &mut Self { self.v.bend = b; self }
    fn rise(&mut self, s: f32) -> &mut Self { self.v.rise = s; self }
    fn send(&mut self, s: f32) -> &mut Self { self.v.send = s; self }
}

impl Voice {
    pub fn new(h: Hit, rate: f32, r: &mut Rng) -> Voice {
        let seed = r.next_u32() | 1;
        let mut m = Make { v: Voice { parts: Default::default(), n: 0, noise: Noise::default(), bend: 0.0, t: 0.0, life: 0.0, pan: h.pan, send: 0.35, rise: 0.001, seed }, g: h.gain, p: h.pitch, r };
        let j = 1.0 + 0.05 * m.r.gauss() as f32;
        match h.kind {
            Kind::Tick => m.strike(&BAR, 1100.0, 0.10, 0.9, 0.10).send(0.2),
            Kind::Choose => m.notes(523.0, &[(1.0, 0.0, 0.7), (1.5, 0.06, 0.9), (2.0, 0.0, 0.3)], 0.10).send(0.7),
            Kind::Deny => m.notes(170.0, &[(1.0, 0.0, 0.25), (1.07, 0.0, 0.25)], 0.16).air(0.05, 400.0, 200.0, 0.12, 0.8),
            Kind::Step => m.air(0.30, 420.0 * j, 160.0, 0.09, 0.6).strike(&PLATE, 72.0 * j, 0.10, 1.2, 0.18).send(0.25),
            Kind::Land => m.air(0.40, 300.0, 90.0, 0.20, 0.5).strike(&PLATE, 55.0, 0.25, 1.0, 0.45),
            Kind::Stone => m.air(0.20, 900.0 * j, 300.0, 0.06, 0.5).strike(&PLATE, 190.0 * j, 0.22, 0.8, 0.35),
            Kind::Metal => m.strike(&BAR, 310.0 * j, 1.6, 0.35, 0.22).air(0.08, 2500.0, 900.0, 0.03, 0.6).send(0.5),
            Kind::Glass => m.strike(&BOWL, 1250.0 * j, 1.2, 0.3, 0.12).send(0.6),
            Kind::Shatter => { let l: Vec<(f32, f32, f32)> = (0..8).map(|i| (m.r.range(0.7, 3.2) as f32, i as f32 * 0.035 + m.r.range(0.0, 0.05) as f32, m.r.range(0.15, 0.7) as f32)).collect(); m.notes(1400.0, &l, 0.10).air(0.45, 5200.0, 1500.0, 0.35, 0.4).send(0.6) }
            Kind::Bell => m.strike(&BOWL, 262.0, 4.5, 0.4, 0.22).send(0.8),
            Kind::Grab => m.notes(330.0, &[(1.0, 0.0, 0.35), (1.335, 0.03, 0.4)], 0.09).air(0.06, 800.0, 1600.0, 0.10, 0.6),
            Kind::Drop => m.notes(330.0, &[(1.335, 0.0, 0.3), (1.0, 0.04, 0.35)], 0.07),
            Kind::Throw => m.air(0.25, 500.0, 1800.0, 0.28, 0.7),
            Kind::Plate => m.strike(&PLATE, 98.0, 0.9, 0.7, 0.35).notes(392.0, &[(1.0, 0.07, 1.4), (1.5, 0.12, 1.6)], 0.07).send(0.5),
            Kind::Release => m.strike(&PLATE, 82.0, 0.5, 0.9, 0.28).notes(294.0, &[(1.0, 0.03, 0.6)], 0.05),
            Kind::Door => m.air(0.30, 120.0, 210.0, 1.4, 0.5).rise(0.12).strike(&PLATE, 46.0, 1.2, 0.8, 0.30).send(0.6),
            Kind::Lever => m.strike(&BAR, 220.0, 0.5, 0.6, 0.28).air(0.20, 1500.0, 500.0, 0.05, 0.5),
            Kind::Sew => m.notes(196.0, &[(1.0, 0.0, 1.6), (1.5, 0.07, 1.7), (2.0, 0.14, 1.8), (3.0, 0.21, 1.9), (4.5, 0.28, 1.6)], 0.09).air(0.10, 300.0, 2600.0, 0.6, 0.8).send(0.9),
            Kind::Unsew => m.notes(196.0, &[(3.0, 0.0, 0.8), (2.0, 0.07, 0.8), (1.5, 0.14, 0.9), (1.0, 0.21, 1.2)], 0.08).air(0.10, 2600.0, 260.0, 0.5, 0.8).send(0.8),
            Kind::Cross => m.air(0.22, 260.0, 900.0, 0.5, 0.75).rise(0.05).notes(110.0, &[(1.0, 0.0, 0.9), (1.5, 0.0, 0.9)], 0.10).bend(0.5).send(0.9),
            Kind::Turn => m.notes(147.0, &[(1.0, 0.0, 0.8), (1.414, 0.0, 0.9), (2.0, 0.0, 0.7)], 0.09).bend(0.35).send(0.9),
            Kind::Arrive => m.notes(247.0, &[(1.0, 0.0, 1.8), (1.25, 0.05, 1.8), (1.875, 0.1, 1.8)], 0.09).rise(0.25).send(1.0),
            Kind::Vanish => m.notes(247.0, &[(1.875, 0.0, 0.9), (1.25, 0.05, 0.9), (1.0, 0.1, 1.0)], 0.08).bend(-0.4).send(1.0),
            Kind::Paradox => m.notes(83.0, &[(1.0, 0.0, 2.2), (1.0595, 0.0, 2.2), (2.83, 0.1, 1.4), (3.0, 0.1, 1.4), (5.9, 0.0, 0.7)], 0.14).bend(-0.25).air(0.25, 3000.0, 120.0, 1.2, 0.8).send(1.0),
            Kind::Fall => m.air(0.35, 1400.0, 100.0, 0.9, 0.7).notes(98.0, &[(1.0, 0.0, 1.0)], 0.12).bend(-0.8).send(0.8),
            Kind::Goal => m.notes(262.0, &[(1.0, 0.0, 3.6), (1.25, 0.12, 3.6), (1.5, 0.24, 3.8), (2.0, 0.40, 4.2), (2.5, 0.62, 4.2), (3.0, 0.86, 4.4), (4.0, 1.15, 4.6)], 0.10).send(1.0),
            Kind::Star => m.notes(660.0, &[(1.0, 0.0, 1.8), (2.0, 0.0, 1.0), (3.01, 0.0, 0.6)], 0.07).send(1.0),
            Kind::Boom => m.strike(&PURE, 38.0, 2.6, 0.9, 0.6).air(0.55, 500.0, 40.0, 2.0, 0.4).bend(-0.3).send(0.9),
        };
        let mut v = m.v;
        // Nothing above what the device can play.
        for p in &mut v.parts[..v.n] { if p.freq > rate * 0.42 { p.amp = 0.0 } }
        v
    }
    pub fn pan(&self) -> f32 { self.pan }
    pub fn left(&self) -> f32 { self.life - self.t }
    /// The next sample, and how much of it goes to the room.
    #[inline] pub fn next(&mut self, s: &Sine, dt: f32) -> (f32, f32) {
        self.t += dt;
        let t = self.t;
        let mut o = 0.0;
        let bend = 1.0 + self.bend * (1.0 - (-t * 3.0).exp());
        for p in &mut self.parts[..self.n] {
            if t < p.wait { continue }
            p.phase = (p.phase + p.freq * bend * dt).fract();
            let on = ((t - p.wait) / self.rise).min(1.0);
            o += s.at(p.phase) * p.amp * on;
            p.amp -= p.amp * p.fall * dt;
        }
        let z = &mut self.noise;
        if z.amp > 1e-5 {
            self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5;
            let w = (self.seed as i32) as f32 / 2_147_483_648.0;
            let k = 1.0 - (-t * z.fall * 0.5).exp();
            let f = (std::f32::consts::TAU * (z.from + (z.to - z.from) * k) * dt).min(0.9);
            // State-variable filter.
            z.low += f * z.band;
            let high = w - z.low - (1.4 - z.q) * z.band;
            z.band += f * high;
            o += z.band * z.amp * (t / self.rise.max(0.002)).min(1.0);
            z.amp -= z.amp * z.fall * dt;
        }
        // Fade the last bit, so that nothing ends with a click.
        (o * ((self.life - t) * 40.0).clamp(0.0, 1.0), self.send)
    }
}
