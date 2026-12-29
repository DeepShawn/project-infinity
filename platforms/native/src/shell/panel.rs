//! OS-owned window buffers for the same CPU renderer used by the web.
//! Recreate the surface, never the play session, when Android replaces
//! its ANativeWindow. No surface or borrowed buffer leaves this thread.
use inf_renderer::Display;
use std::{num::NonZeroU32, sync::Arc};
use winit::window::Window;

type Size = (u32, u32);
const MAX_SCREEN: u64 = 16_777_216; // fits a 5K display, up to 64 MiB
fn count((w, h): Size) -> Result<usize, String> {
    let area = u64::from(w) * u64::from(h);
    if area == 0 || area > MAX_SCREEN || w.max(h) > 16_384 {
        return Err(format!("原生画布尺寸超出范围 {w}×{h}"));
    }
    Ok(area as usize)
}

/// Only the backing store changes. Keep controls, safe areas, motion
/// and pointing in the same logical coordinates on every backend.
pub fn density((w, h): Size, scale: f32) -> f32 {
    let longer = w.max(h).max(1) as f32;
    let area = w.max(1) as f32 * h.max(1) as f32;
    scale * 1.0_f32.min(1600.0 / longer).min((510_000.0 / area).sqrt())
}

#[derive(Default)]
struct Rows {
    columns: Vec<usize>,
    width: u32,
}

impl Rows {
    // Softbuffer takes native 0x00RRGGBB integers. Read source RGBA
    // bytes in order on both endiannesses. Sample at pixel centres.
    fn paint(&mut self, src: Size, rgba: &[u8], dst: Size, out: &mut [u32]) -> Result<(), String> {
        if count(src)? * 4 != rgba.len() || count(dst)? != out.len() {
            return Err("重绘时缓冲区尺寸发生改变".into());
        }
        let (sw, sh) = (src.0 as usize, src.1 as usize);
        let (dw, dh) = (dst.0 as usize, dst.1 as usize);
        if self.width != src.0 || self.columns.len() != dw {
            self.columns.clear();
            self.columns
                .extend((0..dw).map(|x| 4 * (((x * 2 + 1) * sw) / (dw * 2))));
            self.width = src.0;
        }
        let mut previous = usize::MAX;
        for y in 0..dh {
            let sy = (y * 2 + 1) * sh / (dh * 2);
            if previous == sy {
                out.copy_within((y - 1) * dw..y * dw, y * dw);
                continue;
            }
            previous = sy;
            let row = &rgba[sy * sw * 4..(sy + 1) * sw * 4];
            for (pixel, &k) in out[y * dw..(y + 1) * dw].iter_mut().zip(&self.columns) {
                *pixel = u32::from_be_bytes([0, row[k], row[k + 1], row[k + 2]]);
            }
        }
        Ok(())
    }
}

/// Inspect the RGB words actually handed to the window. Only active
/// during the input tests. Sample at most 65,536 pixels, once per size.
fn sample(words: &[u32]) -> (usize, usize, usize) {
    let (mut n, mut bright) = (0, 0);
    let mut palette = [false; 4096];
    for &word in words.iter().step_by(words.len().div_ceil(65536).max(1)) {
        n += 1;
        let (r, g, b) = ((word >> 16) & 255, (word >> 8) & 255, word & 255);
        bright += usize::from(r + g + b >= 300);
        palette[((r >> 4) * 256 + (g >> 4) * 16 + (b >> 4)) as usize] = true;
    }
    (n, bright, palette.into_iter().filter(|x| *x).count())
}

pub struct Screen {
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    size: Size,
    rows: Rows,
    presents: u64,
    sampled: Option<Size>,
}
impl Screen {
    pub fn open(w: Arc<Window>) -> Result<Self, String> {
        let ctx = softbuffer::Context::new(w.clone()).map_err(|e| e.to_string())?;
        let surface = softbuffer::Surface::new(&ctx, w).map_err(|e| e.to_string())?;
        Ok(Self {
            surface,
            size: (0, 0),
            rows: Rows::default(),
            presents: 0,
            sampled: None,
        })
    }
    pub fn show(&mut self, display: &Display, size: Size, measure: bool) -> Result<(), String> {
        let rgba = display.pixels().ok_or("没有可显示的本地画幅")?;
        if self.size != size {
            count(size)?;
            let w = NonZeroU32::new(size.0).ok_or("窗口宽度为零")?;
            let h = NonZeroU32::new(size.1).ok_or("窗口高度为零")?;
            self.surface.resize(w, h).map_err(|e| e.to_string())?;
            self.size = size;
        }
        let mut b = self.surface.buffer_mut().map_err(|e| e.to_string())?;
        // A platform can finish rotating between resize and buffer_mut.
        let received = (b.width().get(), b.height().get());
        self.rows.paint(display.extent(), rgba, received, &mut b)?;
        let reading =
            (measure && received == size && self.presents >= 7 && self.sampled != Some(size))
                .then(|| sample(&b));
        b.present().map_err(|e| e.to_string())?;
        self.presents = self.presents.saturating_add(1);
        if let Some((n, bright, colours)) = reading {
            let (w, h) = display.extent();
            log::info!(
                "PROBE paper {} {w} {h} {} {} {n} {bright} {colours}",
                self.presents,
                received.0,
                received.1
            );
            self.sampled = Some(size);
        }
        if size != received {
            self.size = (0, 0);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn measurements_use_the_resized_window_and_have_a_fixed_cost() {
        assert_eq!(sample(&[0; 512]), (512, 0, 1));
        assert_eq!(sample(&[0xff8877, 0xff8876, 0x0080ff, 0x001000]), (4, 3, 3));
        let p = vec![0xffffff; 1280 * 800];
        let (n, bright, colours) = sample(&p);
        assert!(n <= 65536);
        assert_eq!((bright, colours), (n, 1));
    }
    #[test]
    fn surface_is_not_a_new_coordinate_system() {
        for (w, h, k) in [
            (320, 640, 1.),
            (1179, 2556, 3.),
            (2256, 1560, 2.),
            (5120, 2880, 2.),
            (2048, 1280, 1.25),
        ] {
            let d = density((w, h), k);
            let width = w as f32 / k;
            let height = h as f32 / k;
            let pixels = (width * d).round() * (height * d).round();
            assert!(d <= k && d > 0. && pixels <= 512000.0);
            assert!((width * d).max(height * d) <= 1600.01);
            // A touch three quarters along either axis keeps its centre.
            for (physical, logical) in [(w, width), (h, height)] {
                let screen = 0.75 * physical as f32;
                let left = (screen / k * d).floor();
                assert!((left - 0.75 * (logical * d).round()).abs() < 1.5)
            }
        }
        assert_eq!(density((320, 640), 1.0), 1.0);
    }
    #[test]
    fn native_byte_order_and_repeated_scanlines() {
        let mut rows = Rows::default();
        let p = [
            243, 0, 12, 255, 0, 226, 7, 255, 9, 42, 185, 255, 250, 224, 188, 255,
        ];
        let mut out = [0; 12];
        rows.paint((2, 2), &p, (4, 3), &mut out).unwrap();
        assert_eq!(&out[0..4], &[0xf3000c, 0xf3000c, 0x00e207, 0x00e207]);
        assert_eq!(&out[4..8], &[0x092ab9, 0x092ab9, 0xfae0bc, 0xfae0bc]);
        assert_eq!(&out[4..8], &out[8..12]);
        rows.paint((1, 4), &p, (4, 3), &mut out).unwrap();
        assert_eq!(&out[0..4], &[0xf3000c; 4]);
        rows.paint((4, 1), &p, (3, 4), &mut out).unwrap();
        assert_eq!(&out[9..], &[0xf3000c, 0x092ab9, 0xfae0bc]);
    }
    #[test]
    fn resized_and_short_buffers_are_rejected_before_writing() {
        let mut rows = Rows::default();
        let mut out = [42; 4];
        for (a, b) in [
            ((2, 3), (2, 2)),
            ((2, 2), (2, 1)),
            ((0, 2), (2, 2)),
            ((2, 2), (u32::MAX, u32::MAX)),
        ] {
            assert!(rows.paint(a, &[0; 16], b, &mut out).is_err());
            assert_eq!(out, [42; 4]);
        }
        assert!(count((8192, 8192)).is_err());
        assert!(count((5120, 2880)).is_ok());
    }
}
