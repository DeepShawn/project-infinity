//! A flat material pass with perspective-correct local coordinates for
//! joints, trigger plates, cargo, and the screen in the recursion room.
use super::*;
struct Basis {
    a: V3,
    u: V3,
    v: V3,
    origin: [f32; 4],
    s: [f32; 4],
    t: [f32; 4],
}
impl Basis {
    fn new(t: &[Vtx]) -> Option<Self> {
        let [a, b, c] = [0, 1, 2].map(|i| f3(t[i].pos));
        let e = b - a;
        let f = c - a;
        let n = e.cross(f);
        let det = n.len2();
        if det < 1e-18 {
            return None;
        }
        let origin = t[0].loc;
        let delta = |j: usize| std::array::from_fn(|i| t[j].loc[i] - origin[i]);
        Some(Self {
            a,
            u: f.cross(n) / det,
            v: n.cross(e) / det,
            origin,
            s: delta(1),
            t: delta(2),
        })
    }
    fn sample(&self, p: V3) -> [f32; 4] {
        let d = p - self.a;
        let a = d.dot(self.u) as f32;
        let b = d.dot(self.v) as f32;
        std::array::from_fn(|i| self.origin[i] + a * self.s[i] + b * self.t[i])
    }
}

pub(super) fn solids(
    dst: &mut Sheet,
    p: Projection,
    r: &Room,
    view: Viewpoint,
    h: &Hyperplane,
    lists: [&[Vtx]; 2],
    last: &Sheet,
) {
    let id = view.eye.space;
    let m = &r.moods[id as usize];
    let light = h.dir(m.sun).norm();
    let up = h.dir(r.up[id as usize]).norm();
    let sky = m.horizon.map(|c| c.sqrt() * 220.);
    // Farther lamps and shadows are omitted. The brightest nearby
    // sources are evaluated where the section intersects the object.
    let mut lamps: Vec<_> = r
        .lamps
        .iter()
        .filter(|l| l.space == id && l.reach > 0. && h.depth(l.pos).abs() < l.reach as f64)
        .map(|l| (h.project(l.pos), l.reach as f64, l.color))
        .collect();
    lamps.sort_by(|a, b| {
        (a.0 - p.cam.eye)
            .len2()
            .total_cmp(&(b.0 - p.cam.eye).len2())
    });
    lamps.truncate(5);
    for t in lists.into_iter().flat_map(|mesh| mesh.chunks_exact(3)) {
        let v = &t[0];
        let [kind, _, side, ghost] = v.mat;
        let n = v3(v.nrm[0] as f64, v.nrm[1] as f64, v.nrm[2] as f64) / 127.;
        let front = n.dot(p.cam.eye - f3(v.pos)) > 0.;
        if !front && p.cut.is_none() && ghost == 0 {
            continue;
        }
        let pos = [0, 1, 2].map(|i| f3(t[i].pos));
        let tri = pos.map(|q| p.view(q));
        if tri.iter().all(|q| q.z < p.near) {
            continue;
        }
        let center = (pos[0] + pos[1] + pos[2]) / 3.;
        let tint = [v.tint[0], v.tint[1], v.tint[2]].map(|x| x as f32 / 255.);
        let a = v.tint[3] as f32 / 255.;
        let (base, glow) = match kind {
            mat::IVORY => (m.tone, 0.),
            mat::INK => ([0.031, 0.043, 0.064], 0.),
            mat::BRASS => ([0.76, 0.49, 0.19], 0.),
            mat::CARGO => ([0.13, 0.115, 0.084], 0.12),
            mat::PLATE => ([0.058, 0.055, 0.062], 0.08 + 0.39 * a),
            mat::DOOR => ([0.18, 0.14, 0.093], 0.08),
            mat::LIGHT => (tint, 0.6 + 1.6 * a),
            mat::GLASS => ([0.16, 0.24, 0.28], 0.035),
            mat::SCREEN => ([0.013; 3], 0.),
            mat::MOSS => ([0.09, 0.21, 0.07], 0.),
            mat::CELL => (tint, 0.05 + 0.35 * a),
            _ => (tint, 0.),
        };
        let local = n.dot(up) as f32;
        let sun = n.dot(light).max(0.) as f32 * m.bright;
        let mut amount = [(0.16 + 0.21 * m.open + 0.13 * local).max(0.05); 3];
        for i in 0..3 {
            amount[i] += sun * 0.6 * m.sun_color[i]
        }
        for &(q, reach, col) in &lamps {
            let d = q - center;
            let gain = (1. - d.len() / reach).max(0.).powi(2) * n.dot(d.norm()).max(0.);
            for i in 0..3 {
                amount[i] += gain as f32 * col[i]
            }
        }
        let rgb: [f32; 3] =
            std::array::from_fn(|i| (base[i] * amount[i] + tint[i] * glow).max(0.).sqrt() * 232.);
        let Some(basis) = Basis::new(t) else { continue };
        p.triangle(tri, |points| {
            dst.cover(points, |s, index, z| {
                let x = (index % s.width) as f32 + 0.5;
                let y = (index / s.width) as f32 + 0.5;
                let distance = 1. / z;
                let hit = p.cam.eye + p.ray(x, y) * distance as f64;
                let uv = basis.sample(hit);
                let pixel = (distance / p.scale[1]).clamp(0.001, 0.08);
                let mut edge = f32::INFINITY;
                let mut seam = f32::INFINITY;
                for (i, at) in uv.iter().enumerate() {
                    if i == side as usize || v.grad[i] < 15 {
                        continue;
                    }
                    let reach = v.half[i];
                    edge = edge.min((reach - at.abs()).abs());
                    if reach >= 1.8 {
                        seam = seam.min(((at.abs() + 1.2) % 2.4 - 1.2).abs())
                    }
                }
                let mut color = rgb;
                let brass = [228., 176., 96.];
                if ghost != 0 {
                    if (index + index / s.width) % 4 != 0 && edge > 0.024 + pixel {
                        return;
                    }
                    color = tint.map(|c| c * 220.);
                } else if kind == mat::SCREEN && side == 2 {
                    color = last.sample(
                        0.5 + 0.5 * uv[0] / v.half[0].max(0.001),
                        0.5 - 0.5 * uv[1] / v.half[1].max(0.001),
                    )
                } else if kind == mat::CELL {
                    if uv[0].abs() < pixel + 0.015 {
                        color = tint.map(|c| 108. + c * 161.)
                    }
                } else if matches!(kind, mat::CARGO | mat::DOOR | mat::PLATE) {
                    let mark = if kind == mat::DOOR { 0.09 } else { 0.065 };
                    if (edge - mark).abs() < 0.023 + pixel || edge < pixel * 0.7 {
                        color = tint.map(|c| 40. + c * (178. + 85. * a))
                    }
                } else if matches!(kind, mat::IVORY | mat::INK) {
                    let line = (1. - (edge - 0.105).abs() / (pixel * 0.75 + 0.01)).max(0.);
                    let grout = (1. - seam / (pixel + 0.009)).max(0.);
                    for i in 0..3 {
                        color[i] = mix(color[i] * (1. - 0.32 * grout), brass[i], 0.78 * line)
                    }
                }
                let fog = (distance * m.fog * view.scale as f32).min(0.92);
                let color = std::array::from_fn(|i| mix(color[i], sky[i], fog));
                let opacity = if ghost > 0 {
                    r.hint * 0.8
                } else if kind == mat::GLASS {
                    0.44
                } else {
                    1.
                };
                Sheet::blend(&mut s.ink[index], rgba(color, 1., opacity));
                if ghost == 0 {
                    s.depth[index] = z;
                }
            })
        })
    }
}
