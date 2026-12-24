//! The synthesiser on the sound thread of the system.

use cpal::{SampleFormat, traits::{DeviceTrait, HostTrait, StreamTrait}};
use inf_audio::{Cmd, Synth};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};

#[derive(Default)]
pub struct Voice { queue: Arc<Mutex<Vec<Cmd>>>, stream: Option<cpal::Stream>, broken: Arc<AtomicBool>, /** What lasts, to begin with after a change of the device. */ last: Vec<Cmd>, pub name: String }
impl Voice {
    pub fn send(&mut self, cmds: Vec<Cmd>) {
        for c in &cmds { if !matches!(c, Cmd::Hit(_)) { let k = std::mem::discriminant(c); self.last.retain(|l| std::mem::discriminant(l) != k); self.last.push(c.clone()) } }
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
        let mut synth = Synth::new(rate);
        let mut both = vec![0.0f32; 4096];
        // Fills any number of channels from left and right.
        let mut fill = move |out: usize, mut put: Box<dyn FnMut(usize, f32) + '_>| {
            // The game holds this lock for an instant only; if it does so right now, commands wait.
            if let Ok(mut q) = queue.try_lock() { for c in q.drain(..) { synth.apply(c) } }
            let frames = out / wide;
            if both.len() < frames * 2 { both.resize(frames * 2, 0.0) }
            let b = &mut both[..frames * 2];
            synth.render(b);
            for (f, s) in b.chunks_exact(2).enumerate() { for k in 0..wide { put(f * wide + k, if wide == 1 { 0.5 * (s[0] + s[1]) } else if k < 2 { s[k] } else { 0.0 }) } }
        };
        let fail = move |x: cpal::Error| { log::warn!("声音中断：{x}"); broken.store(true, Ordering::Relaxed) };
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
