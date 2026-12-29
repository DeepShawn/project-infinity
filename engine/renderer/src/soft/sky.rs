//! Reproject the same particles and galaxy orbits as the hardware
//! renderer, with a bounded number of samples and compact light kernels.
use super::{
    Buffer, Paper, StarField, mix,
    raster::{Projection, f3, rgba},
};
use crate::deep::{Camera, GalaxyView, IsleView, WebView};
use inf_core::Quat;
use inf_universe::web::Web;

pub(super) fn web(dst: &mut Buffer, v: &WebView, w: &Web) {
    if v.fade <= 0. {
        return;
    }
    let cam = Projection::new(dst, v.cam, 0.002);
    let k = (18000. / w.parcels.len().max(1) as f32)
        .sqrt()
        .clamp(0.55, 2.);
    let scale = (0.56 + 0.44 * v.growth.min(1.)) * v.bright * v.fade * k;
    let (s, c) = (v.hue * std::f32::consts::TAU).sin_cos();
    for p in &w.parcels {
        let q = f3(p.q) + f3(p.psi) * v.growth as f64;
        let r = cam.view(q);
        let Some(d) = cam.dot(r) else { continue };
        let z = r.z as f32;
        let t = (p.rho * 0.42 - 0.15).clamp(0., 1.);
        let warm = ((t - 0.39) * 2.24).clamp(0., 1.);
        let far = scale * (0.46 + p.tint) / (1. + (z - 0.8).max(0.) * 0.5);
        let rgb = [
            mix(0.18 + 0.2 * t, 1., warm),
            mix(0.38 + 0.21 * t, 0.48 + 0.4 * t, warm),
            mix(1., 0.24 + 0.4 * t, warm),
        ];
        let rgb = if v.hue == 0. {
            rgb
        } else {
            let grey = (rgb[0] + rgb[1] + rgb[2]) / 3.;
            std::array::from_fn(|i| {
                grey + c * (rgb[i] - grey) + s * 0.57735 * (rgb[(i + 2) % 3] - rgb[(i + 1) % 3])
            })
        };
        let size = (cam.scale[1] * 0.0052 * d.inv * (0.64 + p.rho * 0.45)).clamp(0.95, 3.5);
        dst.glow(
            d,
            size,
            rgba(rgb, far * (14. + 27. * p.rho + 129. * t * t), 1.),
        );
        if t > 0.55 {
            dst.glow(
                d,
                (size * 3.).min(10.),
                rgba(rgb, far * (t - 0.55) * 30., 1.),
            )
        }
    }
}

pub(super) fn galaxy(dst: &mut Buffer, v: &GalaxyView, g: &StarField) {
    if v.fade <= 0. {
        return;
    }
    let p = Projection::new(dst, v.cam, 0.0001);
    let y = g.shape.tilt;
    let x = y.any_perp();
    let z = x.cross(y);
    let gain = v.bright * v.fade;
    if let Some(d) = p.dot(p.view(inf_core::V3::ZERO)) {
        let radius = (p.scale[1] * d.inv * 0.24).min(128.);
        dst.glow(d, radius, [59., 38., 32., gain]);
        dst.glow(d, radius * 0.3, [165., 126., 81., gain]);
    }
    for (m, &light) in g.motes.iter().zip(&g.light) {
        if m.size < 0. {
            continue;
        }
        let a = g.shape.place(m, v.time % 4000.);
        let Some(d) = p.dot(p.view(x * a.x + y * a.y + z * a.z)) else {
            continue;
        };
        if m.size == 0. {
            let energy = (m.lum * v.stars * gain * (0.55 + 0.15 * d.inv).min(2.)).min(9.);
            let r = (0.82 + energy * 0.22).min(2.);
            dst.glow(d, r, rgba(light, 45., energy));
        } else {
            let r = (m.size * p.scale[1] * d.inv).clamp(1.25, 17.);
            dst.glow(d, r, rgba(light, 9., m.lum * gain));
        }
    }
}

pub(super) fn isles(dst: &mut Buffer, v: &IsleView) {
    let p = Projection::new(dst, v.cam, 1e-10);
    for b in v.isles {
        let pos = f3(b.pos);
        let Some(d) = p.dot(p.relative(pos)) else {
            continue;
        };
        let r = (b.radius * p.scale[1] * d.inv).clamp(1., 90.);
        let shade = [mix(0.62, 1., b.age), 0.78, mix(1., 0.55, b.age)];
        let gain = v.fade * v.bright * b.bright;
        dst.glow(d, (r * 0.24).max(1.4), rgba(shade, 127., gain));
        if r < 2.0 {
            continue;
        }
        let axis = f3(b.axis).norm();
        let a = axis.any_perp();
        let c = a.cross(axis);
        let n = ((r * 3.5) as usize).min(140);
        for i in 0..n {
            let u = (i as f32 + 0.5) / n as f32;
            let (s, t) = (u * b.twist + b.seed + std::f32::consts::PI * (i & 1) as f32).sin_cos();
            let direction = a * t as f64 + c * s as f64;
            if let Some(dot) = p.dot(p.relative(pos + direction * (u * b.radius) as f64)) {
                dst.glow(
                    dot,
                    (1. + r * (0.13 + 0.19 * b.round)).min(15.),
                    rgba(shade, 24. * (1. - u), gain),
                )
            }
        }
    }
}

impl Paper {
    pub(super) fn backdrop(&mut self, cam: Camera, turn: Quat, fade: f32) {
        if fade <= 0. {
            return;
        }
        let Some(s) = self.sky else { return };
        if let Some(g) = self.galaxies.touch(&s.g) {
            let cam = Camera {
                axes: cam.axes.map(|axis| turn.rot(axis)),
                eye: s.eye,
                ..cam
            };
            galaxy(
                &mut self.scene,
                &GalaxyView {
                    cam,
                    fade,
                    key: s.g,
                    time: s.time,
                    bright: s.band,
                    key_light: true,
                    stars: 1.,
                },
                g,
            )
        }
    }
}
