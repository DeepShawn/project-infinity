// Below the size of a hand: a crystal that repeats itself at a third of its size for ever, its
// atoms, the clouds of their electrons, and the nucleus.
struct U {
    c: Cam,
    a: vec4<f32>,  // crystal: turn per level, most levels, glow, steps; b.x: how solid the space around it is. balls: fog. orbital: n, l, m, cosine or sine
    b: vec4<f32>,  // orbital: the second state
    n: vec4<f32>,  // orbital: radial and angular norms of both states
    k: vec4<f32>,  // orbital: amplitude of each state, phase between them, charge
    x: vec4<f32>,  // first colour; w: steps through an orbital
    y: vec4<f32>,  // second colour; w: density that counts as opaque
    z: vec4<f32>,  // direction of the light; w: radius of the orbital
};
@group(0) @binding(0) var<uniform> u: U;
struct S { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32> };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> S { var o: S; o.q = cover(i); o.pos = vec4(o.q, 1.0, 1.0); return o; }
struct Out { @location(0) color: vec4<f32> };
fn backdrop(d: vec3<f32>) -> vec3<f32> {
    let h = d.y * 0.5 + 0.5;
    let n = noise(d * 2.3 + 3.0);
    return mix(u.y.rgb * 0.10, u.x.rgb * 0.05, h) * (0.5 + n.x) + u.x.rgb * 0.05 * pow(sat(dot(d, u.z.xyz)), 6.0);
}

// ---- crystal ----
/// Distance to a Menger-like sponge whose corner sits at the origin. Every level is turned about
/// the diagonal, which leaves the corner fixed: zooming in by three is exactly a symmetry.
fn sponge(p: vec3<f32>, most: i32) -> vec2<f32> {
    let s = sin(u.a.x);
    let c = cos(u.a.x);
    var z = p + 1.0;
    var k = 1.0;
    var trap = 9.0;
    var d = -9.0;
    for (var i = 0; i < 12; i++) {
        if (i >= most) { break; }
        z = abs(z);
        if (z.x < z.y) { z = z.yxz; }
        if (z.x < z.z) { z = z.zyx; }
        if (z.y < z.z) { z = z.xzy; }
        z = z * 3.0 - 2.0;
        if (z.z < -1.0) { z.z += 2.0; }
        // Rotation about (1, 1, 1).
        let m = (z.x + z.y + z.z) * 0.57735;
        let v = z - m * 0.57735;
        z = v * c + cross(vec3(0.57735), v) * s + m * 0.57735;
        k *= 3.0;
        trap = min(trap, abs(length(z.xy) - 1.1) + abs(z.z) * 0.2);
    }
    let q = abs(z) - 1.0;
    d = (length(max(q, vec3(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0)) / k;
    return vec2(d, trap);
}
@fragment fn fs_crystal(i: S) -> Out {
    let d = ray(u.c, i.q);
    let e = u.c.eye.xyz;
    let px = 2.0 * u.c.top.w / u.c.size.y;
    let steps = i32(u.a.w);
    var t = 0.0;
    // Start at the ball that contains everything nearby.
    let h = hit_sphere(e + 0.9, d, 3.6);
    var o: Out;
    if (h.y < 0.0 || h.x > h.y) { o.color = vec4(backdrop(d) * u.b.x, u.b.x) * u.c.eye.w; return o; }
    t = max(h.x, 0.0) + ign(i.pos.xy) * 0.002;
    var r = vec2(1.0);
    var hit = false;
    var close = 9.0;
    for (var k = 0; k < 160; k++) {
        if (k >= steps || t > h.y) { break; }
        // Finer levels only where they can be seen.
        let most = clamp(i32(ceil(-log2(px * max(t, 1e-4) * 0.7) / 1.585)), 2, i32(u.a.y));
        r = sponge(e + d * t, most);
        close = min(close, r.x);
        if (r.x < px * t * 0.8) { hit = true; break; }
        t += r.x * 0.86;
    }
    var c = backdrop(d) * u.b.x;
    if (hit) {
        let p = e + d * t;
        let q = max(px * t, 1e-5) * 1.2;
        let most = clamp(i32(ceil(-log2(px * max(t, 1e-4) * 0.7) / 1.585)), 2, i32(u.a.y));
        let n = normalize(vec3(1.0, -1.0, -1.0) * sponge(p + vec3(1.0, -1.0, -1.0) * q, most).x + vec3(-1.0, -1.0, 1.0) * sponge(p + vec3(-1.0, -1.0, 1.0) * q, most).x + vec3(-1.0, 1.0, -1.0) * sponge(p + vec3(-1.0, 1.0, -1.0) * q, most).x + vec3(1.0) * sponge(p + q, most).x);
        // Openness: how far apart things are a little way out.
        var ao = 0.0;
        var a = 0.5;
        for (var k = 1; k < 5; k++) { let s = q * exp2(f32(k) * 1.6) * 2.0; ao += a * sat(sponge(p + n * s, most).x / s); a *= 0.55; }
        ao = sat(ao * 1.05);
        let l = u.z.xyz;
        let nl = max(dot(n, l), 0.0);
        var sh = 1.0;
        var ts = q * 6.0;
        for (var k = 0; k < 14; k++) { let s = sponge(p + n * q * 2.0 + l * ts, min(most, 7)).x; sh = min(sh, 7.0 * s / ts); if (sh < 0.03) { break; } ts += max(s, q * 2.0); if (ts > 1.6) { break; } }
        sh = sat(sh);
        let g = smoothstep(0.35, 0.0, r.y);
        let base = mix(u.x.rgb * u.x.rgb * 0.72, u.y.rgb * 0.55, g);
        let fr = pow(1.0 - sat(-dot(n, d)), 5.0);
        let rf = reflect(d, n);
        c = base * (nl * sh * 1.35 + ao * ao * (0.16 + 0.12 * n.y)) + backdrop(rf) * (0.8 + 5.0 * fr) * ao + vec3(1.0, 0.95, 0.85) * pow(sat(dot(rf, l)), 48.0) * sh * 0.45;
        // Light seeps out of the deepest corners.
        c += u.y.rgb * u.a.z * (1.0 - ao) * (1.0 - ao) * 0.55 + u.y.rgb * g * u.a.z * 0.10;
        c = mix(c, backdrop(d), 1.0 - exp(-t * 0.22 * u.b.x));
    } else { c += u.y.rgb * u.a.z * sq(sat(1.0 - close / 1.3)) * 0.05; }
    // Coverage: around the crystal one sees what lies behind it, until it is all there is.
    o.color = vec4(c, select(u.b.x, 1.0, hit)) * u.c.eye.w;
    return o;
}

// ---- balls ----
struct B { @builtin(position) pos: vec4<f32>, @location(0) q: vec3<f32>, @location(1) @interpolate(flat) at: vec4<f32>, @location(2) @interpolate(flat) color: vec4<f32> };
@vertex fn vs_ball(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) color: vec4<f32>) -> B {
    var o: B;
    let c = corner(i);
    let l = length(at.xyz);
    let f = at.xyz / l;
    let side = normalize(cross(f, u.c.top.xyz + u.c.right.xyz * 0.001));
    let s = 1.25 * at.w * l / sqrt(max(l * l - at.w * at.w, 1e-6));
    o.q = at.xyz + (side * c.x + cross(side, f) * c.y) * s;
    o.at = at;
    o.color = color;
    o.pos = project(u.c, o.q - f * at.w);
    if (l < at.w * 1.1) { o.pos = vec4(0.0, 0.0, 2.0, 1.0); }
    return o;
}
struct Deep { @location(0) color: vec4<f32>, @builtin(frag_depth) depth: f32 };
@fragment fn fs_ball(i: B) -> Deep {
    let d = normalize(i.q);
    let h = hit_sphere(-i.at.xyz, d, i.at.w);
    if (h.x > h.y || h.x < 0.0) { discard; }
    let p = d * h.x;
    let n = (p - i.at.xyz) / i.at.w;
    let l = u.z.xyz;
    let fr = pow(1.0 - sat(-dot(n, d)), 3.0);
    let nl = max(dot(n, l), 0.0);
    let rim = pow(1.0 - sat(-dot(n, d)), 2.2);
    let shine = pow(sat(dot(reflect(d, n), l)), 70.0);
    // A shell of light around a dark heart.
    var c = i.color.rgb * i.color.rgb * (0.05 + 0.62 * nl * nl + 0.10 * (n.y * 0.5 + 0.5)) + i.color.rgb * rim * 0.42 + backdrop(reflect(d, n)) * (0.5 + 2.0 * fr) + vec3(1.0, 0.96, 0.9) * shine * 0.55;
    c += i.color.rgb * max(i.color.a, 0.0) * (0.10 + 1.1 * rim);
    // The one that holds a universe is glass, and dark inside.
    if (i.color.a < 0.0) { c = vec3(0.30, 0.42, 0.80) * rim * rim * 0.22 + vec3(1.0) * shine * 0.5 + backdrop(d) * 0.15; }
    c = mix(c, backdrop(d), 1.0 - exp(-h.x * u.a.x));
    var o: Deep;
    o.color = vec4(c * u.c.eye.w, h.x);
    o.depth = depth_of(u.c, -dot(p, u.c.back.xyz));
    return o;
}

// ---- electron clouds ----
fn laguerre(k: i32, a: f32, x: f32) -> f32 {
    var p = 1.0;
    var q = 1.0 + a - x;
    if (k == 0) { return p; }
    for (var i = 1; i < 6; i++) { if (i >= k) { break; } let f = f32(i); let r = ((2.0 * f + 1.0 + a - x) * q - (f + a) * p) / (f + 1.0); p = q; q = r; }
    return q;
}
fn legendre(l: i32, m: i32, x: f32) -> f32 {
    let s = sqrt(max(1.0 - x * x, 0.0));
    var a = 1.0;
    for (var i = 0; i < 6; i++) { if (i >= m) { break; } a *= f32(2 * i + 1) * s; }
    if (l == m) { return a; }
    var b = x * f32(2 * m + 1) * a;
    for (var k = m + 2; k < 8; k++) { if (k > l) { break; } let f = f32(k); let c = ((2.0 * f - 1.0) * x * b - (f + f32(m) - 1.0) * a) / (f - f32(m)); a = b; b = c; }
    return b;
}
/// The same exact solution as `atom.rs`, axis along y.
fn psi(s: vec4<f32>, norm: vec2<f32>, p: vec3<f32>) -> f32 {
    let r = max(length(p), 1e-4);
    let n = i32(s.x);
    let l = i32(s.y);
    let m = i32(s.z);
    let q = 2.0 * u.k.w * r / s.x;
    var g = 1.0;
    for (var i = 0; i < 6; i++) { if (i >= l) { break; } g *= q; }
    let ph = atan2(p.z, p.x) * s.z;
    return norm.x * norm.y * exp(-0.5 * q) * g * laguerre(n - l - 1, f32(2 * l + 1), q) * legendre(l, m, p.y / r) * select(sin(ph), cos(ph), s.w > 0.0);
}
@fragment fn fs_orbital(i: S) -> Out {
    let d = ray(u.c, i.q);
    let e = u.c.eye.xyz;
    let ext = u.z.w;
    let h = hit_sphere(e, d, ext);
    var c = vec3(0.0);
    var o: Out;
    if (h.x < h.y && h.y > 0.0) {
        let n = i32(u.x.w);
        let t0 = max(h.x, 0.0);
        let dt = (h.y - t0) / f32(n);
        var t = t0 + dt * ign(i.pos.xy + 5.588 * floor(u.c.back.w * 30.0));
        var pass_ = 1.0;
        // Density is scaled so that the brightest shell of any state looks alike.
        let gain = u.y.w;
        for (var k = 0; k < 96; k++) {
            if (k >= n || pass_ < 0.02) { break; }
            let p = e + d * t;
            var f = 0.0;
            var g = 0.0;
            f = psi(u.a, u.n.xy, p);
            if (u.k.y > 0.0) {
                // Two states at once: their phases drift apart and the cloud sways.
                let q = psi(u.b, u.n.zw, p);
                g = q * sin(u.k.z) * u.k.y;
                f = f * u.k.x + q * cos(u.k.z) * u.k.y;
            }
            let w = (f * f + g * g) * gain;
            let s = 1.0 - exp(-w * dt);
            let hue = mix(u.x.rgb, u.y.rgb, smoothstep(-0.25, 0.25, f / (abs(f) + abs(g) + 1e-9)));
            c += pass_ * s * hue * (0.9 + 0.8 * w * 0.05);
            pass_ *= 1.0 - s * 0.55;
            t += dt;
        }
        // The nucleus: a spark, far too small to show at its true size.
        let near = length(cross(e, d));
        let px = pixel(u.c, length(e));
        c += pass_ * vec3(1.0, 0.92, 0.8) * exp(-sq(near / (px * 2.2))) * 3.0 * step(dot(e, d), 0.0);
    }
    o.color = vec4(c * u.c.eye.w, 0.0);
    return o;
}
@fragment fn fs_back(i: S) -> Out { var o: Out; o.color = vec4(backdrop(ray(u.c, i.q)) * u.c.eye.w, 6.0e4); return o; }
@fragment fn fs_clear(i: S) -> Out { var o: Out; o.color = vec4(0.0); return o; }
