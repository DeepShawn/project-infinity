// Test-only, unconditional stellar equations as of 0.26.0.
// Keep the reference independent of the production culling and tint paths.
@vertex fn vs_reference(@builtin(vertex_index) i: u32, a: In) -> B { return cover_ball(i, a, 7.0, 0.16 * u.c.size.y); }
@fragment fn fs_reference(i: B) -> Out {
    let d = normalize(i.d);
    let o = -i.at.xyz;
    let l = length(o);
    let near = length(cross(o, d));
    let px = pixel(u.c, l);
    let k = blackbody(i.look.w);
    let power = i.tint.w;
    var c = vec3(0.0);
    let cover = sat((1.0 - near) / px + 0.5);
    let t = u.c.back.w;
    if (cover > 0.0 && px < 0.9) {
        let h = hit_sphere(o, d, 1.0);
        let n = normalize(o + d * select(dot(-o, d), h.x, h.x < h.y));
        let q = back_turn(i.axis, n);
        let mu = sat(-dot(n, d));
        let f = smoothstep(0.08, 0.01, px);
        let g = fbm(q * 9.0 + vec3(0.0, t * 0.02, i.look.z * 30.0), 3);
        let fine = noise(q * 58.0 + vec3(t * 0.12, 0.0, 0.0)).x * noise(q * 91.0 - vec3(0.0, t * 0.1, 0.0)).y;
        let spot = smoothstep(0.30, 0.22, g) * step(i.look.w, 9000.0) * 0.8;
        let s = (1.0 - spot * f) * mix(1.0, 0.55 + 1.6 * fine, 0.55 * f) * (0.35 + 0.65 * pow(mu, 0.6));
        // The rim is cooler than the middle.
        c = blackbody(i.look.w * mix(0.80, 1.05, mu)) * s * power * cover * 2.2;
    } else if (cover > 0.0) { c = k * power * cover; }
    // Corona: streamers that follow the field, fading with the cube of distance.
    let far = max(near, 1.0);
    let ax = normalize(cross(o, u.c.top.xyz));
    let ay = cross(ax, o / l);
    let v = cross(o, d);
    let a = atan2(dot(v, ay), dot(v, ax));
    let streak = 0.6 + 0.9 * noise(vec3(cos(a) * 2.6, sin(a) * 2.6, t * 0.03 + i.look.z * 9.0)).x * noise(vec3(cos(a) * 9.0, sin(a) * 9.0, t * 0.05)).y * 2.0;
    let e = 1.0 - smoothstep(4.5, 7.0, near);
    c += k * power * (1.0 - cover) * (0.34 * pow(far, -5.0) + 0.07 * pow(far, -2.2) * streak) * e;
    // Seen from far away it is a point with a halo of its own light.
    let q = near / px;
    let w = q / u.c.size.y * 600.0;
    let glare = 0.22 / (1.0 + w * w * 0.10) + 0.035 / (1.0 + w * w * 0.006) * (0.55 + 0.9 * noise(vec3(cos(a) * 5.0, sin(a) * 5.0, 0.5 + i.look.z * 9.0)).x);
    c += k * power * (1.6 * exp(-q * q * 0.30) + glare * smoothstep(0.155, 0.05, q / u.c.size.y)) * smoothstep(0.02, 0.5, px);
    var out: Out;
    out.color = vec4(c * u.c.eye.w, cover * u.c.eye.w * step(px, 0.9));
    if (lum(c) < 1e-4 && cover <= 0.0) { discard; }
    return out;
}
