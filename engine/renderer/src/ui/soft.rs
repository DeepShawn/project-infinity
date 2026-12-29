//! Rasterize the same instanced draw list the GPU sees. Inverting the
//! two half-axes handles angled lines, squashed rings and projected facets.
//! Restrict long diagonal strokes to their true span on every scanline.
use super::{Quad, Ui};
use crate::soft::{Buffer, Mask, len, mix};
use std::f32::consts::TAU;

const PALETTE: [u32; 16] = [
    0x0B0E17, 0x222F55, 0x6E2B45, 0x1E6657, 0x8F5535, 0x505565, 0xB4B6BC, 0xF4EBD9, 0xD9483B,
    0xE88A3C, 0xF1C86A, 0x6FB962, 0x4F8FD6, 0x8A7CB5, 0xE88FA2, 0xEEC6A0,
];
#[inline]
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[inline]
fn rounded(x: f32, y: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let k = r.min(hx).min(hy);
    let x = x.abs() - hx + k;
    let y = y.abs() - hy + k;
    x.max(y).min(0.) + len(x.max(0.), y.max(0.)) - k
}

#[inline]
fn clip_span(slope: f32, b: f32, lim: f32, x0: &mut f32, x1: &mut f32) {
    if slope.abs() < 1e-9 {
        return;
    }
    let t = -b / slope;
    let half = lim / slope.abs() + 0.01;
    *x0 = x0.max(t - half);
    *x1 = x1.min(t + half);
}

pub(crate) fn draw(dst: &mut Buffer, ui: &Ui, atlas: Mask<'_>, last: &Buffer) {
    for q in &ui.quads {
        stamp(dst, q, &atlas, last)
    }
}
fn stamp(dst: &mut Buffer, q: &Quad, m: &Mask<'_>, last: &Buffer) {
    let [cx, cy] = q.pos;
    let [ax, ay] = q.ax;
    let [bx, by] = q.ay;
    let det = ax * by - ay * bx;
    if det.abs() < 1e-6 || !det.is_finite() {
        return;
    }
    let (hx, hy) = (len(ax, ay), len(bx, by));
    let [r, width, blur, shape] = q.p;
    let kind = shape as u8;
    let [left, top, right, bottom] = q.clip;
    let pad = match kind {
        0 => 1. + blur * 1.5,
        2..=6 => 1.,
        _ => 0.,
    };
    let (k, j) = (1. + pad / hx, 1. + pad / hy);
    let dx = k * ax.abs() + j * bx.abs();
    let dy = k * ay.abs() + j * by.abs();
    let x0 = left.max(cx - dx) - 0.5;
    let x1 = right.min(cx + dx) + 0.5;
    let y0 = (top.max(cy - dy) - 0.5).max(0.) as usize;
    let y1 = ((bottom.min(cy + dy) + 0.5).max(0.) as usize).min(dst.height);
    let du = by / det;
    let dv = -ay / det;
    let [s, t, w, h] = q.uv;
    let c0 = q.c0.map(f32::from);
    let delta = std::array::from_fn::<_, 4, _>(|i| q.c1[i] as f32 - c0[i]);
    for py in y0..y1 {
        let d = py as f32 + 0.5 - cy;
        let bu = -d * bx / det;
        let bv = d * ax / det;
        let (mut a, mut b) = (x0 - cx, x1 - cx);
        if ay != 0. || bx != 0. {
            clip_span(du, bu, k, &mut a, &mut b);
            clip_span(dv, bv, j, &mut a, &mut b);
        }
        let start = (cx + a).max(0.) as usize;
        let end = ((cx + b + 1.).max(0.) as usize).min(dst.width);
        if start >= end {
            continue;
        }
        let row = py * dst.width;
        for (off, px) in dst.ink[row + start..row + end].iter_mut().enumerate() {
            let sx = (start + off) as f32 + 0.5;
            let sy = py as f32 + 0.5;
            let u = du * (sx - cx) + bu;
            let v = dv * (sx - cx) + bv;
            if u.abs() > k || v.abs() > j {
                continue;
            }
            let x = u * hx;
            let y = v * hy;
            let i = (u + 1.) * 0.5;
            let f = (v + 1.) * 0.5;
            let shade = f.clamp(0., 1.);
            let mut c = std::array::from_fn::<_, 4, _>(|n| c0[n] + delta[n] * shade);
            let opacity = match kind {
                0 => {
                    let distance = rounded(x, y, hx, hy, r);
                    if width > 0. {
                        0.5 + width * 0.5 - (distance + width * 0.5).abs()
                    } else if blur > 0. {
                        smooth(0.5 - distance / (2. * blur))
                    } else {
                        0.5 - distance
                    }
                }
                1 => {
                    let value = m.at(mix(s, w, i), mix(t, h, f)) as f32 / 255.;
                    value * (1.15 - 0.15 * value)
                }
                2 => {
                    let flat = w.max(0.02);
                    let y = y / flat;
                    let dist = len(x, y);
                    if (dist - r).abs() * flat > width + 1. {
                        continue;
                    }
                    let a = y.atan2(x) - blur;
                    let over = ((a - TAU * (a / TAU).round()).abs() - s).max(0.) * dist;
                    let shrink = dist / len(x, y / flat).max(0.001);
                    width + 0.5 - len((dist - r) * shrink, over)
                }
                3 | 5 => {
                    let tx = mix(s, w, i);
                    let ty = mix(t, h, f);
                    let col = if kind == 3 {
                        last.sample(tx, ty)
                    } else {
                        let k = PALETTE[(m.at(tx, ty) >> 4) as usize];
                        [
                            ((k >> 16) & 255) as f32,
                            ((k >> 8) & 255) as f32,
                            (k & 255) as f32,
                        ]
                    };
                    for b in 0..3 {
                        c[b] *= col[b] / 255.;
                    }
                    0.5 - rounded(x, y, hx, hy, r)
                }
                4 => {
                    let g = (1. - len(u, v)).max(0.);
                    g * g * g
                }
                7 => {
                    if u + v > 0. {
                        continue;
                    }
                    1.
                }
                8 => {
                    let wave = mix(mix(s, t, i), mix(w, h, i), f);
                    let strength = wave.abs() / (wave.abs() + if r > 0.5 { 0.148 } else { 0.026 });
                    let color = if wave > 0. {
                        [251., 158., 61.]
                    } else {
                        [22., 177., 216.]
                    };
                    let lum = 0.86 + 0.14 / (1. + (wave * 13. - (wave * 13.).round()).abs() * 14.);
                    for b in 0..3 {
                        c[b] = mix([4., 10., 19.][b], color[b], strength) * lum
                    }
                    1.
                }
                _ => fields::paint(kind, &mut c, q, [x, y], [hx, hy]),
            };
            if opacity <= 0. {
                continue;
            }
            let edge = (sx - left).min(sy - top).min(right - sx).min(bottom - sy);
            c[3] *= opacity.min(1.) * (edge + 0.5).clamp(0., 1.) / 255.;
            Buffer::blend(px, c);
        }
    }
}

mod fields;
#[cfg(test)]
mod tests;
