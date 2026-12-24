// What stands on the ground: plants, stones, houses. One mesh, many instances, the light of the land.
struct In {
    @location(0) pos: vec4<f32>,  // metres; w: how far the wind moves it
    @location(1) nrm: vec4<f32>,  // w: light that shines through
    @location(2) col: vec4<f32>,  // w: how open it lies to the sky
    @location(7) mark: vec4<f32>, // place on its pattern: across, along, which, and a number of its own
    @location(3) at: vec3<f32>, @location(4) tint: vec4<f32>, @location(5) turn: vec4<f32>,
    @location(6) size: vec4<f32>, // w: light of its own by night
};
struct V {
    @builtin(position) pos: vec4<f32>, @location(0) q: vec3<f32>, @location(1) n: vec3<f32>, @location(2) col: vec4<f32>,
    @location(3) light: vec3<f32>, @location(4) left: vec3<f32>, @location(5) sun: vec3<f32>, @location(6) @interpolate(flat) look: vec3<f32>,
    @location(7) uv: vec2<f32>, @location(8) @interpolate(flat) mark: vec2<f32>,
};
/// Pattern of a leaf or a twig full of leaves. x: how much of the pixel it covers, y: brightness.
fn leaf(uv: vec2<f32>, mark: vec2<f32>, wide: vec2<f32>) -> vec2<f32> {
    let code = i32(mark.x + 0.5);
    let kind = code & 7;
    let many = f32(code >> 3u);
    let a = abs(uv.x);
    let v = uv.y;
    // How far the piece reaches to the side here.
    let edge = max(min(v / 0.457, (1.0 - v) / 0.543), 0.02);
    if (kind == 1 || kind == 4) {
        // One leaf: corners rounded off, a rib, veins that run forward.
        let q = a / edge;
        let round = 1.0 - 0.30 * exp(-pow((v - 0.457) / 0.16, 2.0));
        let cut = sat((round - q) * edge / max(wide.x, 0.004) + 0.5);
        let rib = smoothstep(0.05, 0.0, a) * 0.22;
        let s = v * max(many, 4.0) - a * 1.6;
        let vein = smoothstep(0.35, 0.5, abs(fract(s) - 0.5)) * 0.10 * sat(1.2 - wide.y * max(many, 4.0) * 3.0);
        let deep = select(0.0, 0.30 * smoothstep(0.55, 0.0, v), kind == 4);
        return vec2(cut, (1.0 + rib - vein - deep) * (1.0 + 0.10 * sign(uv.x)) * mix(0.84, 1.06, q));
    }
    // Leaflets on both sides of a stalk.
    let lean = select(1.15, 2.0, kind == 3);
    let s = v * many - a * lean + select(0.0, 0.5, uv.x > 0.0) + mark.y;
    let f = abs(fract(s) - 0.5);
    let q = a / edge;
    let h = select(0.49 * smoothstep(-0.10, 0.30, q) * sqrt(sat(1.04 - q)), 0.24 * sqrt(sat(1.02 - q)), kind == 3);
    let w = max(wide.y * many + wide.x * lean, 0.02);
    let cut = max(sat((h - f) / w + 0.5), sat((0.022 - a) / max(wide.x, 0.004) + 0.5));
    // Too small to be seen one by one, they close up, and the whole piece shrinks by what lay between them.
    let t = smoothstep(0.28, 0.70, w);
    let whole = sat((0.80 - q) * edge / max(wide.x, 0.004) + 0.5);
    let own = fract(sin((floor(s) + mark.y * 57.0) * 12.9898 + step(0.0, uv.x) * 3.7) * 437.585);
    return vec2(mix(cut, whole, t), mix(0.86 + 0.26 * own + 0.10 * (1.0 - f * 2.0), 1.0, sat(w)));
}
/// Gusts run over the land in long waves with short ones on them.
fn gust(p: vec3<f32>, t: f32) -> f32 {
    let k = TAU / 512.0;
    return 0.55 + 0.38 * sin(k * dot(p, vec3(5.0, 3.0, 7.0)) - t * 0.8) + 0.24 * sin(k * dot(p, vec3(17.0, -11.0, 23.0)) - t * 1.9);
}
fn place(a: In, small: f32) -> vec3<f32> {
    let t = u.c.back.w;
    var p = a.pos.xyz * a.size.xyz * small;
    if (a.pos.w > 0.0) {
        let k = dot(a.turn, vec4(13.0, 7.0, 29.0, 17.0));
        let g = gust(a.at + u.base.xyz, t);
        p += back_turn(normalize(a.turn), u.wind.xyz) * (a.pos.w * a.size.y * small * u.shift.w * (g + 0.22 * sin(t * 5.3 + k * 3.0 + dot(a.pos.xyz, vec3(1.7, 0.9, 2.3)))));
    }
    return a.at + turn(normalize(a.turn), p);
}
@vertex fn vs(a: In) -> V {
    var o: V;
    let away = length(a.at + u.shift.xyz);
    // Grass sinks into the ground where it would be too fine to be seen.
    let small = select(1.0, 1.0 - smoothstep(0.62, 1.0, away / max(u.more.z, 1.0)), u.more.z > 0.0);
    o.q = place(a, small) + u.shift.xyz;
    o.n = turn(normalize(a.turn), a.nrm.xyz / max(a.size.xyz, vec3(0.01)));
    o.col = vec4(pow(a.col.rgb * a.tint.rgb * 2.0, vec3(2.2)), a.col.w);
    o.look = vec3(a.tint.w, a.nrm.w, a.size.w);
    o.uv = a.mark.xy;
    o.mark = vec2(round(a.mark.z * 127.0), a.mark.w);
    o.pos = project(u.c, o.q);
    let far = length(o.q);
    let dir = normalize(u.up.xyz * (u.air.size.x + u.up.w) + o.q);
    let mu = dot(dir, u.air.sun.xyz);
    let shade = 1.0 - 0.72 * select(0.0, clouds(normalize(dir + u.air.sun.xyz * 0.002), u.look.x, u.cloud.w, u.c.back.w, 4), u.cloud.w > 0.02);
    o.sun = sun_through(u.air, 0.0, mu) * u.air.color.rgb * u.air.size.w * 0.30 * shade * smoothstep(-0.03, 0.04, mu);
    o.light = vec3(0.0);
    o.left = vec3(1.0);
    if (far > 25.0) {
        var air = u.air;
        air.color.w = 4.0;
        let s = scatter(air, u.up.w, u.up.xyz, o.q / far, 0.0, far, 0.5);
        o.light = s.light;
        o.left = s.left;
    }
    return o;
}
struct W { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) @interpolate(flat) mark: vec2<f32> };
@vertex fn vs_shadow(a: In) -> W {
    var o: W;
    o.pos = u.shade[0] * vec4(place(a, 1.0), 1.0);
    o.uv = a.mark.xy;
    o.mark = vec2(round(a.mark.z * 127.0), a.mark.w);
    return o;
}
@fragment fn fs_shadow(i: W) {
    let kind = i32(i.mark.x) & 7;
    let w = fwidth(i.uv);
    if (kind > 0 && kind < 5 && leaf(i.uv, i.mark, w).x < 0.5) { discard; }
}

struct Out { @location(0) color: vec4<f32> };
@fragment fn fs(i: V) -> Out {
    let j = ign(i.pos.xy);
    let kind = i32(i.mark.x) & 7;
    let wide = fwidth(i.uv);
    var cover = 1.0;
    var c = i.col.rgb;
    if (kind > 0 && kind < 5) {
        let p = leaf(i.uv, i.mark, wide);
        cover = p.x;
        c *= p.y;
    }
    // With several samples the edge of a leaf covers some of them, without them all or nothing.
    if (cover < select(0.5, 0.06, u.base.w > 0.5) || i.look.x < 1.0 && j >= i.look.x) { discard; }
    if (kind == 6) {
        // Bark: ridges that wander around the trunk and meet again.
        let k = f32(i32(i.mark.x) >> 3u);
        let q = TAU * i.uv;
        let r = sin(k * q.x + 1.3 * sin(q.y + i.mark.y * 9.0) + 0.9 * sin(2.0 * q.y + 3.0 * q.x));
        let e = 0.6 * r + 0.4 * sin(2.0 * k * q.x + 1.7 * sin(3.0 * q.y + 2.0 * q.x) + 4.0 * i.mark.y);
        c *= mix(1.0, 0.86 + 0.34 * e, sat(1.4 - wide.x * k * 4.0));
    }
    let n = normalize(i.n);
    let up = u.up.xyz;
    let l = u.air.sun.xyz;
    let d = normalize(i.q);
    let through = i.look.y;
    let s = sunlit(i.q, n, j);
    let b = dot(n, l);
    // Leaves scatter light inside: they are bright on both sides, and glow against the sun.
    let front = mix(max(b, 0.0), sat(b * 0.62 + 0.38), through);
    let behind = through * (sat(-b * 0.5 + 0.35) * 0.55 + 0.9 * pow(sat(dot(d, l)), 6.0));
    let mu = dot(up, l);
    // Inside a crown light goes from leaf to leaf and does not get lost at the first.
    let sky = daylight(mu) * i.col.w * (0.62 + 0.38 * dot(n, up)) * (1.0 + 0.55 * through);
    // The ground throws some light back up.
    let bounce = i.sun * max(mu, 0.0) * 0.10 * (0.5 - 0.5 * dot(n, up)) * i.col.w;
    var o = c * (i.sun * s * (front + behind * vec3(1.12, 1.18, 0.55)) + sky + bounce);
    // Lamps behind windows.
    if (i.look.z > 0.0) { o += vec3(1.0, 0.62, 0.28) * i.look.z * u.wind.w * smoothstep(0.10, -0.06, mu); }
    var r: Out;
    r.color = vec4((o * i.left + i.light) * u.look.w, cover);
    return r;
}
