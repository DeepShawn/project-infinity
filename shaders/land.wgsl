// The ground of a planet, its seas, its air and its clouds, in metres and in the planet's own frame.
struct U {
    c: Cam,
    air: Air,
    up: vec4<f32>,     // direction of the eye from the centre; w: height of the eye
    cloud: vec4<f32>,  // colour and amount
    look: vec4<f32>,   // seed, kind of sea (0 none, 1 water, 2 lava), height of clouds, opacity of the ground
    sky: vec4<f32>,    // orientation of the painted sky
    plant: vec4<f32>,  // colour of plants; w: whether the life map is loaded
    more: vec4<f32>,   // brightness of the painted sky, steps for the sky, flat ground radius, unused
};
@group(0) @binding(0) var<uniform> u: U;

struct In { @location(0) pos: vec3<f32>, @location(1) deep: f32, @location(2) nrm: vec4<f32>, @location(3) col: vec4<f32>, @location(4) off: vec4<f32>, @location(5) base: vec4<f32> };
struct V {
    @builtin(position) pos: vec4<f32>, @location(0) q: vec3<f32>, @location(1) p: vec3<f32>, @location(2) n: vec3<f32>, @location(3) col: vec4<f32>, @location(4) deep: f32, @location(5) z: f32, @location(6) @interpolate(flat) fade: f32,
};
@vertex fn vs(a: In) -> V {
    var o: V;
    o.q = a.pos + a.off.xyz;
    o.p = a.pos + a.base.xyz;
    o.n = a.nrm.xyz;
    o.col = a.col;
    o.deep = a.deep;
    o.fade = a.off.w;
    o.pos = project(u.c, o.q);
    o.z = o.pos.w;
    return o;
}
struct Out { @location(0) color: vec4<f32> };
fn daylight(c: f32) -> vec3<f32> {
    // Light of the open sky: bluish by day, faint and warm at dusk.
    let k = smoothstep(-0.22, 0.35, c);
    return (u.air.beta.rgb * 0.55 + u.air.beta.w * 0.6) * u.air.color.rgb * u.air.size.w * 0.20 * k + vec3(0.0060, 0.0085, 0.0140);
}
fn heaven(d: vec3<f32>) -> vec3<f32> { return textureSampleLevel(t_sky, s_clamp, turn(u.sky, d), 0.0).rgb * u.more.x; }

@fragment fn fs_land(i: V) -> Out {
    let j = ign(i.pos.xy);
    let far = length(i.q);
    let d = i.q / far;
    let r0 = u.air.size.x + u.up.w;
    let dir = normalize(u.up.xyz * r0 + i.q);
    let mu = dot(dir, u.air.sun.xyz);
    let px = pixel(u.c, i.z);
    var n = normalize(i.n);
    var c = pow(i.col.rgb, vec3(2.2));
    var light: vec3<f32>;
    var out_: vec3<f32>;
    let shade = 1.0 - 0.72 * select(0.0, clouds(normalize(dir + u.air.sun.xyz * 0.002), u.look.x, u.cloud.w, u.c.back.w, 4), u.cloud.w > 0.02);
    let sun = sun_through(u.air, 0.0, mu) * u.air.color.rgb * u.air.size.w * 0.30 * shade;
    let sky = daylight(mu);
    let wet = smoothstep(0.0, max(0.6, px * 1.5), i.deep);
    // ---- dry ground ----
    var bump = vec3(0.0);
    var speck = 0.0;
    var per = array<f32, 6>(12288.0, 2432.0, 448.0, 96.0, 0.0, 0.0);
    var l = 0.33;
    for (var k = 0; k < 6; k++) {
        let w = smoothstep(l * 0.5, l * 0.16, px);
        if (w > 0.0) {
            // Short waves use coordinates that repeat every 8192 m, long ones the direction itself:
            // either way a 32-bit float has digits to spare and neighbouring tiles agree.
            var at = i.p * per[k] / 4096.0;
            if (k > 3) { at = dir * (u.air.size.x / l); }
            // Two grids that do not line up hide each other. Whole numbers keep the repeat intact.
            let g = (noise(at + f32(k) * 9.7) + noise(vec3(at.x + at.y, at.y - at.x + at.z, 2.0 * at.z - at.y) + f32(k) * 5.3)) * 0.5;
            bump += (g.xyz - 0.5) * w * 0.46;
            speck += (g.w - 0.5) * w * 0.46;
        }
        l *= 5.1;
    }
    var life = vec4(0.0);
    if (u.plant.w > 0.5) { life = textureSampleLevel(t_life, s_wrap, chart_uv(dir), 0.0); c = mix(c, mix(u.plant.rgb * 0.55, u.plant.rgb, speck + 0.5), sat(life.r * 0.75) * smoothstep(0.75, 0.93, dot(n, dir))); }
    let m = normalize(n + bump * (1.0 - wet));
    c *= 1.0 + 0.55 * speck;
    let gloss = i.col.a;
    light = sun * max(dot(m, u.air.sun.xyz), 0.0) * smoothstep(-0.03, 0.04, mu) + sky * (0.55 + 0.45 * dot(m, dir));
    out_ = c * light;
    if (gloss > 0.0) { out_ += gloss * sun * pow(max(dot(m, normalize(u.air.sun.xyz - d)), 0.0), 60.0) * 0.35; }
    // ---- seas ----
    if (wet > 0.0) {
        let t = u.c.back.w;
        var w = vec3(0.0);
        var pa = array<f32, 3>(832.0, 160.0, 32.0);
        var pb = array<f32, 3>(1152.0, 224.0, 64.0);
        for (var k = 0; k < 3; k++) {
            let s = 4096.0 / pa[k];
            let f = smoothstep(s * 0.6, s * 0.12, px);
            if (f > 0.0) { w += (noise(i.p / s + vec3(t * 0.6, 0.0, t * 0.37) / sqrt(s) * (1.0 + f32(k & 1))).xyz + noise(i.p.zxy * pb[k] / 4096.0 - vec3(0.0, t * 0.5, t * 0.2) / sqrt(s)).zxy - 1.0) * f * 0.11; }
        }
        w += (noise(dir * (u.air.size.x / 520.0) + t * 0.02).xyz - 0.5) * smoothstep(300.0, 60.0, px) * 0.10;
        let nn = normalize(dir + w);
        if (u.look.y > 1.5) {
            // Lava: dark crust, bright cracks.
            let q = noise(dir * (u.air.size.x / 260.0) + vec3(t * 0.004)).xyz;
            let a = abs(fbm(dir * (u.air.size.x / 900.0) + q * 0.7, 4) - 0.47);
            let k = smoothstep(0.10, 0.0, a) + 0.25 * smoothstep(0.3, 0.0, a);
            out_ = mix(out_, vec3(0.02, 0.012, 0.01) * light + vec3(1.0, 0.24, 0.035) * k * 2.4, wet);
        } else {
            let depth = max(i.deep, 0.0);
            let body = mix(vec3(0.020, 0.088, 0.092), vec3(0.004, 0.020, 0.046), 1.0 - exp(-depth / 30.0));
            let v = -d;
            let fr = 0.02 + 0.98 * pow(1.0 - max(dot(nn, v), 0.0), 5.0) * 0.85;
            let r = reflect(d, nn);
            var a2 = u.air;
            a2.color.w = 4.0;
            let e = normalize(r + dir * max(0.02 - dot(r, dir), 0.0) * 1.5);
            let span = air_span(a2, 1.0, dir, e);
            let mirror = scatter(a2, 1.0, dir, e, 0.0, span.y, 0.5).light;
            let rough = mix(420.0, 60.0, sat(px / 8.0));
            let glint = pow(max(dot(nn, normalize(u.air.sun.xyz + v)), 0.0), rough) * rough * 0.02;
            let foam = smoothstep(7.0, 0.0, depth) * smoothstep(0.45, 0.75, noise(i.p * 0.1640625 + vec3(t * 0.15)).x) * smoothstep(20.0, 3.0, px);
            let sea = body * (sun * max(mu, 0.0) + sky) * 1.6 + mirror * fr + sun * glint + foam * light * 0.6;
            // Shallow water lets the bottom through.
            out_ = mix(out_, mix(sea, out_ * vec3(0.55, 0.85, 0.8), exp(-depth / 3.0) * 0.8), wet);
        }
    }
    // Lamps of cities.
    if (life.g > 0.02) {
        let night = smoothstep(0.06, -0.10, mu);
        let k = noise(i.p * 0.015625).x * noise(i.p * 0.0390625).y;
        out_ += vec3(1.0, 0.60, 0.26) * life.g * night * (smoothstep(0.30, 0.62, k + 0.2 * life.g) * 2.2 + 0.10) * (1.0 - wet);
    }
    let a = scatter(u.air, u.up.w, u.up.xyz, d, max(air_span(u.air, u.up.w, u.up.xyz, d).x, 0.0), far, j);
    var o: Out;
    o.color = vec4(out_ * a.left + a.light, 1.0) * u.look.w;
    return o;
}

// ---- sky ----
struct S { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32> };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> S { var o: S; o.q = cover(i); o.pos = vec4(o.q, 1.0, 1.0); return o; }
@fragment fn fs_sky(i: S) -> Out {
    let d = ray(u.c, i.q);
    var a = u.air;
    a.color.w = u.more.y;
    let s = air_span(a, u.up.w, u.up.xyz, d);
    var o: Out;
    var c = vec3(0.0);
    var pass_ = vec3(1.0);
    let g = ground(a, max(u.up.w, 0.5), u.up.xyz, d);
    if (s.x < s.y) {
        let k = scatter(a, max(u.up.w, 0.5), u.up.xyz, d, s.x, select(s.y, min(s.y, g), g > 0.0), ign(i.pos.xy));
        c = k.light;
        pass_ = k.left;
    }
    if (g <= 0.0) {
        let k = dot(d, a.sun.xyz);
        // The disc of the star, a little darker towards its rim.
        let r = 0.0052;
        let e = acos(clamp(k, -1.0, 1.0));
        c += pass_ * a.color.rgb * smoothstep(r * 1.05, r * 0.92, e) * 60.0;
        c += pass_ * heaven(d) * sat(1.0 - lum(c) * 6.0);
    }
    // Where the air is thin the painted sky shows through.
    o.color = vec4(c, 6.0e4) ;
    return o;
}

// ---- clouds ----
struct C { @location(0) color: vec4<f32>, @builtin(frag_depth) depth: f32 };
@fragment fn fs_cloud(i: S) -> C {
    let d = ray(u.c, i.q);
    let h = u.look.z;
    let r0 = u.air.size.x + u.up.w;
    let b = r0 * dot(u.up.xyz, d);
    let k = b * b - (u.up.w - h) * (r0 + u.air.size.x + h);
    if (k < 0.0) { discard; }
    let s = sqrt(k);
    let above = u.up.w > h;
    let t = select(-b + s, -b - s, above);
    if (t <= 0.0) { discard; }
    // From below, the far side of the shell is hidden by the ground.
    let g = ground(u.air, max(u.up.w, 0.5), u.up.xyz, d);
    if (!above && g > 0.0) { discard; }
    let p = normalize(u.up.xyz * r0 + d * t);
    let q = clouds(p, u.look.x, u.cloud.w, u.c.back.w, 6);
    // Finer billows close by, each size as soon as it can be seen.
    let px = pixel(u.c, t);
    var heap = 0.0;
    var l = 90000.0;
    var share = 0.5;
    var z = p;
    for (var k = 0; k < 7; k++) {
        let w = share * smoothstep(l * 0.35, l * 0.08, px);
        if (w > 0.0) { let g = noise(z * (u.air.size.x / l) + vec3(u.c.back.w * 0.0004 * f32(k + 1), f32(k) * 3.7, 0.0)); heap += w * (g.x - 0.5); }
        z = vec3(0.8 * z.x + 0.6 * z.z, z.y, -0.6 * z.x + 0.8 * z.z);
        z = vec3(z.x, 0.6 * z.y - 0.8 * z.z, 0.8 * z.y + 0.6 * z.z);
        share *= 0.62;
        l *= 0.41;
    }
    let f = sat(q * 1.05 + heap * 1.9 * smoothstep(0.0, 0.5, q) - 0.03);
    if (f <= 0.004) { discard; }
    let mu = dot(p, u.air.sun.xyz);
    let sun = sun_through(u.air, h, mu) * u.air.color.rgb * u.air.size.w * 0.30;
    let thick = clouds(normalize(p + u.air.sun.xyz * 0.003), u.look.x, u.cloud.w, u.c.back.w, 4);
    let silver = 1.0 + 1.6 * pow(sat(dot(d, u.air.sun.xyz)), 24.0) * (1.0 - f);
    let c = u.cloud.rgb * 0.62 * (sun * smoothstep(-0.08, 0.12, mu) * mix(1.0, 0.42, thick * select(1.0, 0.75, above)) * silver + daylight(mu) * 1.6);
    // They give way to whoever comes through them.
    let a = f * 0.92 * smoothstep(1500.0, 30000.0, t);
    let v = scatter(u.air, max(u.up.w, 0.5), u.up.xyz, d, max(air_span(u.air, u.up.w, u.up.xyz, d).x, 0.0), t, ign(i.pos.xy));
    var o: C;
    // The air behind the cloud is already in the picture.
    o.color = vec4((c * v.left + v.light) * a, a) * u.look.w;
    o.depth = depth_of(u.c, -dot(d * t, u.c.back.xyz));
    return o;
}
@fragment fn fs_clear(i: S) -> Out { var o: Out; o.color = vec4(0.0); return o; }
