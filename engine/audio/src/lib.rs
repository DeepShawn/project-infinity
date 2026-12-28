//! Sound without samples. The game sends [`Cmd`]s; [`Synth::render`] fills buffers on whatever
//! thread the platform plays sound from (an AudioWorklet on the web, cpal elsewhere).
//!
//! * Things that are struck are sums of decaying partials whose ratios are those of real bars,
//!   plates and bowls.
//! * Diving through scales is a Shepard glide: it descends for ever, as the scales do.
//! * Rewinding plays the last seconds that were really heard, backwards.
//! * Animals speak through a tube as long as their necks, and the weather makes the noise it would.

mod arrival;
mod monitor;
pub use monitor::Hydrophones;
mod nature;
pub use arrival::{PATHS,Strike,Tap,ear_delay};
mod room;
mod throat;
mod voice;
pub use {nature::Nature, throat::Call, voice::Kind};
use inf_core::{Codec, DecodeError, Reader, Rng, Writer, codec_struct};
use {nature::Weather, room::Room, throat::Throat, voice::Voice};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit { pub kind: Kind, pub gain: f32, /** −1 left … 1 right. */ pub pan: f32, /** 1 is the natural pitch. */ pub pitch: f32 }
codec_struct!(Hit { kind, gain, pan, pitch });
/// One held tone: a frequency in hertz, its loudness and direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone { pub freq: f32, pub gain: f32, pub pan: f32 }
codec_struct!(Tone { freq, gain, pan });

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Hit(Hit),
    /// Root note and colour of the background, and how loud it is.
    Pad { root: f32, scale: u8, bright: f32, gain: f32 },
    /// Position on the scale of lengths (in octaves) and loudness of the endless glide.
    Dive { at: f32, gain: f32 },
    /// Tones that go on until the next list, for instance one per planet.
    Choir(Vec<Tone>),
    /// 1 plays what was heard backwards, 0 returns to the present.
    Back(f32),
    /// Loudness of everything, and of the music alone.
    Level(f32, f32),
    /// How large the room sounds, 0..1.
    Space(f32),
    /// An animal raises its voice.
    Call(Call),
    /// Wind, leaves, waves and what sings at night.
    Nature(Nature),
    /// A single event with one or more geometric paths through a chamber.
    Strike(Strike),
    /// Discard sounds still in flight when leaving the chamber.
    CancelPending,
    /// Measured, aligned samples. The mixer plays both directions at 32×.
    Monitor(Box<Hydrophones>),
}
impl Cmd {
    pub fn transient(&self) -> bool { matches!(self, Self::Hit(_) | Self::Strike(_) | Self::Call(_) | Self::CancelPending | Self::Monitor(_)) }
}
impl Codec for Cmd {
    fn enc(&self, w: &mut Writer) {
        match self {
            Cmd::Hit(h) => { w.u8(0); h.enc(w) }
            Cmd::Pad { root, scale, bright, gain } => { w.u8(1); root.enc(w); scale.enc(w); bright.enc(w); gain.enc(w) }
            Cmd::Dive { at, gain } => { w.u8(2); at.enc(w); gain.enc(w) }
            Cmd::Choir(t) => { w.u8(3); t.enc(w) }
            Cmd::Back(v) => { w.u8(4); v.enc(w) }
            Cmd::Level(a, b) => { w.u8(5); a.enc(w); b.enc(w) }
            Cmd::Space(v) => { w.u8(6); v.enc(w) }
            Cmd::Call(c) => { w.u8(7); c.enc(w) }
            Cmd::Nature(n) => { w.u8(8); n.enc(w) }
            Cmd::Strike(s) => { w.u8(9); s.enc(w) }
            Cmd::CancelPending => w.u8(10),
            Cmd::Monitor(samples) => { w.u8(11); samples.enc(w) }
        }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        Ok(match r.u8()? {
            0 => Cmd::Hit(Codec::dec(r)?),
            1 => Cmd::Pad { root: Codec::dec(r)?, scale: Codec::dec(r)?, bright: Codec::dec(r)?, gain: Codec::dec(r)? },
            2 => Cmd::Dive { at: Codec::dec(r)?, gain: Codec::dec(r)? },
            3 => Cmd::Choir(Codec::dec(r)?),
            4 => Cmd::Back(Codec::dec(r)?),
            5 => Cmd::Level(Codec::dec(r)?, Codec::dec(r)?),
            6 => Cmd::Space(Codec::dec(r)?),
            7 => Cmd::Call(Codec::dec(r)?),
            8 => Cmd::Nature(Codec::dec(r)?),
            9 => Cmd::Strike(Codec::dec(r)?),
            10 => Cmd::CancelPending,
            11 => Cmd::Monitor(Box::new(Codec::dec(r)?)),
            _ => return Err(DecodeError::BadValue("声音")),
        })
    }
}

/// Steps of the scales the background chooses from, in cents.
const SCALES: [[f32; 7]; 6] = [
    [0.0, 204.0, 386.0, 702.0, 884.0, 1200.0, 1586.0],   // bright pentatonic, pure thirds
    [0.0, 316.0, 498.0, 702.0, 1018.0, 1200.0, 1516.0],  // dark pentatonic
    [0.0, 204.0, 590.0, 702.0, 1088.0, 1200.0, 1404.0],  // raised fourth, weightless
    [0.0, 112.0, 498.0, 702.0, 814.0, 1200.0, 1312.0],   // narrow seconds, uneasy
    [0.0, 702.0, 1200.0, 1902.0, 2400.0, 2786.0, 3102.0],// overtones only
    [0.0, 267.0, 498.0, 702.0, 969.0, 1200.0, 1467.0],   // sevenths of nature
];
const TABLE: usize = 2048;
/// A sine from a table: cheap enough for hundreds of partials on a phone.
pub(crate) struct Sine([f32; TABLE + 1]);
impl Sine {
    fn new() -> Sine { let mut t = [0.0; TABLE + 1]; for (i, v) in t.iter_mut().enumerate() { *v = inf_core::m::sin(i as f64 / TABLE as f64 * inf_core::m::TAU) as f32 } Sine(t) }
    /// `p` in turns, not negative.
    #[inline] pub fn at(&self, p: f32) -> f32 { let x = (p - p.floor()) * TABLE as f32; let i = (x as usize).min(TABLE - 1); let f = x - i as f32; self.0[i] + (self.0[i + 1] - self.0[i]) * f }
}
#[derive(Clone, Copy, Default)]
struct Drone { phase: [f32; 2], cents: f32, want: f32, gain: f32, goal: f32, pan: f32, wait: f32 }
#[derive(Clone, Copy, Default)]
struct Held { tone: [f32; 3], want: [f32; 3], phase: f32 }

pub struct Synth {
    rate: f32, sine: Sine, voices: Vec<arrival::Playing>, rng: Rng, room: Room,
    pad: [Drone; 6], root: f32, root_want: f32, scale: u8, bright: [f32; 2], pad_gain: [f32; 2], low: [f32; 4],
    dive: [f32; 2], dive_gain: [f32; 2], glide: [f32; 9],
    choir: Vec<Held>,
    level: [f32; 2], level_want: [f32; 2], space: [f32; 2],
    past: Vec<[f32; 2]>, head: usize, tail: f32, back: f32, back_want: f32,
    lim: f32,
    monitor: monitor::Monitor,
    throats: Vec<Throat>, weather: Weather,
}
const VOICES: usize = 40;
const THROATS: usize = 10;
impl Synth {
    pub fn new(rate: f32) -> Synth {
        let rate = rate.clamp(8000.0, 192_000.0);
        Synth {
            rate, sine: Sine::new(), voices: Vec::with_capacity(VOICES), rng: Rng::new(0x50f7), room: Room::new(rate),
            pad: [Drone::default(); 6], root: 55.0, root_want: 55.0, scale: 0, bright: [0.4; 2], pad_gain: [0.0; 2], low: [0.0; 4],
            dive: [0.0; 2], dive_gain: [0.0; 2], glide: [0.0; 9], choir: vec![], level: [0.0, 0.0], level_want: [0.8, 0.8], space: [0.5; 2],
            past: vec![[0.0; 2]; (rate * 8.0) as usize], head: 0, tail: 0.0, back: 0.0, back_want: 0.0, lim: 1.0,
            monitor: monitor::Monitor::new(),
            throats: Vec::with_capacity(THROATS), weather: Weather::new(),
        }
    }
    pub fn busy(&self) -> usize { self.voices.len() + self.throats.len() + usize::from(self.monitor.active()) }
    pub fn apply(&mut self, c: Cmd) {
        let ok = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        match c {
            Cmd::Hit(h) => self.instant(Hit { gain: ok(h.gain, 0.0, 2.0), pan: ok(h.pan, -1.0, 1.0), pitch: ok(h.pitch, 0.05, 16.0), ..h }),
            Cmd::Strike(s) => self.strike(s),
            Cmd::CancelPending => self.cancel_pending(),
            Cmd::Monitor(data) => { if self.back_want == 0. && self.level_want[0] > 0. { self.monitor.start(*data); } }
            Cmd::Pad { root, scale, bright, gain } => { self.root_want = ok(root, 20.0, 400.0); if scale != self.scale { self.scale = scale; for d in &mut self.pad { d.wait = 0.0 } } self.bright[1] = ok(bright, 0.0, 1.0); self.pad_gain[1] = ok(gain, 0.0, 1.0) }
            Cmd::Dive { at, gain } => { self.dive[1] = ok(at, -1e6, 1e6); self.dive_gain[1] = ok(gain, 0.0, 1.0) }
            Cmd::Choir(t) => {
                for (i, x) in t.iter().take(16).enumerate() { if i >= self.choir.len() { self.choir.push(Held { tone: [ok(x.freq, 20.0, 8000.0), 0.0, 0.0], ..Held::default() }) } self.choir[i].want = [ok(x.freq, 20.0, 8000.0), ok(x.gain, 0.0, 1.0), ok(x.pan, -1.0, 1.0)] }
                for h in self.choir.iter_mut().skip(t.len()) { h.want[1] = 0.0 }
            }
            Cmd::Back(v) => { let v = ok(v, 0.0, 1.0); if v > 0.0 && self.back_want == 0.0 { self.cancel_pending(); self.tail = 0.0 } self.back_want = v }
            Cmd::Level(a, b) => { if a <= 0. { self.cancel_pending() } self.level_want = [ok(a, 0.0, 1.0), ok(b, 0.0, 1.0)] },
            Cmd::Space(v) => self.space[1] = ok(v, 0.0, 1.0),
            Cmd::Call(c) => { if self.throats.len() >= THROATS { let k = (0..THROATS).min_by(|a, b| self.throats[*a].left().total_cmp(&self.throats[*b].left())).unwrap(); self.throats.swap_remove(k); } self.throats.push(Throat::new(c, self.rate, self.rng.next_u32())) }
            Cmd::Nature(n) => self.weather.set(n),
        }
    }
    /// Fills interleaved left and right samples.
    pub fn render(&mut self, out: &mut [f32]) {
        let dt = 1.0 / self.rate;
        let n = out.len() / 2;
        let slow = 1.0 - (-(n as f32) * dt / 0.6).exp();
        let quick = 1.0 - (-(n as f32) * dt / 0.05).exp();
        for (v, k) in [(&mut self.bright, slow), (&mut self.pad_gain, slow), (&mut self.dive_gain, quick), (&mut self.space, slow)] { v[0] += (v[1] - v[0]) * k }
        for i in 0..2 { self.level[i] += (self.level_want[i] - self.level[i]) * quick }
        self.root += (self.root_want - self.root) * slow;
        self.dive[0] += (self.dive[1] - self.dive[0]) * quick;
        self.room.set(self.space[0]);
        self.weather.step(n as f32 * dt);
        let calm = self.weather.silent();
        // Slow voices choose new notes now and then.
        for i in 0..self.pad.len() {
            let d = &mut self.pad[i];
            d.wait -= n as f32 * dt;
            if d.wait <= 0.0 {
                let s = &SCALES[self.scale as usize % SCALES.len()];
                d.want = s[self.rng.below(s.len() as u32) as usize] + if i == 0 { -s[0] } else { 1200.0 * (i as f32 * 0.45).floor() };
                if i == 0 { d.want = 0.0 }
                d.goal = self.rng.range(0.25, 1.0) as f32 / (1.0 + i as f32 * 0.55);
                d.wait = self.rng.range(5.0, 14.0) as f32;
                if d.gain < 0.02 { d.cents = d.want }
            }
            d.cents += (d.want - d.cents) * slow * 0.7;
            // Fade out before a leap, fade in after it.
            let goal = if (d.want - d.cents).abs() > 30.0 { 0.0 } else { d.goal };
            if goal == 0.0 && d.gain < 0.03 { d.cents = d.want }
            d.gain += (goal - d.gain) * slow * 0.5;
            d.pan = 0.7 * self.sine.at(0.13 * i as f32 + 0.37 + d.cents * 0.001).clamp(-1.0, 1.0);
        }
        self.choir.retain(|h| h.want[1] > 0.0 || h.tone[1] > 0.0005);
        for h in &mut self.choir { for k in 0..3 { h.tone[k] += (h.want[k] - h.tone[k]) * quick * 0.6 } }
        let freq: [f32; 6] = core::array::from_fn(|i| self.root * (self.pad[i].cents / 1200.0).exp2());
        // The endless glide: nine tones an octave apart under a bell that stays where it is.
        let oct = self.dive[0].rem_euclid(1.0);
        let glide: [(f32, f32); 9] = core::array::from_fn(|i| { let x = i as f32 + 1.0 - oct; let b = (x - 4.6) / 2.1; (24.0 * x.exp2(), (-b * b).exp()) });
        let cut = 0.02 + 0.25 * self.bright[0] * self.bright[0];
        for f in 0..n {
            let (mut dry, mut wet) = ([0.0f32; 2], [0.0f32; 2]);
            let put = |to: &mut [f32; 2], v: f32, pan: f32| { to[0] += v * (1.0 - pan * 0.8).min(1.0); to[1] += v * (1.0 + pan * 0.8).min(1.0) };
            let music = self.level[1];
            if self.pad_gain[0] > 0.001 {
                let mut s = [0.0; 2];
                for (d, w) in self.pad.iter_mut().zip(freq) {
                    d.phase[0] = (d.phase[0] + w * dt).fract();
                    d.phase[1] = (d.phase[1] + w * 1.0035 * dt).fract();
                    let a = self.sine.at(d.phase[0]);
                    let b = self.sine.at(d.phase[1]);
                    // A little of the odd harmonics, like bowed glass.
                    let v = (a + b) * 0.5;
                    put(&mut s, (v - 0.28 * v * v * v) * d.gain, d.pan);
                }
                for c in 0..2 { self.low[c] += (s[c] - self.low[c]) * cut; self.low[c + 2] += (self.low[c] - self.low[c + 2]) * cut; let v = (self.low[c + 2] * 0.8 + s[c] * 0.12) * self.pad_gain[0] * music * 0.30; dry[c] += v * 0.5; wet[c] += v }
            }
            if self.dive_gain[0] > 0.001 {
                for (p, (w, g)) in self.glide.iter_mut().zip(glide) { *p = (*p + w * dt).fract(); let v = self.sine.at(*p) * g * self.dive_gain[0] * 0.11; put(&mut dry, v * 0.6, 0.0); put(&mut wet, v, 0.0) }
            }
            for h in &mut self.choir { h.phase = (h.phase + h.tone[0] * dt).fract(); let a = self.sine.at(h.phase); let v = (a + 0.25 * self.sine.at((h.phase * 2.0).fract())) * h.tone[1] * music * 0.16; put(&mut dry, v * 0.5, h.tone[2]); put(&mut wet, v * 0.7, h.tone[2]) }
            self.monitor.mix(self.rate, &mut dry);
            for v in &mut self.voices { v.mix(&self.sine,dt,&mut dry,&mut wet) }
            for v in &mut self.throats { let (s, send) = v.next(dt); for c in 0..2 { dry[c] += s[c]; wet[c] += s[c] * send } }
            if !calm { let s = self.weather.next(dt); for c in 0..2 { dry[c] += s[c]; wet[c] += s[c] * 0.10 } }
            let r = self.room.next(wet);
            let mut s = [dry[0] + r[0], dry[1] + r[1]];
            // What was really heard goes into a ring, which rewinding reads backwards.
            self.back += (self.back_want - self.back) * 0.0008;
            if self.back > 0.001 {
                let len = self.past.len();
                self.tail = (self.tail + 1.0).min(len as f32 - 2.0);
                let k = (self.head + 2 * len - 1 - self.tail as usize) % len;
                let p = self.past[k];
                for c in 0..2 { s[c] = s[c] * (1.0 - self.back) + (p[c] * 0.9 + r[c] * 0.3) * self.back }
            }
            if self.back_want == 0.0 { self.past[self.head] = s; self.head = (self.head + 1) % self.past.len() }
            // A limiter that never clips and is never noticed.
            let peak = s[0].abs().max(s[1].abs()) * self.level[0];
            let want = if peak > 0.85 { 0.85 / peak } else { 1.0 };
            self.lim += (want - self.lim) * if want < self.lim { 0.2 } else { 0.0002 };
            for c in 0..2 { out[2 * f + c] = (s[c] * self.level[0] * self.lim).clamp(-1.0, 1.0) }
        }
        self.voices.retain(|v| v.left() > 0.0);
        self.throats.retain(|v| v.left() > 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn play(s: &mut Synth, sec: f32) -> Vec<f32> { let mut o = vec![0.0; (s.rate * sec) as usize * 2]; for c in o.chunks_mut(256) { s.render(c) } o }
    fn power(v: &[f32]) -> f32 { (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt() }
    #[test] fn every_kind_is_heard_and_ends() {
        for k in Kind::ALL {
            let mut s = Synth::new(24_000.0);
            s.apply(Cmd::Level(1.0, 1.0));
            play(&mut s, 0.3);
            s.apply(Cmd::Hit(Hit { kind: *k, gain: 1.0, pan: 0.0, pitch: 1.0 }));
            let a = play(&mut s, 0.5);
            assert!(power(&a) > 0.0015, "{k:?} is silent: {}", power(&a));
            assert!(a.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
            play(&mut s, 9.0);
            assert_eq!(s.busy(), 0, "{k:?} never ends");
            assert!(power(&play(&mut s, 0.2)) < 0.002, "{k:?} rings for ever");
        }
    }
    #[test] fn never_too_loud_and_never_not_a_number() {
        let mut s = Synth::new(22_050.0);
        s.apply(Cmd::Level(1.0, 1.0));
        s.apply(Cmd::Pad { root: 60.0, scale: 3, bright: 1.0, gain: 1.0 });
        s.apply(Cmd::Dive { at: f32::NAN, gain: 1.0 });
        for i in 0..200 { s.apply(Cmd::Hit(Hit { kind: Kind::ALL[i % Kind::ALL.len()], gain: 2.0, pan: 0.0, pitch: 0.3 + i as f32 * 0.05 })) }
        assert!(play(&mut s, 2.0).iter().all(|v| v.abs() <= 1.0));
    }
    #[test] fn a_glide_through_one_octave_ends_where_it_began() {
        // The spectrum after an octave of diving is the same: the descent never arrives.
        let at = |oct: f32| { let x: [(f32, f32); 9] = core::array::from_fn(|i| { let x = i as f32 + 1.0 - oct.rem_euclid(1.0); let b = (x - 4.6) / 2.1; (24.0 * x.exp2(), (-b * b).exp()) }); x };
        assert_eq!(at(0.25), at(1.25));
        let (a, b) = (at(0.999), at(0.0));
        for i in 0..8 { assert!((a[i + 1].0 / b[i].0 - 1.0).abs() < 0.01) }
        assert!(a[0].1 < 0.06 && b[8].1 < 0.02);
    }
    #[test] fn rewinding_plays_what_was_heard() {
        let mut s = Synth::new(16_000.0);
        s.apply(Cmd::Level(1.0, 1.0));
        s.apply(Cmd::Space(0.0));
        play(&mut s, 1.0);
        s.apply(Cmd::Hit(Hit { kind: Kind::Bell, gain: 1.0, pan: 0.0, pitch: 1.0 }));
        play(&mut s, 1.0);
        s.voices.clear();
        s.apply(Cmd::Back(1.0));
        let a = play(&mut s, 1.6);
        // Backwards, the bell swells towards its stroke, one second ago, and then there is nothing.
        let part = |t: f32| { let i = (t * 32_000.0) as usize; power(&a[i..i + 3200]) };
        assert!(part(0.85) > 1.5 * part(0.45), "{} {}", part(0.85), part(0.45));
        assert!(part(1.35) < 0.25 * part(0.85));
    }
    fn call(pitch: f32, tube: f32) -> Call { Call { pitch, peak: 0.3, end: -0.2, tube, parts: 1, long: 0.8, gap: 0.0, rough: 0.0, breath: 0.05, waver: 0.0, gain: 1.0, pan: 0.0, far: 5.0 } }
    /// The middle of the spectrum, from how fast the wave changes.
    fn middle(v: &[f32], rate: f32) -> f32 { let (mut a, mut b) = (0.0, 0.0); for i in 1..v.len() / 2 { let d = v[2 * i] - v[2 * i - 2]; a += d * d; b += v[2 * i] * v[2 * i] } (a / b.max(1e-12)).sqrt() * rate / std::f32::consts::TAU }
    #[test] fn a_longer_throat_sounds_deeper() {
        let heard = |c: Call| { let mut s = Synth::new(32_000.0); s.apply(Cmd::Level(1.0, 1.0)); s.apply(Cmd::Space(0.0)); play(&mut s, 0.4); s.apply(Cmd::Call(c)); let v = play(&mut s, 0.7); assert!(power(&v) > 0.01, "{}", power(&v)); play(&mut s, 2.0); assert_eq!(s.busy(), 0); middle(&v, 32_000.0) };
        // The same folds under a tube of thirty centimetres and one of two metres.
        let (short, long) = (heard(call(90.0, 286.0)), heard(call(90.0, 43.0)));
        assert!(short > 1.5 * long, "{short} {long}");
        // Squeaks and thunder are both possible.
        assert!(heard(call(3000.0, 2100.0)) > 2000.0);
        heard(call(14.0, 25.0));
    }
    #[test] fn one_hears_from_which_side_it_comes() {
        let mut s = Synth::new(48_000.0);
        s.apply(Cmd::Level(1.0, 1.0));
        s.apply(Cmd::Space(0.0));
        play(&mut s, 0.5);
        s.apply(Cmd::Call(Call { pan: 0.9, ..call(200.0, 400.0) }));
        let v = play(&mut s, 0.6);
        let side = |c: usize| power(&v.iter().skip(c).step_by(2).copied().collect::<Vec<_>>());
        assert!(side(1) > 1.6 * side(0), "{} {}", side(0), side(1));
        // And the farther ear hears it later: that is when both sides fit best.
        let fit = |lag: usize| (lag..v.len() / 2).map(|i| v[2 * i] * v[2 * (i - lag) + 1]).sum::<f32>();
        let best = (0..60).max_by(|a, b| fit(*a).total_cmp(&fit(*b))).unwrap();
        assert!((20..40).contains(&best), "{best}");
    }
    #[test] fn weather_is_heard_and_falls_silent() {
        let one = |n: Nature| { let mut s = Synth::new(32_000.0); s.apply(Cmd::Level(1.0, 1.0)); s.apply(Cmd::Nature(n)); play(&mut s, 3.0); let v = play(&mut s, 4.0); assert!(v.iter().all(|v| v.is_finite())); s.apply(Cmd::Nature(Nature::default())); play(&mut s, 9.0); assert!(power(&play(&mut s, 0.5)) < 1e-3); (power(&v), middle(&v, 32_000.0)) };
        let z = Nature { beat: 4.0, ..Nature::default() };
        let (wind, leaves, waves, grass) = (one(Nature { wind: 1.0, ..z }), one(Nature { leaves: 1.0, ..z }), one(Nature { waves: 1.0, ..z }), one(Nature { grass: 1.0, ..z }));
        for (name, v) in [("wind", wind), ("leaves", leaves), ("waves", waves), ("grass", grass)] { assert!(v.0 > 0.0012 && v.0 < 0.2, "{name}: {v:?}") }
        assert!(wind.1 < 0.5 * leaves.1 && grass.1 > 2500.0, "{wind:?} {leaves:?} {grass:?}");
    }
    #[test] fn commands_survive_the_wire() {
        for c in [Cmd::Call(call(100.0, 200.0)), Cmd::Nature(Nature { wind: 0.5, leaves: 0.2, waves: 0.1, grass: 0.9, beat: 3.0 }), Cmd::Hit(Hit { kind: Kind::Glass, gain: 0.5, pan: -0.2, pitch: 2.0 }), Cmd::Choir(vec![Tone { freq: 220.0, gain: 0.1, pan: 0.0 }]), Cmd::Back(1.0), Cmd::Dive { at: 3.0, gain: 0.2 }, Cmd::Pad { root: 55.0, scale: 2, bright: 0.1, gain: 0.3 }] { assert_eq!(Cmd::from_bytes(&c.to_bytes()), Ok(c)) }
    }
}
