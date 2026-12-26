//! The faces of planets, from the whole disc down to a pebble.
//!
//! Height is a sum of noise whose finest wavelength is chosen by whoever asks, so a tile the size
//! of a continent and a tile the size of a table come from the same function. The slowest part is
//! sampled in four dimensions: [`Land::w`] slides a planet along the fourth axis and the
//! continents flow into other continents.

use inf_core::{Rng, V3, V4, clamp01, hash::seed, lerp, m, mix64, noise, smoothstep, v3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Climate { Garden, Desert, Rock, Ice, Lava, Steam, Gas }
impl Climate {
    pub fn name(self) -> &'static str { match self { Climate::Garden => "有生命的世界", Climate::Desert => "荒漠", Climate::Rock => "裸岩", Climate::Ice => "冰封世界", Climate::Lava => "熔岩世界", Climate::Steam => "蒸汽世界", Climate::Gas => "气态巨星" } }
}
/// An atmosphere: enough to colour a sunset.
#[derive(Clone, Copy, Debug)]
pub struct Air { /** Surface density, ours is 1. */ pub dense: f64, /** Scattering per colour, relative. */ pub blue: [f32; 3], /** Height over which it thins by e, metres. */ pub scale: f64, pub cloud: f32, pub cloud_tint: [f32; 3] }
impl Air {
    pub const NONE: Air = Air { dense: 0.0, blue: [0.0; 3], scale: 8000.0, cloud: 0.0, cloud_tint: [1.0; 3] };
    pub fn gas(r: &mut Rng) -> Air { Air { dense: 1.0, blue: [0.3, 0.45, 0.8], scale: 60_000.0, cloud: r.range(0.3, 1.0) as f32, cloud_tint: [1.0; 3] } }
    pub fn new(c: Climate, dense: f64, temp: f64, r: &mut Rng) -> Air {
        if dense < 0.02 { return Air::NONE }
        let mut blue = match c { Climate::Garden => [0.18, 0.42, 1.0], Climate::Desert => [0.75, 0.5, 0.34], Climate::Lava => [0.9, 0.35, 0.16], Climate::Steam => [0.95, 0.75, 0.42], _ => [0.35, 0.55, 0.9] };
        for v in &mut blue { *v *= r.range(0.82, 1.2) as f32 }
        let (cloud, cloud_tint) = match c { Climate::Garden => (r.range(0.35, 0.62), [1.0, 1.0, 1.0]), Climate::Steam => (1.0, [0.96, 0.87, 0.66]), Climate::Lava => (0.25, [0.35, 0.28, 0.26]), Climate::Desert => (0.12, [1.0, 0.9, 0.78]), _ => (0.1, [0.95, 0.97, 1.0]) };
        Air { dense: dense.min(2.5), blue, scale: 8000.0 * temp / 288.0, cloud: cloud as f32, cloud_tint }
    }
}

/// A level spot kept free for something built.
#[derive(Clone, Copy, Debug)]
pub struct Site { pub dir: V3, pub radius: f64, pub height: f64 }

#[derive(Clone, Debug)]
pub struct Land {
    pub seed: u64, pub name: String, pub climate: Climate,
    pub radius: f64, pub temp: f64, pub wet: f64, pub air: Air,
    /// Height of mountains and of hills, metres.
    pub relief: f64, pub hills: f64,
    /// Position along the fourth axis.
    pub w: f64,
    /// Colours of plants and of bare ground, linear RGB.
    pub plant: [f64; 3], pub soil: [f64; 3], pub stone: [f64; 3],
    shift: f64,
    pub sites: Vec<Site>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vert { /** Metres from the centre of the tile. */ pub pos: [f32; 3], /** Metres below the sea; negative on land. */ pub deep: f32, /** Snorm xyz and a saltwater mask (w) for equilibrium tides. */ pub nrm: [i8; 4], pub col: [u8; 4] }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileId { pub face: u8, pub level: u8, pub x: u32, pub y: u32 }
impl TileId {
    pub fn root(face: u8) -> TileId { TileId { face, level: 0, x: 0, y: 0 } }
    pub fn kids(self) -> [TileId; 4] { core::array::from_fn(|k| TileId { face: self.face, level: self.level + 1, x: self.x * 2 + (k as u32 & 1), y: self.y * 2 + (k as u32 >> 1) }) }
    /// Direction of a point of the tile, `u` and `v` in 0..1.
    pub fn dir(self, u: f64, v: f64) -> V3 {
        let n = (1u64 << self.level) as f64;
        cube_dir(self.face, 2.0 * (self.x as f64 + u) / n - 1.0, 2.0 * (self.y as f64 + v) / n - 1.0)
    }
    /// Edge length as a fraction of the radius, roughly.
    pub fn span(self) -> f64 { 0.5 * m::PI / (1u64 << self.level) as f64 }
}
fn cube_dir(face: u8, u: f64, v: f64) -> V3 {
    // Tangent spacing makes cells nearly equal in area.
    let (u, v) = (m::tan(u * 0.25 * m::PI), m::tan(v * 0.25 * m::PI));
    match face { 0 => v3(1.0, v, -u), 1 => v3(-1.0, v, u), 2 => v3(u, 1.0, -v), 3 => v3(u, -1.0, v), 4 => v3(u, v, 1.0), _ => v3(-u, v, -1.0) }.norm()
}

pub struct Tile { pub id: TileId, /** Centre in metres from the planet's centre. */ pub center: V3, pub verts: Vec<Vert>, pub reach: f64, /** Lowest and highest ground, metres. */ pub span: (f32, f32) }
/// Quads along a tile's edge.
pub const GRID: usize = 32;
/// Vertices per tile: a square grid and a skirt hanging from its rim.
pub const VERTS: usize = (GRID + 1) * (GRID + 1) + 4 * (GRID + 1);
/// Triangle list shared by all tiles.
pub fn indices() -> Vec<u16> {
    let n = GRID as u16 + 1;
    let mut v = Vec::with_capacity((GRID * GRID + 4 * GRID) * 6);
    for y in 0..GRID as u16 { for x in 0..GRID as u16 { let a = y * n + x; v.extend([a, a + 1, a + n, a + 1, a + n + 1, a + n]) } }
    let rim = |side: u16, k: u16| match side { 0 => k, 1 => (n - 1) * n + k, 2 => k * n, _ => k * n + n - 1 };
    for side in 0..4 { for k in 0..GRID as u16 {
        let (a, b) = (rim(side, k), rim(side, k + 1));
        let (c, d) = (n * n + side * n + k, n * n + side * n + k + 1);
        // The skirt faces outwards on every side.
        if side == 0 || side == 3 { v.extend([a, c, b, b, c, d]) } else { v.extend([a, b, c, b, d, c]) }
    } }
    v
}

/// Perlin noise with its gradient.
fn noised(seed: u64, p: V3) -> (f64, V3) {
    let (fx, fy, fz) = (m::floor(p.x), m::floor(p.y), m::floor(p.z));
    let (x, y, z) = (p.x - fx, p.y - fy, p.z - fz);
    let (ix, iy, iz) = (fx as i64 as u64, fy as i64 as u64, fz as i64 as u64);
    let f = |t: f64| (t * t * t * (t * (t * 6.0 - 15.0) + 10.0), 30.0 * t * t * (t * (t - 2.0) + 1.0));
    let ((u, du), (v, dv), (w, dw)) = (f(x), f(y), f(z));
    let hx = [ix.wrapping_mul(0x9E37_79B9_7F4A_7C15), (ix.wrapping_add(1)).wrapping_mul(0x9E37_79B9_7F4A_7C15)];
    let hy = [iy.wrapping_mul(0xC2B2_AE3D_27D4_EB4F), (iy.wrapping_add(1)).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)];
    let hz = [iz.wrapping_mul(0x1656_67B1_9E37_79F9), (iz.wrapping_add(1)).wrapping_mul(0x1656_67B1_9E37_79F9)];
    let mut val = 0.0;
    let mut g = V3::ZERO;
    for k in 0..8 {
        let (i, j, l) = (k & 1, k >> 1 & 1, k >> 2 & 1);
        let h = mix64(seed ^ hx[i] ^ hy[j] ^ hz[l]);
        const G: [V3; 16] = [v3(1.0, 1.0, 0.0), v3(-1.0, 1.0, 0.0), v3(1.0, -1.0, 0.0), v3(-1.0, -1.0, 0.0), v3(1.0, 0.0, 1.0), v3(-1.0, 0.0, 1.0), v3(1.0, 0.0, -1.0), v3(-1.0, 0.0, -1.0), v3(0.0, 1.0, 1.0), v3(0.0, -1.0, 1.0), v3(0.0, 1.0, -1.0), v3(0.0, -1.0, -1.0), v3(1.0, 1.0, 0.0), v3(0.0, -1.0, 1.0), v3(-1.0, 1.0, 0.0), v3(0.0, -1.0, -1.0)];
        let gr = G[(h & 15) as usize];
        let d = gr.dot(v3(x - i as f64, y - j as f64, z - l as f64));
        let (a, da) = if i == 1 { (u, du) } else { (1.0 - u, -du) };
        let (b, db) = if j == 1 { (v, dv) } else { (1.0 - v, -dv) };
        let (c, dc) = if l == 1 { (w, dw) } else { (1.0 - w, -dw) };
        val += a * b * c * d;
        g += gr * (a * b * c) + v3(da * b * c, a * db * c, a * b * dc) * d;
    }
    (val, g)
}

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] { let t = clamp01(t); [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)] }
fn hsv(h: f64, s: f64, v: f64) -> [f64; 3] { let f = |n: f64| { let k = (n + h * 6.0).rem_euclid(6.0); v - v * s * k.min(4.0 - k).clamp(0.0, 1.0) }; [f(5.0), f(3.0), f(1.0)].map(|c| m::pow(c, 2.2)) }

impl Land {
    pub fn new(sd: u64, name: String, climate: Climate, radius: f64, temp: f64, wet: f64, air: Air) -> Land {
        let mut r = Rng::new(sd ^ 0x1a5d);
        let earth = radius / 6.371e6;
        // Weak gravity lets mountains stand higher.
        let relief = 7200.0 * m::pow(earth.max(0.05), -0.4).min(3.0) * r.range(0.75, 1.3);
        let plant = match r.weighted(&[0.5, 0.16, 0.14, 0.12, 0.08]) { 0 => hsv(r.range(0.24, 0.33), 0.62, 0.42), 1 => hsv(r.range(0.45, 0.52), 0.6, 0.42), 2 => hsv(r.range(0.08, 0.12), 0.7, 0.58), 3 => hsv(r.range(0.93, 0.99), 0.55, 0.46), _ => hsv(r.range(0.68, 0.76), 0.4, 0.45) };
        let (soil, stone) = match climate {
            Climate::Garden => (hsv(r.range(0.07, 0.13), 0.42, 0.72), hsv(r.range(0.05, 0.12), 0.16, 0.45)),
            Climate::Desert => (hsv(r.range(0.03, 0.11), r.range(0.42, 0.66), 0.74), hsv(r.range(0.01, 0.08), 0.5, 0.42)),
            Climate::Rock => (hsv(r.range(0.05, 0.12), r.range(0.03, 0.18), 0.5), hsv(r.range(0.02, 0.1), 0.1, 0.3)),
            Climate::Ice => (hsv(r.range(0.5, 0.58), r.range(0.05, 0.16), 0.93), hsv(r.range(0.52, 0.62), 0.38, 0.6)),
            Climate::Lava => (hsv(0.03, 0.25, 0.2), hsv(0.02, 0.2, 0.12)),
            Climate::Steam => (hsv(r.range(0.09, 0.13), 0.4, 0.62), hsv(0.08, 0.35, 0.4)),
            Climate::Gas => { let h = r.range(0.02, 0.7); (hsv(h, r.range(0.2, 0.5), 0.85), hsv(h + r.range(-0.07, 0.07), r.range(0.3, 0.65), 0.55)) }
        };
        let mut l = Land { seed: sd, name, climate, radius, temp, wet, air, relief, hills: relief * Rng::new(sd ^ 0x4111).range(0.014, 0.055), w: r.range(-50.0, 50.0), plant, soil, stone, shift: 0.0, sites: vec![] };
        if climate != Climate::Gas { l.flood() }
        l
    }
    /// Cuts the ground at another place along the fourth axis: the same world, seen elsewhere.
    pub fn slide(&mut self, by: f64) { if by != 0.0 && self.climate != Climate::Gas { self.w += by; self.flood() } }
    /// Raises or lowers the ground until the right share of it lies under the sea.
    fn flood(&mut self) {
        let share = match self.climate { Climate::Garden => lerp(0.42, 0.82, self.wet), Climate::Lava => 0.34, Climate::Ice => 0.0, _ => 0.0 };
        if share == 0.0 { self.shift = 0.42; return }
        let mut h: Vec<f64> = (0..600).map(|i| { let z = 1.0 - 2.0 * (i as f64 + 0.5) / 600.0; let a = i as f64 * 2.399_963_229; let r = (1.0 - z * z).sqrt(); self.plates(v3(r * m::cos(a), z, r * m::sin(a))) }).collect();
        h.sort_by(f64::total_cmp);
        self.shift = -h[(share * 599.0) as usize];
    }
    pub fn has_sea(&self) -> bool { matches!(self.climate, Climate::Garden | Climate::Lava) }
    /// Slow shapes: continents and basins, about −1..1. The only part that knows about `w`.
    fn plates(&self, d: V3) -> f64 {
        let s = self.seed;
        let q = d * 1.15;
        let warp = v3(noise::noise4(s ^ 1, V4 { w: self.w, ..(q * 1.7).ext(0.0) }), noise::noise4(s ^ 2, V4 { w: self.w, ..(q * 1.7).ext(0.0) }), 0.0);
        let p = q + warp * 0.42;
        noise::fbm4(s ^ 3, V4 { w: self.w * 0.7, ..p.ext(0.0) }, 5, 0.53) * 1.5
    }
    /// Height in metres above the sea (or above the datum of dry worlds) in direction `d`.
    /// `finest` is the shortest wavelength of interest, in metres.
    pub fn height(&self, d: V3, finest: f64) -> f64 { self.shape(d, finest).0 }
    /// Height of what one would stand on or swim in.
    pub fn surface(&self, d: V3, finest: f64) -> f64 { let (h, w) = self.shape(d, finest); h.max(w) }
    /// Height of the ground, and that to which water (or lava) would fill it.
    pub fn shape(&self, d: V3, finest: f64) -> (f64, f64) {
        let sea = if self.has_sea() { 0.0 } else { -1.0e4 };
        let mut level = f64::MIN;
        let c = self.plates(d) + self.shift;
        let r = self.relief;
        let s = self.seed;
        let most = self.radius / finest.max(0.05);
        // Shelves: continents stand on a step above deep basins.
        let base = if c > 0.0 { 0.10 * c + 0.16 * smoothstep(0.02, 0.8, c) } else { 0.42 * c - 0.10 * smoothstep(0.0, 0.22, -c) };
        // Mountain belts sit where two slow fields disagree.
        let belt = 1.0 - (noise::noise3(s ^ 11, d * 2.1) * 2.4).abs();
        let up = smoothstep(-0.12, 0.35, c) * smoothstep(0.1, 0.95, belt);
        let mut ridge = 0.0;
        if up > 0.0 && most > 7.0 {
            let (mut f, mut a, mut prev) = (7.0, 0.52, 1.0);
            for i in 0..9 { if f > most { break } let n = 1.0 - noise::noise3(s ^ (20 + i), d * f).abs() * 1.45; let n = n * n; ridge += a * n * prev; prev = clamp01(n * 1.3); a *= 0.5; f *= 2.03; }
        }
        // Everything below 200 km: noise that quiets down on slopes, as if rain had smoothed it.
        let (mut fine, mut f, mut a) = (0.0, 26.0, 1.0);
        let mut slope = V3::ZERO;
        let mut i = 0;
        let gain = match self.climate { Climate::Ice => 0.42, Climate::Desert => 0.45, _ => 0.475 };
        while f < most && i < 26 {
            let (n, g) = noised(s ^ (40 + i), d * f + V3::splat(i as f64 * 17.13));
            slope += g * (a * 0.8);
            fine += a * n / (1.0 + slope.len2());
            a *= gain;
            f *= 2.0;
            i += 1;
        }
        let rough = lerp(0.035, 0.10, up) * if c < 0.0 { 0.6 } else { 1.0 };
        let mut h = r * (base + 0.78 * up * ridge + rough * fine);
        // Hills and the valleys between them, a few kilometres across: what one sees when standing.
        let side = self.radius / 5200.0;
        if most > side && c > -0.05 {
            let k = smoothstep(-0.35, 0.45, noise::noise3(s ^ 60, d * 37.0)) * smoothstep(-0.05, 0.03, c) * smoothstep(side, 3.0 * side, most);
            if k > 0.0 {
                let bend = v3(noise::noise3(s ^ 61, d * side * 0.41), noise::noise3(s ^ 62, d * side * 0.41), noise::noise3(s ^ 63, d * side * 0.41)) * (0.55 / side);
                let q = d + bend;
                let (mut f, mut a, mut sum, mut last) = (side, 1.0, 0.0, 1.0);
                for i in 0..6 { if f > most { break } let n = 1.0 - noise::noise3(s ^ (64 + i), q * f).abs() * 1.7; let n = n * n.abs(); sum += a * n * last; last = clamp01(0.35 + n); a *= 0.44; f *= 2.1; }
                let tall = self.hills * (0.35 + 1.1 * smoothstep(-0.1, 0.6, noise::noise3(s ^ 70, d * 90.0)));
                // Rivers have cut their beds where a slow field changes its sign; the valley floor is
                // flat, and full up to a level that follows the wider lie of the land.
                let v = noise::noise3(s ^ 71, q * (side * 0.23)).abs();
                let bed = k * tall * (1.0 - smoothstep(0.0, 0.16, v));
                if self.has_sea() && self.wet > 0.15 { level = h - 0.43 * k * tall - 40.0 * (1.0 - smoothstep(0.1, 0.35, k)) }
                h += k * tall * sum * smoothstep(0.02, 0.30, v) - 0.55 * bed;
            }
        }
        if self.air.dense < 0.3 && !self.has_sea() { h += self.craters(d, most) }
        if self.climate == Climate::Ice { let k = noise::noise3(s ^ 77, d * 9.0 + V3::splat(noise::noise3(s ^ 78, d * 4.0))).abs(); h -= r * 0.09 * (1.0 - smoothstep(0.0, 0.045, k)) }
        if self.climate == Climate::Desert && most > 3000.0 {
            // Dunes: sharp crests across the wind.
            let q = noise::noise3(s ^ 79, d * 900.0);
            let w = m::sin((d.x * 0.6 + d.z * 0.8) * 26_000.0 + 7.0 * q);
            h += 28.0 * (1.0 - w.abs()) * smoothstep(0.0, 0.35, 0.3 - up) * smoothstep(-0.2, 0.3, q);
        }
        for t in &self.sites {
            let x = (d - t.dir).len() * self.radius / t.radius;
            if x < 3.0 { h = lerp(t.height, h, smoothstep(1.0, 3.0, x)); level = level.min(t.height - 3.0) }
        }
        (h, level.max(sea))
    }
    fn craters(&self, d: V3, most: f64) -> f64 {
        let mut h = 0.0;
        for (i, f) in [3.5, 9.0, 24.0, 65.0, 170.0, 460.0, 1300.0, 5200.0, 21_000.0].iter().enumerate() {
            if *f > most { break }
            let (d1, _, id) = noise::cellular3(self.seed ^ (60 + i as u64), d * *f);
            let size = 0.22 + 0.3 * ((id >> 20 & 255) as f64 / 255.0);
            if id & 3 == 0 && i < 2 { continue }
            let x = d1 / size;
            let bowl = if x < 1.0 { 1.15 * x * x - 1.0 } else { 0.15 * m::exp(-(x - 1.0) * 4.5) };
            // Depth is about a tenth of the diameter.
            h += bowl * 0.2 * size / f * self.radius * if i < 3 { 0.24 } else { 0.55 } * if x < 3.0 { 1.0 } else { 0.0 };
        }
        h
    }
    /// Temperature in kelvin and moisture 0..1.
    pub fn weather(&self, d: V3, h: f64) -> (f64, f64) {
        let lat = d.y * d.y;
        let t = self.temp + 17.0 - 52.0 * lat - 0.0062 * h.max(0.0) + 5.0 * noise::noise3(self.seed ^ 91, d * 5.0);
        let bands = 0.5 + 0.35 * m::cos(6.0 * m::asin(d.y));
        (t, clamp01(bands * (0.35 + 0.8 * self.wet) + 0.55 * noise::fbm3(self.seed ^ 92, d * 3.0, 3, 0.5)))
    }
    /// How well plants bear this temperature: 1 is good, 0 deadly.
    pub fn mild(t: f64) -> f64 { smoothstep(258.0, 271.0, t) * (1.0 - smoothstep(316.0, 332.0, t)) }
    /// Colour of the ground, linear RGB, with a smoothness in the fourth channel.
    pub fn color(&self, d: V3, h: f64, steep: f64) -> [f64; 4] {
        let (t, wet) = self.weather(d, h);
        let grain = noise::noise3(self.seed ^ 93, d * 41.0) * 0.5 + noise::noise3(self.seed ^ 94, d * 730.0) * 0.5;
        let rock = smoothstep(0.42, 0.72, steep + 0.12 * grain);
        let mut smooth = 0.0;
        let c = match self.climate {
            Climate::Garden => {
                let sand = self.soil;
                // Among leaves lie dead ones, moss and earth: the ground is never as colourful as a leaf.
                let grey = 0.30 * self.plant[0] + 0.55 * self.plant[1] + 0.15 * self.plant[2];
                let green = mix(self.plant.map(|c| lerp(c, grey, 0.30)), self.soil, 0.10);
                let steppe = mix(self.soil, green, 0.45);
                let forest = green.map(|c| c * 0.66);
                let mut c = mix(sand, mix(steppe, forest, smoothstep(0.42, 0.75, wet + 0.1 * grain)), smoothstep(0.2, 0.42, wet + 0.12 * grain));
                c = mix(mix(self.soil, self.stone, 0.4), c, smoothstep(262.0, 276.0, t));
                c = mix(mix(self.soil, self.stone, 0.15), c, 1.0 - smoothstep(316.0, 332.0, t));
                c = mix(sand.map(|c| c * 1.12), c, smoothstep(4.0, 34.0, h + 9.0 * grain));
                c = mix(c, self.stone, rock);
                let snow = smoothstep(270.0, 262.0, t + 7.0 * grain) * (1.0 - 0.75 * rock);
                smooth = 0.4 * snow;
                mix(c, [0.86, 0.9, 0.95], snow)
            }
            Climate::Ice => { smooth = 0.5; mix(mix(self.soil, self.stone, smoothstep(0.02, -0.06, h / self.relief)), self.stone, 0.45 * rock + 0.18 * grain) }
            Climate::Lava => mix(mix(self.soil, self.stone, 0.5 + grain), [0.09, 0.05, 0.045], smoothstep(300.0, 0.0, h)),
            _ => {
                let hi = smoothstep(-0.2, 0.75, h / self.relief + 0.25 * grain);
                let c = mix(mix(self.stone, self.soil, hi), self.stone, 0.75 * rock);
                let band = m::sin(h / 230.0 + 3.0 * grain) * 0.5 + 0.5;
                let c = if self.climate == Climate::Desert { mix(c, self.stone, 0.3 * band * rock) } else { c };
                let frost = smoothstep(0.88, 0.95, d.y.abs() + 0.04 * grain) * if self.temp < 285.0 && self.air.dense > 0.0 { 1.0 } else { 0.0 };
                mix(c, [0.85, 0.88, 0.92], frost)
            }
        };
        let k = 1.0 + 0.13 * grain;
        [clamp01(c[0] * k), clamp01(c[1] * k), clamp01(c[2] * k), smooth]
    }
    /// Builds the mesh of one tile.
    pub fn tile(&self, id: TileId) -> Tile {
        let step = self.radius * id.span() / GRID as f64;
        self.patch(id, 1.6 * step, 0.035 * self.radius * id.span() + 2.0 * step, |x, y| {
            id.dir(x as f64 / GRID as f64, y as f64 / GRID as f64)
        })
    }
    /// A grid addressed in local survey coordinates. Use the same sampling
    /// and surface construction as the quadtree, with a neighbour ring on
    /// every side. The callback maps grid indices (including -1 and GRID+1)
    /// to unit surface directions. Its id belongs to a separate cache.
    pub fn survey(&self, id: TileId, step: f64, dir: impl Fn(i32, i32) -> V3) -> Tile {
        self.patch(id, 1.0, step * (0.035 * GRID as f64 + 2.0), dir)
    }
    fn patch(&self, id: TileId, finest: f64, drop: f64, dir: impl Fn(i32, i32) -> V3) -> Tile {
        let n = GRID + 1;
        let mid = GRID as i32 / 2;
        let center = dir(mid, mid) * self.radius;
        // One extra ring of samples gives normals that agree with the neighbours.
        let e = n + 2;
        let mut p = vec![V3::ZERO; e * e];
        let mut hs = vec![(0.0, 0.0); e * e];
        for y in 0..e { for x in 0..e {
            let d = dir(x as i32 - 1, y as i32 - 1);
            let (h, w) = self.shape(d, finest);
            hs[y * e + x] = (h, w);
            p[y * e + x] = d * (self.radius + h);
        } }
        let mut verts = Vec::with_capacity(VERTS);
        let (mut lo, mut hi, mut reach) = (f64::MAX, f64::MIN, 0.0f64);
        for y in 0..n { for x in 0..n {
            let i = (y + 1) * e + x + 1;
            let (h, w) = hs[i];
            let up = p[i].norm();
            let nr = (p[i + 1] - p[i - 1]).cross(p[i + e] - p[i - e]).norm();
            let nr = if nr.dot(up) < 0.0 { -nr } else { nr };
            let steep = 1.0 - nr.dot(up);
            let c = self.color(up, h, steep * 2.2);
            let under = h < w;
            let q = if under { up * (self.radius + w) } else { p[i] } - center;
            reach = reach.max(q.len());
            lo = lo.min(h);
            hi = hi.max(h);
            let b = |v: f64| (v * 127.0) as i8;
            verts.push(Vert { pos: q.f32(), deep: (w - h) as f32, nrm: [b(nr.x), b(nr.y), b(nr.z), if self.climate == Climate::Garden && w == 0.0 { 127 } else { 0 }], col: c.map(|v| (m::pow(v, 1.0 / 2.2) * 255.0) as u8) });
        } }
        for side in 0..4 { for k in 0..n {
            let i = match side { 0 => k, 1 => (n - 1) * n + k, 2 => k * n, _ => k * n + n - 1 };
            let mut v = verts[i];
            let q = v3(v.pos[0] as f64, v.pos[1] as f64, v.pos[2] as f64);
            v.pos = (q - (q + center).norm() * drop).f32();
            verts.push(v);
        } }
        Tile { id, center, verts, reach: reach + drop, span: (lo as f32, hi as f32) }
    }
    /// A small world map (longitude × latitude) for planets that are only dots or discs.
    /// Alpha is 255 on dry land and lower on liquid.
    pub fn chart(&self, w: usize) -> Vec<[u8; 4]> {
        let h = w / 2;
        let mut o = Vec::with_capacity(w * h);
        for y in 0..h { for x in 0..w {
            let (s, c) = m::sincos(((x as f64 + 0.5) / w as f64 - 0.5) * m::TAU);
            let (sl, cl) = m::sincos((0.5 - (y as f64 + 0.5) / h as f64) * m::PI);
            let d = v3(cl * c, sl, cl * s);
            let e = self.height(d, self.radius * 6.0 / w as f64);
            let wet = self.has_sea() && e < 0.0;
            let c = if wet { self.liquid(-e) } else { let c = self.color(d, e, 0.12 + 0.3 * clamp01(e / self.relief)); [c[0], c[1], c[2]] };
            o.push([c[0], c[1], c[2]].map(|v| (m::pow(v, 1.0 / 2.2) * 255.0) as u8).into_iter().chain([if wet { 40 } else { 255 }]).collect::<Vec<_>>().try_into().unwrap());
        } }
        o
    }
    pub fn liquid(&self, deep: f64) -> [f64; 3] {
        if self.climate == Climate::Lava { return mix([1.0, 0.32, 0.05], [0.8, 0.12, 0.02], smoothstep(0.0, 2000.0, deep)) }
        mix([0.05, 0.19, 0.23], [0.006, 0.028, 0.075], smoothstep(0.0, 900.0, deep))
    }
    /// A good spot to build something: dry, level and in mild weather.
    pub fn spot(&self, sd: u64) -> V3 {
        let mut r = Rng::new(seed(self.seed ^ 0x5b07, sd));
        let mut best = (f64::MIN, V3::Y);
        for _ in 0..90 {
            let d = r.unit3();
            let h = self.height(d, 4000.0);
            let e = d.any_perp() * 0.002;
            let steep = (self.height((d + e).norm(), 4000.0) - h).abs() / (0.002 * self.radius);
            let (t, wet) = self.weather(d, h);
            let score = if self.climate == Climate::Garden { 1.8 * smoothstep(0.25, 0.6, wet) - 6.0 * (1.0 - Land::mild(t)) } else { 0.0 } - d.y.abs() * 1.5 - steep * 30.0 - if h < self.shape(d, 400.0).1 + 25.0 { 9.0 } else { 0.0 } - (t - 290.0).abs() / 90.0 - if h > 0.35 * self.relief { 1.0 } else { 0.0 };
            if score <= best.0 - 1.6 { continue }
            // Better still with something to look at: heights or a coast not too far away.
            let (e1, e2) = (d.any_perp(), d.any_perp().cross(d));
            let (mut lo, mut hi) = (h, h);
            for i in 0..14 { let (s, c) = m::sincos(m::TAU * i as f64 / 14.0); let far = if i % 2 == 0 { 4500.0 } else { 14_000.0 } / self.radius; let q = self.height((d + e1 * (c * far) + e2 * (s * far)).norm(), 900.0); lo = lo.min(q); hi = hi.max(q) }
            let score = score + 1.6 * smoothstep(60.0, 900.0, hi - h) + if self.has_sea() && lo < 0.0 { 0.7 } else { 0.0 };
            if score > best.0 { best = (score, d) }
        }
        best.1
    }
    /// Levels the ground around a spot and remembers it. Returns the height of the platform.
    pub fn level(&mut self, dir: V3, radius: f64) -> f64 {
        let h = self.shape(dir, 2.0); let h = h.0.max(h.1 + 3.0);
        self.sites.push(Site { dir, radius, height: h });
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn land(sd: u64, c: Climate) -> Land { let mut r = Rng::new(sd); Land::new(sd, "试".into(), c, 6.0e6, 288.0, 0.6, Air::new(c, 1.0, 288.0, &mut r)) }
    #[test] fn seas_cover_the_share_they_should() {
        for sd in 0..6 {
            let l = land(sd, Climate::Garden);
            let n = 1500;
            let under = (0..n).filter(|i| { let z = 1.0 - 2.0 * (*i as f64 + 0.5) / n as f64; let a = *i as f64 * 2.4; let r = (1.0 - z * z).sqrt(); l.height(v3(r * m::cos(a), z, r * m::sin(a)), 50_000.0) < 0.0 }).count() as f64 / n as f64;
            assert!((under - lerp(0.42, 0.82, 0.6)).abs() < 0.09, "{under}");
        }
    }
    #[test] fn neighbouring_tiles_meet_exactly() {
        let l = land(3, Climate::Garden);
        for (a, b) in [(TileId { face: 2, level: 3, x: 2, y: 5 }, TileId { face: 2, level: 3, x: 3, y: 5 })] {
            let (ta, tb) = (l.tile(a), l.tile(b));
            assert_eq!(ta.verts.len(), VERTS);
            for y in 0..=GRID {
                let (p, q) = (&ta.verts[y * (GRID + 1) + GRID], &tb.verts[y * (GRID + 1)]);
                let w = |v: &Vert, c: V3| v3(v.pos[0] as f64, v.pos[1] as f64, v.pos[2] as f64) + c;
                assert!((w(p, ta.center) - w(q, tb.center)).len() < 1.0, "within float precision of a 1000 km tile");
                assert_eq!(p.nrm, q.nrm);
            }
        }
    }
    #[test] fn the_ground_stays_put_as_detail_is_added() {
        let l = land(5, Climate::Garden);
        let mut r = Rng::new(1);
        for _ in 0..50 {
            let d = r.unit3();
            let (a, b, c) = (l.height(d, 1000.0), l.height(d, 10.0), l.height(d, 1.0));
            assert!((a - b).abs() < 260.0 && (b - c).abs() < 4.0, "{a} {b} {c}");
            assert!(a.abs() < 3.0 * l.relief);
        }
    }
    #[test] fn sliding_along_w_changes_continents_smoothly() {
        let mut l = land(6, Climate::Garden);
        let d = v3(0.3, 0.2, 0.9).norm();
        let (h0, w0) = (l.height(d, 1e5), l.w);
        l.w = w0 + 1e-4;
        assert!((l.height(d, 1e5) - h0).abs() < 5.0);
        let far = (0..40).filter(|i| { l.w = w0 + 0.4 * *i as f64; (l.height(d, 1e5) < 0.0) != (h0 < 0.0) }).count();
        assert!(far > 3, "sea becomes land and back");
    }
    #[test] fn sites_are_level() {
        let mut l = land(8, Climate::Garden);
        let d = l.spot(1);
        let h = l.level(d, 60.0);
        for k in 0..20 { let q = (d + d.any_perp() * (k as f64 * 2.9 / l.radius)).norm(); assert!((l.height(q, 0.5) - h).abs() < 1e-6) }
        assert!(h > 0.0);
    }
    #[test] fn gradients_are_derivatives() {
        let p = v3(1.3, -0.2, 7.7);
        let (v, g) = noised(4, p);
        for (a, d) in [(V3::X, g.x), (V3::Y, g.y), (V3::Z, g.z)] { assert!(((noised(4, p + a * 1e-6).0 - v) / 1e-6 - d).abs() < 1e-4) }
        assert!((v - noise::noise3(4, p)).abs() < 1.5);
    }
    #[test] fn every_climate_makes_finite_ground() {
        for c in [Climate::Garden, Climate::Desert, Climate::Rock, Climate::Ice, Climate::Lava, Climate::Steam] {
            let l = land(11, c);
            let t = l.tile(TileId { face: 1, level: 14, x: 5000, y: 9000 });
            assert!(t.verts.iter().all(|v| v.pos.iter().all(|x| x.is_finite())), "{c:?}");
            assert!((t.span.1 - t.span.0) < 3000.0, "{c:?} {:?}", t.span);
        }
    }
}
