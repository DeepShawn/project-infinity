//! Delay the first sample, including fractional buffer boundaries. The
//! near ear hears the strike first. The far ear is delayed separately.
use super::{Hit, Kind, Rng, Sine, Synth, VOICES, Voice};
use inf_core::codec_struct;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tap {
    pub seconds: f32,
    pub pan: f32,
    pub gain: f32,
}
codec_struct!(Tap { seconds, pan, gain });
pub const PATHS: usize = 5;
/// Extra propagation from the near to the far ear in the two-point
/// listener model. The audio output rounds to whole device samples.
pub fn ear_delay(pan: f32) -> f32 {
    0.18 / 343. * pan.abs().min(1.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub kind: Kind,
    pub pitch: f32,
    pub taps: [Tap; PATHS],
}
codec_struct!(Strike { kind, pitch, taps });

pub(super) struct Playing {
    voice: Voice,
    // Some(0) is armed for the next sample but has not started yet.
    wait: Option<u32>,
    line: [f32; 128],
    delay: usize,
    cursor: usize,
}
impl Playing {
    fn new(voice: Voice, wait: u32, delay: usize) -> Self {
        Self {
            voice,
            wait: (wait != 0).then_some(wait),
            line: [0.; 128],
            delay,
            cursor: 0,
        }
    }
    pub fn left(&self) -> f32 {
        self.voice.left()
    }
    pub fn begun(&self) -> bool {
        self.wait.is_none()
    }
    #[inline]
    pub fn mix(&mut self, sine: &Sine, dt: f32, dry: &mut [f32; 2], wet: &mut [f32; 2]) {
        match self.wait {
            Some(0) => self.wait = None,
            Some(left) => {
                self.wait = Some(left - 1);
                return;
            }
            None => {}
        }
        let (v, send) = self.voice.next(sine, dt);
        let far = if self.delay == 0 {
            v
        } else {
            let t = self.line[self.cursor];
            self.line[self.cursor] = v;
            self.cursor += 1;
            if self.cursor == self.delay {
                self.cursor = 0
            }
            t
        };
        let pan = self.voice.pan();
        let left = if pan > 0. { far } else { v };
        let right = if pan < 0. { far } else { v };
        let gains = [(1. - pan * 0.8).min(1.), (1. + pan * 0.8).min(1.)];
        dry[0] += left * gains[0];
        dry[1] += right * gains[1];
        wet[0] += left * send * gains[0];
        wet[1] += right * send * gains[1];
    }
}
impl Synth {
    fn seat(&mut self, voice: Playing) {
        if self.voices.len() >= VOICES {
            let k = self
                .voices
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| a.left().total_cmp(&b.left()))
                .unwrap()
                .0;
            self.voices.swap_remove(k);
        }
        self.voices.push(voice);
    }
    pub(super) fn instant(&mut self, hit: Hit) {
        let voice = Voice::new(hit, self.rate, &mut self.rng);
        self.seat(Playing::new(voice, 0, 0));
    }
    pub(super) fn strike(&mut self, s: Strike) {
        if !s.pitch.is_finite() || self.back_want > 0. {
            return;
        }
        // Multiple paths carry the same strike, down to the noise seed.
        let seed = Rng::new(self.rng.next_u32() as u64);
        for tap in s.taps {
            if !(0.0..=1.5).contains(&tap.seconds)
                || !tap.pan.is_finite()
                || !tap.gain.is_finite()
                || tap.gain <= 0.
            {
                continue;
            }
            let pan = tap.pan.clamp(-1., 1.);
            let hit = Hit {
                kind: s.kind,
                gain: tap.gain.min(2.),
                pan,
                pitch: s.pitch.clamp(0.05, 16.),
            };
            let mut local = seed;
            let voice = Voice::new(hit, self.rate, &mut local);
            let wait = (tap.seconds * self.rate).round() as u32;
            let delay = (ear_delay(pan) * self.rate).round() as usize;
            self.seat(Playing::new(voice, wait, delay.min(127)));
        }
    }
    pub(super) fn cancel_pending(&mut self) {
        self.monitor.cancel();
        self.voices.retain(Playing::begun);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cmd;
    use inf_core::Codec;
    fn sound(seconds: f32, pan: f32) -> Cmd {
        let mut taps = [Tap::default(); PATHS];
        taps[0] = Tap {
            seconds,
            pan,
            gain: 0.8,
        };
        Cmd::Strike(Strike {
            kind: Kind::Stone,
            pitch: 1.,
            taps,
        })
    }

    #[test]
    fn a_cold_room_stays_silent_until_the_stretched_strike_arrives() {
        for rate in [48000, 8000, 32000, 44100, 96000, 192000] {
            let start = 8. * 24. / 343.;
            let onset = (start * rate as f32).round() as usize;
            let side = (0.18 / 343. * rate as f32).round() as usize;
            let mut quiet = Synth::new(rate as f32);
            let mut pulse = Synth::new(rate as f32);
            pulse.apply(sound(start, -1.));
            let mut first = [None, None, None];
            let mut peak = 0f32;
            let mut base = 0;
            for block in [128, 533, 1024, 31, 255].into_iter().cycle() {
                let n = block.min(onset + side + 37 - base);
                if n == 0 {
                    break;
                }
                let (mut a, mut b) = ([0.; 2048], [0.; 2048]);
                quiet.render(&mut a[..2 * n]);
                pulse.render(&mut b[..2 * n]);
                for j in 0..n {
                    let sample = base + j;
                    for ch in 0..2 {
                        let (q, v) = (a[2 * j + ch], b[2 * j + ch]);
                        assert!(q.is_finite() && v.is_finite());
                        peak = peak.max(q.abs());
                        if q != 0. {
                            first[0].get_or_insert(sample);
                        }
                        if v != 0. {
                            first[ch + 1].get_or_insert(sample);
                        }
                    }
                }
                base += n;
            }
            println!(
                "{rate} Hz, empty + slow strike {first:?}, empty peak {peak:e}, predicted [{onset},{}]",
                onset + side
            );
            assert_eq!(first, [None, Some(onset), Some(onset + side)]);
        }
    }

    #[test]
    fn reversing_on_the_last_silent_frame_cancels_the_waiting_sound() {
        let mut s = Synth::new(48000.);
        s.apply(sound(128. / 48000., 0.));
        let mut block = [0.; 256];
        s.render(&mut block);
        assert!(block.iter().all(|&x| x == 0.));
        assert_eq!(s.busy(), 1);
        s.apply(Cmd::Back(1.));
        assert_eq!(s.busy(), 0);
        s.apply(Cmd::Back(0.));
        s.render(&mut block);
        assert!(block.iter().all(|&x| x == 0.));
    }

    #[test]
    fn exact_sample_deadline_and_ear_delay_across_blocks() {
        for rate in [8000, 32000, 44100, 48000, 96000, 192000] {
            for pan in [-1., -0.4, 0., 0.4, 1.] {
                let mut s = Synth::new(rate as f32);
                let seconds = 8. / 343.;
                s.apply(sound(seconds, pan));
                let at = (seconds * rate as f32).round() as usize;
                let side = (0.18 / 343. * pan.abs() * rate as f32).round() as usize;
                let mut first = [usize::MAX; 2];
                let mut output = vec![0.; (at + side + 200) * 2];
                for q in output.chunks_mut(2 * 127) {
                    s.render(q)
                }
                for (i, f) in output.chunks_exact(2).enumerate() {
                    for j in 0..2 {
                        if f[j] != 0. {
                            first[j] = first[j].min(i)
                        }
                    }
                }
                let nearer = usize::from(pan > 0.);
                assert_eq!(first[nearer], at, "{rate} {pan}");
                assert_eq!(first[1 - nearer], at + side, "{rate} {pan}");
                if rate == 48000 {
                    println!("{rate} Hz pan {pan}: {first:?}")
                }
            }
        }
    }

    #[test]
    fn two_images_carry_the_same_noise_and_transient_commands_are_bounded() {
        let mut s = Synth::new(48000.);
        let Cmd::Strike(mut event) = sound(0., 0.) else {
            unreachable!()
        };
        event.taps[1] = Tap {
            seconds: 0.025,
            ..event.taps[0]
        };
        let cmd = Cmd::Strike(event);
        assert!(cmd.transient() && Cmd::CancelPending.transient());
        assert_eq!(Cmd::from_bytes(&cmd.to_bytes()).unwrap(), cmd);
        assert_eq!(
            Cmd::from_bytes(&Cmd::CancelPending.to_bytes()).unwrap(),
            Cmd::CancelPending
        );
        s.apply(cmd.clone());
        assert_eq!(s.busy(), 2);
        let mut samples = vec![];
        for v in &mut s.voices {
            let trace: Vec<_> = (0..1450)
                .map(|_| {
                    let mut lr = [0.; 2];
                    v.mix(&s.sine, 1. / 48000., &mut lr, &mut [0.; 2]);
                    lr
                })
                .collect();
            samples.push(trace);
        }
        assert!(samples[0][..250].iter().any(|p| p[0].abs() > 1e-4));
        assert_eq!(samples[0][..250], samples[1][1200..]);
        s.voices.clear();
        for _ in 0..100 {
            s.apply(cmd.clone())
        }
        assert_eq!(s.busy(), VOICES);
        s.apply(Cmd::CancelPending);
        assert!(s.voices.iter().all(Playing::begun));
        s.voices.clear();
        s.apply(sound(0.1, 0.5));
        s.apply(Cmd::Back(1.));
        assert_eq!(s.busy(), 0);
        s.apply(sound(0.1, 0.5));
        assert_eq!(s.busy(), 0);
        s.apply(Cmd::Back(0.));
        s.apply(sound(0.1, 0.5));
        s.apply(Cmd::Level(0., 0.));
        assert_eq!(s.busy(), 0);
        s.apply(sound(f32::NAN, 0.));
        s.apply(sound(-0.3, 1.));
        s.apply(sound(1.51, 0.));
        s.apply(sound(1., f32::INFINITY));
        assert_eq!(s.busy(), 0);
    }
}
