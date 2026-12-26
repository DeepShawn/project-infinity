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
        let z = (v - 0.457) / 0.16;
        let round = 1.0 - 0.30 * exp(-z * z);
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
struct Lit { sun: vec3<f32>, light: vec3<f32>, left: vec3<f32> };
/// The sun at a place, and the air between it and the eye.
fn lit(q: vec3<f32>) -> Lit {
    var o: Lit;
    let far = length(q);
    let dir = normalize(u.up.xyz * (u.air.size.x + u.up.w) + q);
    let mu = dot(dir, u.air.sun.xyz);
    let shade = 1.0 - 0.72 * select(0.0, clouds(normalize(dir + u.air.sun.xyz * 0.002), u.look.x, u.cloud.w, u.c.back.w, 4), u.cloud.w > 0.02);
    o.sun = sun_through(u.air, 0.0, mu) * u.air.color.rgb * u.air.size.w * 0.30 * shade * smoothstep(-0.03, 0.04, mu);
    o.light = vec3(0.0);
    o.left = vec3(1.0);
    if (far > 25.0) {
        var air = u.air;
        air.color.w = 4.0;
        let s = scatter(air, u.up.w, u.up.xyz, q / far, 0.0, far, 0.5);
        o.light = s.light;
        o.left = s.left;
    }
    return o;
}
@vertex fn vs(a: In) -> V {
    var o: V;
    let away = length(a.at + u.shift.xyz);
    // Grass sinks into the ground where it would be too fine to be seen.
    var small = select(1.0, 1.0 - smoothstep(0.62, 1.0, away / max(u.more.z, 1.0)), u.more.z > 0.0);
    if (u.more.z > 0.0 && u.town.w > 0.0) {
        small *= smoothstep(u.town.w, u.town.w + 2.5, distance(a.at + u.shift.xyz, u.town.xyz));
    }
    o.q = place(a, small) + u.shift.xyz;
    o.n = turn(normalize(a.turn), a.nrm.xyz / max(a.size.xyz, vec3(0.01)));
    o.col = vec4(pow(a.col.rgb * a.tint.rgb * 2.0, vec3(2.2)), a.col.w);
    o.look = vec3(a.tint.w, a.nrm.w, a.size.w);
    o.uv = a.mark.xy;
    o.mark = vec2(round(a.mark.z * 127.0), a.mark.w);
    o.pos = project(u.c, o.q);
    let k = lit(o.q);
    o.sun = k.sun;
    o.light = k.light;
    o.left = k.left;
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
    var lamp = 0.0;
    if (kind == 5) {
        // A different light in each window. Only the front wall has a door.
        let floors = f32(i32(i.mark.x) >> 3u);
        let grid = vec2(4.0, floors);
        let cell = i.uv * grid;
        let uv = fract(cell);
        let a = abs(uv - vec2(0.5, 0.56));
        let aa = min(wide * grid, vec2(0.48)) + 0.012;
        let door = i.mark.y > 0.5 && abs(i.uv.x - 0.5) < 0.107 && cell.y < 0.72;
        let pane = 1.0 - smoothstep(vec2(0.25, 0.23) - aa, vec2(0.25, 0.23) + aa, a);
        let fine = 1.0 - smoothstep(0.34, 1.2, max(aa.x, aa.y) * 1.8);
        let glass = pane.x * pane.y * fine;
        let frame = smoothstep(0.015, 0.035 + aa.x, a.x);
        let k = hash3(vec3(vec2<u32>(max(floor(cell), vec2(0.0))), 1u)).x;
        c *= 0.80 + 0.20 * uv.y;
        c = mix(c, vec3(0.04, 0.07, 0.085), glass * 0.95);
        if (door) { c = vec3(0.09, 0.042, 0.02); }
        lamp = select((0.035 + glass * (0.21 + frame * 0.79)) * step(0.26, k), 0.0, door);
    } else if (kind == 7) {
        lamp = 1.0;
    }
    if (kind > 0 && kind < 5) {
        let p = leaf(i.uv, i.mark, wide);
        cover = p.x;
        c *= p.y;
    }
    // With several samples the edge of a leaf covers some of them, without them all or nothing.
    if (cover < select(0.5, 0.06, u.base.w > 0.5) || (i.look.x < 1.0 && j >= i.look.x)) { discard; }
    if (u.open.w > 0.0) {
        // What grows between the eye and the one it follows gives way.
        let along = dot(i.q, u.open.xyz) / dot(u.open.xyz, u.open.xyz);
        let side = length(i.q - u.open.xyz * sat(along)) / (u.open.w * mix(0.55, 1.0, sat(along)));
        if (j > max(smoothstep(0.70, 1.25, side), smoothstep(0.86, 0.98, along))) { discard; }
    }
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
    if (lamp > 0.0) { o += vec3(1.0, 0.52, 0.17) * lamp * i.look.z * u.wind.w * (1.0 - smoothstep(-0.06, 0.10, mu)); }
    o += lantern(i.q, mu) * i.col.rgb;
    var r: Out;
    r.color = vec4((o * i.left + i.light) * u.look.w, cover);
    return r;
}

// ---- animals: one skin over bones, and a hide that no one has painted ----
struct B {
    @builtin(position) pos: vec4<f32>, @location(0) q: vec3<f32>, @location(1) n: vec3<f32>,
    @location(2) rest: vec3<f32>, // place on the body as it was built, in girths
    @location(3) col: vec4<f32>,  // how much shows of the pattern and of the belly, how dark, how open to the sky
    @location(4) light: vec3<f32>, @location(5) left: vec3<f32>, @location(6) sun: vec3<f32>,
    @location(7) @interpolate(flat) back: vec4<f32>,  // w: pattern: 0 none, 1 stripes, 2 spots, 3 patches
    @location(8) @interpolate(flat) mark: vec4<f32>,  // w: size of the pattern in girths
    @location(9) @interpolate(flat) belly: vec4<f32>, // w: how furry
    @location(10) @interpolate(flat) own: vec4<f32>,  // how shiny, a number of its own, which part of the body, how much there is of it
};
struct Limb { p: vec3<f32>, n: vec3<f32> };
fn limb(row: i32, i: i32, p: vec3<f32>, n: vec3<f32>) -> Limb {
    let q = textureLoad(t_bones, vec2(4 + 2 * i, row), 0);
    let t = textureLoad(t_bones, vec2(5 + 2 * i, row), 0);
    return Limb(turn(q, p) * t.w + t.xyz, turn(q, n));
}
/// Follows two bones. The result stands where the animal stands and faces as it faces.
fn posed(a: In) -> Limb {
    let row = i32(a.size.w + 0.5);
    let k = vec3<i32>(round(a.mark.xyz * 127.0));
    let w = f32(k.z) / 127.0;
    let b = limb(row, k.x, a.pos.xyz, a.nrm.xyz);
    let c = limb(row, k.y, a.pos.xyz, a.nrm.xyz);
    let q = normalize(a.turn);
    return Limb(a.at + turn(q, mix(b.p, c.p, w) * a.size.xyz), turn(q, mix(b.n, c.n, w)));
}
@vertex fn vs_beast(a: In) -> B {
    var o: B;
    let row = i32(a.size.w + 0.5);
    let l = posed(a);
    o.q = l.p + u.shift.xyz;
    o.n = l.n;
    o.back = textureLoad(t_bones, vec2(0, row), 0);
    o.mark = textureLoad(t_bones, vec2(1, row), 0);
    o.belly = textureLoad(t_bones, vec2(2, row), 0);
    let own = textureLoad(t_bones, vec2(3, row), 0);
    o.own = vec4(own.xy, round(a.mark.w * 127.0), a.tint.w);
    o.rest = a.pos.xyz / max(own.z, 1e-4);
    o.col = a.col;
    o.pos = project(u.c, o.q);
    let k = lit(o.q);
    o.sun = k.sun;
    o.light = k.light;
    o.left = k.left;
    return o;
}
@vertex fn vs_beast_shadow(a: In) -> @builtin(position) vec4<f32> { return u.shade[0] * vec4(posed(a).p, 1.0); }
@fragment fn fs_beast_shadow() {}
/// How much of the pattern lies here. Four noises that know nothing of each other divide the body
/// among them: each rules where it is strongest, and between their realms run seams.
fn pattern(kind: i32, p: vec3<f32>, own: f32, wide: f32) -> f32 {
    let q = p + own * vec3(17.0, 31.0, 11.0);
    if (kind == 1) {
        let n = noise(q * vec3(1.1, 0.7, 0.7));
        let s = p.x * 1.5 + (n.x - 0.5) * 2.2 + 0.25 * abs(p.z);
        let f = abs(fract(s) - 0.5) * 2.0;
        let w = max(wide * 1.5, 0.10);
        return mix(smoothstep(0.52 - w, 0.52 + w, f + (n.y - 0.5) * 0.5), 0.45, sat(wide * 1.2 - 0.4));
    }
    let n = noise(q * select(0.95, 1.7, kind == 2));
    let a = max(n.x, n.y);
    let b = max(n.z, n.w);
    let first = max(a, b);
    let second = max(min(a, b), max(min(n.x, n.y), min(n.z, n.w)));
    let gap = first - second;
    let w = max(wide * 0.30, 0.02);
    if (kind == 2) { return mix(smoothstep(0.17 - w, 0.17 + w, gap), 0.35, sat(wide * 1.2 - 0.4)); }
    return mix(smoothstep(0.035 - w, 0.035 + w, gap), 0.75, sat(wide * 1.2 - 0.4));
}
@fragment fn fs_beast(i: B, @builtin(front_facing) front: bool) -> Out {
    let j = ign(i.pos.xy);
    if (i.own.w < 1.0 && j >= i.own.w) { discard; }
    let part = i32(i.own.z + 0.5);
    let kind = i32(i.back.w + 0.5);
    let d = normalize(i.q);
    let up = u.up.xyz;
    let l = u.air.sun.xyz;
    var n = normalize(i.n);
    if (part >= 3 && dot(n, d) > 0.0) { n = -n; }
    let p = i.rest / i.mark.w;
    let wide = length(fwidth(p));
    var c = i.back.rgb;
    var shine = 0.05 + 0.75 * i.own.x;
    var sharp = 24.0 + 90.0 * i.own.x;
    var through = 0.0;
    var fur = i.belly.w;
    // Hairs or scales, as long as they can be told apart; and folds of the skin.
    let fine = length(fwidth(i.rest));
    // Changes from pixel to pixel may only be asked for before the paths part.
    let quill = fwidth(i.col.x) * 26.0;
    let hairs = noise(i.rest * vec3(9.0, 26.0, 26.0));
    let hair = (hairs.x - 0.5) * sat(1.3 - fine * 22.0);
    if (part == 0 || part == 4) {
        let folds = noise(i.rest * vec3(3.4, 2.1, 2.1) + i.own.y * 7.0);
        n = normalize(n + (folds.xyz - 0.5) * 0.42 * sat(1.4 - fine * 4.0) + (hairs.yzw - 0.5) * (0.35 + 0.45 * fur) * sat(1.3 - fine * 22.0));
    }
    if (part == 0) {
        if (kind > 0) { c = mix(c, i.mark.rgb, pattern(kind, p, i.own.y, wide) * i.col.x); }
        c = mix(c, i.belly.rgb, i.col.y);
        // Older hair on the back, dust on the legs: no hide is of one colour.
        c *= 0.80 + 0.40 * noise(i.rest * 1.3 + i.own.y * 13.0).y;
        c = mix(c, i.mark.rgb * 0.45, i.col.z * 0.8) * (1.0 + hair * 0.75);
    } else if (part == 1) {
        c = vec3(0.010, 0.008, 0.006);
        shine = 1.6;
        sharp = 420.0;
        fur = 0.0;
    } else if (part == 2) {
        c = mix(vec3(0.42, 0.34, 0.24), vec3(0.035, 0.030, 0.026), i.col.z) * (0.92 + 0.16 * sin(i.rest.y * 46.0));
        shine = 0.35;
        sharp = 60.0;
        fur = 0.0;
    } else if (part == 3) {
        // Quills run from the arm to the rim; bars run across them.
        let s = i.col.x * 26.0;
        let f = abs(fract(s) - 0.5) * 2.0;
        let k = sat(1.2 - quill * 1.6);
        c = mix(c, i.mark.rgb, 0.75 * smoothstep(0.62, 0.92, i.col.y + 0.10 * f) + 0.45 * smoothstep(0.75, 1.0, i.col.x));
        if (kind == 1) { c = mix(c, i.mark.rgb, 0.6 * smoothstep(0.35, 0.65, abs(fract(i.col.y * 3.0) - 0.5) * 2.0)); }
        c *= mix(1.0, 0.80 + 0.28 * f, k);
        if (dot(n, up) < 0.0) { c = mix(c, i.belly.rgb, 0.55); }
        through = 0.45;
    } else if (part >= 5) {
        // Cloth, skin and undyed details use the same joint transforms as the animals.
        let dye = select(select(vec3(1.0), i.back.rgb, part == 6), i.mark.rgb, part == 7);
        c = pow(max(i.col.rgb, vec3(0.0)), vec3(2.2)) * dye;
        shine = 0.035;
        fur = 0.0;
    } else {
        c = mix(c, mix(i.belly.rgb, vec3(0.55, 0.30, 0.25), 0.4), 0.55 * smoothstep(0.6, 0.0, i.col.z));
        through = 0.35;
    }
    let s = sunlit(i.q, n, j);
    let b = dot(n, l);
    let face = sat(-dot(d, n));
    let mu = dot(up, l);
    // Light creeps a little way around fur.
    let soft = 0.10 + 0.22 * fur;
    let direct = sat((b + soft) / (1.0 + soft)) + through * (sat(-b) * 0.7 + 0.5 * pow(sat(dot(d, l)), 5.0));
    let sky = daylight(mu) * i.col.w;
    let bounce = i.sun * max(mu, 0.0) * 0.13 * (0.5 - 0.5 * dot(n, up)) * i.col.w;
    var o = c * (i.sun * s * direct + sky * (0.60 + 0.40 * dot(n, up)) + bounce);
    o += lantern(i.q, mu) * c;
    // Tips of hairs catch the light at the outline.
    let rim = pow(sat(1.0 - face), 3.0);
    o += (c * 0.7 + 0.03) * rim * fur * (i.sun * s * (0.35 + 0.65 * sat(dot(d, l) * 0.5 + 0.5)) * 0.9 + sky * 0.8);
    let h = normalize(l - d);
    let fresnel = 0.04 + 0.96 * pow(sat(1.0 - face), 5.0);
    o += i.sun * s * step(0.0, b) * shine * (sharp + 8.0) * 0.012 * pow(sat(dot(n, h)), sharp);
    o += sky * shine * fresnel * sat(0.5 + 0.5 * dot(reflect(d, n), up)) * 1.4;
    var r: Out;
    r.color = vec4((o * i.left + i.light) * u.look.w, 1.0);
    return r;
}
