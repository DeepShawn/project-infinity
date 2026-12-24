// What stands on the ground: plants, stones, houses. One mesh, many instances, the light of the land.
struct In {
    @location(0) pos: vec4<f32>,  // metres; w: how far the wind moves it
    @location(1) nrm: vec4<f32>,  // w: light that shines through
    @location(2) col: vec4<f32>,  // w: how open it lies to the sky
    @location(3) at: vec3<f32>, @location(4) tint: vec4<f32>, @location(5) turn: vec4<f32>,
    @location(6) size: vec4<f32>, // w: light of its own by night
};
struct V {
    @builtin(position) pos: vec4<f32>, @location(0) q: vec3<f32>, @location(1) n: vec3<f32>, @location(2) col: vec4<f32>,
    @location(3) light: vec3<f32>, @location(4) left: vec3<f32>, @location(5) sun: vec3<f32>, @location(6) @interpolate(flat) look: vec3<f32>,
};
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
@vertex fn vs_shadow(a: In) -> @builtin(position) vec4<f32> { return u.shade[0] * vec4(place(a, 1.0), 1.0); }

struct Out { @location(0) color: vec4<f32> };
@fragment fn fs(i: V) -> Out {
    let j = ign(i.pos.xy);
    if (i.look.x < 1.0 && j >= i.look.x) { discard; }
    let n = normalize(i.n);
    let up = u.up.xyz;
    let l = u.air.sun.xyz;
    let d = normalize(i.q);
    let through = i.look.y;
    let c = i.col.rgb;
    let s = sunlit(i.q, n, j);
    let b = dot(n, l);
    // Leaves scatter light inside: they are bright on both sides, and glow against the sun.
    let front = mix(max(b, 0.0), sat(b * 0.62 + 0.38), through);
    let behind = through * (sat(-b * 0.5 + 0.35) * 0.55 + 0.9 * pow(sat(dot(d, l)), 6.0));
    let mu = dot(up, l);
    let sky = daylight(mu) * i.col.w * (0.62 + 0.38 * dot(n, up)) ;
    // The ground throws some light back up.
    let bounce = i.sun * max(mu, 0.0) * 0.10 * (0.5 - 0.5 * dot(n, up)) * i.col.w;
    var o = c * (i.sun * s * (front + behind * vec3(1.12, 1.18, 0.55)) + sky + bounce);
    // Lamps behind windows.
    if (i.look.z > 0.0) { o += vec3(1.0, 0.62, 0.28) * i.look.z * u.wind.w * smoothstep(0.10, -0.06, mu); }
    var r: Out;
    r.color = vec4(o * i.left + i.light, 1.0) * u.look.w;
    return r;
}
@fragment fn fs_none() {}
