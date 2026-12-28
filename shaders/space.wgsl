// Star systems: spheres drawn exactly, one ray per pixel, in units of each body's own radius.
struct U {
    c: Cam,
    suns: array<vec4<f32>, 4>, // position (layer units, from the camera) and brightness; colour and radius
    hole: vec4<f32>,           // black hole in units of its horizon, from the camera; w: horizon in layer units
    disc: vec4<f32>,           // axis of its disc; w: brightness
    more: vec4<f32>,           // steps for bending light, reach of the bending, brightness of the sky, chart of the living planet + 1
    sky: vec4<f32>,            // orientation of the sky
    extra: vec4<f32>,          // used part of the scene copy, size of dust in pixels, how strongly nations are coloured
};
@group(0) @binding(0) var<uniform> u: U;

struct In { @location(0) at: vec4<f32>, @location(1) axis: vec4<f32>, @location(2) look: vec4<f32>, @location(3) air: vec4<f32>, @location(4) ring: vec4<f32>, @location(5) tint: vec4<f32> };
struct B {
    @builtin(position) pos: vec4<f32>, @location(0) d: vec3<f32>,
    @location(1) @interpolate(flat) at: vec4<f32>, @location(2) @interpolate(flat) axis: vec4<f32>, @location(3) @interpolate(flat) look: vec4<f32>,
    @location(4) @interpolate(flat) air: vec4<f32>, @location(5) @interpolate(flat) ring: vec4<f32>, @location(6) @interpolate(flat) tint: vec4<f32>,
};
/// A quad that covers a ball of `reach` radii, or the whole picture when we are inside it.
fn cover_ball(i: u32, a: In, reach: f32, least: f32) -> B {
    var o: B;
    o.at = a.at; o.axis = a.axis; o.look = a.look; o.air = a.air; o.ring = a.ring; o.tint = a.tint;
    let c = corner(i);
    let l = length(a.at.xyz);
    if (l < reach * 1.02) {
        o.d = u.c.right.xyz * c.x * u.c.right.w + u.c.top.xyz * c.y * u.c.top.w - u.c.back.xyz;
        o.pos = vec4(c, depth_of(u.c, max(l - 1.0, 0.0) * a.at.w), 1.0);
        return o;
    }
    let f = a.at.xyz / l;
    let side = normalize(cross(f, u.c.top.xyz + u.c.right.xyz * 0.001));
    let up = cross(side, f);
    let s = max(reach * l / sqrt(l * l - reach * reach), least * pixel(u.c, l));
    let q = a.at.xyz + (side * c.x + up * c.y) * s;
    o.d = q;
    o.pos = project(u.c, q * a.at.w);
    if (o.pos.w > 0.0) { o.pos.z = depth_of(u.c, -dot(a.at.xyz, u.c.back.xyz) * a.at.w) * o.pos.w; }
    return o;
}
@vertex fn vs_planet(@builtin(vertex_index) i: u32, a: In) -> B { return cover_ball(i, a, 1.0 + 7.0 * a.look.w * step(1e-5, a.air.b), 1.3); }
@vertex fn vs_star(@builtin(vertex_index) i: u32, a: In) -> B {
    var o = cover_ball(i, a, 7.0, 0.16 * u.c.size.y);
    // Flat across the quad. The disc still has its own limb temperature.
    o.tint = vec4(blackbody(a.look.w), a.tint.w);
    return o;
}

/// Density of a ring at distance r, and its colour.
fn ring_at(g: vec4<f32>, r: f32) -> vec4<f32> {
    if (g.w <= 0.0 || r < g.x || r > g.y) { return vec4(0.0); }
    let t = (r - g.x) / (g.y - g.x);
    var k = 0.0;
    var a = 0.55;
    var f = 9.0;
    for (var i = 0; i < 4; i++) { k += a * noise(vec3(t * f + g.z * 40.0, g.z * 7.0, 0.5)).x; a *= 0.6; f *= 3.1; }
    let gap = smoothstep(0.0, 0.012, abs(t - 0.62 - 0.1 * g.z) - 0.012);
    let edge = smoothstep(0.0, 0.03, t) * smoothstep(1.0, 0.97, t);
    let c = mix(vec3(0.72, 0.60, 0.46), vec3(0.62, 0.66, 0.72), g.z) * (0.75 + 0.5 * noise(vec3(t * 23.0, g.z * 90.0, 0.5)).y);
    return vec4(c, sat(smoothstep(0.22, 0.75, k) * g.w * gap * edge));
}
struct Out { @location(0) color: vec4<f32> };

@fragment fn fs_planet(i: B) -> Out {
    let d = normalize(i.d);
    let o = -i.at.xyz;
    let l = length(o);
    let near = length(cross(o, d));
    let px = pixel(u.c, l);
    let zen = o / l;
    var out: Out;
    // A dot smaller than a pixel still has to be found.
    if (px > 0.9) {
        let q = near / px;
        let lit = 0.5 + 0.5 * dot(normalize(u.suns[0].xyz / i.at.w + o), zen);
        let c = i.tint.rgb * (0.25 + 1.4 * lit) * sat(1.35 - q);
        out.color = vec4(c * u.c.eye.w, sat(1.35 - q) * u.c.eye.w);
        if (out.color.a <= 0.0) { discard; }
        return out;
    }
    let cover = sat((1.0 - near) / px + 0.5) * select(0.0, 1.0, dot(o, d) < 0.0 || l < 1.0);
    let h0 = l - 1.0;
    // Light from up to two suns; the stronger one also lights the air.
    let to_sun = normalize(u.suns[0].xyz / i.at.w + o);
    let sun_c = u.suns[1].rgb * u.suns[0].w;
    var a: Air;
    let scale = max(i.look.w, 1e-4);
    a.beta = vec4(i.air.rgb * 0.27, 0.03 * lum(i.air.rgb) * 2.0);
    a.size = vec4(1.0, scale, scale * 7.0, 11.0 * u.suns[0].w);
    a.sun = vec4(to_sun, 1.0);
    a.color = vec4(u.suns[1].rgb, 7.0);
    var c = vec3(0.0);
    var alpha = cover;
    var clear = 1.0;
    let id = i.look.x;
    if (cover > 0.0) {
        let h = hit_sphere(o, d, 1.0);
        let t = select(dot(-o, d), h.x, h.x < h.y);
        let n = normalize(o + d * t);
        let q = back_turn(i.axis, n);
        let level = log2(max(px * 384.0 / TAU / max(-dot(n, d), 0.25), 1e-3));
        var base = i.tint.rgb;
        var wet = 0.0;
        var glow = vec3(0.0);
        var nn = n;
        let sd = i.look.z;
        if (id < 0.5) {
            // Ground: the chart, sharpened by noise where it runs out of pixels.
            let m = textureSampleLevel(t_charts, s_wrap, chart_uv(q), i32(i.look.y), level);
            base = pow(m.rgb, vec3(2.2));
            wet = 1.0 - smoothstep(0.35, 0.8, m.a);
            let f = smoothstep(0.02, 0.002, px);
            if (f > 0.0) {
                let g = noise(q * 46.0 + sd * 31.0).xyz * 0.6 + noise(q * 131.0).yzx * 0.4 - 0.5;
                base *= 1.0 + 0.5 * f * g.x * (1.0 - wet);
                nn = normalize(n + turn(i.axis, g) * 0.22 * f * (1.0 - wet));
            }
        } else if (id < 1.5) {
            // Gas: jets run along the parallels and shear the weather between them.
            let tt = u.c.back.w * 0.004;
            let w = noise(q * vec3(4.0, 9.0, 4.0) + vec3(tt, sd * 40.0, 0.0)).xyz - 0.5;
            let w2 = noise(q * vec3(11.0, 26.0, 11.0) + w * 2.0 + vec3(-tt * 3.0, 0.0, sd * 9.0)).xyz - 0.5;
            let lat = q.y + 0.045 * w.x + 0.022 * w2.y;
            let b = noise(vec3(lat * (7.0 + 6.0 * sd), sd * 50.0, 0.5)).x * 0.65 + noise(vec3(lat * 31.0, sd * 20.0, 0.5)).y * 0.35;
            let second = i.air.rgb;
            base = mix(i.tint.rgb, second * second, smoothstep(0.3, 0.7, b));
            base *= 0.82 + 0.42 * (noise(vec3(lat * 60.0, w2.z * 3.0, sd)).x) + 0.25 * w2.x;
            // One great storm.
            let e = normalize(vec3(cos(sd * 40.0), 0.0, sin(sd * 40.0)) * 0.92 + vec3(0.0, -0.39 + 0.3 * sd, 0.0));
            let s = q - e;
            let r = length(s * vec3(1.0, 2.1, 1.0));
            base = mix(base, mix(vec3(0.85, 0.42, 0.25), vec3(0.95, 0.9, 0.85), sd), 0.75 * smoothstep(0.19, 0.13, r + 0.03 * w2.x));
        } else {
            base = i.tint.rgb * (0.7 + 0.6 * fbm(q * 5.0 + sd * 20.0, 4));
            nn = normalize(n + (noise(q * 17.0 + sd * 9.0).xyz - 0.5) * 0.5);
        }
        // Fields, where somebody works the ground.
        let peopled = id < 0.5 && u.more.w > 0.5 && i.look.y == u.more.w - 1.0;
        var life = vec4(0.0);
        if (peopled) {
            life = life_at(q);
            let g = noise(q * 230.0 + sd * 7.0);
            base = mix(base, base * vec3(1.25, 1.12, 0.62) + vec3(0.050, 0.036, 0.004), sat(life.r * (0.45 + 0.9 * g.y)) * 0.75 * (1.0 - wet));
        }
        // Clouds and the shade they cast.
        var cl = 0.0;
        if (i.air.w > 0.02 && id < 0.5) {
            cl = clouds(q, sd, i.air.w, u.c.back.w, 5);
            // Whoever studies a map does not want them in the way.
            if (peopled) { cl *= 1.0 - 0.80 * u.extra.w; }
            let sh = clouds(normalize(q + back_turn(i.axis, to_sun) * 0.012), sd, i.air.w, u.c.back.w, 3);
            base *= 1.0 - 0.5 * sh * (1.0 - cl);
        }
        let mu = dot(n, to_sun);
        var light = sun_through(a, 0.0, mu) * sun_c * max(dot(nn, to_sun), 0.0) * smoothstep(-0.02, 0.05, mu) + i.air.rgb * 0.10 * smoothstep(-0.2, 0.5, mu) * u.suns[0].w;
        // The ring's shadow lies across the globe.
        if (i.ring.w > 0.0) {
            let ax = turn(i.axis, vec3(0.0, 1.0, 0.0));
            let k = -dot(n, ax) / dot(to_sun, ax);
            if (k > 0.0) { light *= 1.0 - 0.85 * ring_at(i.ring, length(n + to_sun * k)).a; }
        }
        if (u.suns[2].w > 0.0) { light += u.suns[3].rgb * u.suns[2].w * max(dot(nn, normalize(u.suns[2].xyz / i.at.w + o)), 0.0); }
        c = base * light + base * 0.004;
        if (wet > 0.0) {
            let hv = normalize(to_sun - d);
            c += wet * (1.0 - cl) * light * (pow(max(dot(n, hv), 0.0), 180.0) * 2.2 + 0.02);
        }
        // Without a ring its place holds the colour of the clouds.
        c = mix(c, select(i.ring.rgb, vec3(0.93, 0.95, 1.0), i.ring.w > 0.0) * light * 1.15, cl * 0.92);
        // Seas of lava shine by themselves.
        if (i.look.x < 0.5 && i.air.x > i.air.z * 2.5 && wet > 0.0) { c += wet * vec3(1.0, 0.25, 0.04) * (0.6 + 1.8 * noise(q * 60.0 + u.c.back.w * 0.01).x); }
        // After an impact the crust breaks up and floats on what is below.
        if (i.tint.w > 0.0) {
            let hot = i.tint.w;
            let g = noise(q * 7.0 + sd * 13.0).xyz * 0.6 + noise(q * 19.0).yzx * 0.4;
            let crack = smoothstep(0.16, 0.0, abs(g.x - 0.5) * (1.6 - hot));
            let k = sat(hot * 1.5 - 0.35 + 0.8 * hot * (g.y - 0.3)) + crack * smoothstep(0.0, 0.25, hot);
            c = c * (1.0 - 0.7 * sat(k)) + blackbody(1300.0 + 2600.0 * hot) * k * (0.5 + 2.2 * hot) * (0.6 + 0.8 * g.z);
        }
        // Lamps of cities on the night side.
        if (peopled) {
            let s = noise(q * 420.0).x * noise(q * 170.0).y;
            c += vec3(1.0, 0.62, 0.28) * life.g * smoothstep(0.12, 0.5, s + 0.35 * life.g) * smoothstep(0.05, -0.12, mu) * (1.0 - 0.7 * cl) * 2.4;
            // Cities that burn can be seen by day.
            c += vec3(1.0, 0.34, 0.08) * smoothstep(0.80, 0.98, life.a) * life.g * (0.4 + 1.6 * s) * 2.6;
            if (u.extra.w > 0.0) { let r = realm(q, max(px, 1e-5) / max(-dot(n, d), 0.2)); c = mix(c, r.rgb * r.rgb * (0.05 + 1.25 * lum(light)), r.a * u.extra.w * (1.0 - wet)); }
        }
        // Nor does the haze help whoever reads it.
        if (peopled) { clear = 1.0 - 0.62 * u.extra.w * smoothstep(0.15, 0.7, -dot(n, d)); }
    }
    if (i.air.b > 0.0 && id < 1.5) {
        var s = air_span(a, h0, zen, d);
        let g = select(ground(a, h0, zen, d), -1.0, cover <= 0.0);
        if (s.x < s.y) {
            if (g > 0.0) { s.y = min(s.y, g); }
            let k = scatter(a, h0, zen, d, s.x, s.y, ign(i.pos.xy));
            c = c * mix(vec3(1.0), k.left, clear) * cover + k.light * clear;
            alpha = max(alpha, sat(1.0 - lum(k.left)));
        } else { c *= cover; }
    } else { c *= cover; }
    if (alpha <= 0.002) { discard; }
    out.color = vec4(c * u.c.eye.w, alpha * u.c.eye.w);
    return out;
}

@fragment fn fs_star(i: B) -> Out {
    let d = normalize(i.d);
    let o = -i.at.xyz;
    let l = length(o);
    let v = cross(o, d);
    let near = length(v);
    let px = pixel(u.c, l);
    let cover = sat((1.0 - near) / px + 0.5);
    let q = near / px;
    let spread = q / u.c.size.y;
    // exp(-120) is already smaller than the least subnormal f32.
    if (cover <= 0.0 && near >= 7.0 && (px <= 0.02 || (spread >= 0.155 && q >= 20.0))) { discard; }
    let k = i.tint.xyz;
    let power = i.tint.w;
    var c = vec3(0.0);
    let t = u.c.back.w;
    if (cover > 0.0 && px < 0.9) {
        let h = hit_sphere(o, d, 1.0);
        let n = normalize(o + d * select(dot(-o, d), h.x, h.x < h.y));
        let normal = back_turn(i.axis, n);
        let mu = sat(-dot(n, d));
        let f = smoothstep(0.08, 0.01, px);
        let g = fbm(normal * 9.0 + vec3(0.0, t * 0.02, i.look.z * 30.0), 3);
        let fine = noise(normal * 58.0 + vec3(t * 0.12, 0.0, 0.0)).x * noise(normal * 91.0 - vec3(0.0, t * 0.1, 0.0)).y;
        let spot = smoothstep(0.30, 0.22, g) * step(i.look.w, 9000.0) * 0.8;
        let s = (1.0 - spot * f) * mix(1.0, 0.55 + 1.6 * fine, 0.55 * f) * (0.35 + 0.65 * pow(mu, 0.6));
        // The rim is cooler than the middle.
        c = blackbody(i.look.w * mix(0.80, 1.05, mu)) * s * power * cover * 2.2;
    } else if (cover > 0.0) { c = k * power * cover; }
    // The corona has compact support. Do not fetch either noise field
    // for the much larger part of a distant star occupied by glare alone.
    let corona = cover < 1.0 && near < 7.0;
    let glare = px > 0.02 && spread < 0.155;
    var glow = 0.0;
    if (corona || glare) {
        let ax = normalize(cross(o, u.c.top.xyz));
        let ay = cross(ax, o / l);
        let a = atan2(dot(v, ay), dot(v, ax));
        let x = cos(a);
        let y = sin(a);
        if (corona) {
            let far = max(near, 1.0);
            let streak = 0.6 + 0.9 * noise(vec3(x * 2.6, y * 2.6, t * 0.03 + i.look.z * 9.0)).x * noise(vec3(x * 9.0, y * 9.0, t * 0.05)).y * 2.0;
            let e = 1.0 - smoothstep(4.5, 7.0, near);
            c += k * power * (1.0 - cover) * (0.34 * pow(far, -5.0) + 0.07 * pow(far, -2.2) * streak) * e;
        }
        if (glare) {
            let w = q / u.c.size.y * 600.0;
            glow = 0.22 / (1.0 + w * w * 0.10) + 0.035 / (1.0 + w * w * 0.006) * (0.55 + 0.9 * noise(vec3(x * 5.0, y * 5.0, 0.5 + i.look.z * 9.0)).x);
            glow *= smoothstep(0.155, 0.05, spread);
        }
    }
    // At low resolutions the Gaussian can extend past the glare cut.
    if (px > 0.02) {
        c += k * power * (1.6 * exp(-q * q * 0.30) + glow) * smoothstep(0.02, 0.5, px);
    }
    var out: Out;
    out.color = vec4(c * u.c.eye.w, cover * u.c.eye.w * step(px, 0.9));
    if (lum(c) < 1e-4 && cover <= 0.0) { discard; }
    return out;
}

// ---- rings ----
struct R { @builtin(position) pos: vec4<f32>, @location(0) q: vec3<f32>, @location(1) @interpolate(flat) at: vec4<f32>, @location(2) @interpolate(flat) ring: vec4<f32>, @location(3) z: f32, @location(4) @interpolate(flat) ax: vec3<f32> };
@vertex fn vs_ring(@builtin(vertex_index) i: u32, a: In) -> R {
    let c = corner(i);
    var o: R;
    o.q = turn(a.axis, vec3(c.x, 0.0, c.y)) * a.ring.y;
    o.at = a.at;
    o.ring = a.ring;
    o.ax = turn(a.axis, vec3(0.0, 1.0, 0.0));
    o.pos = project(u.c, (a.at.xyz + o.q) * a.at.w);
    o.z = o.pos.w;
    return o;
}
struct Deep { @location(0) color: vec4<f32>, @builtin(frag_depth) depth: f32 };
@fragment fn fs_ring(i: R) -> Deep {
    let r = length(i.q);
    let g = ring_at(i.ring, r);
    if (g.a <= 0.003) { discard; }
    let s = normalize(u.suns[0].xyz / i.at.w - i.at.xyz - i.q);
    // The planet's shadow.
    let h = hit_sphere(i.q, s, 1.0);
    let shade = select(1.0, smoothstep(0.985, 1.01, length(cross(i.q, s))), h.y > 0.0);
    let v = normalize(i.at.xyz + i.q);
    let same = step(0.0, -dot(v, i.ax) * dot(s, i.ax));
    // Ice glitters towards the sun and glows when lit from behind.
    let k = mix(0.35, 0.95, same) + 1.2 * pow(sat(dot(v, s)), 9.0);
    var o: Deep;
    o.color = vec4(g.rgb * u.suns[1].rgb * u.suns[0].w * k * shade * g.a, g.a) * u.c.eye.w;
    o.depth = depth_of(u.c, i.z);
    return o;
}

// ---- lines ----
struct L { @builtin(position) pos: vec4<f32>, @location(0) s: f32, @location(1) color: vec4<f32> };
@vertex fn vs_line(@builtin(vertex_index) i: u32, @location(0) a0: vec4<f32>, @location(1) b0: vec4<f32>, @location(2) color: vec4<f32>) -> L {
    let c = corner(i);
    var a = a0.xyz;
    var b = b0.xyz;
    let za = -dot(a, u.c.back.xyz);
    let zb = -dot(b, u.c.back.xyz);
    let n = 0.5 / u.c.size.z;
    var o: L;
    o.color = color;
    o.s = c.x;
    if (za < n && zb < n) { o.pos = vec4(0.0, 0.0, 2.0, 1.0); return o; }
    if (za < n) { a = mix(a, b, (n - za) / (zb - za)); }
    if (zb < n) { b = mix(b, a, (n - zb) / (za - zb)); }
    let p = project(u.c, a);
    let q = project(u.c, b);
    let half = u.c.size.xy * 0.5;
    var d = (q.xy / q.w - p.xy / p.w) * half;
    d = d / max(length(d), 1e-5);
    let w = a0.w + 0.75;
    var e = p;
    if (c.y > 0.0) { e = q; }
    // Neighbours meet without overlapping: light that is added twice would show as beads.
    let v = vec2(-d.y, d.x) * c.x * w / half;
    o.pos = vec4(e.xy + v * e.w, e.z, e.w);
    o.color = vec4(color.rgb, color.a * mix(1.0, b0.w, c.y * 0.5 + 0.5) * min(a0.w / 0.75, 1.0));
    return o;
}
@fragment fn fs_line(i: L) -> Out { var o: Out; let k = sat((1.0 - abs(i.s)) * 2.2) * i.color.a * u.c.eye.w; o.color = vec4(i.color.rgb * k, 0.0); return o; }

// ---- dust ----
struct D { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32>, @location(1) color: vec3<f32>, @location(2) @interpolate(flat) haze: f32 };
@vertex fn vs_dust(@builtin(vertex_index) i: u32, @location(0) p: vec3<f32>, @location(1) tint: vec4<f32>) -> D {
    var o: D;
    let q = project(u.c, p);
    // Bright ones are a little larger, as they are to the eye.
    // The faintest are not grains but the haze of all those too small to be drawn.
    let haze = tint.a < 0.1;
    let r = u.extra.z * select(0.75 + 0.75 * tint.a, 13.0, haze);
    o.q = corner(i);
    o.pos = vec4(q.xy + o.q * r / u.c.size.xy * q.w, q.z, q.w);
    o.color = tint.rgb * tint.rgb * (tint.a * select(1.6 + 5.0 * tint.a, 1.3, haze) * u.c.eye.w);
    o.haze = select(0.0, 1.0, haze);
    return o;
}
@fragment fn fs_dust(i: D) -> Out { var o: Out; let d = dot(i.q, i.q); if (d > 1.0) { discard; } let k = sq(1.0 - d); o.color = vec4(i.color * k * mix(1.0, k, i.haze), 0.0); return o; }

// ---- the painted sky ----
struct S { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32> };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> S { var o: S; o.q = cover(i); o.pos = vec4(o.q, 1.0, 1.0); return o; }
fn heaven(d: vec3<f32>) -> vec3<f32> { return textureSampleLevel(t_sky, s_clamp, turn(u.sky, d), 0.0).rgb; }
@fragment fn fs_sky(i: S) -> Out { var o: Out; o.color = vec4(heaven(ray(u.c, i.q)) * u.more.z * u.c.eye.w, 6.0e4); return o; }
@fragment fn fs_clear(i: S) -> Out { var o: Out; o.color = vec4(0.0); return o; }

// ---- black holes: every pixel follows its light back along the curve ----
struct H { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32> };
@vertex fn vs_lens(@builtin(vertex_index) i: u32) -> H {
    var o: H;
    let c = corner(i);
    let l = length(u.hole.xyz);
    let reach = u.more.y;
    if (l < reach * 1.2) { o.pos = vec4(c, 0.5, 1.0); o.q = c; return o; }
    let f = u.hole.xyz / l;
    let ref_axis = select(u.c.top.xyz, u.c.right.xyz, abs(dot(f,u.c.top.xyz)) > 0.95);
    let side = normalize(cross(f,ref_axis));
    let up = cross(side,f);
    let s = reach * l / sqrt(l * l - reach * reach);
    // All four vertices must agree on clipping. When the quad straddles
    // the camera plane we conservatively rasterize the complete viewport.
    let edge = s*(abs(dot(side,u.c.back.xyz)) + abs(dot(up,u.c.back.xyz)));
    if (-dot(u.hole.xyz,u.c.back.xyz) <= edge) { o.pos = vec4(c,0.5,1.0); o.q = c; return o; }
    let p = project(u.c, u.hole.xyz + (side*c.x + up*c.y)*s);
    // q is already in screen space. Keep w constant so it is not
    // perspective-corrected a second time when the lens is off axis.
    o.q = p.xy / p.w;
    o.pos = vec4(o.q, 0.5, 1.0);
    return o;
}
/// Light of the disc at `p` for a photon travelling along `v`.
fn disc(p: vec3<f32>, v: vec3<f32>) -> vec4<f32> {
    let r = length(p);
    if (r < 2.7 || r > 13.0) { return vec4(0.0); }
    let e = u.disc.xyz;
    let axis = select(normalize(vec3(0.3, 0.1, 0.9)), vec3(0.0,1.0,0.0), abs(e.z) > 0.92);
    let x = normalize(cross(e,axis));
    let y = cross(e, x);
    let a = atan2(dot(p, y), dot(p, x));
    // Inner gas overtakes outer gas; two patterns take turns so that neither winds up for ever.
    let w = 2.2 / pow(r, 1.5);
    let t = u.c.back.w * 0.5;
    var n = 0.0;
    for (var k = 0; k < 2; k++) {
        let f = fract(t / 9.0 + 0.5 * f32(k));
        let b = a - w * f * 9.0;
        let g = vec3(cos(b) * r * 0.55, r * 1.7, sin(b) * r * 0.55) + f32(k) * 13.7;
        n += (1.0 - abs(2.0 * f - 1.0)) * (0.62 * noise(g).x + 0.38 * noise(g * 2.7).y);
    }
    let beta = sqrt(0.5 / (r - 1.0));
    let m = normalize(cross(e, p));
    // Red shift from the pull of the hole, blue or red shift from the orbit.
    let lapse = sqrt(max(1.0 - 1.0/length(u.hole.xyz),0.0001));
    let s = min(4.0, sqrt(1.0 - 1.0 / r) * sqrt(1.0 - beta * beta) / ((1.0 + beta * dot(m, v))*lapse));
    let heat = pow(3.0 / r, 0.75) * (1.0 - sqrt(2.7 / r) * 0.85) * 2.4;
    let edge = smoothstep(2.7, 3.3, r) * (1.0 - smoothstep(7.5, 13.0, r));
    let k = edge * smoothstep(0.22, 0.78, n);
    let c = blackbody(5200.0 * heat * s) * pow(s, 3.5) * heat * 2.6;
    return vec4(c * k * u.disc.w, sat(k * 0.9));
}
fn disc_hit(hit: vec4<f32>, radial: vec3<f32>, across: vec3<f32>) -> vec4<f32> {
    let c = cos(hit.w);
    let s = sin(hit.w);
    let p = c*radial + s*across;
    let v = (c*across - s*radial)*hit.z - p*hit.y;
    return disc(p*hit.x,normalize(v));
}
@fragment fn fs_lens(i: H) -> Out {
    let d0 = ray(u.c, i.q);
    let r = length(u.hole.xyz);
    var o: Out;
    o.color = vec4(0.0,0.0,0.0,1.0);
    if (r <= 1.0) { return o; }
    let radial = -u.hole.xyz/r;
    let axis = cross(radial,d0);
    let sine = length(axis);
    let cosine = -dot(radial,d0);
    let b = r*sine;
    if ((b >= u.more.y) || ((cosine <= 0.0) && (r >= u.more.y))) { discard; }
    let across = cross(axis,radial)/max(1.0e-12,sine);
    let n0 = dot(u.disc.xyz,radial);
    let n1 = dot(u.disc.xyz,across);
    var plane = 32.0;
    if ((u.disc.w > 0.0) && (abs(n0)+abs(n1) > 1.0e-6)) {
        plane = atan2(-n0,n1);
        if (plane <= 0.0) { plane += 3.14159265359; }
        if (plane <= 0.0) { plane = 3.14159265359; }
    }
    let path = photon(r,sine,cosine,plane,u.more.x);
    var c = vec3(0.0);
    var pass_ = 1.0;
    if (path.near_hit.x > 0.0) {
        let g = disc_hit(path.near_hit,radial,across);
        c += g.rgb;
        pass_ *= 1.0 - g.a;
    }
    if (path.far_hit.x > 0.0) {
        let g = disc_hit(path.far_hit,radial,across);
        c += pass_ * g.rgb;
        pass_ *= 1.0 - g.a;
    }
    if (path.arc >= 0.0) {
        let exit_ray = radial*cos(path.arc) + across*sin(path.arc);
        // Fade into the finite screen copy at the edge of the pass.
        let fade = smoothstep(0.55,1.0,b/u.more.y);
        let w = normalize(mix(exit_ray,d0,fade));
        let z = -dot(w, u.c.back.xyz);
        let s = vec2(dot(w, u.c.right.xyz) / u.c.right.w, dot(w, u.c.top.xyz) / u.c.top.w) / max(z, 1e-4);
        let edge = max(abs(s.x), abs(s.y));
        let on = select(0.0, 1.0 - smoothstep(0.92, 1.0, edge), z > 0.0);
        var bg = vec3(0.0);
        if (on < 1.0) { bg = heaven(w) * u.more.z * u.c.eye.w; }
        if (on > 0.0) { bg = mix(bg, textureSampleLevel(t_screen, s_clamp, vec2(s.x * 0.5 + 0.5, 0.5 - s.y * 0.5) * u.extra.xy, 0.0).rgb, on); }
        c += pass_ * bg;
    }
    o.color = vec4(c, 1.0);
    return o;
}
