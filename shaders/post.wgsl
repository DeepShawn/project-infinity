struct U {
    uv: vec4<f32>,  // used part of the source, size of a source texel
    a: vec4<f32>,   // exposure, bloom, vignette, grain
    b: vec4<f32>,   // fringe, warp, colour, contrast
    c: vec4<f32>,   // tint, occlusion
    d: vec4<f32>,   // veil
    e: vec4<f32>,   // tangents of the half field of view, time, aspect
    f: vec4<f32>,   // how far the eye gets used to the light
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(10) var t0: texture_2d<f32>;
@group(0) @binding(11) var t1: texture_2d<f32>;
@group(0) @binding(12) var t2: texture_2d<f32>;

struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
fn quad(i: u32) -> V {
    var o: V;
    let c = cover(i);
    o.pos = vec4(c, 0.0, 1.0);
    o.uv = vec2(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
    return o;
}
@vertex fn vs(@builtin(vertex_index) i: u32) -> V { return quad(i); }
/// Reads the used part of a target without bleeding in from outside it.
fn tap(t: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> { return textureSampleLevel(t, s_clamp, min(uv * u.uv.xy, u.uv.xy - u.uv.zw * 0.5), 0.0); }

/// One sample that is no number must not spread over half the picture.
fn clean(c: vec3<f32>) -> vec3<f32> { return select(vec3(0.0), c, abs(c) < vec3(1.0e5)); }

// A lens may keep only the rendered corner of a larger scene. The copy
// shares the source's pixel grid, so normalized UV would stretch the sky.
@fragment fn copy(i: V) -> @location(0) vec4<f32> { return textureLoad(t0, vec2<i32>(i.pos.xy), 0); }

@fragment fn down(i: V) -> @location(0) vec4<f32> {
    let d = u.uv.zw / u.uv.xy;
    var s = min(clean(tap(t0, i.uv).rgb), vec3(60.0)) * 4.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2(f32(k & 1) * 2.0 - 1.0, f32(k >> 1u) * 2.0 - 1.0) * d;
        s += min(clean(tap(t0, i.uv + o).rgb), vec3(60.0));
    }
    return vec4(s / 8.0, 1.0);
}
@fragment fn up(i: V) -> @location(0) vec4<f32> {
    let d = u.uv.zw / u.uv.xy;
    var s = vec3(0.0);
    for (var k = 0; k < 4; k++) {
        let o = vec2(f32(k & 1) * 2.0 - 1.0, f32(k >> 1u) * 2.0 - 1.0);
        s += tap(t0, i.uv + o * 0.5 * d).rgb * 2.0;
        // The four neighbours along the axes.
        s += tap(t0, i.uv + vec2(o.x + o.y, o.x - o.y) * 0.5 * d).rgb;
    }
    return vec4(s / 12.0, 1.0);
}

// ---- ambient occlusion from the distances in the alpha channel ----
fn at(uv: vec2<f32>) -> vec3<f32> {
    let z = tap(t0, uv).a;
    return vec3((uv.x * 2.0 - 1.0) * u.e.x, (1.0 - uv.y * 2.0) * u.e.y, -1.0) * z;
}
@fragment fn ao(i: V) -> @location(0) vec4<f32> {
    let p = at(i.uv);
    let z = -p.z;
    if (z > 300.0) { return vec4(1.0); }
    let d = u.uv.zw / u.uv.xy;
    // The nearer neighbour on either side gives the true slope at edges.
    let r = at(i.uv + vec2(d.x, 0.0)) - p; let l = p - at(i.uv - vec2(d.x, 0.0));
    let b = at(i.uv + vec2(0.0, d.y)) - p; let t = p - at(i.uv - vec2(0.0, d.y));
    let dx = select(l, r, abs(r.z) < abs(l.z));
    let dy = select(t, b, abs(b.z) < abs(t.z));
    let n = normalize(cross(dy, dx));
    let rad = 0.75;
    let size = min(rad / (z * u.e.y) * 0.5, 0.16);
    let turn = ign(i.pos.xy) * TAU;
    var s = 0.0;
    const N = 11;
    for (var k = 0; k < N; k++) {
        let f = (f32(k) + 0.6) / f32(N);
        let a = turn + f * TAU * 3.0;
        let o = vec2(cos(a) / u.e.w, sin(a)) * f * size;
        let v = at(i.uv + o) - p;
        let q = dot(v, v);
        s += max(dot(v, n) - 0.012 * z, 0.0) / (q + 0.02) * sat(1.0 - q / (rad * rad * 1.8));
    }
    let k = sat(1.0 - s * 0.95 * rad / f32(N) * 2.2);
    return vec4(mix(k, 1.0, sat(z / 160.0)));
}
@fragment fn blur(i: V) -> @location(0) vec4<f32> {
    let z = tap(t0, i.uv).a;
    let d = u.uv.zw * 2.0 / u.uv.xy;
    var s = 0.0;
    var w = 0.0;
    for (var y = -1; y <= 2; y++) { for (var x = -1; x <= 2; x++) {
        let o = (vec2(f32(x), f32(y)) - 0.5) * d;
        let k = max(0.0, 1.0 - abs(tap(t0, i.uv + o).a - z) / (0.04 * z + 0.01)) + 0.001;
        s += k * tap(t1, i.uv + o).r;
        w += k;
    } }
    return vec4(s / w);
}

// ---- colour ----
/// Filmic curve after Hill's fit of the ACES transforms.
fn film(x: vec3<f32>) -> vec3<f32> {
    let a = mat3x3<f32>(vec3(0.59719, 0.07600, 0.02840), vec3(0.35458, 0.90834, 0.13383), vec3(0.04823, 0.01566, 0.83777)) * x;
    let b = (a * (a + 0.0245786) - 0.000090537) / (a * (0.983729 * a + 0.4329510) + 0.238081);
    return clamp(mat3x3<f32>(vec3(1.60475, -0.10208, -0.00327), vec3(-0.53108, 1.10813, -0.07276), vec3(-0.07367, -0.00605, 1.07602)) * b, vec3(0.0), vec3(1.0));
}
struct G { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) @interpolate(flat) gain: f32 };
/// The eye gets used to the light: the whole picture is measured, the middle counting more.
@vertex fn vs_grade(@builtin(vertex_index) i: u32) -> G {
    let v = quad(i);
    var gain = 1.0;
    if (u.f.x > 0.0) {
        var s = 0.0;
        var w = 0.0;
        for (var y = 0; y < 6; y++) { for (var x = 0; x < 6; x++) {
            let p = (vec2(f32(x), f32(y)) + 0.5) / 6.0;
            let k = 1.3 - length(p - 0.5);
            // What was blurred five times over and added up is five times as bright.
            s += k * log2(max(lum(tap(t1, p).rgb) * u.a.x * 0.2, 1e-5));
            w += k;
        } }
        gain = exp2(clamp((-2.9 - s / w) * u.f.x, -0.9, 5.2));
    }
    return G(v.pos, v.uv, gain);
}
@fragment fn grade(i: G) -> @location(0) vec4<f32> {
    let c = i.uv - 0.5;
    let r2 = dot(c * vec2(u.e.w, 1.0), c * vec2(u.e.w, 1.0));
    let uv = 0.5 + c * (1.0 + u.b.y * (r2 - 0.25));
    var h = tap(t0, uv).rgb;
    if (u.b.x > 0.0) {
        let o = c * r2 * u.b.x * 0.08;
        h.x = tap(t0, uv + o).r;
        h.z = tap(t0, uv - o).b;
    }
    h = clean(h);
    if (u.c.w > 0.0) { h *= mix(1.0, tap(t2, uv).r, u.c.w); }
    h += tap(t1, uv).rgb * u.a.y;
    h *= u.a.x * i.gain * u.c.rgb;
    var o = film(h);
    let g = lum(o);
    o = mix(vec3(g), o, u.b.z);
    o = pow(max(o, vec3(0.0)), vec3(1.0 / 2.2));
    o = mix(vec3(0.5), o, u.b.w);
    o *= 1.0 - u.a.z * smoothstep(0.12, 0.9, r2);
    o = mix(o, u.d.rgb, u.d.a);
    // Grain hides banding in dark gradients.
    let n = hash3(vec3<u32>(vec2<u32>(i.pos.xy), u32(u.e.z * 60.0))).x + hash3(vec3<u32>(vec2<u32>(i.pos.yx), u32(u.e.z * 60.0) + 77u)).x - 1.0;
    o += n * max(u.a.w * (1.0 - 0.7 * g), 0.0035);
    return vec4(o, 1.0);
}
/// Smooths stair-steps along edges, then sharpens nothing and invents nothing.
@fragment fn last(i: V) -> @location(0) vec4<f32> {
    let d = u.uv.zw / u.uv.xy;
    let m = tap(t0, i.uv).rgb;
    let nw = lum(tap(t0, i.uv + vec2(-0.5, -0.5) * d).rgb); let ne = lum(tap(t0, i.uv + vec2(0.5, -0.5) * d).rgb);
    let sw = lum(tap(t0, i.uv + vec2(-0.5, 0.5) * d).rgb); let se = lum(tap(t0, i.uv + vec2(0.5, 0.5) * d).rgb);
    let lm = lum(m);
    let lo = min(lm, min(min(nw, ne), min(sw, se)));
    let hi = max(lm, max(max(nw, ne), max(sw, se)));
    if (hi - lo < max(0.03, hi * 0.09)) { return vec4(m, 1.0); }
    var g = vec2(-((nw + ne) - (sw + se)), (nw + sw) - (ne + se));
    let k = max((nw + ne + sw + se) * 0.03125, 0.0078125);
    g = clamp(g / (min(abs(g.x), abs(g.y)) + k), vec2(-6.0), vec2(6.0)) * d;
    let a = 0.5 * (tap(t0, i.uv + g * (1.0 / 3.0 - 0.5)).rgb + tap(t0, i.uv + g * (2.0 / 3.0 - 0.5)).rgb);
    let b = a * 0.5 + 0.25 * (tap(t0, i.uv - g * 0.5).rgb + tap(t0, i.uv + g * 0.5).rgb);
    let l = lum(b);
    return vec4(select(b, a, l < lo || l > hi), 1.0);
}
