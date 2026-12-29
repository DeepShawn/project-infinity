struct U { size: vec2<f32>, pad: vec2<f32> };
@group(0) @binding(0) var<uniform> u: U;
struct In {
    @location(0) pos: vec2<f32>, @location(1) ax: vec2<f32>, @location(2) ay: vec2<f32>,
    @location(3) p: vec4<f32>, @location(4) uv: vec4<f32>, @location(5) c0: vec4<f32>, @location(6) c1: vec4<f32>, @location(7) clip: vec4<f32>,
};
struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) @interpolate(flat) half: vec2<f32>,
    @location(3) @interpolate(flat) p: vec4<f32>, @location(4) @interpolate(flat) r: vec4<f32>,
    @location(5) color: vec4<f32>, @location(6) @interpolate(flat) clip: vec4<f32>, @location(7) at: vec2<f32>,
};
@vertex fn vs(@builtin(vertex_index) i: u32, a: In) -> V {
    let c = corner(i);
    var o: V;
    let half = vec2(length(a.ax), length(a.ay));
    // Leave room for antialiasing and blur around everything except glyphs.
    let grow = select(1.0 + a.p.z * 1.5, 0.0, a.p.w > 0.5 && a.p.w < 1.5);
    // The first three corners of the strip are the three vertices of a
    // facet. Collapsing corner 3 onto 2 removes the second triangle.
    let triangle = select(c, vec2(-1.0, 1.0), i == 3u);
    let closed = select(triangle, c, a.p.w > 7.5);
    let k = select(c * (1.0 + grow / max(half, vec2(0.01))), closed, a.p.w > 6.5);
    let p = a.pos + a.ax * k.x + a.ay * k.y;
    o.at = p;
    o.pos = vec4(p.x / u.size.x * 2.0 - 1.0, 1.0 - p.y / u.size.y * 2.0, 0.0, 1.0);
    o.q = half * k;
    o.uv = mix(a.uv.xy, a.uv.zw, c * 0.5 + 0.5);
    o.half = half;
    o.p = a.p;
    o.r = a.uv;
    o.color = mix(a.c0, a.c1, c.y * 0.5 + 0.5);
    o.clip = a.clip;
    return o;
}
fn round_box(q: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let k = min(r, min(b.x, b.y));
    let d = abs(q) - b + k;
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2(0.0))) - k;
}
/// The sixteen colours of the little screen, as they are in `inf-script`.
fn dot_colour(k: i32) -> vec3<f32> {
    var c = array<u32, 16>(0x0B0E17u, 0x222F55u, 0x6E2B45u, 0x1E6657u, 0x8F5535u, 0x505565u, 0xB4B6BCu, 0xF4EBD9u, 0xD9483Bu, 0xE88A3Cu, 0xF1C86Au, 0x6FB962u, 0x4F8FD6u, 0x8A7CB5u, 0xE88FA2u, 0xEEC6A0u);
    let v = c[clamp(k, 0, 15)];
    return vec3(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}
/// A dot is a small tile; between the tiles lies a little darkness where they are large enough.
fn dots(uv: vec2<f32>, wide: f32) -> vec3<f32> {
    let t = uv * vec2<f32>(textureDimensions(t_life));
    let c = dot_colour(i32(floor(textureLoad(t_life, vec2<i32>(floor(t)), 0).r * 255.0 / 16.0)));
    let f = abs(fract(t) - 0.5) * 2.0;
    let edge = smoothstep(1.0 - 2.2 / max(wide, 2.2), 1.0, max(f.x, f.y));
    return c * (1.0 - 0.22 * edge * smoothstep(2.0, 4.0, wide));
}
// Trace a detector sample back to the unlensed sky. The diffuse source
// has structure on several scales so the parity flip is visible. The
// point-flash times and gains used by the shutter are computed on the CPU.
fn binary_sky(z:vec2<f32>, source:vec2<f32>, lenses:vec2<f32>, mu:f32, pixel:f32) -> vec3<f32> {
    let left = z - vec2(lenses.x, 0.0);
    let right = z - vec2(lenses.y, 0.0);
    let r2 = max(vec2(dot(left,left), dot(right,right)), vec2(0.00001));
    let deflect = vec2(1.0-mu, mu) / r2;
    let beta = z - (deflect.x * left + deflect.y * right);
    let d = beta - source;
    let rr = dot(d,d);
    let r = sqrt(rr);
    let shear = (deflect.x / r2.x) * vec2(sq(left.x)-sq(left.y), 2.0*left.x*left.y)
              + (deflect.y / r2.y) * vec2(sq(right.x)-sq(right.y), 2.0*right.x*right.y);
    let g = length(shear);
    let footprint = pixel * (1.0 + g);

    // Dust and stars are fixed to the background, independent of the aim.
    let dust = noise(vec3(beta * vec2(1.6, 4.0), 16.0));
    let grain = noise(vec3(beta * 15.0, 6.0));
    let band = beta.y + 0.36*beta.x + 0.42*(dust.x - 0.6);
    let cloud = (0.1 + dust.y) * (0.65 + grain.w*0.7) / (1.0 + 12.0*band*band);
    let cell = beta * 11.0;
    let rnd = hash3(vec3<u32>(vec3(floor(clamp(cell,vec2(-200.0),vec2(200.0)))+300.0, 3.0)));
    let star = fract(cell) - 0.2 - 0.6*rnd.xy;
    let blur = 0.006 + sq(5.0 * footprint);
    let field = sq(sq(rnd.z)) * 0.009 / blur * exp(-dot(star,star)/blur);
    var sky = vec3(0.012,0.026,0.063)
            + mix(vec3(0.018,0.165,0.186),vec3(0.139,0.081,0.206),dust.z) * cloud
            + vec3(0.82,0.92,1.0)*field;

    // Two winding arms and a single offset gas knot in the source plane.
    // Use the Jacobian to soften compressed detail near the lens poles.
    let twist = 4.2 * log(1.0 + 15.0*r) + 0.65*grain.y;
    let proj = dot(vec2(d.x*d.x-d.y*d.y,2.0*d.x*d.y),vec2(cos(twist),sin(twist)));
    let arm = sat(0.5 + 0.5*proj/(rr + sq(footprint)));
    let veil = (0.33 + sq(arm) * (1.55 + grain.x)) / (1.0 + rr*26.0);
    let tint = mix(vec3(1.0,0.49,0.16),vec3(0.38,0.80,1.0),smoothstep(0.04,0.31,r));
    sky += tint * (0.54*veil + 0.62/(1.0 + rr*470.0));
    let knot = d - vec2(-0.108,0.067);
    sky += vec3(0.48,0.97,0.91) / (1.0+1200.0*dot(knot,knot));
    let w2 = 0.0009 + sq(0.47*footprint);
    sky += vec3(1.35,1.32,1.12)*(0.0012/w2)*exp(-rr/w2);
    return sky * smoothstep(0.0002,0.006,min(r2.x,r2.y));
}
@fragment fn fs(i: V) -> @location(0) vec4<f32> {
    // Sample first: control flow below depends on per-quad data.
    let glyph = textureSampleLevel(t_life, s_clamp, i.uv, 0.0).r;
    let shot = textureSampleLevel(t_screen, s_clamp, i.uv, 0.0).rgb;
    var a = 0.0;
    var c = i.color.rgb;
    let kind = i.p.w;
    if (kind < 0.5) {
        let d = round_box(i.q, i.half, i.p.x);
        if (i.p.y > 0.0) { a = sat(0.5 - (abs(d + i.p.y * 0.5) - i.p.y * 0.5)); }
        else if (i.p.z > 0.0) { let t = sat(0.5 - d / (2.0 * i.p.z)); a = t * t * (3.0 - 2.0 * t); }
        else { a = sat(0.5 - d); }
    } else if (kind < 1.5) {
        a = pow(glyph, 0.85);
    } else if (kind < 2.5) {
        // Undo the squash so that angles are those of the flat circle.
        let q = vec2(i.q.x, i.q.y / max(i.r.z, 0.02));
        let len = length(q);
        var t = atan2(q.y, q.x) - i.p.z;
        t = abs(t - TAU * round(t / TAU));
        let over = max(t - i.r.x, 0.0) * len;
        // Width in pixels shrinks where the ring runs away from us.
        let g = length(vec2(q.x, q.y / max(i.r.z, 0.02)) / max(len, 0.001));
        let d = length(vec2(abs(len - i.p.x) / g, over)) - i.p.y;
        a = sat(0.5 - d);
    } else if (kind < 3.5) {
        a = sat(0.5 - round_box(i.q, i.half, i.p.x));
        c = shot * i.color.rgb;
    } else if (kind > 11.5) {
        let unit = i.p.z / max(i.half.x,1.0);
        let z = i.q * vec2(unit,-unit);
        let falloff = dot(z,z)/sq(i.p.z);
        c = binary_sky(z,i.r.xy,i.r.zw,i.p.x,unit) * (1.0 - 0.42*falloff);
        a = sat(i.half.x - length(i.q) + 0.5);
    } else if (kind > 10.5) {
        // Two clocks on one dial. Equal-phase curves follow the actual
        // centres. The hands advance with proper ages, not frame time.
        let st = i.q * vec2(1.0,-1.0) / max(i.half,vec2(1.0));
        let radius = length(st);
        let pixel = 1.0 / max(i.half.x,1.0);
        let dist = vec2(length(st-i.r.xy),length(st-i.r.zw));
        let enabled = step(vec2(0.0), i.p.xy);
        let phase = dist*4.0 - i.p.xy*0.25;
        let width = vec2(0.012+pixel*3.0);
        let iso = 1.0-smoothstep(vec2(0.0),width,abs(fract(phase+0.5)-0.5));
        let waves = enabled * (0.10 + 0.04*cos(6.2831853*phase) + 0.13*iso)
                    / (1.0 + dist*dist*4.6);
        let stone = mix(vec3(0.045,0.065,0.106),vec3(0.023,0.030,0.067),radius);
        let rim = 0.055 / (1.0+abs(1.0-radius)*45.0);
        let spacing = abs(fract(6.0 * radius + 0.5) - 0.5);
        let guide = 1.0-smoothstep(0.0,5.0*pixel,spacing);
        c = stone + vec3(1.0,0.60,0.21)*waves.x + vec3(0.22,0.80,1.0)*waves.y;
        c += vec3(0.56,0.74,0.96) * (rim+0.056*guide);
        a = sat((1.0-radius)/pixel);
    } else if (kind > 9.5) {
        // Hill regions of the circular restricted problem. The value is
        // twice the effective potential minus C. Evaluate the gradient
        // analytically to avoid screen derivatives in divergent control.
        let unit = i.p.z / max(i.half.x, 1.0);
        let xy = i.q * vec2(unit, -unit);
        let z = vec2(dot(xy, i.r.xy), dot(xy, vec2(-i.r.y, i.r.x)));
        let mu = i.p.y;
        let d1 = z + vec2(mu, 0.0);
        let d2 = d1 - vec2(1.0, 0.0);
        let dist = vec2(length(d1), length(d2));
        let inv = 1.0 / max(dist, vec2(0.025));
        let gm = vec2(1.0-mu, mu) * inv;
        let force = gm * inv * inv;
        let speed2 = dot(z,z) + 2.0*(gm.x+gm.y) - i.p.x;
        let slope = 2.0 * (z - d1*force.x - d2*force.y);
        let pixel = max(unit*length(slope), 8.0*unit*unit);
        let height = abs(speed2);
        let gap = height / pixel;
        let locked = 1.0-smoothstep(-pixel, pixel, speed2);
        let ridge = log2(1.0 + 4.0*height);
        let level = 3.0*ridge;
        let dw = max(0.012, 4.6 * pixel/(0.25+height));
        let iso = (1.0 - smoothstep(0.0, dw, abs(level-round(level)))) / (1.0+5.0*dw);
        let n = normalize(vec3(slope * 0.18 / (0.35+height), 1.0));
        let side = dot(n, vec3(-0.52,0.73,0.44));
        let hatch = abs(fract((z.x+z.y)*7.5)-0.5);
        let slash = 1.0-smoothstep(0.015, 0.015+unit*10.0, hatch);
        let sea = mix(vec3(0.016,0.054,0.103), vec3(0.033,0.241,0.313), 1.1/(1.1+height));
        let shore = vec3(0.24,0.083,0.084)+vec3(0.16,0.064,0.024)*slash;
        let tone = mix(vec3(0.36,0.77,0.89), vec3(1.0,0.52,0.29), locked);
        c = mix(sea, shore, locked) * (0.78+0.43*side) + tone * (0.25*iso+0.09*max(0.0,side));
        c += vec3(1.0,0.68,0.42) * (0.72*(1.0-smoothstep(0.22,1.37,gap))+0.22/(1.0+gap*gap*0.19));
        // The stellar photospheres use the absorbing radii of the solver.
        let secondary = dist.y < dist.x;
        let size = select(i.r.z, i.r.w, secondary);
        let star = select(d1,d2,secondary)/size;
        let limb = length(star);
        let rgb = select(vec3(1.0,0.49,0.14), vec3(1.0,0.27,0.10), secondary);
        let exterior = max(limb-1.0,0.0);
        let glow = 1.0/(1.0+exterior*(4.0+exterior));
        let ray = abs(star.x*star.y);
        c += rgb * (0.78*glow + 0.24/(1.0+48.0*ray+exterior*1.7));
        let light = sqrt(max(0.0,1.0-limb*limb));
        let grain = sin(20.0*star.x+5.7*light)*sin(19.0*star.y+3.4*star.x);
        let core = mix(rgb,vec3(1.0,0.98,0.84), light*(0.87+grain*0.12));
        c = mix(c,core,sat(0.5+(1.0-limb)*size/unit));
        a = sat(i.half.x-length(i.q));
    } else if (kind > 8.5) {
        // Non-filtered samples. Never blend two nearly correct trajectories
        // into a false hit. Pending rows have zero alpha.
        let extent = vec2<f32>(textureDimensions(t_bones)) - 1.0;
        let xy = clamp((i.uv - 0.5) * i.p.x + 0.5, vec2(0.0), vec2(1.0));
        let m = textureLoad(t_bones, vec2<i32>(round(xy * extent)), 0);
        let a0 = vec3(0.16, 0.71, 0.89) * m.r * m.r;
        let a1 = vec3(0.92, 0.49, 0.16) * m.g * m.g;
        c = mix(a0 + a1, vec3(1.0, 0.91, 0.67), m.b);
        a = m.a * (0.28 + 0.14*m.b);
    } else if (kind > 7.5) {
        // Surface and gradient from the same four displacement samples.
        // No time parameter here. A node stays dark at every frame.
        let xy = 0.5 * (i.q / max(i.half, vec2(0.01)) + 1.0);
        let rim = mix(i.r.xz, i.r.yw, xy.x);
        let wave = mix(rim.x, rim.y, xy.y);
        let slope = vec2(mix(i.r.y-i.r.x, i.r.w-i.r.z, xy.y), rim.y-rim.x);
        let h = abs(wave);
        let ink = vec3(0.016, 0.041, 0.073);
        if (i.p.x > 0.5) {
            // The reverse field spans a much wider amplitude range than
            // a single ripple. Keep quiet regions dark and mark successive
            // doublings of the displacement. Half-width depends only on
            // the local slope and pixel density, including on WebGL.
            let tone = select(vec3(0.036, 0.635, 0.848), vec3(1.0, 0.566, 0.214), wave > 0.0);
            let n = normalize(vec3(-slope * 4.0, 1.0));
            let value = h / (0.148+h);
            let band = log2(1.0+6.0*h);
            let samples = max(0.03, 0.72 * length(slope / max(i.half, vec2(0.5))) / (0.167+h));
            let line = 1.0 - smoothstep(0.0, min(0.35, samples), abs(band-round(band)));
            let crest = line * smoothstep(0.4,0.95,band) / (1.0+6.0*samples);
            let glint = pow(max(0.0, dot(n, vec3(-0.44,-0.35,0.827))), 20.0);
            c = mix(ink, tone * (0.70 + 0.22*n.z), value);
            c += vec3(0.85,0.97,1.0) * value * (0.31*crest + 0.43*glint);
        } else {
            let tone = select(vec3(0.096, 0.674, 0.851), vec3(1.0, 0.619, 0.239), wave > 0.0);
            let n = normalize(vec3(-slope * 17.0, 1.0));
            let glint = pow(max(0.0, dot(n, vec3(-0.34,-0.5,0.796))), 14.0);
            let contrast = h / (h + 0.026);
            let contours = 1.0 - smoothstep(0.015, 0.165, abs(fract(2.6 * log2(1.0 + 17.0*h)) - 0.5));
            c = mix(ink, tone * (0.68 + 0.24 * n.z), contrast);
            c += vec3(0.94,0.98,1.0) * (0.17 * contours + 0.59 * glint) * contrast;
        }
        a = 1.0;
    } else if (kind > 6.5) {
        a = 1.0;
    } else if (kind > 5.5) {
        // Two angular discs, in the tangent plane of the observer. The
        // moon's limb moves with parallax, even with the clock paused.
        let scale = max(i.half.x * 0.64, 1.0);
        let ray = i.q / scale;
        let radial = length(ray);
        let limb = length(ray - i.r.xy) - i.r.z;
        let clear = sat(0.5 + limb * scale);
        let source = sat(0.5 + (1.0 - radial) * scale);
        let angle = atan2(ray.y, ray.x + 0.00001);
        let flare = 1.0 + 0.21 * sin(angle * 7.0) + 0.07 * sin(angle * 23.0 + radial * 2.8);
        let fall = max(0.0, radial - 1.0);
        let light = vec3(1.0, 0.49, 0.16);
        let halo = light * (0.37 * exp(-fall * 31.0) + 0.23 * flare * exp(-fall * 5.4));
        let mu = sqrt(max(0.0, 1.0 - radial * radial));
        let star = mix(vec3(1.0, 0.59, 0.26), vec3(1.0, 0.96, 0.79), mu);
        let field = vec3(0.025, 0.045, 0.077) * (1.0 - radial * 0.32);
        let front = vec3(0.019, 0.029, 0.05) + vec3(0.038, 0.059, 0.085) * exp(-abs(limb)*2.1);
        c = mix(front, mix(field + halo, star, source), clear);
        c += light * 0.17 * exp(-abs(limb) * 12.0) * source * (1.0 - i.r.w);
        a = sat(0.5 + i.half.x - length(i.q));
    } else if (kind > 4.5) {
        a = sat(0.5 - round_box(i.q, i.half, i.p.x));
        c = dots(i.uv, i.half.x / 64.0) * i.color.rgb;
    } else {
        let d = length(i.q / i.half);
        let k = sat(1.0 - d);
        a = k * k * k;
    }
    let e = min(i.at - i.clip.xy, i.clip.zw - i.at);
    a *= i.color.a * sat(min(e.x, e.y) + 0.5);
    return vec4(c * a, a);
}
