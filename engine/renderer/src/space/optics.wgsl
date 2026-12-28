// The probe runs photon.wgsl itself. Each instance fills four adjacent
// pixels. Write individual IEEE-754 bytes so no float target is required.
struct Plot {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) initial: vec4<f32>,
    @location(1) @interpolate(flat) budget: f32,
};
@vertex fn launch(@builtin(vertex_index) j: u32, @builtin(instance_index) i: u32,
        @location(0) init: vec4<f32>, @location(1) budget: f32) -> Plot {
    let cell = vec2(f32(i%64u),f32(i/64u)) + 0.5*(corner(j)+1.0);
    let ndc = cell/vec2(64.0,24.0)*2.0 - 1.0;
    return Plot(vec4(ndc.x,-ndc.y,0.0,1.0), init, budget);
}
@fragment fn solve(p: Plot) -> @location(0) vec4<f32> {
    let in0 = p.initial;
    let t = photon(in0.x,in0.y,in0.z,in0.w,p.budget);
    let result = vec4(t.arc,t.near_hit.x,t.far_hit.x,t.near_hit.y);
    let bits = bitcast<u32>(result[u32(p.pos.x)%4u]);
    return vec4<f32>((vec4(bits)>>vec4(0u,8u,16u,24u)) & vec4(255u))/255.0;
}
