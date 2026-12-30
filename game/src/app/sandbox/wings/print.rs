use super::{Forecast, panel::Space};
use crate::app::{pen::*, touch::id};
use inf_core::{V4, m};
use inf_physics::cosmos::Shape;
use inf_renderer::Align;

const BLUE: [f32; 3] = [0.29, 0.79, 0.99];
const GOLD: [f32; 3] = [1., 0.67, 0.26];

pub(super) fn night(p: &mut Pen) {
    let d = p.w.min(p.h);
    p.ui.grad(
        0.,
        0.,
        p.w,
        p.h,
        0.,
        of([0.025, 0.062, 0.102], 1.),
        of([0.018, 0.02, 0.035], 1.),
    );
    p.ui.glow(
        p.w * 0.18,
        p.h * 0.34,
        d * 0.69,
        of([0.035, 0.17, 0.26], 0.65),
    );
    p.ui.glow(
        p.w * 0.91,
        p.h * 0.37,
        d * 0.61,
        of([0.25, 0.105, 0.063], 0.33),
    );
    for i in 1..=97u32 {
        let a = i.wrapping_mul(2654435769);
        p.ui.disc(
            p.w * (a as u16 as f32 / 65536.),
            p.h * (a.rotate_left(14) as u16 as f32 / 65536.),
            (0.38 + 0.07 * ((a >> 21) & 7) as f32) * p.u,
            of(IVORY, 0.17 + ((a >> 6) & 7) as f32 * 0.038),
        );
    }
}

pub(super) fn orbits(
    p: &mut Pen,
    r: Space,
    f: &Forecast,
    index: usize,
    angle: &mut [f64; 2],
    fourth: &mut bool,
    shape: Shape,
) -> Option<f64> {
    let u = r.u;
    let floor = r.y + r.h - 53. * u;
    let view = p.press(id("flutter-view"), r.x, r.y, r.w, floor - r.y);
    if view.down {
        angle[0] += f64::from(view.by[0] / u) * 0.008;
        angle[1] = (angle[1] + f64::from(view.by[1] / u) * 0.008).clamp(-1.57, 1.57);
    }
    let key = if *fourth { "看 Z" } else { "看 W" };
    if p.pill(
        id("flutter-w"),
        r.x + r.w - 61. * u,
        r.y,
        61. * u,
        35. * u,
        key,
        false,
    ) {
        *fourth = !*fourth;
        *angle = [0., 0.];
    }
    let [yaw, pitch] = *angle;
    let (sy, cy) = m::sincos(yaw);
    let (sp, cp) = m::sincos(pitch);
    let project = |v: V4| {
        let z = if *fourth { v.w } else { v.z };
        [cy * v.x - sy * z, cp * (sy * v.x + cy * z) - sp * v.y]
    };
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    let mut paths = Vec::with_capacity(f.samples.len());
    // Each star is unwrapped through the closest image from its previous
    // point. Subtract the floating origin before converting a pixel to f32.
    let mut prev = [[f.samples[0].positions[0][0]; 3]; 2];
    let mut coords = [[V4::ZERO; 3]; 2];
    for s in &f.samples {
        let mut row = [[[0.; 2]; 3]; 2];
        for i in 0..2 {
            for j in 0..3 {
                let v = s.positions[i][j];
                coords[i][j] += shape.nearest(v - prev[i][j]);
                prev[i][j] = v;
                row[i][j] = project(coords[i][j]);
                for (k, q) in row[i][j].iter().enumerate() {
                    min[k] = min[k].min(*q);
                    max[k] = max[k].max(*q);
                }
            }
        }
        paths.push(row);
    }
    let mid = [r.x + r.w * 0.5, (r.y + floor + 26. * u) * 0.5];
    let ww = f64::from(r.w - 26. * u);
    let hh = f64::from(floor - r.y - 51. * u);
    let scale = (ww / (max[0] - min[0]).max(1.0e-80)).min(hh / (max[1] - min[1]).max(1.0e-80));
    let point = |v: [f64; 2]| {
        std::array::from_fn::<_, 2, _>(|i| {
            mid[i] + ((v[i] - 0.5 * min[i] - 0.5 * max[i]) * scale) as f32
        })
    };
    for i in 0..3 {
        let rad = (0.13 + i as f32 * 0.12) * (ww.min(hh) as f32);
        p.ui.ring(mid[0], mid[1], rad, 0.7 * u, of(IVORY, 0.085));
    }
    for (i, ink) in [BLUE, GOLD].into_iter().enumerate() {
        for j in [1, 2, 0] {
            let mut prev = point(paths[0][i][j]);
            let stride = if j == 0 { 1 } else { 3 };
            for k in (1..paths.len()).step_by(stride) {
                let to = (k + stride - 1).min(paths.len() - 1);
                let q = point(paths[to][i][j]);
                let alpha = if j != 0 {
                    0.13
                } else if k > index {
                    0.37
                } else {
                    0.94
                };
                if j != 0 || i != 0 || (k / 4) % 2 == 0 {
                    p.ui.line(
                        prev[0],
                        prev[1],
                        q[0],
                        q[1],
                        if j == 0 { 1.64 * u } else { 0.84 * u },
                        of(ink, alpha),
                    );
                }
                prev = q;
            }
            let [x, y] = point(paths[index][i][j]);
            let size = if j == 0 { 4.2 * u } else { 2.45 * u };
            p.ui.glow(x, y, 5.4 * size, of(ink, if j == 0 { 0.68 } else { 0.22 }));
            p.ui.disc(x, y, size, of(ink, 0.92));
            if j == 0 {
                p.ui.ring(x, y, (8. + i as f32 * 3.) * u, 1.35 * u, of(ink, 0.98));
                p.ui.disc(x, y, size * 0.48, of(IVORY, 0.94));
            }
        }
    }
    let a = point(paths[index][0][0]);
    let b = point(paths[index][1][0]);
    p.ui.line(a[0], a[1], b[0], b[1], 1.05 * u, of(IVORY, 0.7));
    for (i, (ink, label)) in [(BLUE, "原轨迹"), (GOLD, "推后")].into_iter().enumerate() {
        let x = r.x + (5. + i as f32 * 63.) * u;
        let y = r.y + 14. * u;
        p.ui.disc(x, y, 3.4 * u, of(ink, 1.));
        p.text(
            x + 8. * u,
            y + 4. * u,
            11.6 * u,
            label,
            Align::Left,
            of(ink, 1.),
        );
    }
    p.text(
        r.x + 123. * u,
        r.y + 18. * u,
        11.6 * u,
        if *fourth { "XW 投影" } else { "XZ 投影" },
        Align::Left,
        of(IVORY, 0.64),
    );
    graph(
        p,
        Space {
            y: floor,
            h: 53. * u,
            ..r
        },
        f,
        index,
    )
}

/// Horizontal position is elapsed time, not the step number. One diameter
/// is the dashed threshold, including when every sample falls short of it.
fn graph(p: &mut Pen, r: Space, f: &Forecast, index: usize) -> Option<f64> {
    let u = r.u;
    let l = r.x + 10. * u;
    let w = r.w - 20. * u;
    let y = r.y + 40. * u;
    let z = f.samples.last().unwrap().elapsed.max(1.0e-80);
    let peak = f.samples.iter().map(|s| s.apart).fold(1.1f64, f64::max);
    let at = |i: usize| {
        let s = f.samples[i];
        [
            l + w * (s.elapsed / z) as f32,
            y - 34. * u * (s.apart / peak) as f32,
        ]
    };
    let edge = y - 34. * u * (1. / peak) as f32;
    p.ui.line(l, y, l + w, y, u, of(IVORY, 0.26));
    for i in 0..29 {
        let x = l + w * i as f32 / 29.;
        p.ui.line(x, edge, x + w / 58., edge, u, of(IVORY, 0.43));
    }
    let mut a = at(0);
    for i in 1..f.samples.len() {
        let b = at(i);
        p.ui.line(
            a[0],
            a[1],
            b[0],
            b[1],
            1.75 * u,
            of(if f.samples[i].apart >= 1. { GOLD } else { BLUE }, 0.95),
        );
        a = b;
    }
    if let Some(k) = f.first {
        let [x, q] = at(k);
        p.ui.disc(x, q, 3.6 * u, of(GOLD, 1.));
        p.ui.ring(x, q, 6.8 * u, u, of(GOLD, 0.72));
    }
    let [x, q] = at(index);
    p.ui.line(x, r.y, x, y + 4. * u, 1.1 * u, of(IVORY, 0.9));
    p.ui.disc(x, q, 4. * u, of(IVORY, 1.));
    let drag = p.press(id("flutter-time"), r.x, r.y, r.w, r.h);
    (drag.down || drag.fresh && drag.clicked).then(|| f64::from((drag.at[0] - l) / w).clamp(0., 1.))
}
