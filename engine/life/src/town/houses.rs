//! The few shapes from which a whole town is built. Even the far meshes keep their
//! characteristic roof lines. Windows are cut by the wall shader, one row per storey.

use super::House;
use inf_core::{
    Rng, V3, m,
    mesh::{Mesh, Paint, look},
    v3,
};

type Colour = [f64; 3];
const STONE: Colour = [0.67, 0.60, 0.49];
const PALE: Colour = [0.93, 0.84, 0.68];
const DARK: Colour = [0.24, 0.20, 0.19];
const WOOD: Colour = [0.47, 0.27, 0.16];
const GOLD: Colour = [0.97, 0.66, 0.21];
const METAL: Colour = [0.26, 0.38, 0.41];
const GLASS: Colour = [0.44, 0.67, 0.72];
fn paint(col: Colour) -> Paint {
    Paint::of(col)
}
fn flame(col: Colour) -> Paint {
    Paint { mark: [0, 0, look::LAMP, 0], ..paint(col) }
}
fn scaled(c: Colour, k: f64) -> Colour {
    c.map(|x| x * k)
}

struct Builder {
    mesh: Mesh,
    detail: bool,
    roof: Colour,
    wall: Colour,
    cloth: Colour,
    /// Steepness and finish of all the roofs here.
    slope: f64,
}

impl Builder {
    fn block(&mut self, pos: V3, half: V3, c: Colour) {
        self.mesh.block(pos, half, pos.y > half.y, paint(c));
    }
    fn slab(&mut self, y: f64, x: f64, half: f64, z: f64, c: Colour) {
        self.block(V3::Y * y, v3(x, half, z), c);
    }
    fn beam(&mut self, a: V3, b: V3, width: f64, c: Colour) {
        self.mesh.tube(a, b, width, width, if self.detail { 7 } else { 4 }, paint(c), paint(c));
    }
    fn stone(&mut self, at: V3, r: V3, c: Paint) {
        self.mesh.ball(self.detail as usize, |n| (at + n.mul_v(r), c));
    }
    /// A closed drum, tapering upwards. The cut of the cylinder is repeated around its axis.
    fn drum(&mut self, center: V3, h: f64, r: f64, top: f64, c: Colour) {
        let many = if self.detail { 16 } else { 8 };
        let p = center + V3::Y * h;
        self.mesh.tube(center, p, r, top, many, paint(c), paint(c));
        let rim = |j: usize| {
            let (s, c) = m::sincos(m::TAU * j as f64 / many as f64);
            p + v3(c, 0.0, s) * top
        };
        for i in 0..many {
            self.mesh.tri([p, rim(i + 1), rim(i)], V3::Y, paint(c))
        }
    }
    /// A wall on every side, including around the corner. Face zero faces the square.
    fn walls(&mut self, base: f64, x: f64, z: f64, high: f64, floors: usize, col: Colour) {
        let top = base + high;
        for (i, n) in [V3::Z, V3::X, -V3::Z, -V3::X].into_iter().enumerate() {
            let wide = V3::Y.cross(n) * if i % 2 == 0 { x } else { z };
            let face = n * if i % 2 == 0 { z } else { x };
            let low = face + V3::Y * base;
            let up = face + V3::Y * top;
            let pts = [low - wide, low + wide, up + wide, up - wide];
            let k = self.mesh.verts.len() as u16;
            for (v, (u, y)) in pts.into_iter().zip([(0, 0), (127, 0), (127, 127), (0, 127)]) {
                self.mesh.push(
                    v,
                    n,
                    Paint {
                        col,
                        open: if y == 0 { 0.66 } else { 0.98 },
                        mark: [u, y, look::with(look::WALL, floors), if i == 0 && base < 0.5 { 127 } else { 0 }],
                        ..paint(col)
                    },
                );
            }
            self.mesh.index.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
        }
        self.mesh.quad([v3(-x, top, z), v3(x, top, z), v3(x, top, -z), v3(-x, top, -z)], V3::Y, paint(col));
        if self.detail && base < 0.5 {
            self.slab(0.17, x + 0.08, 0.27, z + 0.08, STONE);
            self.block(v3(0.0, 0.16, z + 0.23), v3(0.95, 0.16, 0.32), PALE);
            self.block(v3(0.0, 1.07, z + 0.07), v3(0.61, 1.04, 0.08), WOOD);
            for s in [-1.0, 1.0] {
                self.block(v3(s * 0.66, 1.12, z + 0.1), v3(0.07, 1.12, 0.08), DARK);
                self.block(v3(s * 0.11, 1.14, z + 0.17), v3(0.035, 0.08, 0.03), GOLD);
            }
            self.block(v3(0.0, 2.19, z + 0.15), v3(0.82, 0.09, 0.19), DARK);
        }
    }
    /// Hipped roof with overhanging eaves, a long ridge and a strip of flashing.
    fn roof(&mut self, base: f64, x: f64, z: f64, rise: f64, c: Colour) {
        let high = base + rise * self.slope;
        let ridge = 0.54 * x;
        let l = v3(-ridge, high, 0.0);
        let r = v3(ridge, high, 0.0);
        for sign in [-1.0, 1.0] {
            let a = v3(-x, base, z * sign);
            let b = v3(x, base, z * sign);
            let n = v3(0.0, z, (high - base) * sign).norm();
            self.mesh.quad(if sign > 0.0 { [a, b, r, l] } else { [b, a, l, r] }, n, paint(c));
            let n = v3((high - base) * sign, x - ridge, 0.0).norm();
            self.mesh.tri(
                [v3(x * sign, base, z * sign), v3(x * sign, base, -z * sign), v3(ridge * sign, high, 0.0)],
                n,
                paint(scaled(c, 0.85)),
            );
        }
        self.slab(base - 0.055, x, 0.065, z, scaled(c, 0.68));
        if self.detail {
            self.slab(high + 0.03, ridge + 0.14, 0.073, 0.12, scaled(c, 1.2));
            for s in [-1.0, 1.0] {
                for j in -5..=5 {
                    let k = j as f64 / 5.0;
                    self.beam(v3(x * k, base, z * s), v3(ridge * k, high, 0.0), 0.038, scaled(c, 0.76));
                }
            }
        }
    }
    fn flag(&mut self, at: V3) {
        self.beam(at, at + V3::Y * 2.7, 0.048, DARK);
        let top = at + V3::Y * 2.58;
        let p = [top, top - V3::Y * 0.96, top + v3(1.68, -0.3, 0.15)];
        let cloth = Paint { sway: 0.24, ..paint(self.cloth) };
        let a = self.mesh.push(p[0], V3::Z, paint(self.cloth));
        self.mesh.push(p[1], V3::Z, paint(self.cloth));
        self.mesh.push(p[2], V3::Z, cloth);
        self.mesh.index.extend([a, a + 1, a + 2]);
    }

    fn centre(&mut self, house: House) {
        use House::*;
        match house {
            Fire => {
                self.drum(V3::Y * -0.1, 0.34, 1.24, 1.07, DARK);
                for j in 0..9 {
                    let (s, c) = m::sincos(j as f64 * m::TAU / 9.0);
                    self.stone(v3(s, 0.28, c), v3(0.33, 0.24, 0.34), paint(STONE));
                    let p = v3(0.28 * s, 0.54, 0.29 * c);
                    self.mesh.tube(
                        p,
                        p * 0.6 + V3::Y * (0.62 + 0.17 * (j % 3) as f64),
                        0.23,
                        0.015,
                        5,
                        flame(GOLD),
                        Paint { sway: 0.16, ..flame(GOLD) },
                    );
                }
            }
            Well => {
                self.drum(V3::Y * -0.12, 0.3, 1.56, 1.5, STONE);
                self.drum(V3::Y * 0.18, 0.76, 1.06, 1.06, PALE);
                self.drum(V3::Y * 0.94, 0.10, 1.18, 1.18, STONE);
                self.drum(V3::Y * 1.04, 0.01, 0.88, 0.88, METAL);
                for d in [-1.0, 1.0] {
                    self.block(v3(d * 1.25, 1.46, 0.0), v3(0.11, 1.35, 0.11), WOOD);
                }
                self.beam(v3(-1.64, 2.05, 0.0), v3(1.64, 2.05, 0.0), 0.10, DARK);
                self.beam(v3(0.0, 1.27, 0.0), v3(0.0, 2.05, 0.0), 0.019, GOLD);
                self.drum(v3(0.0, 1.12, 0.0), 0.33, 0.19, 0.23, WOOD);
                self.roof(2.91, 1.92, 1.36, 0.77, self.roof);
            }
            Stele => {
                for i in 0..4 {
                    let w = 1.8 - i as f64 * 0.28;
                    self.slab(i as f64 * 0.23, w, 0.125, w, STONE);
                }
                self.slab(2.84, 0.8, 2.06, 0.42, DARK);
                self.slab(4.9, 0.88, 0.13, 0.50, GOLD);
                self.slab(5.14, 0.96, 0.15, 0.56, STONE);
                self.stone(v3(0.0, 4.06, 0.0), v3(0.39, 0.39, 0.49), flame(GOLD));
                if self.detail {
                    for d in [-1.0, 1.0] {
                        for j in -2..=2 {
                            for i in 0..9 {
                                let a = 0.04 + 0.035 * ((i * 5 + j * j) % 3) as f64;
                                self.block(v3(j as f64 * 0.26, 1.37 + 0.24 * i as f64, 0.422 * d), v3(a, 0.036, 0.012), GOLD);
                            }
                        }
                    }
                }
            }
            Shrine => {
                self.slab(0.14, 2.22, 0.26, 2.22, STONE);
                for j in 0..3 {
                    let k = j as f64;
                    let w = 1.78 - k * 0.39;
                    let y = 0.38 + 2.82 * k;
                    self.walls(y, w, w, 2.34, 1, PALE);
                    self.roof(y + 2.34, w + 0.86, w + 0.86, 1.25, self.roof);
                    for s in [-1.0, 1.0] {
                        for t in [-1.0, 1.0] {
                            self.block(v3(w * s, y + 1.20, w * t), v3(0.12, 1.24, 0.12), WOOD);
                        }
                    }
                }
                self.beam(v3(0.0, 9.4, 0.0), v3(0.0, 11.2, 0.0), 0.09, GOLD);
                self.stone(V3::Y * 10.7, V3::splat(0.28), flame(GOLD));
            }
            Orrery => {
                self.drum(V3::Y * -0.18, 0.54, 2.5, 2.3, STONE);
                self.drum(V3::Y * 0.36, 1.15, 1.98, 1.66, METAL);
                self.drum(V3::Y * 1.51, 0.12, 1.81, 1.81, GOLD);
                let center = V3::Y * 4.14;
                self.beam(V3::Y * 1.6, center, 0.12, METAL);
                self.stone(center, V3::splat(0.68), flame(GOLD));
                for (n, r) in [(V3::X, 2.46), (v3(0.32, 0.68, 0.48).norm(), 2.12), (v3(-0.3, 0.85, 0.15).norm(), 1.7)] {
                    let a = n.any_perp();
                    let b = n.cross(a);
                    let sides = if self.detail { 28 } else { 12 };
                    let rim = |i: usize| {
                        let (s, c) = m::sincos(m::TAU * i as f64 / sides as f64);
                        center + (a * c + b * s) * r
                    };
                    for j in 0..sides {
                        self.beam(rim(j), rim(j + 1), 0.072, GOLD)
                    }
                    self.stone(rim(2), V3::splat(0.24), paint(GLASS));
                }
            }
            _ => unreachable!(),
        }
    }

    fn domestic(&mut self, house: House) {
        use House::*;
        match house {
            Hut => {
                self.drum(V3::Y * -0.14, 2.37, 2.68, 2.58, self.wall);
                self.drum(V3::Y * 2.12, 2.2, 3.08, 0.21, [0.76, 0.56, 0.26]);
                self.block(v3(0.0, 0.99, 2.56), v3(0.6, 0.99, 0.1), DARK);
                if self.detail {
                    for i in 0..16 {
                        let (s, c) = m::sincos(m::TAU * i as f64 / 16.0);
                        self.beam(v3(3.08 * s, 2.13, 3.08 * c), v3(0.22 * s, 4.3, 0.22 * c), 0.04, WOOD);
                    }
                    self.beam(v3(0.0, 4.1, 0.0), v3(0.0, 4.6, 0.0), 0.16, DARK);
                }
            }
            Farm | Shop | Hall | Kiln => {
                let tall = house == Hall;
                let h = if tall { 5.78 } else { 3.04 };
                let (x, z) = if tall { (3.24, 2.85) } else { (3.04, 2.53) };
                self.walls(-0.16, x, z, h + 0.16, if tall { 2 } else { 1 }, self.wall);
                self.roof(h, x + 0.53, z + 0.53, if tall { 1.95 } else { 1.46 }, self.roof);
                if tall || self.detail {
                    for d in [-1.0, 1.0] {
                        for s in [-1.0, 1.0] {
                            self.block(v3(x * d, 0.5 * h, z * s), v3(0.12, 0.5 * h, 0.12), WOOD);
                        }
                    }
                    self.slab(h - 0.22, x + 0.08, 0.1, z + 0.08, WOOD);
                }
                if tall {
                    self.slab(2.93, x + 0.35, 0.14, z + 0.58, WOOD);
                    if self.detail {
                        for k in -5..=5 {
                            self.block(v3(k as f64 * 0.61, 3.47, z + 0.5), v3(0.048, 0.45, 0.048), WOOD)
                        }
                        self.block(v3(0.0, 3.96, z + 0.5), v3(x + 0.1, 0.07, 0.08), WOOD);
                    }
                    self.flag(v3(2.72, 5.75, 2.47));
                } else if house == Shop {
                    for i in 0..9 {
                        let l = -2.88 + 0.64 * i as f64;
                        let r = l + 0.64;
                        let c = if i % 2 == 0 { self.cloth } else { PALE };
                        self.mesh.quad(
                            [v3(l, 2.15, 4.1), v3(r, 2.15, 4.1), v3(r, 2.75, 2.51), v3(l, 2.75, 2.51)],
                            v3(0.0, 1.59, 0.60).norm(),
                            paint(c),
                        );
                        self.block(v3(l + 0.32, 2.04, 4.1), v3(0.32, 0.13, 0.035), c);
                    }
                    if self.detail {
                        for d in [-1.0, 1.0] {
                            let (row, spacing) = (2.96, 0.38);
                            self.block(v3(d * 1.88, 0.45, row + spacing * 0.5), v3(0.88, 0.45, 0.46), WOOD);
                            for k in 0..6 {
                                self.stone(
                                    v3(d * (1.35 + (k % 3) as f64 * 0.49), 1.06, row + (k / 3) as f64 * spacing),
                                    V3::splat(0.21),
                                    paint(if k % 2 == 0 { GOLD } else { self.cloth }),
                                );
                            }
                        }
                    }
                } else if house == Kiln {
                    self.drum(v3(-1.72, 2.85, -0.65), 4.93, 0.85, 0.52, WOOD);
                    self.drum(v3(-1.72, 7.53, -0.65), 0.29, 0.64, 0.64, DARK);
                }
            }
            _ => unreachable!(),
        }
    }
}

impl House {
    /// The masonry, roof tiles and awnings vary between settlements, not between redraws.
    pub fn mesh(self, seed: u64, detail: bool) -> Mesh {
        use House::*;
        let mut r = Rng::new(seed ^ 0x8e11);
        let roof = *r.pick(&[[0.21, 0.37, 0.37], [0.66, 0.27, 0.15], [0.32, 0.38, 0.48], [0.44, 0.24, 0.20]]);
        let wall = *r.pick(&[PALE, [0.86, 0.72, 0.53], [0.88, 0.81, 0.72]]);
        let cloth = *r.pick(&[[0.90, 0.25, 0.12], [0.11, 0.60, 0.67], [0.12, 0.41, 0.66], [0.84, 0.31, 0.35]]);
        let mut g = Builder { mesh: Mesh::default(), detail, roof, wall, cloth, slope: r.range(0.78, 1.18) };
        match self {
            Fire | Well | Stele | Shrine | Orrery => g.centre(self),
            Hut | Farm | Shop | Hall | Kiln => g.domestic(self),
            Mill => {
                g.walls(-0.15, 3.2, 2.9, 5.95, 2, [0.72, 0.40, 0.27]);
                for i in [-1.0, 1.0] {
                    let a = v3(1.62 * i, 5.7, 0.0);
                    g.drum(a, if i > 0.0 { 6.7 } else { 4.4 }, 0.76, 0.45, WOOD);
                    g.drum(a + V3::Y * if i > 0.0 { 6.4 } else { 4.1 }, 0.31, 0.54, 0.54, DARK);
                    if detail {
                        for j in 0..3 {
                            g.drum(a + V3::Y * (0.8 + j as f64), 0.12, 0.82 - 0.045 * j as f64, 0.82 - 0.045 * j as f64, STONE);
                        }
                    }
                }
                g.slab(5.86, 3.32, 0.13, 3.02, DARK);
                if detail {
                    for j in -2..=2 {
                        let x = j as f64 * 1.50;
                        g.block(v3(x, 3.0, 2.93), v3(0.13, 3.0, 0.1), WOOD);
                    }
                }
            }
            Block => {
                g.walls(-0.15, 3.36, 3.2, 12.75, 4, PALE);
                g.slab(12.68, 3.59, 0.2, 3.4, METAL);
                g.block(v3(1.24, 13.4, 0.0), v3(1.11, 0.55, 1.11), STONE);
                if detail {
                    for j in 1..4 {
                        g.slab(3.15 * j as f64, 3.47, 0.12, 3.42, METAL);
                        for d in [-1.0, 1.0] {
                            g.block(v3(d * 2.14, 3.15 * j as f64 + 0.52, 3.41), v3(1.19, 0.46, 0.13), GLASS);
                        }
                    }
                    g.beam(v3(-2.6, 12.8, 0.66), v3(-2.6, 15.21, 0.66), 0.052, DARK);
                }
            }
            Spire => {
                g.walls(-0.14, 3.1, 3.1, 5.88, 2, PALE);
                g.walls(5.72, 2.74, 2.74, 19.6, 7, GLASS);
                g.walls(25.28, 1.94, 1.94, 4.8, 2, METAL);
                for (y, w) in [(5.72, 3.45), (25.32, 2.99), (30.1, 2.06)] {
                    g.slab(y, w, 0.15, w, METAL)
                }
                g.beam(V3::Y * 29.9, V3::Y * 33.0, 0.09, PALE);
                g.stone(V3::Y * 32.92, V3::splat(0.18), flame(GOLD));
                if detail {
                    for d in [-1.0, 1.0] {
                        for s in [-1.0, 1.0] {
                            g.block(v3(2.74 * d, 14.76, 2.74 * s), v3(0.13, 11.76, 0.13), PALE);
                        }
                    }
                    for j in 0..6 {
                        g.slab(8.51 + j as f64 * 2.8, 2.8, 0.075, 2.8, METAL)
                    }
                }
            }
            Ruin => {
                g.slab(0.11, 3.05, 0.31, 2.66, STONE);
                for j in 0..7 {
                    let h = [1.24, 0.97, 0.63, 0.39, 0.52, 0.83, 1.02][j];
                    g.block(v3(-2.58 + 0.86 * j as f64, h, -2.33), v3(0.428, h, 0.31), STONE);
                }
                for d in [-1.0, 1.0] {
                    g.block(v3(d * 2.76, 0.52, -0.61), v3(0.27, 0.52, 1.87), STONE);
                    g.drum(v3(d * 2.36, 0.0, 1.81), if d > 0.0 { 2.23 } else { 0.87 }, 0.42, 0.38, PALE);
                }
                if detail {
                    for _ in 0..16 {
                        let at = v3(r.range(-2.6, 2.6), 0.46, r.range(-1.8, 2.3));
                        let size = r.range(0.16, 0.42);
                        g.stone(at, v3(size, 0.6 * size, 1.4 * size), paint(scaled(STONE, r.range(0.72, 1.13))));
                    }
                }
            }
            Lamp => {
                g.drum(-V3::Y * 0.14, 0.7, 0.25, 0.19, METAL);
                g.beam(V3::Y * 0.46, V3::Y * 3.47, 0.078, METAL);
                g.mesh.block(V3::Y * 3.76, v3(0.23, 0.35, 0.23), true, flame(PALE));
                for y in [3.40, 4.10] {
                    g.slab(y, 0.3, 0.05, 0.3, METAL)
                }
            }
        }
        g.mesh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_building_keeps_its_shape_at_a_distance() {
        for house in House::ALL {
            let far = house.mesh(91, false);
            let near = house.mesh(91, true);
            assert!(far.sound() && near.sound() && far.tris() > 0);
            assert!(far.tris() <= near.tris() && near.tris() < 2200, "{house:?}: {}", near.tris());
            for m in [&near, &far] {
                for v in &m.verts {
                    assert!((v.normal().len() - 1.0).abs() < 0.02);
                    let p = v.at();
                    assert!(p.x.abs() < 4.4 && p.z.abs() < 4.4 && p.y > -0.6 && p.y < 36.0, "{house:?} {p:?}");
                }
            }
            assert_eq!(near, house.mesh(91, true));
        }
    }
}
