//! Sphere impostors are ray/sphere intersections, even when a surface
//! fills the frame. Paths and markers use the same reciprocal depth.
use super::{
    Buffer, Lens, Map, Paper, Rgba, len, mix,
    raster::{Projection, f3, rgba},
    sky,
};
use crate::space::{Ball, CHART, HAZE, Hole, Kind, SpaceView};
use inf_core::V3;
use std::f64::consts::{PI, TAU};

impl Buffer {
    pub(crate) fn sphere(
        &mut self,
        p: Projection,
        center: V3,
        r: f64,
        mut shade: impl FnMut(V3, V3) -> Rgba,
    ) {
        if r <= 0. {
            return;
        }
        let v = p.view(center);
        if v.z + r < p.near {
            return;
        }
        let [x0, y0, x1, y1] = if v.z > r + p.near {
            let d = p.project(v);
            // Conservative bounds, including the shift off axis.
            let scale = (r / (v.z - r)) as f32;
            let rx = scale * (p.scale[0] + (d.x - p.half[0]).abs());
            let ry = scale * (p.scale[1] + (d.y - p.half[1]).abs());
            self.rect(d.x, d.y, rx, ry)
        } else {
            [0, 0, self.width, self.height]
        };
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let c = center - p.cam.eye;
        let outside = c.len2() - r * r;
        for y in y0..y1 {
            for x in x0..x1 {
                let ray = p.ray(x as f32 + 0.5, y as f32 + 0.5);
                let b = ray.dot(c);
                let a = ray.len2();
                let hit = b * b - a * outside;
                if hit <= 0. {
                    continue;
                }
                let z = (b - hit.sqrt().copysign(outside)) / a;
                let i = y * self.width + x;
                let inv = z.recip() as f32;
                if z < p.near || inv <= self.depth[i] {
                    continue;
                }
                let n = (ray * z - c) / r;
                let color = shade(n, ray);
                if color[3] > 0.45 {
                    self.depth[i] = inv
                }
                Buffer::blend(&mut self.ink[i], color)
            }
        }
    }
}
fn uv(n: V3) -> [f64; 2] {
    [
        0.5 + n.z.atan2(n.x) / TAU,
        0.5 - n.y.clamp(-1., 1.).asin() / PI,
    ]
}
fn sample(map: &[[u8; 4]], w: usize, h: usize, [u, v]: [f64; 2]) -> [u8; 4] {
    if w == 0 || h == 0 {
        return [0; 4];
    }
    let x = (u * w as f64) as usize % w;
    let y = ((v * h as f64) as usize).min(h - 1);
    map.get(y * w + x).copied().unwrap_or_default()
}
impl Map {
    pub(super) fn life(&self, n: V3) -> [u8; 4] {
        sample(
            &self.rgba,
            self.w as usize,
            (self.w / 2).min(self.h) as usize,
            uv(n),
        )
    }
}
impl Paper {
    pub(super) fn space(&mut self, v: &SpaceView) {
        if v.fade <= 0. {
            return;
        }
        self.backdrop(v.cam, v.sky_turn, v.sky * v.fade);
        if let Some(stars) = &v.stars
            && let Some(g) = self.galaxies.touch(&stars.key)
        {
            sky::galaxy(&mut self.scene, stars, g)
        }
        let p = Projection::new(&self.scene, v.cam, v.near * 0.5);
        let dst = &mut self.scene;
        for s in v
            .specks
            .iter()
            .step_by(v.specks.len().div_ceil(25_000).max(1))
        {
            let pos = p.relative(f3(s.pos));
            let Some(d) = p.dot(pos) else { continue };
            let c = s.tint.map(|t| t as f32);
            let radius = if s.tint[3] < HAZE {
                (4. * v.speck_size).min(14.)
            } else {
                (v.speck_size * 0.56).max(1.)
            };
            dst.glow(d, radius, [c[0], c[1], c[2], c[3] / 255. * v.fade]);
        }
        for b in v.balls {
            let view = p.view(b.pos);
            if b.radius <= 0. || view.z + b.radius < p.near || view.z - b.radius > v.far {
                continue;
            }
            let d = p.dot(view);
            let rad = (p.scale[1] as f64 * b.radius / view.z.max(1e-14)) as f32;
            if let Some(dot) = d
                && rad < 0.9
            {
                dst.glow(dot, 1.5, rgba(b.tint, 170., v.fade * rad.max(0.25)));
                continue;
            }
            let star = b.kind == Kind::Star;
            if let Some(dot) = d
                && star
            {
                dst.glow(dot, (rad * 3.6).clamp(4., 320.), rgba(b.tint, 57., v.fade));
                dst.glow(dot, (rad * 1.8).clamp(3., 320.), rgba(b.tint, 113., v.fade))
            }
            let chart = self.charts.get(&b.chart).filter(|_| b.kind == Kind::Ground);
            let lit = v
                .suns
                .map(|s| s.map(|s| ((s.pos - b.pos).norm(), s.color, s.bright)));
            let life = v.living == Some(b.chart) && b.kind == Kind::Ground;
            dst.sphere(p, b.pos, b.radius, |n, r| {
                let mu = (-n.dot(r.norm()) as f32).max(0.);
                if star {
                    return rgba(b.tint.map(|c| 0.18 + c.sqrt()), 198. + 65. * mu, v.fade);
                }
                let q = b.spin.conj().rot(n);
                let mut glow = 0.;
                let mut albedo = if let Some(c) = chart {
                    let a = sample(c, CHART, CHART / 2, uv(q));
                    [a[0], a[1], a[2]].map(|c| c as f32 / 255.)
                } else {
                    b.tint
                };
                if b.kind == Kind::Gas {
                    let stripe = 0.46
                        + 0.23 * (q.y as f32 * 43. + b.seed).sin()
                        + 0.19 * (q.y as f32 * 23. + q.z as f32 * 0.45).sin();
                    for (i, c) in albedo.iter_mut().enumerate() {
                        *c = mix(*c, b.air[i], stripe)
                    }
                }
                if life {
                    let [plant, lamp, crops, nation] = self.life.life(q);
                    albedo[1] += 0.21 * (plant as f32 / 255.);
                    albedo[0] += 0.22 * (crops as f32 / 255.);
                    albedo[2] += v.realm * 0.38 * nation as f32 / 255.;
                    glow = lamp as f32 / 255.;
                }
                let mut rgb = [0.035; 3];
                for (dir, c, gain) in lit.iter().flatten() {
                    let s = (*gain).min(4.) * n.dot(*dir).max(0.) as f32;
                    for i in 0..3 {
                        rgb[i] += c[i] * s
                    }
                }
                for i in 0..3 {
                    rgb[i] = (albedo[i] * rgb[i].sqrt()
                        + b.air[i] * (1. - mu).powi(2).min(1.) * 0.38)
                        .max(0.)
                        + [1., 0.73, 0.42][i] * glow;
                }
                rgba(rgb, 239., v.fade)
            });
            if b.ring[3] > 0. {
                ring(dst, p, b, v.fade)
            }
        }
        for l in v.lines {
            dst.line(
                p,
                [p.view(l.a), p.view(l.b)],
                l.width,
                [
                    255. * l.color[0],
                    255. * l.color[1],
                    255. * l.color[2],
                    l.color[3] * v.fade * (0.5 + 0.5 * l.fade).min(1.),
                ],
            )
        }
        if let Some(h) = v.hole {
            lens(dst, p, h, &mut self.lens)
        }
    }
}

fn ring(dst: &mut Buffer, p: Projection, b: &Ball, fade: f32) {
    let [inner, outer, tint, amount] = b.ring;
    let [x, z] = [V3::X, V3::Z].map(|a| b.spin.rot(a) * b.radius);
    let edge = |i: f64| {
        let (s, c) = i.sin_cos();
        [inner, outer].map(|r| p.view(b.pos + (x * c + z * s) * r as f64))
    };
    let mut prev = edge(0.);
    for i in 1..=72 {
        let next = edge(TAU * i as f64 / 72.);
        let a = [222., 195., 146. + 68. * tint, amount.min(0.79) * fade];
        dst.fill(p, [prev[0], prev[1], next[0]], a);
        dst.fill(p, [next[0], next[1], prev[1]], a);
        prev = next;
    }
}

// Compact thin-lens solution. In weak fields the deflection angle is
// 2 Rs / b. At the centre we mask the critical impact parameter of a
// Schwarzschild hole. This is an angular map, not geodesic integration.
fn lens(dst: &mut Buffer, p: Projection, h: Hole, back: &mut Lens) {
    let v = p.view(h.pos);
    if h.horizon <= 0. || v.z <= 0. {
        return;
    }
    let d = p.project(v);
    let rs = p.scale[1] * (h.horizon / v.z) as f32;
    if rs < 0.018 {
        return;
    }
    let shadow = rs * 2.598076;
    let bend = 2. * p.scale[1] * rs;
    let span = (4.5 * bend.sqrt()).max(shadow * 2.5).max(4.);
    let [x0, y0, x1, y1] = dst.rect(d.x, d.y, span, span);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    back.image.clone_from(&dst.ink);
    back.idle = 0;
    back.size = (dst.width as u32, dst.height as u32);
    let axis = p.relative(h.axis);
    let normal = [axis.x as f32, axis.y as f32, axis.z as f32];
    for y in y0..y1 {
        for x in x0..x1 {
            let i = y * dst.width + x;
            if dst.depth[i] > d.inv {
                continue;
            }
            let u = x as f32 + 0.5 - d.x;
            let v = y as f32 + 0.5 - d.y;
            let r = len(u, v);
            if r >= span {
                continue;
            }
            let out = &mut dst.ink[i];
            if r <= shadow {
                *out = [1, 1, 3, 255];
                dst.depth[i] = d.inv;
                continue;
            }
            let taper = ((span - r) / (0.38 * span)).min(1.);
            let gain = 1. - bend * taper / (r * r);
            let ix = (d.x + u * gain) as usize;
            let iy = (d.y + v * gain) as usize;
            *out = if ix < dst.width && iy < dst.height {
                back.image[iy * dst.width + ix]
            } else {
                [2, 4, 9, 255]
            };
            let line = u * normal[0] + v * normal[1];
            let belt = len(r, line / normal[2].abs().max(0.075));
            let dust = (1. - (belt - shadow * 1.83).abs() / (shadow * 0.82 + 0.5)).max(0.);
            let ring = (1. - (r - shadow) / (0.18 * shadow + 1.)).max(0.);
            let k = (h.glow.max(0.) * (dust * 0.62 + ring * 0.94)).min(1.);
            Buffer::blend(out, [255., 163. + 64. * ring, 88. + 104. * ring, k]);
        }
    }
}
