// The largest scales: the cosmic web and galaxies. All positions are computed here from formulas,
// so the vertex buffers never change while billions of years go by.
struct U {
    c: Cam,
    a: vec4<f32>, // web: growth, point size, brightness, hue. galaxy: time, twist, inner edge of the twist, brightness
    b: vec4<f32>, // galaxy: axes of the disc
    d: vec4<f32>,
    e: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;

struct P { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32>, @location(1) color: vec3<f32>, @location(2) @interpolate(flat) kind: f32 };
fn sprite(i: u32, q: vec3<f32>, r: f32, least: f32) -> P {
    var o: P;
    let c = corner(i);
    let p = project(u.c, q);
    let s = max(r / max(p.w, 1e-6), least * 2.0 * u.c.top.w / u.c.size.y);
    o.pos = vec4(p.xy + vec2(c.x * s / u.c.right.w, c.y * s / u.c.top.w) * p.w, 0.5 * p.w, p.w);
    o.q = c;
    o.kind = 0.0;
    return o;
}

// ---- cosmic web ----
fn hue(c: vec3<f32>, a: f32) -> vec3<f32> {
    // Rotation around the grey axis.
    let k = vec3(0.57735);
    let s = sin(a); let t = cos(a);
    return max(c * t + cross(k, c) * s + k * dot(k, c) * (1.0 - t), vec3(0.0));
}
@vertex fn vs_web(@builtin(vertex_index) i: u32, @location(0) q0: vec4<f32>, @location(1) psi: vec4<f32>) -> P {
    let x = q0.xyz + psi.xyz * u.a.x;
    let q = x - u.c.eye.xyz;
    let d = length(q);
    let rho = q0.w;
    var o = sprite(i, q, u.a.y * (0.6 + 0.5 * rho), 0.7);
    let heat = sat(rho * 0.42 - 0.15);
    var c = mix(vec3(0.05, 0.09, 0.30), vec3(0.30, 0.24, 0.62), sat(rho * 0.9));
    c = mix(c, vec3(1.0, 0.62, 0.34), smoothstep(0.35, 0.8, heat));
    c = mix(c, vec3(1.0, 0.93, 0.80), smoothstep(0.75, 1.0, heat));
    // Parcels right in front of the eye would be blinding discs.
    let near = smoothstep(0.02, 0.12, d);
    let young = mix(0.35, 1.0, sat(u.a.x));
    o.color = hue(c, u.a.w * TAU) * (0.05 + 0.55 * heat * heat + 0.10 * rho) * u.a.z * near * young * u.c.eye.w * (0.6 + 0.8 * psi.w);
    // Fade with distance so that depth is legible.
    o.color *= exp(-max(d - 0.8, 0.0) * 0.55);
    return o;
}
@fragment fn fs_soft(i: P) -> @location(0) vec4<f32> {
    let d = dot(i.q, i.q);
    if (d > 1.0) { discard; }
    return vec4(i.color * sq(1.0 - d), 0.0);
}

// ---- galaxies ----
fn place(m: vec4<f32>, n: vec4<f32>) -> vec3<f32> {
    let a = m.z + m.w * u.a.x;
    let x = m.x * cos(a);
    let y = m.x * n.w * sin(a);
    let t = u.a.y * max(m.x - u.a.z, 0.0);
    let s = sin(t); let c = cos(t);
    return u.b.xyz * (x * c - y * s) + u.d.xyz * m.y + u.e.xyz * (x * s + y * c);
}
@vertex fn vs_star(@builtin(vertex_index) i: u32, @location(0) m: vec4<f32>, @location(1) n: vec4<f32>) -> P {
    let q = place(m, n) - u.c.eye.xyz;
    let d = length(q);
    // A star is a point: seen from close by it grows brighter, not wider.
    let r = min(0.0011 * (0.5 + 0.5 * n.y), 0.0022 * d);
    var o = sprite(i, q, r, 0.75);
    // Once a star covers less than a pixel its light must be spread, not its size.
    let px = pixel(u.c, d) * 0.75;
    let k = min(r * r / (px * px), 1.0) + 0.09 / (1.0 + d * d * 6.0);
    o.color = blackbody(n.x) * n.y * k * u.a.w * u.c.eye.w * smoothstep(0.0005, 0.004, d);
    return o;
}
@vertex fn vs_cloud(@builtin(vertex_index) i: u32, @location(0) m: vec4<f32>, @location(1) n: vec4<f32>) -> P {
    let q = place(m, n) - u.c.eye.xyz;
    let d = length(q);
    var o = sprite(i, q, abs(n.z), 1.0);
    var c = blackbody(max(n.x, 1000.0)) * vec3(0.55, 0.62, 0.8);
    var k = 0.042;
    if (n.x < 0.0) { c = vec3(1.0, 0.20, 0.32); k = 0.16; }
    o.kind = n.y * 37.0 + m.z;
    o.color = c * n.y * k * u.a.w * u.c.eye.w * smoothstep(0.3 * abs(n.z), 1.6 * abs(n.z), d);
    return o;
}
@fragment fn fs_cloud(i: P) -> @location(0) vec4<f32> {
    let d = dot(i.q, i.q);
    if (d > 1.0) { discard; }
    let n = noise(vec3(i.q * 1.7 + i.kind, i.kind * 3.1)).x * 0.65 + noise(vec3(i.q * 4.1 - i.kind, i.kind)).y * 0.35;
    return vec4(i.color * sq(1.0 - d) * smoothstep(0.18, 0.85, n) * 1.9, 0.0);
}
/// Dust absorbs, and blue light more than red.
@fragment fn fs_dust(i: P) -> @location(0) vec4<f32> {
    let d = dot(i.q, i.q);
    if (d > 1.0) { discard; }
    let n = noise(vec3(i.q * 1.9 + i.kind, i.kind * 1.7)).x * 0.6 + noise(vec3(i.q * 4.7 - i.kind, i.kind)).y * 0.4;
    let t = sq(1.0 - d) * smoothstep(0.25, 0.75, n) * 0.55 * u.c.eye.w * sat(i.color.x);
    return vec4(exp(-t * vec3(0.9, 1.35, 1.9)), 1.0);
}
@vertex fn vs_dust(@builtin(vertex_index) i: u32, @location(0) m: vec4<f32>, @location(1) n: vec4<f32>) -> P {
    let q = place(m, n) - u.c.eye.xyz;
    let d = length(q);
    var o = sprite(i, q, abs(n.z), 0.0);
    o.kind = n.y * 37.0 + m.z;
    o.color = vec3(n.y * smoothstep(0.5 * abs(n.z), 2.5 * abs(n.z), d));
    return o;
}

// ---- the glass around a universe held in the hand ----
struct G { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32> };
@vertex fn vs_glass(@builtin(vertex_index) i: u32) -> G { var o: G; o.q = cover(i); o.pos = vec4(o.q, 0.5, 1.0); return o; }
@fragment fn fs_glass(i: G) -> @location(0) vec4<f32> {
    let d = ray(u.c, i.q);
    let r = u.b.x;
    let h = hit_sphere(u.c.eye.xyz, d, r);
    let near = length(cross(u.c.eye.xyz, d));
    // A breath of light outside the glass.
    let halo = exp(-max(near - r, 0.0) * 5.0) * 0.012;
    if (h.x > h.y || h.y < 0.0) { return vec4(vec3(0.45, 0.6, 1.0) * halo * u.c.eye.w, 0.0); }
    let p = u.c.eye.xyz + d * h.x;
    let n = p / r;
    let f = pow(1.0 - sat(-dot(n, d)), 4.0);
    let l = normalize(vec3(-0.5, 0.75, 0.45));
    let hl = pow(sat(dot(reflect(d, n), l)), 420.0) * 3.0 + pow(sat(dot(reflect(d, n), l)), 24.0) * 0.05;
    let back = -(u.c.eye.xyz + d * h.y) / r;
    let inner = pow(sat(dot(reflect(d, back), l)), 60.0) * 0.12;
    let swirl = noise(n * 3.0 + vec3(0.0, u.c.back.w * 0.05, 0.0)).x;
    let c = mix(vec3(0.30, 0.45, 0.9), vec3(1.0, 0.72, 0.45), swirl) * f * 0.42 + vec3(1.0, 0.95, 0.88) * (hl + inner) + vec3(0.45, 0.6, 1.0) * halo;
    return vec4(c * u.c.eye.w * select(1.0, 0.0, h.x < 0.0), 0.0);
}
