// One work item traces two probes with the same initial velocity.
// Position history of the three wells comes from the Rust ephemerides.
// These colours are advisory. Final contacts are solved again in f64.
struct Field {
    constants: vec4<f32>, // gm A / gm B / dt / exit radius squared
    launch: vec4<f32>,    // x / z / hot radius squared / softening squared
    gates: vec4<f32>,     // xz directions of the two exits
    velocities: vec4<f32>, // low corner and span
    options: vec4<f32>,   // first row, step count, cosine of half aperture
    samples: array<vec4<f32>, 543>,
};
@group(0) @binding(0) var<uniform> sky: Field;
@group(0) @binding(1) var answers: texture_storage_2d<rgba8unorm, write>;
fn star(i:u32, other:bool) -> vec2<f32> {
    let p = sky.samples[i];
    return select(p.xy,p.zw,other);
}
fn response(initial:vec2<f32>, other:bool) -> f32 {
    var v = initial;
    var p = sky.launch.xy;
    let gm = select(sky.constants.x,sky.constants.y,other);
    let dt = sky.constants.z;
    let edge = sky.constants.w;
    let n = u32(sky.options.y);
    for (var tick=0u; tick<n; tick++) {
        let j = tick * 3u;
        var sum = vec2<f32>(0.);
        for (var k=0u; k<3u; k++) {
            let r = star(j+k,other)-p;
            let r2 = dot(r,r)+sky.launch.w;
            sum += r * (gm/(r2*sqrt(r2)));
        }
        v += sum * select(dt,dt*0.5,tick==0u);
        let step = dt*v;
        let pos = p + step;
        let escaped = dot(pos,pos) >= edge;
        var cut = 1.;
        if escaped {
            let a = dot(step, step);
            let b = dot(p, step);
            let c = dot(p,p)-edge;
            cut = clamp((sqrt(max(0.,b*b-a*c))-b)/max(a,1e-18),0.,1.);
        }
        for (var k=0u; k<3u; k++) {
            let s = star(j+k,other);
            let r = s - p;
            let rel = step - (star(j+k+3u,other)-s);
            let t = clamp(dot(r,rel)/max(1e-18,dot(rel,rel)),0.,cut);
            let gap = r - t*rel;
            if dot(gap,gap) <= sky.launch.z { return 0.; }
        }
        if escaped {
            let destination = select(sky.gates.xy,sky.gates.zw,other);
            let c = dot(normalize(p+step*cut),destination);
            if c >= sky.options.z { return 1.; }
            return 0.06 + 0.57*smoothstep(0.3,sky.options.z,c);
        }
        p = pos;
    }
    return 0.;
}
@compute @workgroup_size(8,8,1)
fn sweep(@builtin(global_invocation_id) id: vec3<u32>) {
    let cell = id.xy + vec2<u32>(0u,u32(sky.options.x));
    let size = textureDimensions(answers);
    if any(cell>=size) {return;}
    let uv = vec2<f32>(cell)/vec2<f32>(size-vec2<u32>(1u));
    let initial = sky.velocities.xy + uv*sky.velocities.zw;
    let a = response(initial,false);
    let b = response(initial,true);
    textureStore(answers,cell,vec4<f32>(a,b,select(0.,1.,min(a,b)>0.9),1.));
}
