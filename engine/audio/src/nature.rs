//! What a place sounds like when nobody speaks: wind, leaves, waves, and small things that sing at
//! night. All of it is noise and a few tones, shaped by the weather that really is there.

use inf_core::codec_struct;

/// How strong each of them is, 0 … 1. In a vacuum all are nought.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Nature { pub wind: f32, pub leaves: f32, pub waves: f32, /** Singers in the grass, and how often a second they strike: the warmer, the faster. */ pub grass: f32, pub beat: f32 }
codec_struct!(Nature { wind, leaves, waves, grass, beat });

#[derive(Clone, Copy, Default)]
struct Pink { low: [f32; 3] }
impl Pink { #[inline] fn next(&mut self, w: f32) -> f32 { let l = &mut self.low; l[0] += (w - l[0]) * 0.33; l[1] += (w - l[1]) * 0.055; l[2] += (w - l[2]) * 0.008; 0.25 * w + 0.5 * l[0] + 1.2 * l[1] + 3.0 * l[2] } }
#[derive(Clone, Copy, Default)]
struct Singer { phase: f32, pitch: f32, at: f32, slow: f32, pan: f32 }
pub struct Weather { now: Nature, want: Nature, seed: u32, t: f32, gust: [f32; 2], goal: f32, wait: f32, pink: [Pink; 2], band: [[f32; 2]; 2], leaf: [f32; 2], swell: [f32; 2], sea: [f32; 2], singers: [Singer; 5] }
impl Weather {
    pub fn new() -> Weather {
        let s = |i: f32| Singer { phase: 0.0, pitch: 3300.0 + 420.0 * i + 90.0 * i * i, at: 0.37 * i, slow: 0.82 + 0.09 * i, pan: [-0.8, 0.5, -0.2, 0.9, 0.1][i as usize] };
        Weather { now: Nature::default(), want: Nature::default(), seed: 0x9e37, t: 0.0, gust: [0.4; 2], goal: 0.4, wait: 0.0, pink: Default::default(), band: Default::default(), leaf: [0.0; 2], swell: [0.0, 0.31], sea: [0.0; 2], singers: core::array::from_fn(|i| s(i as f32)) }
    }
    pub fn set(&mut self, n: Nature) { let ok = |v: f32, hi: f32| if v.is_finite() { v.clamp(0.0, hi) } else { 0.0 }; self.want = Nature { wind: ok(n.wind, 1.0), leaves: ok(n.leaves, 1.0), waves: ok(n.waves, 1.0), grass: ok(n.grass, 1.0), beat: ok(n.beat, 12.0) } }
    fn white(&mut self) -> f32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; (self.seed as i32) as f32 / 2_147_483_648.0 }
    pub fn silent(&self) -> bool { let n = &self.now; n.wind + n.leaves + n.waves + n.grass < 1e-3 && { let n = &self.want; n.wind + n.leaves + n.waves + n.grass < 1e-3 } }
    /// Once for every block of samples.
    pub fn step(&mut self, dt: f32) {
        let k = 1.0 - (-dt / 0.8).exp();
        for (a, b) in [(&mut self.now.wind, self.want.wind), (&mut self.now.leaves, self.want.leaves), (&mut self.now.waves, self.want.waves), (&mut self.now.grass, self.want.grass), (&mut self.now.beat, self.want.beat)] { *a += (b - *a) * k }
        self.t += dt;
        self.wait -= dt;
        if self.wait < 0.0 { let (a, b) = (self.white().abs(), self.white().abs()); self.goal = 0.18 + 0.82 * a * a; self.wait = 1.5 + 5.0 * b }
        let k = 1.0 - (-dt / 1.6).exp();
        self.gust[0] += (self.goal - self.gust[0]) * k;
        self.gust[1] += (self.gust[0] - self.gust[1]) * k;
        // Waves roll in one after another, no two alike.
        for (i, s) in self.swell.iter_mut().enumerate() { *s = (*s + dt / (7.3 + 3.1 * i as f32)).fract() }
    }
    #[inline] pub fn next(&mut self, dt: f32) -> [f32; 2] {
        let n = self.now;
        let g = self.gust[1];
        let mut o = [0.0; 2];
        for c in 0..2 {
            let w = self.white();
            let p = self.pink[c].next(w);
            // Wind: a band that opens as the gust grows.
            let f = 0.012 + 0.05 * g * g;
            let b = &mut self.band[c];
            b[0] += f * b[1];
            let high = p - b[0] - 0.75 * b[1];
            b[1] += f * high;
            o[c] += b[0] * n.wind * (0.25 + g) * 0.34;
            // Leaves answer the gusts, all of them a little differently.
            self.leaf[c] += (w - self.leaf[c]) * 0.30;
            o[c] += (w - self.leaf[c]) * n.leaves * g * g * 0.10;
            // Surf: it rises, breaks, and hisses back.
            if n.waves > 1e-3 {
                let mut a = 0.0;
                for s in self.swell { let x = s; a += if x < 0.35 { let q = x / 0.35; q * q * q } else { (-(x - 0.35) * 5.5).exp() } }
                self.sea[c] += (p - self.sea[c]) * (0.05 + 0.22 * (a * 0.5).min(1.0));
                o[c] += self.sea[c] * n.waves * (0.10 + a) * 0.16;
            }
        }
        if n.grass > 1e-3 {
            for s in &mut self.singers {
                s.at += dt * n.beat * s.slow / 3.0;
                if s.at >= 1.0 { s.at -= 1.0 }
                // Three strokes of the wing, then a pause.
                let x = s.at * 5.0;
                if x < 3.0 {
                    let q = x.fract();
                    s.phase = (s.phase + s.pitch * dt).fract();
                    let v = (std::f32::consts::TAU * s.phase).sin() * (4.0 * q * (1.0 - q)).powi(2) * n.grass * 0.012;
                    o[0] += v * (1.0 - 0.7 * s.pan.max(0.0));
                    o[1] += v * (1.0 + 0.7 * s.pan.min(0.0));
                }
            }
        }
        o
    }
}
impl Default for Weather { fn default() -> Self { Weather::new() } }
