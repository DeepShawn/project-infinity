// What all that belongs to the ground of a planet shares: light, air and shadows, in metres and in
// the planet's own frame.
struct U {
    c: Cam,
    air: Air,
    up: vec4<f32>,     // direction of the eye from the centre; w: height of the eye
    cloud: vec4<f32>,  // colour and amount
    look: vec4<f32>,   // seed, kind of sea (0 none, 1 water, 2 lava), height of clouds, opacity of the ground
    sky: vec4<f32>,    // orientation of the painted sky
    plant: vec4<f32>,  // colour of plants; w: whether the life map is loaded
    more: vec4<f32>,   // brightness of the painted sky, steps for the sky, distance at which grass ends, local age
    shift: vec4<f32>,  // where the things that are drawn have their origin, relative to the eye; w: strength of the wind
    base: vec4<f32>,   // the same relative to the planet, repeated every 512 m
    wind: vec4<f32>,   // direction of the wind; w: brightness of lamps
    casts: vec4<f32>,  // how many shadow maps, size of a texel in each of them, side of a map
    herd: vec4<f32>,   // the map of all that moves: size of a texel, 0 without one
    open: vec4<f32>,   // the middle of what must stay visible, relative to the eye, and its radius; 0: nothing
    town: vec4<f32>,   // centre relative to the eye; w: outer street radius, 0 for no settlement
    east: vec4<f32>,   // the first avenue; w: radius of the first row of houses
    south: vec4<f32>,  // the other avenue; w: row spacing
    tide_diag: vec4<f32>, // quadratic (xx, yy, zz) in metres, w: maximum displacement
    tide_mix: vec4<f32>,  // quadratic (xy, yz, zx), already doubled
    disc: vec4<f32>,   // chord of star's angular radius, pixel, solar filter, unused
    moon: vec4<f32>,   // unit direction and chord of angular radius (zero without a companion)
    shade: array<mat4x4<f32>, 3>,
};
@group(0) @binding(0) var<uniform> u: U;

/// Fields of whoever works the ground at `p` (metres, repeated every 8192): the colour of what
/// grows, and how much of the ground it covers. `share` is how much of the land around is worked.
/// Every field is where one cube of a grid meets the ground; on slopes that makes terraces.
fn field(p: vec3<f32>, dir: vec3<f32>, n: vec3<f32>, share: f32, px: f32) -> vec4<f32> {
    let some = noise(dir * (u.air.size.x / 26000.0)).x * 0.65 + noise(dir * (u.air.size.x / 7000.0)).y * 0.35;
    // Nobody ploughs a cliff.
    let on = smoothstep(0.0, 0.05, share * 0.62 + 0.18 - some) * smoothstep(0.80, 0.93, dot(n, dir)) * smoothstep(0.0, 0.04, share);
    if (on <= 0.0) { return vec4(0.0); }
    let s = p / 256.0;
    let cell = vec3<i32>(floor(s));
    let h = hash3(vec3<u32>(((cell % 32) + 32) % 32) + vec3(71u, 13u, 29u));
    let near = smoothstep(260.0, 60.0, px);
    let ripe = mix(u.plant.rgb, vec3(0.60, 0.44, 0.16), 0.78);
    let young = u.plant.rgb * vec3(1.05, 1.10, 0.85) + vec3(0.02, 0.02, 0.0);
    let soil = vec3(0.24, 0.155, 0.095);
    var c = select(select(soil, young, h.x < 0.72), ripe, h.x < 0.40) * (0.78 + 0.44 * h.y);
    c = mix(mix(ripe, young, 0.45) * 0.9, c, near);
    // Rows. Whole numbers keep the repeat of 8192 m intact.
    var ways = array<vec3<f32>, 4>(vec3(1.0, 0.0, 2.0), vec3(2.0, 1.0, 0.0), vec3(0.0, 2.0, 1.0), vec3(1.0, -2.0, 1.0));
    let row = sin(dot(p, ways[i32(h.z * 3.99)]) * TAU / 4.0);
    c *= 1.0 + 0.20 * row * smoothstep(1.4, 0.35, px);
    // Paths between them.
    let e = (0.5 - abs(fract(s) - 0.5)) * 256.0 / sqrt(max(1.0 - n * n, vec3(0.03)));
    let rim = min(e.x, min(e.y, e.z));
    c = mix(c, vec3(0.30, 0.235, 0.16), 0.75 * near * (1.0 - smoothstep(1.4, 2.6 + px, rim)) * sat(3.0 / max(px, 0.5)));
    return vec4(c, on * 0.92);
}
fn daylight(c: f32) -> vec3<f32> {
    // Light of the open sky: bluish by day, faint and warm at dusk.
    let k = smoothstep(-0.22, 0.35, c);
    return (u.air.beta.rgb * 0.55 + u.air.beta.w * 0.6) * u.air.color.rgb * u.air.size.w * 0.25 * k + vec3(0.0060, 0.0085, 0.0140);
}
// A town has four avenues. The nearest lamp is on the right shoulder of one
// avenue, every other block. Work in the settlement frame, even at night.
fn lantern(q: vec3<f32>, mu: f32) -> vec3<f32> {
    if (mu >= 0.10 || u.town.w == 0.0 || u.more.w < 0.5) { return vec3(0.0); }
    let d = q - u.town.xyz;
    let p = vec2(dot(d, u.east.xyz), dot(d, u.south.xyz));
    let h = dot(d, cross(u.south.xyz, u.east.xyz));
    let night = 1.0 - smoothstep(-0.09, 0.10, mu);
    var warm = 0.0;
    if (u.more.w < 1.5) {
        // A single fire in the square.
        let s = vec3(p, h - 0.85);
        warm = (0.42 + 0.04 * sin(7.0 * u.c.back.w)) / (1.0 + dot(s,s));
    } else if (u.more.w >= 7.0) {
        let a = select(p * sign(p.y), vec2(-p.y, p.x) * sign(p.x), abs(p.x) > abs(p.y));
        let row = u.east.w - 0.5 * u.south.w;
        let spacing = 2.0 * u.south.w;
        let z = row + spacing * round((a.y - row) / spacing);
        if (z <= u.town.w - 2.0) {
            let v = vec3(a - vec2(3.3, z), h - 3.72);
            let r2 = dot(v, v);
            warm = 1.9 * (1.0 - smoothstep(24.0, 115.0, r2)) / (1.0 + r2);
        }
    }
    return vec3(1.0, 0.56, 0.22) * warm * night;
}
fn heaven(d: vec3<f32>) -> vec3<f32> { return textureSampleLevel(t_sky, s_clamp, turn(u.sky, d), 0.0).rgb * u.more.x; }

/// How much of the sun animals leave over. Their map is drawn anew for every picture.
fn unhidden(q: vec3<f32>, n: vec3<f32>, j: f32) -> f32 {
    if (u.herd.x <= 0.0) { return 1.0; }
    let c = u.shade[2] * vec4(q + n * u.herd.x * 1.6, 1.0);
    let e = max(abs(c.x), abs(c.y));
    if (e > 0.985 || c.z <= 0.0 || c.z >= 1.0) { return 1.0; }
    let uv = vec2(0.5 + 0.5 * c.x, 0.5 - 0.5 * c.y);
    let a = (j + 0.13) * TAU;
    let d = vec2(cos(a), sin(a)) * 1.3 / u.casts.w;
    let s = textureSampleCompareLevel(t_shadow, s_shadow, uv + d, 2, c.z) + textureSampleCompareLevel(t_shadow, s_shadow, uv - d, 2, c.z);
    return mix(s * 0.5, 1.0, smoothstep(0.80, 0.98, e));
}
/// How much of the sun reaches a point near the eye past trees, stones and houses, and past animals.
fn sunlit(q: vec3<f32>, n: vec3<f32>, j: f32) -> f32 { return standing(q, n, j) * unhidden(q, n, j); }
fn standing(q: vec3<f32>, n: vec3<f32>, j: f32) -> f32 {
    let many = i32(u.casts.x);
    for (var k = 0; k < many; k++) {
        let texel = select(u.casts.y, u.casts.z, k > 0);
        let c = u.shade[k] * vec4(q + n * texel * 1.6, 1.0);
        let e = max(abs(c.x), abs(c.y));
        if (e > 0.985 || c.z <= 0.0 || c.z >= 1.0) { continue; }
        let uv = vec2(0.5 + 0.5 * c.x, 0.5 - 0.5 * c.y);
        let r = 1.5 / u.casts.w;
        let a = j * TAU;
        let d = vec2(cos(a), sin(a)) * r;
        var s = textureSampleCompareLevel(t_shadow, s_shadow, uv + d, k, c.z);
        s += textureSampleCompareLevel(t_shadow, s_shadow, uv - d, k, c.z);
        s += textureSampleCompareLevel(t_shadow, s_shadow, uv + vec2(-d.y, d.x) * 0.55, k, c.z);
        s += textureSampleCompareLevel(t_shadow, s_shadow, uv - vec2(-d.y, d.x) * 0.55, k, c.z);
        // The last map fades out towards its rim.
        return mix(s * 0.25, 1.0, select(0.0, smoothstep(0.75, 0.98, e), k + 1 == many));
    }
    return 1.0;
}
