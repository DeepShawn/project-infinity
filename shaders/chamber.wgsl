// Rooms. Geometry arrives already cut to the observer's three-dimensional slice, but every vertex
// still carries its position on the four-dimensional box, so joints, inlays and stains belong to
// the 4D stone and flow correctly while the slice turns.
struct U {
    vp: mat4x4<f32>,
    eye: vec4<f32>,       // eye in slice coordinates; w scales this space to the first one
    clip: vec4<f32>,      // plane of the gate we look through
    up: vec4<f32>,        // direction against gravity; w is time
    sun: vec4<f32>,       // towards the light; w is brightness
    sun_color: vec4<f32>, // w is the shadow layer, −1 for none
    zenith: vec4<f32>,    // w: how much of the painted sky to use
    horizon: vec4<f32>,   // w: fog per metre
    ground: vec4<f32>,    // w: how many stars
    accent: vec4<f32>,    // w: how open the room is to the sky
    right: vec4<f32>, top: vec4<f32>, back: vec4<f32>, // view axes; w of the first two: tangents
    tone: vec4<f32>,      // tint of the stone; w: number of lamps
    shadow: mat4x4<f32>,
    lamps: array<vec4<f32>, 16>,
    more: vec4<f32>,      // strength of hints from beyond the slice, wet floor, time glitch, texel of shadow map
};
@group(0) @binding(0) var<uniform> u: U;

struct In {
    @location(0) pos: vec3<f32>, @location(1) nrm: vec4<f32>, @location(2) loc: vec4<f32>, @location(3) half: vec4<f32>,
    @location(4) grad: vec4<f32>, @location(5) tint: vec4<f32>, @location(6) mat: vec4<u32>,
};
struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) p: vec3<f32>, @location(1) loc: vec4<f32>,
    @location(2) @interpolate(flat) nrm: vec3<f32>, @location(3) @interpolate(flat) half: vec4<f32>, @location(4) @interpolate(flat) grad: vec4<f32>,
    @location(5) @interpolate(flat) tint: vec4<f32>, @location(6) @interpolate(flat) mat: vec4<u32>, @location(7) z: f32,
};
@vertex fn vs(a: In) -> V {
    var o: V;
    let q = (a.pos - u.eye.xyz) * u.eye.w;
    o.pos = u.vp * vec4(q, 1.0);
    o.z = o.pos.w;
    o.p = a.pos;
    o.loc = a.loc;
    o.nrm = a.nrm.xyz;
    o.half = a.half;
    o.grad = a.grad;
    o.tint = a.tint;
    o.mat = a.mat;
    return o;
}
@vertex fn vs_shadow(a: In) -> @builtin(position) vec4<f32> { return u.shadow * vec4(a.pos, 1.0); }

// ---- light ----
fn sunlight(p: vec3<f32>, n: vec3<f32>, frag: vec2<f32>) -> f32 {
    if (u.sun_color.w < 0.0) { return 0.55; }
    let c = u.shadow * vec4(p + n * u.more.w * 2.5, 1.0);
    let uv = vec2(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
    if (uv.x <= 0.0 || uv.y <= 0.0 || uv.x >= 1.0 || uv.y >= 1.0 || c.z >= 1.0) { return 1.0; }
    let layer = i32(u.sun_color.w);
    let t = ign(frag) * TAU;
    let r = 1.7 / f32(textureDimensions(t_shadow).x);
    var s = 0.0;
    for (var k = 0; k < 6; k++) {
        let a = t + f32(k) * 2.39996;
        s += textureSampleCompareLevel(t_shadow, s_shadow, uv + vec2(cos(a), sin(a)) * r * sqrt(f32(k) + 0.5), layer, c.z);
    }
    return s / 6.0;
}
/// What the sky looks like in direction d. Also used for reflections and fog.
fn sky(d: vec3<f32>, sharp: f32) -> vec3<f32> {
    let y = dot(d, u.up.xyz);
    let h = u.horizon.rgb;
    var c = mix(h, u.zenith.rgb, pow(sat(y), 0.55));
    c = mix(c, u.ground.rgb, smoothstep(0.0, -0.55, y));
    let s = max(dot(d, u.sun.xyz), 0.0);
    let glow = u.sun_color.rgb * u.sun.w;
    c += glow * (0.045 * pow(s, 6.0) + 0.09 * pow(s, 64.0));
    if (sharp > 0.0) {
        c += glow * smoothstep(0.99955, 0.99985, s) * 14.0 * sharp;
        if (u.ground.w > 0.0) { c += stars(d) * u.ground.w * sharp * sat(1.2 - lum(c) * 3.0); }
        if (u.zenith.w > 0.0) { c += textureSampleLevel(t_sky, s_clamp, d, 0.0).rgb * u.zenith.w; }
    }
    return c;
}
fn stars(d: vec3<f32>) -> vec3<f32> {
    // Three shells of cells; at most one star per cell, kept away from its borders.
    var c = vec3(0.0);
    for (var k = 0; k < 3; k++) {
        let s = 34.0 * exp2(f32(k) * 0.9);
        let q = d * s;
        let i = floor(q);
        let h = hash3(vec3<u32>(vec3<i32>(i) + 4096) + u32(k) * 71u);
        let at = normalize(i + 0.3 + 0.4 * h);
        let b = pow(fract(h.x * 61.7 + h.y * 13.1), 14.0);
        let l = length(at - d);
        let r = 0.0009 + 0.0011 * b;
        c += (b * 5.0 + 0.05) * smoothstep(r, r * 0.3, l) * mix(vec3(1.0, 0.76, 0.55), vec3(0.62, 0.78, 1.0), h.z);
    }
    return c;
}
fn lamps(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var c = vec3(0.0);
    let k = i32(u.tone.w);
    for (var i = 0; i < 8; i++) {
        if (i >= k) { break; }
        let a = u.lamps[i * 2];
        let l = a.xyz - p;
        let d2 = dot(l, l);
        let r2 = a.w * a.w;
        if (d2 > r2) { continue; }
        let w = sq(1.0 - d2 / r2);
        c += u.lamps[i * 2 + 1].rgb * w * (0.25 + 0.75 * max(dot(n, l) / sqrt(d2 + 1e-4), 0.0)) / (0.6 + d2);
    }
    return c;
}
fn fog(c: vec3<f32>, d: vec3<f32>, z: f32) -> vec3<f32> {
    let k = 1.0 - exp(-z * u.horizon.w);
    return mix(c, sky(d, 0.0), k);
}

// ---- stone ----
/// Two smallest distances to the neighbouring cells of the box, in metres along this face.
fn edges(i: V) -> vec2<f32> {
    var a = 1e3;
    var b = 1e3;
    for (var k = 0u; k < 4u; k++) {
        if (k == i.mat.z || i.grad[k] < 0.08) { continue; }
        let q = (i.half[k] - abs(i.loc[k])) / i.grad[k];
        if (q < a) { b = a; a = q; } else if (q < b) { b = q; }
    }
    return vec2(a, b);
}
/// Distance to the nearest joint of a grid of slabs fixed to the stone.
fn joints(i: V, pitch: f32) -> f32 {
    var a = 1e3;
    for (var k = 0u; k < 4u; k++) {
        if (k == i.mat.z || i.grad[k] < 0.08 || i.half[k] < pitch * 0.75) { continue; }
        // A whole number of slabs, so that no sliver is left at the end.
        let n = max(round(2.0 * i.half[k] / pitch), 1.0);
        let w = 2.0 * i.half[k] / n;
        let q = (i.loc[k] + i.half[k]) / w;
        a = min(a, abs(q - round(q)) * w / i.grad[k]);
    }
    return a;
}
fn grain(l: vec4<f32>, s: f32) -> vec4<f32> { return noise(vec3(l.x + 0.37 * l.w, l.y + 0.61 * l.w, l.z - 0.43 * l.w) * s); }

struct Out { @location(0) color: vec4<f32> };
fn surface(i: V, view: vec3<f32>) -> vec4<f32> {
    var n = normalize(i.nrm);
    if (dot(n, view) > 0.0) { n = -n; }
    let px = max(i.z, 0.3) * 0.0016;  // a pixel, roughly, in metres
    let t = u.up.w;
    let e = edges(i);
    let g1 = grain(i.loc + f32(i.mat.y) * 3.7, 0.55);
    let g2 = grain(i.loc + f32(i.mat.y) * 1.9, 9.0);
    var base = u.tone.rgb;
    var rough = 0.85;
    var metal = 0.0;
    var glow = vec3(0.0);
    var hold = 1.0; // how much of the ambient light reaches here
    let line = 1.0 - smoothstep(0.004, 0.004 + px, joints(i, 2.4));
    let gold = vec3(0.86, 0.60, 0.27);
    let id = i.mat.x;
    // Soft worn edges catch the light.
    let worn = 1.0 - smoothstep(0.012, 0.03 + px, e.x);
    if (id == 0u) {
        // Ivory stone with a thin line of brass let in along the borders of large faces.
        base *= 0.93 + 0.12 * (g1.x - 0.5) + 0.05 * (g2.y - 0.5);
        base = mix(base, base * vec3(0.93, 0.88, 0.80), sat(g1.z * 1.8 - 0.9));
        base *= 1.0 - 0.45 * line;
        let big = step(0.9, e.y + 0.05);
        let inlay = (1.0 - smoothstep(0.009, 0.009 + px, abs(e.x - 0.16))) * step(0.155, e.y);
        metal = inlay;
        base = mix(base, gold, inlay);
        rough = mix(0.8, 0.28, inlay);
        base *= 1.0 + 0.16 * worn;
    } else if (id == 1u) {
        // Ink stone, polished.
        let q = vec3(i.loc.x + 0.37 * i.loc.w, i.loc.y + 0.61 * i.loc.w, i.loc.z - 0.43 * i.loc.w);
        let vein = abs(fbm(q * 0.9 + 2.0 * g1.xyz, 4) - 0.47);
        base = vec3(0.022, 0.028, 0.044) * (0.8 + 0.5 * g2.y) + vec3(0.075, 0.075, 0.072) * smoothstep(0.022, 0.0, vein) * 0.55;
        let inlay = max(1.0 - smoothstep(0.007, 0.007 + px, abs(e.x - 0.10)), 0.0) * step(0.095, e.y);
        metal = max(inlay, line * 0.7);
        base = mix(base, gold, metal);
        rough = mix(0.20 + 0.10 * g2.x, 0.25, metal);
    } else if (id == 2u) {
        base = gold * (0.9 + 0.2 * g2.x);
        metal = 1.0;
        rough = 0.30 + 0.2 * g1.y;
    } else if (id == 3u) {
        // Things that can be carried: pale, with a glowing seam.
        base = u.tone.rgb * (0.98 + 0.06 * (g2.x - 0.5));
        let m = 1.0 - smoothstep(0.012, 0.012 + px, abs(e.x - 0.085));
        let k = m * step(0.075, e.y);
        base = mix(base, vec3(0.02), k);
        glow = i.tint.rgb * k * (0.9 + 2.2 * i.tint.a);
        base *= 1.0 + 0.2 * worn;
        rough = 0.5;
    } else if (id == 4u) {
        // Plates and switches.
        base = vec3(0.05, 0.055, 0.07);
        let m = 1.0 - smoothstep(0.02, 0.02 + px, abs(e.x - 0.07));
        glow = i.tint.rgb * (m * (0.35 + 2.5 * i.tint.a) + 0.05 + 0.35 * i.tint.a * exp(-e.x * 3.0));
        rough = 0.3;
    } else if (id == 5u) {
        // Doors: ink with a fan of brass.
        base = vec3(0.045, 0.05, 0.07);
        let q = joints(i, 0.35);
        metal = max(1.0 - smoothstep(0.006, 0.006 + px, q), 1.0 - smoothstep(0.012, 0.012 + px, abs(e.x - 0.05)));
        base = mix(base, gold, metal);
        glow = i.tint.rgb * i.tint.a * (1.0 - smoothstep(0.0, 0.05, abs(e.x - 0.09)));
        rough = 0.3;
    } else if (id == 6u) {
        // Pure light.
        glow = i.tint.rgb * (0.4 + 3.6 * i.tint.a);
        base = vec3(0.02);
    } else if (id == 7u) {
        // Brittle glass.
        base = vec3(0.25, 0.42, 0.45) * 0.25;
        rough = 0.05;
        glow = u.accent.rgb * 0.02 + vec3(0.3, 0.5, 0.55) * worn * 0.35;
    } else if (id == 8u) {
        // A screen that shows the game itself.
        let s = vec2(i.loc.x / i.half.x, -i.loc.y / i.half.y) * 0.5 + 0.5;
        glow = select(vec3(0.0), pow(textureSampleLevel(t_screen, s_clamp, s, 0.0).rgb, vec3(2.2)) * 1.15, i.mat.z == 2u);
        base = vec3(0.01);
        rough = 0.1;
    } else if (id == 9u) {
        // Living ground.
        base = mix(vec3(0.10, 0.16, 0.06), vec3(0.20, 0.22, 0.09), g1.x) * (0.7 + 0.6 * g2.x) * i.tint.rgb * 2.0;
        rough = 1.0;
    } else if (id == 10u) {
        // Faces of polytopes: the first coordinate is the distance to the nearest edge.
        let q = i.loc.x;
        let m = 1.0 - smoothstep(0.004, 0.006 + px, q);
        base = i.tint.rgb * 0.22;
        glow = i.tint.rgb * (m * 1.6 + 0.10 + i.tint.a * (0.5 + 0.8 * exp(-q * 9.0)));
        rough = 0.12;
    } else {
        base = i.tint.rgb;
    }
    let r = reflect(view, n);
    let sh = sunlight(i.p, n, i.pos.xy);
    let nl = max(dot(n, u.sun.xyz), 0.0);
    let sun = u.sun_color.rgb * u.sun.w * nl * sh;
    let hemi = dot(n, u.up.xyz) * 0.5 + 0.5;
    // Light from above, and light bounced from sunlit stone below.
    let bounce = u.tone.rgb * u.sun_color.rgb * u.sun.w * 0.10;
    let amb = (mix(u.ground.rgb + bounce, mix(u.horizon.rgb, u.zenith.rgb, 0.55), hemi)) * u.accent.w * hold;
    let near = lamps(i.p, n);
    let f0 = mix(vec3(0.04), base, metal);
    let fr = f0 + (max(vec3(1.0 - rough), f0) - f0) * pow(1.0 - sat(-dot(view, n)), 5.0);
    let env = mix(sky(r, 0.0), amb, rough * rough) * mix(0.55 + 0.45 * u.accent.w, 1.0, 0.0);
    let hv = normalize(u.sun.xyz - view);
    let sp = pow(max(dot(n, hv), 0.0), mix(500.0, 8.0, rough)) * mix(5.0, 0.12, rough) * nl * sh;
    var c = base * (1.0 - metal) * (sun + amb + near) + fr * (env + near * 0.6 + u.sun_color.rgb * u.sun.w * sp) + glow;
    return vec4(c, 1.0);
}
@fragment fn fs(i: V) -> Out {
    let q = (i.p - u.eye.xyz) * u.eye.w;
    let d = normalize(q);
    var c = surface(i, d).rgb;
    var o: Out;
    o.color = vec4(fog(c, d, length(q)), i.z);
    return o;
}
/// The same, seen through a gate: whatever lies between us and the far side is cut away.
/// Also draws hints of things that lie beyond the slice, as a sparse pattern of dots.
@fragment fn fs_cut(i: V) -> Out {
    if (dot(u.clip, vec4(i.p, 1.0)) < 0.0) { discard; }
    let q = (i.p - u.eye.xyz) * u.eye.w;
    let d = normalize(q);
    var o: Out;
    if (i.mat.w > 0u) {
        let e = edges(i);
        let a = f32(i.mat.w) / 255.0 * u.more.x;
        let edge = 1.0 - smoothstep(0.015, 0.05, e.x);
        if (a * (0.10 + 0.9 * edge) < ign(i.pos.xy + 5.3 * floor(u.up.w * 20.0))) { discard; }
        o.color = vec4(fog(i.tint.rgb * (0.35 + 0.9 * edge), d, length(q)), i.z);
        return o;
    }
    o.color = vec4(fog(surface(i, d).rgb, d, length(q)), i.z);
    return o;
}

// ---- sky ----
struct S { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32> };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> S { var o: S; o.q = cover(i); o.pos = vec4(o.q, 1.0, 1.0); return o; }
@fragment fn fs_sky(i: S) -> Out {
    let d = normalize(u.right.xyz * i.q.x * u.right.w + u.top.xyz * i.q.y * u.top.w - u.back.xyz);
    var o: Out;
    o.color = vec4(sky(d, 1.0), 6.0e4);
    return o;
}
@fragment fn fs_none() -> Out { var o: Out; o.color = vec4(0.0); return o; }

// ---- gates ----
@fragment fn fs_veil(i: V) -> Out {
    // `tint` is the colour of the pair, `tint.a` how far it has opened; `mat.y` is 1 when unlinked.
    let q = (i.p - u.eye.xyz) * u.eye.w;
    let d = normalize(q);
    let t = u.up.w;
    let e = edges(i).x;
    let w = noise(vec3(i.loc.xy * 1.7, t * 0.35 + i.loc.w)).x;
    var o: Out;
    if (i.mat.y == 1u) {
        // Closed: a still pool of ink with slow currents.
        let c = i.loc.xy + (vec2(w, noise(vec3(i.loc.yx * 1.7, t * 0.3 + 9.0)).x) - 0.5) * 0.7;
        let k = fbm(vec3(c * 1.4, t * 0.12), 3);
        let l = pow(sat(1.0 - abs(k - 0.45) * 7.0), 3.0);
        let col = vec3(0.012, 0.016, 0.03) + i.tint.rgb * (l * 0.30 + 0.9 * exp(-e * 9.0)) + sky(reflect(d, normalize(i.nrm)), 0.0) * 0.10;
        o.color = vec4(fog(col, d, length(q)), 1.0);
        return o;
    }
    let rim = exp(-max(e - 0.03 * w, 0.0) * 42.0) + exp(-e * 11.0) * 0.10 * w;
    let a = sat(rim) * i.tint.a;
    o.color = vec4(i.tint.rgb * a * 1.5, a * 0.3);
    return o;
}
/// Beyond the last level of recursion: only the colour of the air there.
@fragment fn fs_far(i: V) -> Out { let d = normalize(i.p - u.eye.xyz); var o: Out; o.color = vec4(sky(d, 0.0), 6.0e4); return o; }

// ---- beams and sparks ----
struct B { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32>, @location(1) color: vec4<f32>, @location(2) p: vec3<f32> };
@vertex fn vs_beam(@builtin(vertex_index) i: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>, @location(2) color: vec4<f32>) -> B {
    let c = corner(i);
    let p = mix(a.xyz, b.xyz, c.y * 0.5 + 0.5);
    let q = (p - u.eye.xyz) * u.eye.w;
    var side = cross(normalize(b.xyz - a.xyz + vec3(0.0, 1e-5, 0.0)), normalize(q));
    side = side / max(length(side), 1e-3);
    // Never thinner than about a pixel.
    let w = max(a.w * u.eye.w, length(q) * 0.0012);
    var o: B;
    o.pos = u.vp * vec4(q + side * c.x * w, 1.0);
    o.q = c;
    o.p = p;
    o.color = color;
    return o;
}
@fragment fn fs_beam(i: B) -> Out {
    if (dot(u.clip, vec4(i.p, 1.0)) < 0.0) { discard; }
    let k = exp(-i.q.x * i.q.x * 5.0);
    var o: Out;
    o.color = vec4(i.color.rgb * (k * 0.8 + 2.2 * smoothstep(0.35, 0.0, abs(i.q.x))) * i.color.a, 0.0);
    return o;
}
@vertex fn vs_mote(@builtin(vertex_index) i: u32, @location(0) a: vec4<f32>, @location(1) color: vec4<f32>) -> B {
    let c = corner(i);
    let q = (a.xyz - u.eye.xyz) * u.eye.w;
    var o: B;
    let clip = u.vp * vec4(q, 1.0);
    let s = max(a.w * u.eye.w, clip.w * 0.0014);
    o.pos = u.vp * vec4(q + (u.right.xyz * c.x + u.top.xyz * c.y) * s, 1.0);
    o.q = c;
    o.p = a.xyz;
    o.color = color;
    return o;
}
@fragment fn fs_mote(i: B) -> Out {
    if (dot(u.clip, vec4(i.p, 1.0)) < 0.0) { discard; }
    let d = length(i.q);
    var o: Out;
    o.color = vec4(i.color.rgb * i.color.a * sq(sat(1.0 - d)) * 2.0, 0.0);
    return o;
}

// ---- figures: bodies of revolution in four dimensions ----
struct F { @builtin(position) pos: vec4<f32>, @location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) @interpolate(flat) color: vec4<f32>, @location(3) q: vec3<f32>, @location(4) @interpolate(flat) kind: vec4<f32>, @location(5) z: f32 };
@vertex fn vs_figure(@location(0) m: vec4<f32>, @location(1) at: vec4<f32>, @location(2) ax: vec4<f32>, @location(3) ay: vec4<f32>, @location(4) az: vec4<f32>, @location(5) color: vec4<f32>, @location(6) kind: vec4<f32>) -> F {
    // `m` holds angle, height, radius and slope of the profile; `at.w` how far the slice passes from the axis.
    let r = sqrt(max(m.z * m.z - at.w * at.w, 0.0));
    let l = vec3(cos(m.x) * r, m.y, sin(m.x) * r);
    var n = vec3(cos(m.x) * r / max(m.z, 1e-4), m.w, sin(m.x) * r / max(m.z, 1e-4));
    var o: F;
    o.p = at.xyz + ax.xyz * l.x + ay.xyz * l.y + az.xyz * l.z;
    o.n = ax.xyz * n.x + ay.xyz * n.y + az.xyz * n.z;
    let q = (o.p - u.eye.xyz) * u.eye.w;
    o.pos = u.vp * vec4(q, 1.0);
    o.z = o.pos.w;
    o.q = vec3(m.x, m.y, r);
    o.color = color;
    o.kind = kind;
    return o;
}
@fragment fn fs_figure(i: F) -> Out {
    if (dot(u.clip, vec4(i.p, 1.0)) < 0.0) { discard; }
    let q = (i.p - u.eye.xyz) * u.eye.w;
    let d = normalize(q);
    var n = normalize(i.n);
    if (dot(n, d) > 0.0) { n = -n; }
    let fr = pow(1.0 - sat(-dot(n, d)), 2.5);
    // Echoes are made of flicker.
    if (i.kind.x > 0.0) {
        let k = noise(vec3(i.q.x * 2.0, i.q.y * 14.0 - u.up.w * 3.0, u.up.w)).x;
        if (i.kind.x * (0.45 + 0.35 * k) > 0.35 + 0.65 * fr + 0.6 * ign(i.pos.xy) - 0.25) { discard; }
    }
    let sh = sunlight(i.p, n, i.pos.xy);
    let hemi = dot(n, u.up.xyz) * 0.5 + 0.5;
    let fold = 0.75 + 0.25 * sin(i.q.x * 9.0 + sin(i.q.y * 3.0) * 1.5);
    let base = mix(vec3(0.035, 0.04, 0.06) * fold, i.color.rgb * 0.25, i.kind.x);
    let amb = mix(u.ground.rgb, u.zenith.rgb, hemi) * u.accent.w;
    // A brass hem and collar.
    let trim = max(1.0 - smoothstep(0.012, 0.02, abs(i.q.y - 0.05)), 1.0 - smoothstep(0.008, 0.014, abs(i.q.y - i.kind.y)));
    var c = base * (u.sun_color.rgb * u.sun.w * max(dot(n, u.sun.xyz), 0.0) * sh + amb + lamps(i.p, n)) + fr * sky(reflect(d, n), 0.0) * 0.35;
    c += mix(vec3(0.86, 0.60, 0.27) * (amb + 0.3) * 0.8, i.color.rgb * 1.4, i.kind.x) * trim;
    c += i.color.rgb * i.kind.x * (0.08 + 1.1 * fr) + i.color.rgb * i.color.a * fr;
    var o: Out;
    o.color = vec4(fog(c, d, length(q)), i.z);
    return o;
}
