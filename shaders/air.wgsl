// Single scattering in an exponential atmosphere, in units of the planet's radius or metres alike.
struct Air {
    beta: vec4<f32>,  // optical depth straight up, per colour; w: that of haze
    size: vec4<f32>,  // radius, scale height, height of the top, brightness of the sun
    sun: vec4<f32>,   // direction to the sun; w: how strongly light is passed on (multiple scattering)
    color: vec4<f32>, // colour of sunlight; w: number of steps
};
/// Air between a point and space along a slanted path, relative to straight up (Schüler's fit).
fn chapman(x: f32, c: f32) -> f32 {
    let k = sqrt(0.5 * PI * x);
    if (c >= 0.0) { return k / ((k - 1.0) * c + 1.0); }
    let x0 = sqrt(max(1.0 - c * c, 0.0)) * x;
    return 2.0 * sqrt(0.5 * PI * x0) * exp(min(x - x0, 12.0)) - k / ((k - 1.0) * -c + 1.0);
}
fn sun_through(a: Air, h: f32, c: f32) -> vec3<f32> {
    let k = exp(-max(h, 0.0) / a.size.y) * chapman((a.size.x + h) / a.size.y, c);
    return exp(-min(k, 200.0) * (a.beta.rgb + a.beta.w));
}
struct Scatter { light: vec3<f32>, left: vec3<f32> };
/// `h0` height of the eye, `up` its direction from the centre, `d` the view, from `t0` to `t1`.
fn scatter(a: Air, h0: f32, up: vec3<f32>, d: vec3<f32>, t0: f32, t1: f32, jitter: f32) -> Scatter {
    var o: Scatter;
    o.left = vec3(1.0);
    o.light = vec3(0.0);
    if (t1 <= t0 || a.beta.b <= 0.0) { return o; }
    let mu = dot(up, d);
    let r0 = a.size.x + h0;
    let n = i32(a.color.w);
    let cs = dot(d, a.sun.xyz);
    let ray = 0.0597 * (1.0 + cs * cs);
    let g = 0.76;
    let mie = 0.1194 * (1.0 - g * g) * (1.0 + cs * cs) / ((2.0 + g * g) * pow(max(1.0 + g * g - 2.0 * g * cs, 1e-3), 1.5));
    var depth = 0.0;
    var last = t0;
    for (var i = 0; i < 24; i++) {
        if (i >= n) { break; }
        // Steps grow with distance when we stand in the air ourselves.
        let f = (f32(i) + 1.0) / f32(n);
        let e = t0 + (t1 - t0) * mix(f, f * f, select(0.0, 0.7, h0 < a.size.z));
        let dt = e - last;
        let t = last + dt * mix(0.5, jitter, 0.5);
        last = e;
        let r = sqrt(max(r0 * r0 + 2.0 * r0 * mu * t + t * t, 1e-12));
        let h = max(h0 + (2.0 * r0 * mu * t + t * t) / (r + r0), 0.0);
        let k = exp(-h / a.size.y) * dt / a.size.y;
        let v = exp(-(depth + 0.5 * k) * (a.beta.rgb + a.beta.w));
        depth += k;
        let c = (dot(up, a.sun.xyz) * r0 + cs * t) / r;
        let s = sun_through(a, h, c);
        // Light that has bounced more than once reaches a little beyond the terminator.
        let more = a.sun.w * smoothstep(-0.25, 0.4, c);
        o.light += k * v * (s * (a.beta.rgb * ray + a.beta.w * mie) + more * a.beta.rgb * 0.08);
    }
    // Photographs from orbit are taken with the blue veil filtered out: straight down the ground wins.
    let low = (r0 * mu + t1) / sqrt(max(r0 * r0 + 2.0 * r0 * mu * t1 + t1 * t1, 1e-12));
    o.light *= a.color.rgb * a.size.w * mix(1.0, 0.36, smoothstep(0.1, 0.9, -low));
    o.left = exp(-depth * (a.beta.rgb + a.beta.w));
    return o;
}
/// Where a ray enters and leaves the air.
fn air_span(a: Air, h0: f32, up: vec3<f32>, d: vec3<f32>) -> vec2<f32> {
    let r0 = a.size.x + h0;
    let b = r0 * dot(up, d);
    let k = b * b - (h0 - a.size.z) * (r0 + a.size.x + a.size.z);
    if (k < 0.0) { return vec2(1.0, -1.0); }
    return vec2(max(-b - sqrt(k), 0.0), -b + sqrt(k));
}
/// Where a ray meets the ground (as a perfect sphere); negative if it does not.
fn ground(a: Air, h0: f32, up: vec3<f32>, d: vec3<f32>) -> f32 {
    let r0 = a.size.x + h0;
    let b = r0 * dot(up, d);
    let k = b * b - h0 * (r0 + a.size.x);
    if (k < 0.0 || b > 0.0) { return -1.0; }
    return -b - sqrt(k);
}
fn turn(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }
fn back_turn(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> { return turn(vec4(-q.xyz, q.w), v); }
fn chart_uv(d: vec3<f32>) -> vec2<f32> { return vec2(atan2(d.z, d.x) / TAU + 0.5, 0.5 - asin(clamp(d.y, -1.0, 1.0)) / PI); }

// ---- what lives on a world, and whose land is whose ----
// The map of the living is twice as wide as high. A square one keeps the plan of a town below it.
fn life_part() -> f32 { let s = textureDimensions(t_life); return select(1.0, 0.5, s.x == s.y); }
/// Fields (or plants), lamps, the nation, and unrest at direction `d`.
fn life_at(d: vec3<f32>) -> vec4<f32> {
    let uv = chart_uv(d);
    let k = life_part();
    // The last row must not take in what lies below the map.
    let half_row = 0.5 / (f32(textureDimensions(t_life).y) * k);
    return textureSampleLevel(t_life, s_wrap, vec2(uv.x, clamp(uv.y, half_row, 1.0 - half_row) * k), 0.0);
}
/// The inks maps are coloured with, one for every nation.
fn ink(code: f32) -> vec3<f32> { let a = TAU * (code - 1.0) / 253.0; return vec3(0.50, 0.40, 0.34) + vec3(0.36, 0.25, 0.30) * cos(vec3(a, a - 2.2, a + 2.3)); }
fn nation_at(x: i32, y: i32, wide: i32) -> f32 { return floor(textureLoad(t_life, vec2(((x % wide) + wide) % wide, clamp(y, 0, wide / 2 - 1)), 0).b * 255.0 + 0.5); }
/// The land of a nation as old maps show it: a wash that is strongest along the border, and a line.
/// `px` is the size of a pixel as an angle. Colour, and how much of it.
fn realm(d: vec3<f32>, px: f32) -> vec4<f32> {
    let wide = i32(textureDimensions(t_life).x);
    let at = chart_uv(d) * vec2(f32(wide), f32(wide / 2)) - 0.5;
    let b = floor(at);
    let f = at - b;
    let x = i32(b.x);
    let y = i32(b.y);
    // Whoever has most of the four nearest squares rules here. That makes smooth lines out of squares.
    var c = vec4(nation_at(x, y, wide), nation_at(x + 1, y, wide), nation_at(x, y + 1, wide), nation_at(x + 1, y + 1, wide));
    let w = vec4((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
    let all = vec4(dot(w, vec4<f32>(c == vec4(c.x))), dot(w, vec4<f32>(c == vec4(c.y))), dot(w, vec4<f32>(c == vec4(c.z))), dot(w, vec4<f32>(c == vec4(c.w))));
    let best = max(max(all.x, all.y), max(all.z, all.w));
    let code = select(select(select(c.w, c.z, all.z == best), c.y, all.y == best), c.x, all.x == best);
    if (code < 0.5) { return vec4(0.0); }
    var same = 0.0;
    let long = 1.0 / max(sqrt(max(1.0 - d.y * d.y, 0.0)), 0.12);
    for (var k = 0; k < 8; k++) {
        let a = f32(k) * 0.7853982 + 0.3;
        let r = select(2.2, 5.0, (k & 1) == 0);
        same += select(0.0, 0.125, nation_at(i32(floor(at.x + 0.5 + r * long * cos(a))), i32(floor(at.y + 0.5 + r * sin(a))), wide) == code);
    }
    let texels = max(px * f32(wide) / TAU, 1e-4);
    let edge = (1.0 - smoothstep(0.35 * texels, 1.15 * texels + 0.03, best - 0.5)) * sat(1.6 / texels);
    let i = ink(code);
    return vec4(mix(i, vec3(0.95, 0.88, 0.74), 0.45 * edge), max(0.30 + 0.45 * (1.0 - same), 0.95 * edge));
}
/// Cover of clouds above direction `d` of a planet, 0..1.
fn clouds(d: vec3<f32>, seed: f32, amount: f32, time: f32, oct: i32) -> f32 {
    let q = d * 3.1 + vec3(seed * 17.0, 0.0, seed * 9.0);
    let w = noise(q * 1.3 + vec3(time * 0.006, 0.0, 0.0)).xyz - 0.5;
    // Wind blows along circles of latitude, so clouds are stretched that way.
    let k = fbm(vec3(q.x, q.y * 1.9, q.z) + w * 1.5 + vec3(0.0, time * 0.003, 0.0), oct);
    let belt = 0.06 * cos(d.y * 11.0);
    let c = smoothstep(0.66 - 0.42 * amount - belt, 0.86 - 0.32 * amount - belt, k * 1.06);
    // Weather comes in fields with clear sky between them.
    let b = noise(q * 5.3 + w * 4.0 + 7.0);
    return c * smoothstep(0.20 + 0.15 * (1.0 - amount), 0.62, b.x * 0.65 + b.y * 0.35);
}
