//! Local-scale views. The cloud uses equal-solid-angle samples of the
//! engine's actual wave functions, weighted by the spherical Jacobian.
use super::{
    Buffer, mix,
    raster::{Projection, rgba},
};
use crate::micro::{BeadView, CloudView, CrystalView};
use inf_core::{V3, v3};

pub(super) fn beads(dst: &mut Buffer, v: &BeadView) {
    if v.back {
        dst.clear([5, 10, 18])
    }
    let p = Projection::new(dst, v.cam, v.near);
    for b in v.beads {
        let gap = (b.pos - v.cam.eye).len() - b.radius;
        let fade = v.fade * (-(gap as f32).max(0.) * v.fog).exp();
        if fade < 0.008 {
            continue;
        }
        let c = b.color;
        if let Some(d) = p.dot(p.view(b.pos)) {
            let size = d.inv * p.scale[1] * b.radius as f32;
            if size < 0.86 {
                dst.glow(d, 1.4, rgba([c[0], c[1], c[2]], 168., fade));
                continue;
            }
            if c[3] > 0. {
                dst.glow(
                    d,
                    (size * 1.8).min(64.),
                    rgba([c[0], c[1], c[2]], 37. * c[3], fade),
                )
            }
        }
        dst.sphere(p, b.pos, b.radius, |n, ray| {
            let diffuse = n.dot(v.tone.light).max(0.) as f32;
            let shine = (v.tone.light - ray.norm()).norm().dot(n).max(0.) as f32;
            let l = 62. + 164. * diffuse + 96. * c[3];
            rgba(
                [c[0], c[1], c[2]].map(|x| x.max(0.).sqrt() + 0.42 * shine.powi(12)),
                l,
                fade,
            )
        });
    }
}
pub(super) fn cloud(dst: &mut Buffer, v: &CloudView) {
    if v.back {
        dst.clear([4, 7, 14])
    }
    if v.charge <= 0. || !v.a.valid() || v.b.is_some_and(|b| !b.valid()) {
        return;
    }
    let p = Projection::new(dst, v.cam, 0.0000001);
    let extent =
        v.a.extent(v.charge)
            .max(v.b.map_or(0., |b| b.extent(v.charge)));
    let part = if v.b.is_some() {
        v.mix.clamp(0., 1.)
    } else {
        0.
    };
    let (s, c) = v.phase.sin_cos();
    let points = 10240;
    for i in 0..points {
        let angle = i as f64 * 2.399963229728653;
        let t = ((i * 1123) % points) as f64;
        let y = 2. * (t + 0.5) / points as f64 - 1.;
        let l = (1. - y * y).sqrt();
        let (sin, cos) = angle.sin_cos();
        let u = (i as f64 + 0.5) / points as f64;
        let radius = extent * u * u;
        let pos = v3(l * cos, y, l * sin) * radius;
        let Some(d) = p.dot(p.view(pos)) else {
            continue;
        };
        let a = v.a.psi(v.charge, pos) * (1. - part).sqrt();
        let b = v.b.map_or(0., |orb| orb.psi(v.charge, pos)) * part.sqrt();
        let real = a + c * b;
        let density = (real * real + (s * b).powi(2)) * radius * radius * 2. * u * extent;
        let gain = (density as f32).min(3.) * v.fade;
        let color = if real >= 0. { v.tone.x } else { v.tone.y };
        let rad = (extent as f32 * d.inv * p.scale[1] * 0.032).clamp(1.4, 6.);
        dst.glow(d, rad, rgba(color.map(f32::sqrt), 84., gain));
    }
}

// Signed distance to the folded sponge used by micro.wgsl.
fn sponge(p: V3, (s, c): (f64, f64), levels: usize) -> (f64, f64) {
    let mut a = p + v3(1., 1., 1.);
    let mut trap: f64 = 9.;
    let mut k = 1.;
    for _ in 0..levels {
        let (mut x, mut y, mut z) = (a.x.abs(), a.y.abs(), a.z.abs());
        if x < y {
            std::mem::swap(&mut x, &mut y)
        }
        if x < z {
            std::mem::swap(&mut x, &mut z)
        }
        if y < z {
            std::mem::swap(&mut y, &mut z)
        }
        let x = 3. * x - 2.;
        let y = 3. * y - 2.;
        let z = 3. * z - if z < 1. / 3. { 0. } else { 2. };
        let m = (x + y + z) / 3.;
        let rot = s * 0.5773502691896258;
        a = v3(
            (x - m) * c + (z - y) * rot + m,
            (y - m) * c + (x - z) * rot + m,
            (z - m) * c + (y - x) * rot + m,
        );
        k *= 3.;
        trap = trap.min(((a.x * a.x + a.y * a.y).sqrt() - 1.1).abs() + a.z.abs() * 0.2)
    }
    let q = v3(a.x.abs() - 1., a.y.abs() - 1., a.z.abs() - 1.);
    let outer = v3(q.x.max(0.), q.y.max(0.), q.z.max(0.)).len();
    ((outer + q.x.max(q.y).max(q.z).min(0.)) / k, trap)
}

pub(super) fn crystal(dst: &mut Buffer, v: &CrystalView) {
    let p = Projection::new(dst, v.cam, 1e-8);
    let turn = (v.turn as f64).sin_cos();
    let step = (dst.width.max(dst.height) / 156).clamp(1, 4);
    let pixel = (step as f64) / p.scale[1] as f64;
    let offset = v.cam.eye + v3(0.9, 0.9, 0.9);
    for y in (0..dst.height).step_by(step) {
        for x in (0..dst.width).step_by(step) {
            let ray = p
                .ray((x as f32) + step as f32 * 0.5, y as f32 + step as f32 * 0.5)
                .norm();
            let b = offset.dot(ray);
            let d = b * b - offset.len2() + 3.6 * 3.6;
            let mut color = [6., 10., 20., v.solid * v.fade];
            if d > 0. {
                let mut t = (-b - d.sqrt()).max(0.);
                for _ in 0..32 {
                    if t > -b + d.sqrt() {
                        break;
                    }
                    let eps = (t * pixel * 0.66).max(0.000001);
                    let levels = if eps < 0.00024 {
                        9
                    } else if eps < 0.004 {
                        6
                    } else {
                        4
                    };
                    let pos = v.cam.eye + ray * t;
                    let (dist, trap) = sponge(pos, turn, levels);
                    if dist < eps {
                        let delta = |axis| sponge(pos + axis * eps, turn, levels).0 - dist;
                        let n = v3(delta(V3::X), delta(V3::Y), delta(V3::Z)).norm();
                        let k = (trap as f32 * 0.61).min(1.);
                        let c = std::array::from_fn(|i| {
                            mix(v.tone.x[i], v.tone.y[i], k).max(0.).sqrt()
                        });
                        let sun = n.dot(v.tone.light).max(0.) as f32;
                        let rim = 1. - n.dot(ray).abs() as f32;
                        color = rgba(c, 64. + 157. * sun + v.glow * rim * 60., v.fade);
                        break;
                    }
                    t += dist;
                }
            }
            for j in y..(y + step).min(dst.height) {
                for i in x..(x + step).min(dst.width) {
                    Buffer::blend(&mut dst.ink[j * dst.width + i], color)
                }
            }
        }
    }
}
