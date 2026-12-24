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
    more: vec4<f32>,   // brightness of the painted sky, steps for the sky, distance at which grass ends, whether shadows are drawn
    shift: vec4<f32>,  // where the things that are drawn have their origin, relative to the eye; w: strength of the wind
    base: vec4<f32>,   // the same relative to the planet, repeated every 512 m
    wind: vec4<f32>,   // direction of the wind; w: brightness of lamps
    casts: vec4<f32>,  // how many shadow maps, size of a texel in each of them, side of a map
    shade: array<mat4x4<f32>, 2>,
};
@group(0) @binding(0) var<uniform> u: U;

fn daylight(c: f32) -> vec3<f32> {
    // Light of the open sky: bluish by day, faint and warm at dusk.
    let k = smoothstep(-0.22, 0.35, c);
    return (u.air.beta.rgb * 0.55 + u.air.beta.w * 0.6) * u.air.color.rgb * u.air.size.w * 0.25 * k + vec3(0.0060, 0.0085, 0.0140);
}
fn heaven(d: vec3<f32>) -> vec3<f32> { return textureSampleLevel(t_sky, s_clamp, turn(u.sky, d), 0.0).rgb * u.more.x; }

/// How much of the sun reaches a point near the eye past trees, stones and houses.
fn sunlit(q: vec3<f32>, n: vec3<f32>, j: f32) -> f32 {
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
