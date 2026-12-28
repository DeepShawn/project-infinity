//! The echo of a room: eight delays that feed each other.

pub struct Room { lines: [Vec<f32>; 8], at: [usize; 8], damp: [f32; 8], pre: Vec<[f32; 2]>, pre_at: usize, back: f32, dull: f32, gain: f32 }
const LEN: [f32; 8] = [0.0297, 0.0371, 0.0411, 0.0437, 0.0533, 0.0617, 0.0713, 0.0797];
// Keep feedback out of the subnormal range without injecting a permanent
// DC signal into an empty room. 10^-24 is far below the 24-bit noise floor.
#[inline]
fn flush(v: f32) -> f32 { if v.abs() < 1e-24 { 0.0 } else { v } }

impl Room {
    pub fn new(rate: f32) -> Room { Room { lines: core::array::from_fn(|i| vec![0.0; (LEN[i] * 1.35 * rate) as usize + 1]), at: [0; 8], damp: [0.0; 8], pre: vec![[0.0; 2]; (0.022 * rate) as usize + 1], pre_at: 0, back: 0.8, dull: 0.3, gain: 0.3 } }
    pub fn set(&mut self, size: f32) { self.back = 0.62 + 0.33 * size; self.dull = 0.45 - 0.25 * size; self.gain = 0.16 + 0.22 * size }
    #[inline] pub fn next(&mut self, x: [f32; 2]) -> [f32; 2] {
        let i = std::mem::replace(&mut self.pre[self.pre_at], x);
        self.pre_at = (self.pre_at + 1) % self.pre.len();
        let mut v = [0.0; 8];
        for k in 0..8 {
            let o = self.lines[k][self.at[k]];
            let p = self.damp[k];
            self.damp[k] = flush(p + (o - p) * (1.0 - self.dull));
        }
        v.copy_from_slice(&self.damp[..]);
        // Householder mixing keeps the energy exactly and spreads it evenly.
        let s = v.iter().sum::<f32>() * 0.25;
        for k in 0..8 {
            self.lines[k][self.at[k]] = flush((v[k] - s) * self.back + i[k & 1] * 0.5);
            self.at[k] = (self.at[k] + 1) % self.lines[k].len();
        }
        [(v[0] + v[2] - v[4] + v[6]) * self.gain, (v[1] + v[3] - v[5] + v[7]) * self.gain]
    }
}
