//! Two-channel time reversal on the water graph.
//!
//! At the last sample the pressure is the inner product of the recordings
//! with the Green functions measured at this cell. This holds even in a
//! lossy cavity. It requires reciprocal edges and identical pulse shapes
//! for recording and retransmission, not negative damping.
use super::Shore;
use inf_core::m;

mod separate;
pub use separate::{Fit, Separation};
type Tape = [[f64; 2]; SAMPLES];

pub const SAMPLES: usize = 144;
pub const MARGIN: usize = 8;
const LENGTH: usize = SAMPLES + 2 * MARGIN;
pub const BYTES: usize = LENGTH * 4;
const PEAK: f64 = 30_000.;

struct Surface<const K: usize> {
    now: Vec<[f64; K]>,
    past: Vec<[f64; K]>,
}
impl<const K: usize> Surface<K> {
    fn new(n: usize) -> Self {
        Self {
            now: vec![[0.; K]; n],
            past: vec![[0.; K]; n],
        }
    }
    fn step(&mut self, sea: &Shore) {
        let u = &self.now;
        for (i, &[a, b, c, d]) in sea.edges.iter().enumerate() {
            for j in 0..K {
                let v = u[i][j];
                let old = &mut self.past[i][j];
                let neighbours =
                    (u[a as usize][j] + u[b as usize][j]) + (u[c as usize][j] + u[d as usize][j]);
                *old = v + 0.995 * (v - *old) + 0.36 * (neighbours - 4. * v);
            }
        }
        std::mem::swap(&mut self.now, &mut self.past);
    }
}
fn sensors(sea: &Shore, ears: [usize; 2]) -> bool {
    ears[0] != ears[1] && ears.into_iter().all(|i| sea.water(i))
}
fn impulse(step: usize) -> f64 {
    match step {
        0 => 1.,
        1 => -1.,
        _ => 0.,
    }
}

/// Raw interleaved samples, with a guard band to retain both ends of
/// the second channel when its time origin is uncertain. No coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sounding([[i16; 2]; LENGTH]);

impl Sounding {
    pub fn record(sea: &Shore, source: usize, ears: [usize; 2], late: i8) -> Option<Self> {
        Self::emit(sea, source, None, ears, late)
    }
    /// Simultaneous bipolar knocks in one shared medium. Quantise only
    /// after interference, with a single gain for the complete recording.
    pub fn duet(
        sea: &Shore,
        sources: [usize; 2],
        second: f64,
        ears: [usize; 2],
        late: i8,
    ) -> Option<Self> {
        let [lead, faint] = sources;
        if lead == faint || !sea.water(faint) || !(second > 0. && second <= 1.) {
            return None;
        }
        Self::emit(sea, lead, Some((faint, second)), ears, late)
    }
    fn emit(
        sea: &Shore,
        source: usize,
        extra: Option<(usize, f64)>,
        ears: [usize; 2],
        late: i8,
    ) -> Option<Self> {
        if !sensors(sea, ears) || !sea.water(source) || late.unsigned_abs() as usize > MARGIN {
            return None;
        }
        let mut medium = Surface::<1>::new(sea.edges.len());
        let mut data = [[0.; 2]; SAMPLES];
        for (t, row) in data.iter_mut().enumerate() {
            medium.step(sea);
            medium.now[source][0] += impulse(t);
            if let Some((other, weight)) = extra {
                medium.now[other][0] += weight * impulse(t);
            }
            for (j, &at) in ears.iter().enumerate() {
                row[j] = medium.now[at][0];
            }
        }
        Self::encode(data, late)
    }
    fn encode(data: Tape, late: i8) -> Option<Self> {
        let peak = data.iter().flatten().fold(0_f64, |m, v| m.max(v.abs()));
        if peak < 1e-10
            || data.iter().flatten().any(|v| !v.is_finite())
            || late.unsigned_abs() as usize > MARGIN
        {
            return None;
        }
        let mut out = Self([[0; 2]; LENGTH]);
        for (t, [a, b]) in data.into_iter().enumerate() {
            out.0[t + MARGIN][0] = (a * PEAK / peak).round() as i16;
            out.0[(t + MARGIN).saturating_add_signed(late as isize)][1] =
                (b * PEAK / peak).round() as i16;
        }
        Some(out)
    }
    pub fn bytes(&self) -> [u8; BYTES] {
        let mut result = [0; BYTES];
        for (bytes, value) in result.chunks_exact_mut(2).zip(self.0.iter().flatten()) {
            bytes.copy_from_slice(&value.to_le_bytes());
        }
        result
    }
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != BYTES {
            return None;
        }
        let mut out = Self([[0; 2]; LENGTH]);
        for (dst, b) in out.0.iter_mut().flatten().zip(bytes.chunks_exact(2)) {
            *dst = i16::from_le_bytes([b[0], b[1]]);
        }
        let peak = out.0.iter().flatten().map(|x| x.unsigned_abs()).max()?;
        if peak != PEAK as u16
            || out
                .0
                .iter()
                .enumerate()
                .any(|(i, r)| !(MARGIN..MARGIN + SAMPLES).contains(&i) && r[0] != 0)
        {
            return None;
        }
        Some(out)
    }
    pub fn window(&self, shift: i8) -> Option<[[f64; 2]; SAMPLES]> {
        Some(self.aligned(shift)?.map(|row| row.map(|v| v as f64 / PEAK)))
    }
    /// Exact PCM for auditioning the same data used by the locator.
    pub fn aligned(&self, shift: i8) -> Option<[[i16; 2]; SAMPLES]> {
        if shift.unsigned_abs() as usize > MARGIN {
            return None;
        }
        Some(std::array::from_fn(|t| {
            let i = t + MARGIN;
            [
                self.0[i][0],
                self.0[i.saturating_add_signed(shift as isize)][1],
            ]
        }))
    }
}

/// Channel 0 propagates the reversed recordings. The others model
/// unit pulses from the receivers to measure local sensitivity.
pub struct Mirror {
    pub shore: Shore,
    ears: [usize; 2],
    drive: [[f64; 2]; SAMPLES],
    norm: f64,
    stereo: bool,
    measured: Box<Tape>,
    traces: Vec<(usize, Box<Tape>)>,
    medium: Surface<3>,
    sensitivity: Vec<f64>,
    frames: Vec<f32>,
    tick: usize,
}
impl Mirror {
    pub fn new(
        shore: Shore,
        ears: [usize; 2],
        sound: &Sounding,
        stereo: bool,
        shift: i8,
    ) -> Option<Self> {
        if !sensors(&shore, ears) || (!stereo && shift != 0) {
            return None;
        }
        let mut drive = sound.window(shift)?;
        if !stereo {
            for r in &mut drive {
                r[1] = 0.;
            }
        }
        let norm = drive.iter().flatten().map(|x| x * x).sum::<f64>();
        if norm <= 0. {
            return None;
        }
        let measured = Box::new(drive);
        drive.reverse();
        // Emit each time-reversed measurement as the same bipolar pulse.
        for i in (1..SAMPLES).rev() {
            for j in 0..2 {
                drive[i][j] -= drive[i - 1][j];
            }
        }
        let n = shore.edges.len();
        Some(Self {
            shore,
            ears,
            drive,
            norm,
            stereo,
            measured,
            traces: Vec::new(),
            medium: Surface::new(n),
            sensitivity: vec![0.; n],
            frames: Vec::with_capacity(n * SAMPLES),
            tick: 0,
        })
    }
    pub fn tick(&self) -> usize {
        self.tick
    }
    pub fn ready(&self) -> bool {
        self.tick == SAMPLES
    }
    pub fn advance(&mut self, steps: usize) {
        for t in self.tick..self.tick.saturating_add(steps).min(SAMPLES) {
            self.medium.step(&self.shore);
            for (j, &at) in self.ears.iter().enumerate() {
                self.medium.now[at][0] += self.drive[t][j];
                if j == 0 || self.stereo {
                    self.medium.now[at][1 + j] += impulse(t);
                }
            }
            for (e, &[p, a, b]) in self.sensitivity.iter_mut().zip(&self.medium.now) {
                self.frames.push(p as f32);
                *e += a * a + b * b;
            }
            for (site, trace) in &mut self.traces {
                let [_, a, b] = self.medium.now[*site];
                trace[t] = [a, b];
            }
            self.tick += 1;
        }
    }
    /// Actual displacement, numbered from 1. Never divided by sensitivity.
    pub fn frame(&self, tick: usize) -> Option<&[f32]> {
        if tick == 0 || tick > self.tick {
            return None;
        }
        let n = self.sensitivity.len();
        Some(&self.frames[(tick - 1) * n..tick * n])
    }
    pub fn similarity(&self, index: usize) -> Option<f64> {
        if !self.ready() || !self.shore.water(index) {
            return None;
        }
        let e = self.sensitivity[index];
        if e < 1e-16 {
            return None;
        }
        Some((self.medium.now[index][0] / m::sqrt(e * self.norm)).clamp(-1., 1.))
    }
}

#[cfg(test)]
mod tests;
