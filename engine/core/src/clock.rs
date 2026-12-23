//! Fixed-step time. The platform reports elapsed real time; simulations only ever see whole ticks.

#[derive(Clone, Debug)]
pub struct FixedClock { pub dt: f64, acc: f64, pub max_steps: u32, /** Real time dropped because the device could not keep up. */ pub dropped: f64 }
impl FixedClock {
    pub fn new(hz: f64) -> Self { FixedClock { dt: 1.0 / hz, acc: 0.0, max_steps: 5, dropped: 0.0 } }
    /// Adds `real` seconds and returns how many ticks to run. A long stall (a background tab, a
    /// phone call) is dropped instead of replayed, so the game never spirals trying to catch up.
    pub fn advance(&mut self, real: f64) -> u32 {
        self.acc += real.max(0.0);
        let n = (self.acc / self.dt + 1e-9) as u64;
        let run = n.min(self.max_steps as u64);
        self.acc -= n as f64 * self.dt;
        if self.acc < 0.0 { self.acc = 0.0 }
        self.dropped += (n - run) as f64 * self.dt;
        run as u32
    }
    /// How far the present lies between the last tick and the next, 0..1.
    pub fn alpha(&self) -> f64 { (self.acc / self.dt).clamp(0.0, 1.0) }
    pub fn reset(&mut self) { self.acc = 0.0 }
}

/// A smoothed frame-time estimate that ignores isolated spikes.
#[derive(Clone, Debug, Default)]
pub struct FrameStats { ring: Vec<f32>, at: usize }
impl FrameStats {
    pub fn push(&mut self, ms: f32) {
        if self.ring.len() < 90 { self.ring.push(ms) } else { self.ring[self.at] = ms; self.at = (self.at + 1) % 90 }
    }
    pub fn len(&self) -> usize { self.ring.len() }
    pub fn is_empty(&self) -> bool { self.ring.is_empty() }
    pub fn clear(&mut self) { self.ring.clear(); self.at = 0 }
    /// The `q` quantile (0.5 is the median) of the last 90 frames, in milliseconds.
    pub fn quantile(&self, q: f32) -> f32 {
        if self.ring.is_empty() { return 0.0 }
        let mut v = self.ring.clone();
        v.sort_by(|a, b| a.total_cmp(b));
        v[((v.len() - 1) as f32 * q).round() as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ticks_do_not_drift() {
        let mut c = FixedClock::new(60.0);
        let n: u32 = (0..1000).map(|_| c.advance(1.0 / 144.0)).sum();
        assert!((n as i64 - (1000.0 / 144.0 * 60.0) as i64).abs() <= 1);
        assert_eq!(c.dropped, 0.0);
    }
    #[test] fn a_long_stall_is_dropped() {
        let mut c = FixedClock::new(60.0);
        assert_eq!(c.advance(10.0), 5);
        assert!(c.dropped > 9.8);
        assert!(c.advance(1.0 / 60.0) <= 2);
    }
    #[test] fn quantiles() {
        let mut s = FrameStats::default();
        for i in 0..200 { s.push(if i % 30 == 0 { 100.0 } else { 16.0 }) }
        assert_eq!(s.quantile(0.5), 16.0);
        assert_eq!(s.quantile(1.0), 100.0);
    }
}
