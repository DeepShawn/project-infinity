//! A small perspective rasterizer. Subtract the eye in f64 in layer
//! coordinates. Only clipped screen coordinates and 1/z go through f32.
use super::{Buffer, Rgba, len, mix};
use crate::deep::Camera;
use inf_core::{V3, v3};

#[derive(Clone, Copy)]
pub(crate) struct Plane {
    pub normal: V3,
    pub bias: f64,
}
impl Plane {
    pub fn at(self, p: V3) -> f64 {
        self.normal.dot(p) + self.bias
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Projection {
    pub cam: Camera,
    pub half: [f32; 2],
    pub scale: [f32; 2],
    pub near: f64,
    pub cut: Option<Plane>,
}
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Dot {
    pub x: f32,
    pub y: f32,
    pub inv: f32,
}
impl Projection {
    pub fn new(dst: &Buffer, cam: Camera, near: f64) -> Self {
        let half = [dst.width as f32 * 0.5, dst.height as f32 * 0.5];
        let scale = std::array::from_fn(|i| half[i] / cam.tan[i].max(1e-9) as f32);
        Self {
            cam,
            half,
            scale,
            near: near.max(1e-12),
            cut: None,
        }
    }
    #[inline]
    pub fn ray(self, x: f32, y: f32) -> V3 {
        let [r, u, b] = self.cam.axes;
        r * ((x - self.half[0]) / self.scale[0]) as f64
            - u * ((y - self.half[1]) / self.scale[1]) as f64
            - b
    }
    #[inline]
    pub fn relative(self, q: V3) -> V3 {
        let [r, u, b] = self.cam.axes;
        v3(q.dot(r), -q.dot(u), -q.dot(b))
    }
    #[inline]
    pub fn view(self, p: V3) -> V3 {
        self.relative(p - self.cam.eye)
    }
    #[inline]
    pub fn project(self, v: V3) -> Dot {
        let inv = (1. / v.z) as f32;
        Dot {
            x: self.half[0] + (v.x as f32) * self.scale[0] * inv,
            y: self.half[1] + (v.y as f32) * self.scale[1] * inv,
            inv,
        }
    }
    #[inline]
    pub fn dot(self, v: V3) -> Option<Dot> {
        if v.z < self.near || self.cut.is_some_and(|c| c.at(v) < 0.) {
            return None;
        }
        let d = self.project(v);
        (d.x.is_finite() && d.y.is_finite() && d.inv.is_finite()).then_some(d)
    }
    // The intersection of a triangle with two half-spaces has at most
    // five vertices. Preserve winding through both cuts.
    pub fn triangle(self, v: [V3; 3], mut draw: impl FnMut([Dot; 3])) {
        if v.iter().all(|p| p.z >= self.near) && self.cut.is_none() {
            draw(v.map(|p| self.project(p)));
            return;
        }
        let mut t = [V3::ZERO; 6];
        t[..3].copy_from_slice(&v);
        let mut n = 3;
        for c in [
            Some(Plane {
                normal: V3::Z,
                bias: -self.near,
            }),
            self.cut,
        ]
        .into_iter()
        .flatten()
        {
            let prev = t;
            let count = n;
            n = 0;
            let mut a = prev[count - 1];
            let mut da = c.at(a);
            for &b in &prev[..count] {
                let db = c.at(b);
                if (da < 0.) != (db < 0.) {
                    t[n] = a + (b - a) * (da / (da - db));
                    n += 1;
                }
                if db >= 0. {
                    t[n] = b;
                    n += 1
                }
                a = b;
                da = db;
            }
            if n < 3 {
                return;
            }
        }
        let first = self.project(t[0]);
        for pair in t[1..n].windows(2) {
            draw([first, self.project(pair[0]), self.project(pair[1])])
        }
    }
    pub fn segment(self, [mut a, mut b]: [V3; 2]) -> Option<[Dot; 2]> {
        for c in [
            Some(Plane {
                normal: V3::Z,
                bias: -self.near,
            }),
            self.cut,
        ]
        .into_iter()
        .flatten()
        {
            let da = c.at(a);
            let db = c.at(b);
            if da < 0. && db < 0. {
                return None;
            }
            if da < 0. {
                a = a + (b - a) * (da / (da - db));
            }
            if db < 0. {
                b = b + (a - b) * (db / (db - da));
            }
        }
        Some([self.project(a), self.project(b)])
    }
}

pub(crate) fn rgba(c: [f32; 3], k: f32, a: f32) -> Rgba {
    [c[0] * k, c[1] * k, c[2] * k, a]
}
pub(crate) fn f3(v: [f32; 3]) -> V3 {
    v3(v[0] as f64, v[1] as f64, v[2] as f64)
}

impl Buffer {
    #[inline]
    pub(crate) fn rect(&self, x: f32, y: f32, rx: f32, ry: f32) -> [usize; 4] {
        [
            (x - rx) as usize,
            (y - ry) as usize,
            (((x + rx) as usize).saturating_add(1)).min(self.width),
            (((y + ry) as usize).saturating_add(1)).min(self.height),
        ]
    }
    #[inline]
    pub(crate) fn glow(&mut self, d: Dot, rad: f32, c: Rgba) {
        if c[3] <= 0. || d.inv <= 0. || rad <= 0. {
            return;
        }
        let r = rad.max(0.76);
        let [x0, y0, x1, y1] = self.rect(d.x, d.y, r, r);
        if x0 >= x1 {
            return;
        }
        let k = 1. / (r * r);
        for y in y0..y1 {
            let v = (y as f32 + 0.5 - d.y).powi(2);
            for x in x0..x1 {
                let s = 1. - (v + (x as f32 + 0.5 - d.x).powi(2)) * k;
                let i = y * self.width + x;
                if s <= 0. || self.depth[i] > d.inv * 1.001 {
                    continue;
                }
                let p = &mut self.ink[i];
                for l in 0..3 {
                    p[l] = (p[l] as f32 + c[l] * s * s * c[3]) as u8
                }
            }
        }
    }

    /// Use signed area for both windings. The depth plane is affine in
    /// screen space for reciprocal z. Infinity in the depth array masks
    /// pixels outside the active portal.
    #[inline]
    pub(crate) fn cover(
        &mut self,
        [a, b, c]: [Dot; 3],
        mut paint: impl FnMut(&mut Self, usize, f32),
    ) {
        let x0 = a.x.min(b.x).min(c.x) as usize;
        let y0 = a.y.min(b.y).min(c.y) as usize;
        let x1 = ((a.x.max(b.x).max(c.x) + 1.) as usize).min(self.width);
        let y1 = ((a.y.max(b.y).max(c.y) + 1.) as usize).min(self.height);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let bx = b.x - a.x;
        let by = b.y - a.y;
        let cx = c.x - a.x;
        let cy = c.y - a.y;
        let area = bx * cy - by * cx;
        if !area.is_finite() || area.abs() < 0.00001 {
            return;
        }
        let u = cy / area;
        let v = -cx / area;
        let s = -by / area;
        let t = bx / area;
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - a.y;
            let start = dy * v;
            let end = dy * t;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - a.x;
                let wb = dx * u + start;
                let wc = dx * s + end;
                let wa = 1. - wb - wc;
                if wa.min(wb).min(wc) < -0.000006 {
                    continue;
                }
                let z = wa * a.inv + wb * b.inv + wc * c.inv;
                let i = y * self.width + x;
                if z > self.depth[i] && z.is_finite() {
                    paint(self, i, z)
                }
            }
        }
    }
    pub(crate) fn fill(&mut self, p: Projection, tri: [V3; 3], color: Rgba) {
        if color[3] <= 0. {
            return;
        }
        p.triangle(tri, |v| {
            self.cover(v, |s, i, z| {
                Self::blend(&mut s.ink[i], color);
                if color[3] > 0.42 {
                    s.depth[i] = z;
                }
            })
        })
    }
    pub(crate) fn line(&mut self, p: Projection, points: [V3; 2], width: f32, c: Rgba) {
        let Some([a, b]) = p.segment(points) else {
            return;
        };
        self.stroke(a, b, width, c);
    }
    pub(crate) fn stroke(&mut self, a: Dot, b: Dot, width: f32, c: Rgba) {
        let r = width.max(0.3) * 0.5 + 0.6;
        if c[3] <= 0. {
            return;
        }
        let bx = b.x - a.x;
        let by = b.y - a.y;
        let inv = 1. / (bx * bx + by * by).max(1e-9);
        // Restrict the candidate interval along the long axis. Beams can
        // extend well beyond the near plane and the edge of the picture.
        let flip = by.abs() > bx.abs();
        let [x, y, dx, dy, w, h] = if flip {
            [a.y, a.x, by, bx, self.height as f32, self.width as f32]
        } else {
            [a.x, a.y, bx, by, self.width as f32, self.height as f32]
        };
        let m = if dx.abs() > 0.00001 { dy / dx } else { 0. };
        for i in (x.min(x + dx) - r) as usize..(x.max(x + dx) + r + 1.).min(w) as usize {
            let u = i as f32 + 0.5 - x;
            let mid = y + m * u;
            for j in (mid - 1.51 * r) as usize..(mid + 1.51 * r + 1.).min(h) as usize {
                let v = j as f32 + 0.5 - y;
                let t = ((dx * u + dy * v) * inv).clamp(0., 1.);
                let amount = (r - len(u - dx * t, v - dy * t)).clamp(0., 1.);
                let id = if flip {
                    i * self.width + j
                } else {
                    j * self.width + i
                };
                if amount > 0. && mix(a.inv, b.inv, t) * 1.001 >= self.depth[id] {
                    Self::blend(&mut self.ink[id], [c[0], c[1], c[2], c[3] * amount]);
                }
            }
        }
    }
}
