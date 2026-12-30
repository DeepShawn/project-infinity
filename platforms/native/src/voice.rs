//! The synthesiser on the sound thread of the system.

use cpal::{SampleFormat, traits::{DeviceTrait, HostTrait, StreamTrait}};
use inf_audio::{Cmd, Synth};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};

// Leave the synthesizer at the same sample when an in-game chapter
// covers a timed echo. A CPAL stream may be rebuilt while it is covered.
#[derive(Default)]
struct BookPause(AtomicBool);

impl BookPause {
    fn render(&self, synth: &mut Synth, dst: &mut [f32]) {
        if self.0.load(Ordering::Relaxed) {
            dst.fill(0.);
        } else {
            synth.render(dst);
        }
    }
}

#[derive(Default)]
pub struct Voice { book: Arc<BookPause>, queue: Arc<Mutex<Vec<Cmd>>>, stream: Option<cpal::Stream>, broken: Arc<AtomicBool>, /** What lasts, to begin with after a change of the device. */ last: Vec<Cmd>, pub name: String }
// CPAL reports these from a continuing stream. In particular AAudio checks
// its x-run counter on the render callback before handing us the next block.
// Reopening the device here would restart the synth during a frame stall.
fn note_stream_error(broken: &AtomicBool, kind: cpal::ErrorKind) {
    if !matches!(kind, cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied) {
        broken.store(true, Ordering::Relaxed);
    }
}
impl Voice {
    pub fn reading(&self, active: bool) { self.book.0.store(active, Ordering::Relaxed); }
    pub fn send(&mut self, cmds: Vec<Cmd>) {
        // Do not queue the reader's own clicks for playback on dismissal.
        if self.book.0.load(Ordering::Relaxed) { return }
        for c in &cmds { if !c.transient() { let k = std::mem::discriminant(c); self.last.retain(|l| std::mem::discriminant(l) != k); self.last.push(c.clone()) } }
        if self.stream.is_some() && let Ok(mut q) = self.queue.lock() { q.extend(cmds) }
    }
    /// Starts to sound, or goes on. Without a loudspeaker the game is silent and nothing else.
    pub fn wake(&mut self) {
        if self.broken.swap(false, Ordering::Relaxed) { self.stream = None }
        if let Some(s) = &self.stream { if s.play().is_err() { self.stream = None } else { return } }
        match self.open() { Ok(s) => { self.stream = Some(s); let l = self.last.clone(); if let Ok(mut q) = self.queue.lock() { q.extend(l) } } Err(e) => { self.name.clear(); log::warn!("没有声音：{e}") } }
    }
    /// Whether the loudspeaker was taken away, as when headphones are pulled out.
    pub fn lost(&self) -> bool { self.broken.load(Ordering::Relaxed) }
    pub fn rest(&mut self) { if let Some(s) = &self.stream { let _ = s.pause(); } }
    fn open(&mut self) -> Result<cpal::Stream, String> {
        let e = |x: cpal::Error| x.to_string();
        let device = cpal::default_host().default_output_device().ok_or("没有找到输出设备")?;
        let c = device.default_output_config().map_err(e)?;
        self.name = device.description().map(|d| d.name().to_string()).unwrap_or_default();
        log::info!("声音：{} {} Hz，{} 声道，{:?}", self.name, c.sample_rate(), c.channels(), c.sample_format());
        let (rate, wide) = (c.sample_rate() as f32, c.channels() as usize);
        let (queue, broken) = (self.queue.clone(), self.broken.clone());
        let book = self.book.clone();
        let mut synth = Synth::new(rate);
        let mut both = vec![0.0f32; 4096];
        // Fills any number of channels from left and right.
        let mut fill = move |out: usize, mut put: Box<dyn FnMut(usize, f32) + '_>| {
            // The game holds this lock for an instant only; if it does so right now, commands wait.
            if let Ok(mut q) = queue.try_lock() { for c in q.drain(..) { synth.apply(c) } }
            let frames = out / wide;
            if both.len() < frames * 2 { both.resize(frames * 2, 0.0) }
            let b = &mut both[..frames * 2];
            book.render(&mut synth, b);
            for (f, s) in b.chunks_exact(2).enumerate() { for k in 0..wide { put(f * wide + k, if wide == 1 { 0.5 * (s[0] + s[1]) } else if k < 2 { s[k] } else { 0.0 }) } }
        };
        let fail = move |x: cpal::Error| {
            note_stream_error(&broken, x.kind());
            if x.kind() != cpal::ErrorKind::Xrun { log::warn!("声音设备报告：{x}") }
        };
        let k = c.config();
        let s = match c.sample_format() {
            SampleFormat::F32 => device.build_output_stream(k, move |d: &mut [f32], _: &cpal::OutputCallbackInfo| { let n = d.len(); fill(n, Box::new(|i, v| d[i] = v)) }, fail, None),
            SampleFormat::I16 => device.build_output_stream(k, move |d: &mut [i16], _: &cpal::OutputCallbackInfo| { let n = d.len(); fill(n, Box::new(|i, v| d[i] = (v.clamp(-1.0, 1.0) * 32767.0) as i16)) }, fail, None),
            SampleFormat::I32 => device.build_output_stream(k, move |d: &mut [i32], _: &cpal::OutputCallbackInfo| { let n = d.len(); fill(n, Box::new(|i, v| d[i] = (v.clamp(-1.0, 1.0) as f64 * 2_147_483_647.0) as i32)) }, fail, None),
            f => return Err(format!("不认识的声音格式 {f:?}")),
        }.map_err(e)?;
        s.play().map_err(e)?;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_audio::{Hit, Kind};

    #[test]
    fn a_late_audio_buffer_does_not_replace_the_device_or_erase_a_loss() {
        use cpal::ErrorKind::*;
        let voice = Voice::default();
        for k in [Xrun, RealtimeDenied, Xrun] {
            note_stream_error(&voice.broken, k);
            assert!(!voice.lost());
        }
        for k in [DeviceNotAvailable, StreamInvalidated, BackendError] {
            note_stream_error(&voice.broken, k);
            note_stream_error(&voice.broken, Xrun);
            assert!(voice.lost());
            voice.broken.store(false, Ordering::Relaxed);
        }
    }

    #[test]
    fn reading_returns_silence_without_spending_a_sound_sample() {
        let mut synth = Synth::new(48_000.);
        let mut control = Synth::new(48_000.);
        for s in [&mut synth, &mut control] {
            s.apply(Cmd::Level(1., 0.));
            s.apply(Cmd::Hit(Hit { kind: Kind::Bell, gain: 0.7, pan: 0.3, pitch: 1. }));
        }
        let voice = Voice::default();
        let mut buffer = [0.; 1024];
        let mut expected = buffer;
        for reading in [false, true, true, true, false] {
            voice.reading(reading);
            voice.book.render(&mut synth, &mut buffer);
            if reading {
                assert!(buffer.iter().all(|&s| s == 0.));
            } else {
                control.render(&mut expected);
                assert!(expected.iter().any(|s| s.abs() > 0.0001));
                assert_eq!(buffer, expected);
            }
        }
    }
}
