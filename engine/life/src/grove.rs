//! Where things stand: trees, undergrowth, stones and grass, piece by piece.

use crate::{flora::{Niche, tame}, rock::{MARKS, STONES}};
use inf_core::{Quat, Rng, V3, clamp01, hash::seed, lerp, m, mesh::Prop, noise, smoothstep, v3};
use inf_universe::planet::{Climate, GRID, Land, Tile, TileId};

/// A plant or a stone on the ground, 24 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Sprout { /** Metres from the middle of its piece of ground. */ pub pos: [f32; 3], pub size: f32, /** Turn around the upright, radians. */ pub turn: f32, /** Index of the species; stones start at [`STONE`]. */ pub kind: u8, /** Those with a low rank are drawn from farther away. */ pub rank: u8, pub tone: u8, pub pad: u8 }
pub const STONE: u8 = 200;
/// Edge of a piece of forest and of a piece of undergrowth, metres.
pub const WOOD: f64 = 150.0;
pub const UNDER: f64 = 38.0;
/// The level of tiles that comes closest to a size.
pub fn level(radius: f64, size: f64) -> u8 { m::log2(0.5 * m::PI * radius / size).round().clamp(0.0, 24.0) as u8 }
/// Pieces of ground of this level that come within `far` metres of a direction.
pub fn around(radius: f64, level: u8, dir: V3, far: f64) -> Vec<TileId> {
    let mut v = vec![];
    let mut todo: Vec<TileId> = (0..6).map(TileId::root).collect();
    while let Some(t) = todo.pop() {
        let half = t.span() * 0.75;
        let c = t.dir(0.5, 0.5);
        let a = m::atan2(c.cross(dir).len(), c.dot(dir));
        if (a - half) * radius > far { continue }
        if t.level == level { v.push(t) } else { todo.extend(t.kids()) }
    }
    v
}

/// What the weather of a place lets grow: density of trees, and of anything green.
#[derive(Clone, Copy, Debug)]
pub struct Soil { pub height: f64, pub warm: f64, pub wet: f64, pub trees: f64, pub green: f64 }
/// Looks at a place. `None` if it lies under water.
pub fn soil(l: &Land, d: V3, finest: f64) -> Option<Soil> {
    let (h, w) = l.shape(d, finest);
    (h >= w + 0.35).then(|| at(l, d, h, w, 1.0))
}
/// What can live at this height above ground level and water; `near` tells how much single clearings count.
fn at(l: &Land, d: V3, h: f64, w: f64, near: f64) -> Soil {
    let (t, wet) = l.weather(d, h);
    let q = d * (l.radius / 520.0);
    let patch = if near > 0.0 { near * (noise::noise3(l.seed ^ 0x9a7c, q) + 0.5 * noise::noise3(l.seed ^ 0x9a7d, q * 3.1)) } else { 0.0 };
    let warm = Land::mild(t);
    let shore = smoothstep(0.4, 3.0, h - w.max(-50.0));
    // Forests end in clearings, clearings in forests.
    let wood = smoothstep(0.34, 0.66, wet + 0.16 * patch) * smoothstep(-0.50, 0.10, patch + 0.7 * (wet - 0.3));
    let trees = warm * shore * lerp(0.05, 1.0, wood);
    let green = warm * smoothstep(0.16, 0.42, wet + 0.10 * patch) * shore;
    Soil { height: h, warm: t, wet, trees, green }
}
/// The best place within some kilometres to arrive at: grass underfoot, open all around, with the
/// edge of a wood or water not far off. That is also where herds are.
pub fn meadow(l: &Land, dir: V3) -> V3 {
    if l.climate != Climate::Garden { return dir }
    let (e, n) = (dir.any_perp(), dir.any_perp().cross(dir));
    let at = |c: V3, a: f64, d: f64| { let (s, k) = m::sincos(a); (c + (e * k + n * s) * (d / l.radius)).norm() };
    let own = |s: &Soil| 1.2 * s.green - 1.4 * s.trees;
    let mut first: Vec<(f64, V3, Soil)> = (0..56).filter_map(|i| { let d = 85.0 * i as f64; let c = at(dir, i as f64 * 2.4, d); soil(l, c, 4.0).map(|s| (own(&s) - d / 9000.0, c, s)) }).collect();
    first.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut best = (f64::MIN, dir);
    for (score, c, s) in first.into_iter().take(12) {
        let mut score = score;
        for i in 0..7 { score += match soil(l, at(c, i as f64 * 0.9, 42.0), 4.0) { Some(q) => 0.30 * own(&q) - 3.0 * ((q.height - s.height).abs() / 42.0 - 0.06).max(0.0), None => -0.35 } }
        let mut wood = 0.0f64;
        let mut water = 0.0f64;
        for i in 0..9 { let d = 110.0 + 45.0 * i as f64; match soil(l, at(c, i as f64 * 2.4, d), 8.0) { Some(q) => { wood = wood.max(q.trees); if d < 220.0 { score += 0.15 * own(&q) } } None => water = 1.0 } }
        score += 0.5 * wood + 0.6 * water;
        if score > best.0 { best = (score, c) }
    }
    best.1
}
/// From afar one sees the roof of a forest and not the ground it stands on.
pub fn roof(l: &Land, t: &mut Tile) {
    let edge = t.id.span() * l.radius;
    if l.climate != Climate::Garden || edge < 240.0 { return }
    let near = 1.0 - smoothstep(2500.0, 9000.0, edge);
    let leaf = tame(l.plant.map(|v| m::pow(v, 1.0 / 2.2)));
    for v in &mut t.verts {
        if v.deep > -0.35 { continue }
        let p = t.center + v3(v.pos[0] as f64, v.pos[1] as f64, v.pos[2] as f64);
        let (r, d) = (p.len(), p.norm());
        let h = r - l.radius;
        let s = at(l, d, h, h + v.deep as f64, near);
        let nr = v3(v.nrm[0] as f64, v.nrm[1] as f64, v.nrm[2] as f64).norm();
        let k = s.trees * smoothstep(0.62, 0.86, nr.dot(d));
        if k < 0.02 { continue }
        let tone = 0.66 + 0.16 * noise::noise3(l.seed ^ 0x9a7e, d * (l.radius / 170.0));
        for (c, g) in leaf.iter().enumerate() { let o = v.col[c] as f64 / 255.0; v.col[c] = (255.0 * clamp01(lerp(o, g * tone, 0.92 * k))) as u8 }
    }
}
/// Steepness of the ground, rise over run.
fn steep(l: &Land, d: V3, h: f64) -> f64 { let e = d.any_perp(); let s = 2.0 / l.radius; let a = l.height((d + e * s).norm(), 1.5) - h; let b = l.height((d + d.cross(e) * s).norm(), 1.5) - h; 0.5 * a.hypot(b) }
fn upon(l: &Land, id: TileId, d: V3, h: f64) -> [f32; 3] { (d * (l.radius + h) - id.dir(0.5, 0.5) * l.radius).f32() }

/// The trees of one piece of forest. `room` is the radius of the crown of every kind.
pub fn trees(l: &Land, id: TileId, room: &[f32]) -> Vec<Sprout> {
    let mut v = vec![];
    if l.climate != Climate::Garden { return v }
    let wide = |n: Niche| *room.get(n as usize).unwrap_or(&4.0) as f64;
    let gap = (1.25 * wide(Niche::Wood).max(wide(Niche::Mate))).clamp(4.6, 13.0);
    let edge = id.span() * l.radius;
    let n = (edge / gap).clamp(3.0, 32.0) as usize;
    let mut r = Rng::new(seed(l.seed ^ 0x7ee5, (id.face as u64) << 56 | (id.x as u64) << 28 | id.y as u64));
    for y in 0..n { for x in 0..n {
        let (a, b, c, k, rank) = (r.f64(), r.f64(), r.f64(), r.f64(), r.next_u32());
        let d = id.dir((x as f64 + lerp(0.1, 0.9, a)) / n as f64, (y as f64 + lerp(0.1, 0.9, b)) / n as f64);
        let Some(s) = soil(l, d, 1.5) else { continue };
        if c > 0.82 * s.trees { continue }
        if steep(l, d, s.height) > 0.62 { continue }
        // The two kinds of the forest keep to their own quarters, mostly.
        let mine = noise::noise3(l.seed ^ 0x3a7e, d * (l.radius / 210.0));
        let kind = if s.warm < 276.0 + 6.0 * (k - 0.5) { Niche::Cold } else if s.wet < 0.40 + 0.1 * (k - 0.5) { Niche::Steppe } else if mine + 0.5 * (k - 0.5) > 0.05 { Niche::Mate } else { Niche::Wood };
        // Some are young.
        let size = if rank & 7 == 0 { r.range(0.3, 0.6) } else { r.range(0.72, 1.18) };
        v.push(Sprout { pos: upon(l, id, d, s.height), size: size as f32, turn: r.range(0.0, m::TAU) as f32, kind: kind as u8, rank: (rank >> 8) as u8, tone: (rank >> 16) as u8, pad: 0 });
    } }
    v
}
/// Landmarks of a world without life, on pieces of ground as large as those of a forest.
pub fn marks(l: &Land, id: TileId) -> Vec<Sprout> {
    let mut v = vec![];
    if matches!(l.climate, Climate::Garden | Climate::Gas) { return v }
    let n = (id.span() * l.radius / 21.0).clamp(2.0, 12.0) as usize;
    let mut r = Rng::new(seed(l.seed ^ 0x3a2c, (id.face as u64) << 56 | (id.x as u64) << 28 | id.y as u64));
    for y in 0..n { for x in 0..n {
        let (a, b, c, k, rank) = (r.f64(), r.f64(), r.f64(), r.f64(), r.next_u32());
        let d = id.dir((x as f64 + a) / n as f64, (y as f64 + b) / n as f64);
        // They stand in groups with emptiness between.
        let field = noise::noise3(l.seed ^ 0x3a2d, d * (l.radius / 420.0)) + 0.5 * noise::noise3(l.seed ^ 0x3a2e, d * (l.radius / 95.0));
        if c > 0.62 * smoothstep(0.0, 0.62, field) { continue }
        let (h, w) = l.shape(d, 1.0);
        if h < w + 0.3 || steep(l, d, h) > 0.75 { continue }
        let size = (2.6 * m::pow(1.0 - 0.99 * k, -0.58)).min(34.0);
        v.push(Sprout { pos: upon(l, id, d, h), size: size as f32, turn: r.range(0.0, m::TAU) as f32, kind: STONE + STONES + (rank % MARKS as u32) as u8, rank: (rank >> 8) as u8, tone: (rank >> 16) as u8, pad: 0 });
    } }
    v
}
/// Shrubs, flowers and stones of a smaller piece of ground.
pub fn under(l: &Land, id: TileId) -> Vec<Sprout> {
    let mut v = vec![];
    let edge = id.span() * l.radius;
    let n = (edge / 1.9).clamp(3.0, 24.0) as usize;
    let mut r = Rng::new(seed(l.seed ^ 0x5b0b, (id.face as u64) << 56 | (id.x as u64) << 28 | id.y as u64));
    let stony = match l.climate { Climate::Garden => 0.03, Climate::Ice => 0.06, Climate::Desert => 0.09, _ => 0.17 };
    for y in 0..n { for x in 0..n {
        let (a, b, c, k, rank) = (r.f64(), r.f64(), r.f64(), r.f64(), r.next_u32());
        let d = id.dir((x as f64 + a) / n as f64, (y as f64 + b) / n as f64);
        let q = d * (l.radius / 60.0);
        let field = noise::noise3(l.seed ^ 0x57f1, q);
        // Stones lie where slopes have shed them, large ones rarely.
        let rocky = stony * (0.35 + 1.9 * smoothstep(0.0, 0.7, field));
        let put = |r: &mut Rng, kind: u8, size: f64, h: f64| Sprout { pos: upon(l, id, d, h), size: size as f32, turn: r.range(0.0, m::TAU) as f32, kind, rank: (rank >> 8) as u8, tone: (rank >> 16) as u8, pad: 0 };
        if c < rocky {
            let (h, w) = l.shape(d, 1.0);
            if h < w - 0.6 { continue }
            let size = 0.22 * m::pow(1.0 - 0.995 * k, -0.52);
            v.push(put(&mut r, STONE + (rank % STONES as u32) as u8, size.min(5.0), h - 0.12 * size));
            continue;
        }
        if l.climate != Climate::Garden || c > 0.72 { continue }
        let Some(s) = soil(l, d, 1.0) else { continue };
        if k > s.green * (0.35 + 0.65 * smoothstep(-0.3, 0.4, field)) { continue }
        let meadow = noise::noise3(l.seed ^ 0xf10e, q * 1.7);
        let kind = if c < 0.20 + 0.12 * s.trees { Niche::Shrub } else if meadow > 0.12 { Niche::Flower } else if meadow < -0.12 { Niche::Herb } else { continue };
        v.push(put(&mut r, kind as u8, if kind == Niche::Shrub { 0.95 } else { 1.0 } * lerp(0.6, 1.25, a), s.height - 0.02));
    } }
    v
}
/// Edges of tiles on which grass grows, metres.
pub fn grassy(size: f64) -> bool { (9.0..27.0).contains(&size) }
/// Grass on a tile, as finished instances: it follows the very triangles of the ground.
pub fn turf(l: &Land, t: &Tile, many: usize) -> Vec<Prop> {
    let mut v = vec![];
    let edge = t.id.span() * l.radius;
    if l.climate != Climate::Garden || !grassy(edge) || t.span.1 < 0.0 && t.span.0 < -60.0 { return v }
    let n = GRID + 1;
    // The weather changes slowly: the corners of the tile are enough.
    let at = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(x, y)| soil(l, t.id.dir(x, y), 2.0).map_or(0.0, |s| s.green));
    if at.iter().all(|g| *g < 0.02) { return v }
    let up = t.id.dir(0.5, 0.5);
    let mut r = Rng::new(seed(l.seed ^ 0x9a55, (t.id.face as u64) << 56 | (t.id.x as u64) << 28 | t.id.y as u64));
    for _ in 0..many {
        let (x, y, k, a) = (r.f64(), r.f64(), r.f64(), r.f64());
        let green = lerp(lerp(at[0], at[1], x), lerp(at[2], at[3], x), y);
        let (u, w) = (x * GRID as f64, y * GRID as f64);
        let (i, j) = ((u as usize).min(GRID - 1), (w as usize).min(GRID - 1));
        let (fx, fy) = (u - i as f64, w - j as f64);
        let q = |i: usize, j: usize| &t.verts[j * n + i];
        let (p00, p10, p01, p11) = (q(i, j), q(i + 1, j), q(i, j + 1), q(i + 1, j + 1));
        // The same two triangles as in `planet::indices`.
        let mix = |f: &dyn Fn(&inf_universe::planet::Vert) -> f64| if fx + fy < 1.0 { f(p00) + (f(p10) - f(p00)) * fx + (f(p01) - f(p00)) * fy } else { f(p11) + (f(p01) - f(p11)) * (1.0 - fx) + (f(p10) - f(p11)) * (1.0 - fy) };
        if mix(&|v| v.deep as f64) > -0.3 { continue }
        let c = [0, 1, 2].map(|c| mix(&|v| v.col[c] as f64 / 255.0));
        let nr = v3(mix(&|v| v.nrm[0] as f64), mix(&|v| v.nrm[1] as f64), mix(&|v| v.nrm[2] as f64)).norm();
        let tilt = nr.dot(up);
        let tuft = noise::noise3(l.seed ^ 0x9a56, (t.center + v3(p00.pos[0] as f64, p00.pos[1] as f64, p00.pos[2] as f64)) * 0.21);
        if k > green * smoothstep(0.72, 0.93, tilt) * (0.55 + 0.9 * clamp01(tuft + 0.5)) { continue }
        let pos = v3(mix(&|v| v.pos[0] as f64), mix(&|v| v.pos[1] as f64), mix(&|v| v.pos[2] as f64));
        let size = r.range(0.65, 1.35) * lerp(0.7, 1.25, clamp01(tuft + 0.5)) * lerp(0.6, 1.0, green);
        // Half its colour comes from the ground below, so that far grass melts into it.
        let tone = r.range(0.9, 1.1);
        let turn = Quat::between(V3::Y, (nr + up * 1.5).norm()) * Quat::axis_angle(V3::Y, a * m::TAU);
        v.push(Prop::new(pos, turn, v3(size, size * r.range(0.8, 1.2), size), [c[0] * tone, c[1] * tone, c[2] * tone].map(inf_core::mesh::byte).into_iter().chain([255]).collect::<Vec<_>>().try_into().unwrap()));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_universe::planet::Air;
    fn garden() -> Land { let mut r = Rng::new(4); Land::new(4, "试".into(), Climate::Garden, 6.0e6, 288.0, 0.7, Air::new(Climate::Garden, 1.0, 288.0, &mut r)) }
    #[test] fn pieces_cover_what_is_near() {
        let l = garden();
        let d = l.spot(3);
        let k = level(l.radius, WOOD);
        let all = around(l.radius, k, d, 400.0);
        let edge = all[0].span() * l.radius;
        assert!((90.0..230.0).contains(&edge) && all.len() < 60, "{edge} {}", all.len());
        let e = d.any_perp();
        for i in 0..40 { let (s, c) = m::sincos(i as f64); let q = (d + (e * c + d.cross(e) * s) * (390.0 / l.radius * (i as f64 / 40.0))).norm(); assert!(all.iter().any(|t| (t.dir(0.5, 0.5) - q).len() * l.radius < edge * 0.8)) }
    }
    #[test] fn trees_stand_on_the_ground_and_not_in_the_sea() {
        let l = garden();
        let mut n = 0;
        for i in 0..6 {
            let d = l.spot(i);
            for t in around(l.radius, level(l.radius, WOOD), d, 100.0) {
                let c = t.dir(0.5, 0.5) * l.radius;
                for s in trees(&l, t, &[4.0; 7]) {
                    let p = c + v3(s.pos[0] as f64, s.pos[1] as f64, s.pos[2] as f64);
                    let (h, w) = l.shape(p.norm(), 1.5);
                    assert!((p.len() - l.radius - h).abs() < 0.05 && h > w && s.kind < 7);
                    n += 1;
                }
            }
        }
        assert!(n > 200, "{n} trees");
    }
    #[test] fn grass_follows_the_tile_it_grows_on() {
        let l = garden();
        let d = l.spot(3);
        // The tile right under one's feet, or a neighbour where it is green.
        let (t, g) = around(l.radius, level(l.radius, 19.0), d, 300.0).into_iter().take(400).map(|id| { let t = l.tile(id); let g = turf(&l, &t, 800); (t, g) }).max_by_key(|x| x.1.len()).unwrap();
        assert!(g.len() > 60, "{}", g.len());
        for p in &g {
            let q = t.center + v3(p.pos[0] as f64, p.pos[1] as f64, p.pos[2] as f64);
            // Within the roughness that a quad of the tile cannot show.
            assert!((q.len() - l.radius - l.height(q.norm(), 1.0)).abs() < 0.35);
        }
    }
    #[test] fn dead_worlds_have_stones_only() {
        let mut r = Rng::new(9);
        let l = Land::new(9, "试".into(), Climate::Rock, 3.0e6, 250.0, 0.1, Air::new(Climate::Rock, 0.0, 250.0, &mut r));
        let d = l.spot(0);
        let v: Vec<_> = around(l.radius, level(l.radius, UNDER), d, 60.0).into_iter().flat_map(|t| under(&l, t)).collect();
        assert!(v.len() > 20 && v.iter().all(|s| s.kind >= STONE));
        assert!(trees(&l, around(l.radius, level(l.radius, WOOD), d, 10.0)[0], &[]).is_empty());
    }
}
