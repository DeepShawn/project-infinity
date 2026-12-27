// The largest scales: the cosmic web and galaxies. All positions are computed here from formulas,
// so the vertex buffers never change while billions of years go by.
struct U {
    c: Cam,
    a: vec4<f32>, // web: growth, point size, brightness, hue. galaxy: time, twist, inner edge of the twist, brightness
    b: vec4<f32>, // galaxy: axes of the disc; w: thickness, bulge, how round it is
    d: vec4<f32>,
    e: vec4<f32>,
    f: vec4<f32>, // x: extra light of single stars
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
    // From close by a parcel is not a ball of fog but a point: a galaxy.
    var o = sprite(i, q, min(u.a.y * (0.6 + 0.5 * rho), 0.008 * d), 0.7);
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
    if (u.b.y > 0.5) {
        // A compact core and a faint halo. Density still drives hue,
        // brightness and apparent size, as in the exploration view.
        let dawn = smoothstep(0.42, 0.9, heat);
        let deep = mix(vec3(0.052,0.20,0.56),vec3(0.16,0.55,0.99),heat);
        let warm = mix(vec3(1.0,0.47,0.14),vec3(1.0,0.90,0.62),smoothstep(0.8,1.0,heat));
        o.color = mix(deep, warm, dawn) * (0.08 + heat*heat + 0.16*rho)
             * u.a.z * u.c.eye.w * young * (0.24 + 1.12*psi.w)
             * exp(-max(d-0.8,0.0)*0.4);
        o.kind = -1.0;
    }
    return o;
}
@fragment fn fs_soft(i: P) -> @location(0) vec4<f32> {
    let d = dot(i.q, i.q);
    if (d > 1.0) { discard; }
    if (i.kind < 0.0) {
        return vec4(i.color * (1.67 * exp(-12.0*d)+0.124*sq(1.0-d)),0.0);
    }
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
    o.color = blackbody(n.x) * n.y * k * u.a.w * u.f.x * u.c.eye.w * smoothstep(0.0005, 0.004, d);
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

// ---- a galaxy from the inside ----
/// Clouds of every size: at each distance the ones that look equally large from here.
fn clouds_at(p: vec3<f32>, t: f32, shift: f32) -> f32 {
    let e = log2(5.0 / t);
    let k = exp2(floor(e));
    return mix(fbm(p * vec3(k, 1.8 * k, k) + shift, 4), fbm(p * vec3(k, 1.8 * k, k) * 2.0 + shift, 4), fract(e));
}
/// The light of stars too faint to be drawn one by one, and the dust in front of it. Painted once
/// per face of the sky, so it may take its time.
@fragment fn fs_band(i: G) -> @location(0) vec4<f32> {
    let d = ray(u.c, i.q);
    let e = u.c.eye.xyz;
    let p0 = vec3(dot(e, u.b.xyz), dot(e, u.d.xyz), dot(e, u.e.xyz));
    let v = vec3(dot(d, u.b.xyz), dot(d, u.d.xyz), dot(d, u.e.xyz));
    let round = u.e.w;
    var light = vec3(0.0);
    var left = vec3(1.0);
    var t = 0.002;
    for (var k = 0; k < 40; k++) {
        let dt = 0.005 + t * 0.12;
        let p = p0 + v * (t + dt * 0.5);
        let r = length(p.xz);
        let a = atan2(p.z, p.x) - u.a.y * max(r - u.a.z, 0.0);
        let arm = mix(0.55 + 0.45 * cos(2.0 * a), 1.0, max(round, smoothstep(0.25, 0.08, r)));
        let h = abs(p.y);
        let core = length(p * vec3(1.0, mix(1.7, 1.1, round), 1.0));
        let thick = u.b.w * 0.62 * (0.6 + r);
        // Once out of the disc there is nothing more on the way.
        if (h > 8.0 * thick && p.y * v.y > 0.0 && core > mix(0.75, 1.7, round)) { break; }
        var s = 0.0;
        if (h < 8.0 * thick && round < 0.5) { s = exp(-r * 3.1 - h / thick) * arm * (0.10 + 4.2 * smoothstep(0.38, 0.76, clouds_at(p, t + dt, 5.0))) * 3.2; }
        s += u.d.w * exp(-core * mix(13.0, 5.0, round)) * mix(9.0, 3.5, round);
        if (h < 1.7 * u.b.w && round < 0.5) {
            let dust = smoothstep(0.47, 0.66, clouds_at(p, 0.6 * (t + dt), -3.0)) * exp(-h / (u.b.w * 0.22) - r * 1.4) * 60.0;
            left *= exp(-dust * dt * vec3(0.55, 0.85, 1.25));
        }
        let c = mix(vec3(1.0, 0.80, 0.56), vec3(0.62, 0.74, 1.0), smoothstep(0.10, 0.55, r) * (1.0 - round));
        light += left * c * s * dt;
        t += dt;
        if (t > 2.4) { break; }
    }
    return vec4(light * u.a.w * u.c.eye.w, 0.0);
}

// ---- other galaxies, each drawn by a formula ----
struct I { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32>, @location(1) @interpolate(flat) look: vec4<f32>, @location(2) @interpolate(flat) k: vec2<f32> };
@vertex fn vs_isle(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>, @location(1) axis: vec4<f32>, @location(2) look: vec4<f32>) -> I {
    var o: I;
    let d = length(at.xyz);
    let f = at.xyz / d;
    // The disc is seen as an ellipse; its short side lies along the projection of its axis.
    let c = corner(i);
    let flat_ = max(abs(dot(axis.xyz, f)), mix(0.14, 0.8, look.w));
    let m = axis.xyz - f * dot(axis.xyz, f);
    let short = normalize(m + cross(f, vec3(0.31, 0.87, 0.38)) * 1e-4);
    let long_ = cross(f, short);
    let r = max(at.w, pixel(u.c, d) * 1.3);
    let w = max(flat_, min(pixel(u.c, d) * 1.3 / r, 1.0));
    o.q = c;
    o.pos = project(u.c, at.xyz + (long_ * c.x + short * c.y * w) * r);
    o.pos.z = 0.5 * o.pos.w;
    o.look = look;
    // Light spread over what is drawn.
    let small = sq(at.w / r);
    o.k = vec2(axis.w * u.a.w * u.c.eye.w * max(small, 0.10) * smoothstep(1.5 * at.w, 5.0 * at.w, d), look.x);
    return o;
}
@fragment fn fs_isle(i: I) -> @location(0) vec4<f32> {
    let r = length(i.q);
    if (r > 1.0) { discard; }
    let a = atan2(i.q.y, i.q.x);
    let arm = mix(pow(0.5 + 0.5 * cos(2.0 * a - i.look.y * r + i.look.z * 40.0), 1.6), 0.6, max(i.look.w, smoothstep(0.22, 0.05, r)));
    let s = exp(-r * r * 90.0) * 1.8 + exp(-r * 6.0) * 0.55 + exp(-r * 2.9) * arm * 0.55;
    let c = mix(vec3(1.0, 0.83, 0.62), mix(vec3(0.60, 0.74, 1.0), vec3(1.0, 0.80, 0.62), i.look.x), smoothstep(0.04, 0.5, r));
    return vec4(c * s * i.k.x * smoothstep(1.0, 0.6, r), 0.0);
}

// ---- the glass around a universe held in the hand ----
struct G { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32> };
@vertex fn vs_glass(@builtin(vertex_index) i: u32) -> G { var o: G; o.q = cover(i); o.pos = vec4(o.q, 0.5, 1.0); return o; }

// The navigation glass uses a graphic reticle outside the simulation.
// Particle positions are unchanged. Background pinpoints are a separate
// unselectable sky, with smooth parallax and angular point spread.
fn pins(q: vec2<f32>, cells: f32, sc: f32, salt: u32) -> vec3<f32> {
    let px = q * cells;
    let seed = hash3(vec3(vec2<u32>(floor(px + 1500.0)), salt));
    let pos = fract(px) - (0.16 + 0.68 * seed.xy);
    let m = seed.z * seed.z;
    let intensity = m * m * m;
    let span = clamp(sc * cells * (0.45 + 0.40 * intensity), 0.021, 0.164);
    let rr = dot(pos, pos) / (span * span);
    let colour = mix(vec3(0.43, 0.65, 0.97), vec3(1.0, 0.82, 0.60), seed.x);
    return colour * intensity * (exp(-rr) + 0.055 * exp(-rr * 0.12));
}

// A projected ellipse with constant screen-space line weight. The far
// half disappears behind the sphere. Its angle follows the camera.
fn brass(q: vec2<f32>, a: f32, tilt: f32, span: f32, px: f32) -> vec3<f32> {
    let axis = vec2(cos(a), sin(a));
    let side = vec2(-axis.y, axis.x);
    let y = dot(q,side);
    let local = vec2(dot(q,axis),y/tilt);
    let arc = length(local);
    let normal = length(vec2(local.x, local.y/tilt)) / max(arc, 0.001);
    let d = abs(arc-span)/max(normal,0.1);
    let hair = (1.0 - smoothstep(0.06*px, 1.05*px, d));
    let stream = smoothstep(0.5, 1.3, abs(local.x));
    let glint = pow(sat(0.49-0.39*local.x), 6.0);
    let front = 1.0 - smoothstep(-0.18,0.04,y);
    let occlusion = mix(smoothstep(1.0, 1.02, length(q)), 1.0, front);
    let c = mix(vec3(0.32,0.60,0.80),vec3(1.0,0.58,0.22),sat(0.58-0.54*local.x));
    return c * (0.10 + 0.43 * stream + 0.85 * glint)
        * (0.69*hair + 0.049*exp(-d*52.0)) * occlusion;
}

fn dial(c: Cam, screen: vec2<f32>, r: f32) -> vec3<f32> {
    let d = ray(c, screen);
    let far = length(c.eye.xyz);
    let size = r * inverseSqrt(max(far*far-r*r,0.05));
    let q = screen * vec2(c.right.w, c.top.w) / size;
    let pix = 2.0 * c.top.w / (c.size.y * size);
    let p = screen * vec2(c.right.w / c.top.w,1.0);
    let rel = p + 0.12 * c.back.xy;
    let radius = length(q);
    let line = radius - 1.0;
    let inBall = 1.0 - smoothstep(-0.85*pix, 0.85*pix, line);
    let edge = exp(-abs(line)*7.5);
    let south = normalize(vec2(-0.52,-0.85));
    let amber = vec3(1.0,0.49,0.16);
    let ice = vec3(0.16,0.62,1.0);
    let shift = c.back.w * 0.012;
    let fog = noise(vec3(1.7*rel,shift));
    let veil = fbm(vec3(rel*3.4+fog.xy,0.41+shift),3);
    let ribbon = exp(-abs(dot(rel, vec2(-1.57, 3.3)) + 1.6*(fog.x-0.55)));
    var sky = vec3(0.0017,0.0032,0.0078) + vec3(0.004,0.016,0.046) * veil*veil;
    sky += mix(vec3(0.014,0.060,0.115),vec3(0.112,0.050,0.023),fog.z)
        * ribbon * sq(veil) * 0.76;
    let px = 2.0/c.size.y;
    let stars = 0.46*pins(rel,21.0,px,9u)+0.13*pins(rel-0.075*c.back.xy,57.0,px,5u);
    sky += stars * (1.0 - 0.84*inBall);
    let dir = q/max(radius,0.001);
    let wash = sat(0.45 + 0.60*dot(dir,south)+0.41*(fog.z-0.5));
    let rim = mix(ice,amber, wash);
    let light = vec2(-0.786, 0.618);
    let flare = length(q-light);
    let opposed = length(q+light);
    let sharp = exp(-abs(line)/(0.77 * pix));
    let specular = pow(sat(dot(dir, light)),11.0);
    let silver = mix(rim,vec3(0.94,0.98,1.0),specular);
    let variation = noise(vec3(dir * 7.0 + 1.7 * d.xy, shift)).y;
    let scattering = mix(vec3(0.012,0.041,0.116), vec3(0.16,0.06,0.02), wash);
    sky += scattering * (0.08 + 0.26 * variation) * exp(-abs(line)*3.45);
    sky += silver * (0.42+0.72*variation) * (0.44*sharp+0.14*edge*edge
         +0.08*edge*inBall + specular*0.52*exp(-abs(line)*21.0));
    // Light at grazing incidence has a narrow core and a broad halo.
    sky += vec3(0.64,0.85,1.0) * (3.6*exp(-flare*72.0)+0.41*exp(-flare*9.0));
    sky += amber * (0.60*exp(-opposed*32.0)+0.10*exp(-opposed*7.0));
    let a = 0.34 - 0.12*c.back.x;
    let t = 0.32+0.12*c.back.y;
    sky += brass(q,a,t,1.39,pix);
    sky += brass(q,a,t,1.418,pix)*0.26;
    return sky * c.eye.w;
}

@fragment fn fs_glass(i: G) -> @location(0) vec4<f32> {
    if (u.b.y > 0.5) { return vec4(dial(u.c,i.q,u.b.x),0.0); }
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
