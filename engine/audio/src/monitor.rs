//! Audition a short, signed hydrophone recording in both directions.
//! Device sample indices, never animation frames or callback counts,
//! determine the read head. Each pass interpolates to silence at both ends.
pub type Hydrophones = [[i16; 2]; 144];
const RATE: f64 = 1536.; // 32 × the 48 cells/second review speed
const REVERSE: usize = 336;
const END: usize = REVERSE + 144 + 1;

pub(super) struct Monitor {
    data: Hydrophones,
    cursor: Option<u32>,
}
impl Monitor {
    pub fn new() -> Self {
        Self {
            data: [[0; 2]; 144],
            cursor: None,
        }
    }
    pub fn start(&mut self, data: Hydrophones) {
        self.data = data;
        self.cursor = Some(0);
    }
    pub fn cancel(&mut self) {
        self.cursor = None;
    }
    pub fn active(&self) -> bool {
        self.cursor.is_some()
    }
    #[inline]
    fn at(&self, pos: usize) -> [i16; 2] {
        match pos {
            1..=144 => self.data[pos - 1],
            _ if pos > REVERSE && pos < END => self.data[END - 1 - pos],
            _ => [0, 0],
        }
    }
    #[inline]
    pub fn mix(&mut self, rate: f32, dry: &mut [f32; 2]) {
        let Some(t) = self.cursor else { return };
        let pos = t as f64 * RATE / rate as f64;
        if pos >= END as f64 {
            self.cancel();
            return;
        }
        self.cursor = Some(t + 1);
        let j = pos as usize;
        let part = (pos - j as f64) as f32;
        let (a, b) = (self.at(j), self.at(j + 1));
        for c in 0..2 {
            dry[c] += (a[c] as f32 * (1. - part) + b[c] as f32 * part) / 60000.;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Cmd, Synth};
    use inf_core::Codec;

    fn packet() -> Cmd {
        let mut p = [[0; 2]; 144];
        p[0] = [30000, 0];
        p[57] = [0, -24000];
        p[143] = [-9000, 27000];
        Cmd::Monitor(Box::new(p))
    }

    #[test]
    fn stereo_tape_crosses_the_wire_without_unbounded_length_fields() {
        let cmd = packet();
        assert!(cmd.transient());
        let bytes = cmd.to_bytes();
        assert_eq!(bytes[0], 11);
        assert_eq!(Cmd::from_bytes(&bytes).unwrap(), cmd);
        for n in 0..bytes.len() {
            assert!(Cmd::from_bytes(&bytes[..n]).is_err());
        }
        assert!(
            Cmd::from_bytes(&[
                11, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80
            ])
            .is_err()
        );
    }

    fn capture(rate: u32, frames: usize) -> Vec<f32> {
        let mut synth = Synth::new(rate as f32);
        synth.level = [1., 1.];
        synth.level_want = [1., 1.];
        synth.apply(packet());
        assert_eq!(synth.busy(), 1);
        let mut output = vec![0.; rate as usize];
        for block in output.chunks_mut(frames * 2) {
            synth.render(block);
        }
        assert_eq!(synth.busy(), 0);
        output
    }

    #[test]
    fn forward_and_reverse_read_every_edge_and_keep_channels_separate() {
        for rate in [8000, 16000, 32000, 44100, 48000, 96000, 192000] {
            let samples = capture(rate, 128);
            assert_eq!(samples, capture(rate, 367));
            for (t, s) in samples.chunks_exact(2).enumerate() {
                let x = t as f64 * 1536. / rate as f64;
                let basis = |index: f64| {
                    (1. - (x - index).abs()).max(0.) + (1. - (x - (481. - index)).abs()).max(0.)
                };
                let a = basis(1.) * 0.5 - basis(144.) * 0.15;
                let b = basis(144.) * 0.45 - basis(58.) * 0.4;
                assert!(
                    (a - s[0] as f64).abs() < 1e-7 && (b - s[1] as f64).abs() < 1e-7,
                    "{rate}/{t}"
                );
            }
        }
    }
    #[test]
    fn changing_coast_muting_and_rewinding_cancel_the_second_pass() {
        for cancel in [Cmd::CancelPending, Cmd::Back(1.), Cmd::Level(0., 1.)] {
            let mut mix = Synth::new(48000.);
            mix.apply(packet());
            mix.render(&mut [0.; 12000]);
            assert_eq!(mix.busy(), 1);
            mix.apply(cancel);
            assert_eq!(mix.busy(), 0);
            mix.apply(packet());
            assert_eq!(
                mix.busy(),
                usize::from(mix.level_want[0] > 0. && mix.back_want == 0.)
            );
        }
    }
}
