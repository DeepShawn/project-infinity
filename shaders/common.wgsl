// Shared by every module. Noise comes from a tiling 3D texture of random bytes: the hardware
// interpolates it, which is several times faster on phones than hashing in the shader.
@group(0) @binding(1) var s_wrap: sampler;
@group(0) @binding(2) var s_clamp: sampler;
@group(0) @binding(3) var t_noise: texture_3d<f32>;
@group(0) @binding(4) var t_charts: texture_2d_array<f32>;
@group(0) @binding(5) var t_sky: texture_cube<f32>;
@group(0) @binding(6) var t_shadow: texture_depth_2d_array;
@group(0) @binding(7) var s_shadow: sampler_comparison;
@group(0) @binding(8) var t_screen: texture_2d<f32>;
@group(0) @binding(9) var t_life: texture_2d<f32>;
@group(0) @binding(10) var t_bones: texture_2d<f32>;

const PI = 3.14159265358979;
const TAU = 6.28318530717959;

fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn sq(x: f32) -> f32 { return x * x; }
fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

/// Smooth value noise, 0..1 per channel, one feature per unit.
fn noise(p: vec3<f32>) -> vec4<f32> {
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return textureSampleLevel(t_noise, s_wrap, (i + u + 0.5) / 64.0, 0.0);
}
fn fbm(p0: vec3<f32>, oct: i32) -> f32 {
    var p = p0;
    var a = 0.5;
    var s = 0.0;
    for (var i = 0; i < oct; i++) {
        s += a * noise(p).x;
        p = vec3(0.8 * p.x + 0.6 * p.z, p.y, -0.6 * p.x + 0.8 * p.z) * 2.03 + vec3(17.1, 9.2, 5.7);
        a *= 0.5;
    }
    return s;
}
fn hash3(v0: vec3<u32>) -> vec3<f32> {
    var v = v0 * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v = v ^ (v >> vec3(16u));
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return vec3<f32>(v >> vec3(8u)) / 16777216.0;
}
fn blackbody(k: f32) -> vec3<f32> {
    let t = clamp(k, 1000.0, 40000.0) / 100.0;
    var c = vec3(1.0);
    if (t > 66.0) {
        c.x = 1.2929 * pow(t - 60.0, -0.1332);
        c.y = 1.1299 * pow(t - 60.0, -0.0755);
    } else {
        c.y = 0.39008 * log(t) - 0.63184;
        c.z = select(0.0, 0.54321 * log(max(t - 10.0, 0.01)) - 1.19625, t > 19.0);
    }
    return pow(clamp(c, vec3(0.0), vec3(1.0)), vec3(2.2));
}
/// Interleaved gradient noise, for dithering and jittered marching.
fn ign(p: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))); }
/// A triangle that covers the screen.
fn cover(i: u32) -> vec2<f32> { return vec2(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0); }
/// Corners of a quad: of a strip of four, or of every fourth vertex in a list of sprites.
fn corner(i: u32) -> vec2<f32> { return vec2(f32(i & 1u) * 2.0 - 1.0, f32((i >> 1u) & 1u) * 2.0 - 1.0); }
/// Nearest and farthest intersection of a ray with a sphere; x > y means a miss.
fn hit_sphere(o: vec3<f32>, d: vec3<f32>, r: f32) -> vec2<f32> {
    let b = dot(o, d);
    let q = o - b * d;
    let h = r * r - dot(q, q);
    if (h < 0.0) { return vec2(1.0, -1.0); }
    let s = sqrt(h);
    return vec2(-b - s, -b + s);
}

// ---- open space: everything is placed relative to the camera, depth is logarithmic ----
struct Cam {
    right: vec4<f32>,  // w: tangent of half the horizontal field of view
    top: vec4<f32>,    // w: the same, vertical
    back: vec4<f32>,   // w: time
    eye: vec4<f32>,    // position in the layer's own unit; w: opacity of the layer
    size: vec4<f32>,   // picture in pixels, then the two constants of the depth curve
};
fn depth_of(c: Cam, z: f32) -> f32 { return clamp(log2(max(z, 0.0) * c.size.z + 1.0) * c.size.w, 0.0, 1.0); }
/// Clip position of a point given relative to the camera.
fn project(c: Cam, q: vec3<f32>) -> vec4<f32> {
    let z = -dot(q, c.back.xyz);
    return vec4(dot(q, c.right.xyz) / c.right.w, dot(q, c.top.xyz) / c.top.w, depth_of(c, z) * z, z);
}
/// Size in world units of one pixel at distance z.
fn pixel(c: Cam, z: f32) -> f32 { return 2.0 * c.top.w * z / c.size.y; }
fn ray(c: Cam, q: vec2<f32>) -> vec3<f32> { return normalize(c.right.xyz * q.x * c.right.w + c.top.xyz * q.y * c.top.w - c.back.xyz); }
