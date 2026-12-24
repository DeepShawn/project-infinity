//! Voices of animals: pulses of a glottis, coloured by the resonances of the tube above it. How
//! long that tube is follows from the body, so nobody has to say how a kind of animal sounds.

use inf_core::codec_struct;

/// One call as it leaves the throat, and where it comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Call {
    /// Pulses per second at the start; how many octaves the pitch climbs to the middle and has climbed at the end.
    pub pitch: f32, pub peak: f32, pub end: f32,
    /// Hertz of the lowest resonance: the speed of sound over four lengths of the tube.
    pub tube: f32,
    /// How often it is repeated, seconds of each part and between them.
    pub parts: u8, pub long: f32, pub gap: f32,
    /// 0 a clear note, 1 a growl. And how much of it is only breath.
    pub rough: f32, pub breath: f32, /** Wavering, in octaves. */ pub waver: f32,
    /// Loudness here, from left −1 to right 1, and metres away.
    pub gain: f32, pub pan: f32, pub far: f32,
}
codec_struct!(Call { pitch, peak, end, tube, parts, long, gap, rough, breath, waver, gain, pan, far });
impl Call {
    pub(crate) fn sane(self) -> Call {
        let ok = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        Call {
            pitch: ok(self.pitch, 12.0, 7000.0), peak: ok(self.peak, -2.0, 2.0), end: ok(self.end, -2.0, 2.0), tube: ok(self.tube, 20.0, 6000.0), parts: self.parts.clamp(1, 12), long: ok(self.long, 0.02, 4.0), gap: ok(self.gap, 0.0, 2.0),
            rough: ok(self.rough, 0.0, 1.0), breath: ok(self.breath, 0.0, 1.0), waver: ok(self.waver, 0.0, 0.5), gain: ok(self.gain, 0.0, 1.5), pan: ok(self.pan, -1.0, 1.0), far: ok(self.far, 0.0, 5000.0),
        }
    }
}
/// A resonance: two poles close to the unit circle.
#[derive(Clone, Copy, Default)]
struct Ring { a: f32, b: f32, c: f32, y: [f32; 2] }
impl Ring {
    fn new(f: f32, wide: f32, dt: f32) -> Ring {
        let r = (-std::f32::consts::PI * wide * dt).exp();
        let w = (std::f32::consts::TAU * f * dt).min(3.0);
        Ring { a: (1.0 - r) * (1.0 - 2.0 * r * (2.0 * w).cos() + r * r).max(0.0).sqrt(), b: 2.0 * r * w.cos(), c: -r * r, y: [0.0; 2] }
    }
    #[inline] fn next(&mut self, x: f32) -> f32 { let y = self.a * x + self.b * self.y[0] + self.c * self.y[1]; self.y = [y, self.y[0]]; y }
}
const EARS: usize = 64;
pub struct Throat { c: Call, t: f32, phase: f32, slow: f32, seed: u32, rings: [Ring; 4], low: f32, cut: f32, line: [f32; EARS], at: usize, late: [usize; 2], loud: [f32; 2], send: f32 }
impl Throat {
    pub fn new(c: Call, rate: f32, seed: u32) -> Throat {
        let c = c.sane();
        let dt = 1.0 / rate;
        // A tube closed at one end rings at odd multiples of its lowest note.
        let rings = [1.0, 3.0, 5.0, 7.0].map(|k: f32| { let f = (c.tube * k * (1.0 + 0.03 * k)).min(rate * 0.42); Ring::new(f, 50.0 + 0.09 * f, dt) });
        // Air swallows high tones first, and the farther ear hears later.
        let cut = 1.0 - (-std::f32::consts::TAU * (11_000.0 / (1.0 + c.far / 45.0)) * dt).exp();
        let lag = |p: f32| ((p.max(0.0) * 0.00066 * rate) as usize).min(EARS - 1);
        Throat { c, t: 0.0, phase: 0.0, slow: 0.0, seed: seed | 1, rings, low: 0.0, cut, line: [0.0; EARS], at: 0, late: [lag(c.pan), lag(-c.pan)], loud: [1.0 - 0.62 * c.pan.max(0.0), 1.0 - 0.62 * (-c.pan).max(0.0)], send: 0.25 + 0.6 * (c.far / 120.0).min(1.0) }
    }
    fn whole(&self) -> f32 { self.c.parts as f32 * (self.c.long + self.c.gap) }
    pub fn left(&self) -> f32 { self.whole() + 0.05 - self.t }
    /// Next sample for each ear, and how much of it goes to the room.
    #[inline] pub fn next(&mut self, dt: f32) -> ([f32; 2], f32) {
        let c = &self.c;
        self.t += dt;
        let each = c.long + c.gap;
        let k = (self.t / each) as u32;
        let x = (self.t - k as f32 * each) / c.long;
        let mut s = 0.0;
        self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5;
        let w = (self.seed as i32) as f32 / 2_147_483_648.0;
        self.slow += (w - self.slow) * 0.004;
        if x < 1.0 && k < c.parts as u32 {
            // The breath swells quickly and fades slowly.
            let env = (x * 14.0).min(1.0) * (1.0 - x * x * x) * (1.0 - 0.35 * x);
            let turn = 4.0 * x * (1.0 - x) * (c.peak - 0.5 * c.end) + c.end * x + c.waver * (self.t * 38.0).sin() + self.slow * (0.6 + 6.0 * c.rough);
            let f = (c.pitch * turn.exp2()).min(0.24 / dt);
            let d = f * dt;
            let was = self.phase;
            self.phase += d;
            if self.phase >= 1.0 { self.phase -= 1.0 }
            // A saw whose jump is rounded off, so that it does not fold back as false tones.
            let p = self.phase;
            let mut v = 1.0 - 2.0 * p;
            if p < d { let q = p / d; v += 2.0 * q - q * q - 1.0 } else if p > 1.0 - d { let q = (p - 1.0) / d; v += q * q + 2.0 * q + 1.0 }
            // Folds that slap: every other pulse is weaker, and the whole flutters.
            let half = if was > p { 1.0 } else { 0.0 };
            let growl = 1.0 - c.rough * (0.5 + 0.5 * (self.t * 173.0 + 5.0 * self.slow).sin()) * 0.8 - 0.1 * half;
            s = env * (v * growl * (1.0 - 0.8 * c.breath) + w * (0.10 + 1.6 * c.breath + 0.4 * c.rough));
        }
        let mut o = 0.05 * s;
        for (i, r) in self.rings.iter_mut().enumerate() { o += r.next(s) * [1.0, 0.8, 0.5, 0.3][i] }
        self.low += (o * 2.6 - self.low) * self.cut;
        self.line[self.at] = self.low * c.gain;
        let ear = |i: usize| self.line[(self.at + EARS - self.late[i]) % EARS] * self.loud[i];
        let out = [ear(0), ear(1)];
        self.at = (self.at + 1) % EARS;
        let k = (self.left() * 40.0).clamp(0.0, 1.0);
        (out.map(|v| v * k), self.send)
    }
}
