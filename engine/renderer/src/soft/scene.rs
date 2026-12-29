//! Colour grade the small scene before expanding to the full UI resolution.
//! Fades cover the scene only. UI quads carry their own opacity and clips.
use super::{Buffer, mix};
use crate::Look;
impl Buffer {
    pub(super) fn grade(&mut self, l: &Look) {
        let saturation = l.color.clamp(0., 2.);
        let scale = l.exposure.clamp(0.015, 6.).sqrt();
        let fade = l.veil[3].clamp(0., 1.);
        let warm = [l.veil[0], l.veil[1], l.veil[2]].map(|k| k.max(0.).sqrt() * 255.);
        let tint = l.tint.map(|k| k.max(0.).sqrt() * scale);
        let sy = 2. / self.height as f32;
        let sx = 2. / self.width as f32;
        for (y, row) in self.ink.chunks_exact_mut(self.width).enumerate() {
            let v = (y as f32 + 0.5) * sy - 1.;
            for (x, p) in row.iter_mut().enumerate() {
                let u = (x as f32 + 0.5) * sx - 1.;
                let strength = (1. - l.vignette * (v * v + u * u) * 0.44).max(0.17);
                let value = 0.25 * p[0] as f32 + 0.61 * p[1] as f32 + 0.14 * p[2] as f32;
                for i in 0..3 {
                    let t = mix(value, p[i] as f32, saturation);
                    p[i] = mix(
                        ((t - 88.) * l.contrast + 88.) * tint[i] * strength,
                        warm[i],
                        fade,
                    ) as u8;
                }
            }
        }
    }

    pub(super) fn expand(&mut self, src: &Buffer, window: [f32; 4], warp: f32, fringe: f32) {
        let [x, y, w, h] = window;
        let vw = self.width as f32;
        let vh = self.height as f32;
        let left = x * vw;
        let top = y * vh;
        let a = left.round() as usize;
        let b = top.round() as usize;
        let c = ((left + w * vw).round() as usize).min(self.width);
        let d = ((top + h * vh).round() as usize).min(self.height);
        if (a, b, c, d) != (0, 0, self.width, self.height) {
            self.ink.fill([5, 7, 13, 255]);
        }
        if a >= c || b >= d {
            return;
        }
        if warp.abs() < 0.00001 && fringe.abs() < 0.00001 {
            self.enlarge(src, [a, b, c - a, d - b]);
            return;
        }
        let dx = 2. / (c - a) as f32;
        let dy = 2. / (d - b) as f32;
        for y in b..d {
            let py = ((y - b) as f32 + 0.5) * dy - 1.;
            let row = &mut self.ink[y * self.width + a..y * self.width + c];
            {
                for (x, pix) in row.iter_mut().enumerate() {
                    let px = (x as f32 + 0.5) * dx - 1.;
                    let k = px * px + py * py;
                    let m = 0.5 / (1. + warp * k).max(0.42);
                    let f = (fringe * k * 0.4).clamp(-0.03, 0.03);
                    let point = |r| src.sample(0.5 + px * r, 0.5 + py * r);
                    let g = point(m);
                    if f.abs() > 0.0001 {
                        *pix = [
                            point(m + f)[0] as u8,
                            g[1] as u8,
                            point(m - f)[2] as u8,
                            255,
                        ]
                    } else {
                        *pix = [g[0] as u8, g[1] as u8, g[2] as u8, 255]
                    }
                }
            }
        }
    }
}

// Linear reconstruction costs a few operations per pixel, even on
// Wasm without SIMD. Keep red and blue in separate 16-bit lanes. For
// every channel the two weights add up to 256; the maximum numerator
// including rounding is 65408. The presentation buffer is opaque.
#[inline(always)]
fn lerp(a: [u8; 4], b: [u8; 4], t: u32) -> [u8; 4] {
    let a = u32::from_le_bytes(a);
    let b = u32::from_le_bytes(b);
    let rb = ((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t + 0x800080) >> 8;
    let g = ((a & 0xff00) * (256 - t) + (b & 0xff00) * t + 0x8000) >> 8;
    (0xff000000 | (rb & 0xff00ff) | (g & 0xff00)).to_le_bytes()
}
#[derive(Clone, Copy, Default)]
struct Footprint {
    lo: usize,
    hi: usize,
    t: u32,
}
#[inline]
fn footprint(i: usize, src: usize, dst: usize) -> Footprint {
    let x = (((i * 2 + 1) * src * 128 + dst / 2) / dst).saturating_sub(128);
    let lo = (x >> 8).min(src - 1);
    Footprint {
        lo,
        hi: (lo + 1).min(src - 1),
        t: (x & 255) as u32,
    }
}
impl Buffer {
    fn enlarge(&mut self, src: &Buffer, [x, y, w, h]: [usize; 4]) {
        let mut cols = [Footprint::default(); super::EDGE];
        let cols = &mut cols[..w];
        for (i, tap) in cols.iter_mut().enumerate() {
            *tap = footprint(i, src.width, w);
        }
        for (j, row) in self
            .ink
            .chunks_exact_mut(self.width)
            .skip(y)
            .take(h)
            .enumerate()
        {
            let Footprint { lo, hi, t } = footprint(j, src.height, h);
            let top = &src.ink[lo * src.width..(lo + 1) * src.width];
            let bottom = &src.ink[hi * src.width..(hi + 1) * src.width];
            for (dst, &cx) in row[x..x + w].iter_mut().zip(cols.iter()) {
                let a = lerp(top[cx.lo], top[cx.hi], cx.t);
                let b = lerp(bottom[cx.lo], bottom[cx.hi], cx.t);
                *dst = lerp(a, b, t);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_weights_never_bleed() {
        for (a, b) in [
            ([255, 0, 255, 0], [0, 255, 0, 0]),
            ([255; 4], [255; 4]),
            ([18, 236, 201, 0], [153, 147, 34, 0]),
        ] {
            for t in 0..=256 {
                let mut expected = [255; 4];
                for k in 0..3 {
                    expected[k] =
                        ((u32::from(a[k]) * (256 - t) + u32::from(b[k]) * t + 128) >> 8) as u8;
                }
                assert_eq!(lerp(a, b, t), expected);
            }
        }
    }

    #[test]
    fn centres_and_edges_match_when_letterboxed() {
        let mut src = Buffer::default();
        src.size(2, 2);
        src.ink.copy_from_slice(&[
            [0, 0, 9, 255],
            [200, 0, 9, 255],
            [0, 200, 9, 255],
            [200, 200, 9, 255],
        ]);
        let mut dst = Buffer::default();
        dst.size(5, 5);
        dst.enlarge(&src, [1, 1, 3, 3]);
        assert_eq!(
            &dst.ink[10..15],
            &[
                [0, 0, 0, 255],
                [0, 100, 9, 255],
                [100, 100, 9, 255],
                [200, 100, 9, 255],
                [0, 0, 0, 255]
            ]
        );
        dst.enlarge(&src, [0, 0, 2, 2]);
        assert_eq!(dst.ink[6], src.ink[3]);
        src.size(1, 1);
        dst.enlarge(&src, [0, 0, 5, 5]);
        assert!(dst.ink.iter().all(|v| v == &src.ink[0]));
    }
}
