// Null rays in the plane of a static observer and a Schwarzschild black hole.
// Angles are measured around the hole. One length unit is its horizon radius.
// Keep this pass independent of camera bindings so it can be checked directly.
struct Orbit {
    // Total azimuth swept to infinity, or a negative value for a dark sky.
    arc: f32,
    // Disc crossings in order: radius, inward speed, tangential speed, azimuth.
    near_hit: vec4<f32>,
    far_hit: vec4<f32>,
};

fn acceleration(x: f32, k: f32) -> f32 { return x * (k*x - 1.0); }

// Fourth-order Runge-Kutta-Nyström for (b/r, d(b/r)/dphi).
fn orbit_step(x: f32, v: f32, k: f32, h: f32) -> vec2<f32> {
    let a = acceleration(x,k);
    let m = acceleration(x + 0.5*h*(v + 0.25*h*a), k);
    let f = acceleration(x + h*(v + 0.5*h*m), k);
    return vec2(x + h*(v + (h/6.0)*(a + 2.0*m)), v + (h/6.0)*(a + 4.0*m + f));
}

// First equatorial intersection is at 'plane', then one every pi.
// With the disc entirely outside r=2.7 there is at most one luminous
// intersection on each arm of a scattering orbit.
fn photon(r: f32, sine: f32, cosine: f32, plane: f32, budget: f32) -> Orbit {
    var path = Orbit(-1.0, vec4(0.0), vec4(0.0));
    if (r <= 1.0) { return path; }
    // Local (tetrad) direction, not the flat-space impact parameter.
    var x = sine * inverseSqrt(1.0 - 1.0/r);
    var v = cosine;
    let b = x*r;
    let critical = 2.59807621135;
    let fall = select((r < 1.5) && (b >= critical), (r <= 1.5) || (b <= critical), v >= 0.0);
    if (fall && ((r <= 2.7) || (plane > 30.0))) { return path; }
    if (b < 0.000001) {
        if (!fall) { path.arc = x; }
        return path;
    }
    let k = 1.5/b;
    // The two innermost half-turns need the finest steps. Most rays
    // miss the photon sphere by a wide margin and exit in 10–30 steps.
    let h = min(0.18*b, clamp(16.5/budget,0.075,0.24));
    var phi = 0.0;
    var crossing = plane;
    let energy = (critical-b)*(critical+b)*(4.0/27.0);
    for (var j = 0; j < 220; j++) {
        if (f32(j) >= budget) { break; }
        let next = orbit_step(x,v,k,h);
        if (crossing <= phi+h) {
            let p = orbit_step(x,v,k,max(crossing-phi,0.0));
            if ((p.x > b/13.0) && (p.x < b/2.7)) {
                let hit = vec4(b/p.x, p.y, p.x*sqrt(max(1.0 - p.x/b,0.0)), crossing);
                if (path.near_hit.x == 0.0) { path.near_hit = hit; }
                else { path.far_hit = hit; }
            }
            crossing += 3.14159265359;
        }
        if (fall && (next.x >= b/2.7)) { break; }
        if (next.x <= 0.0) {
            if (!fall) {
                // Secant estimate followed by a Newton correction. At
                // infinity x=0 and the outgoing radial speed is exactly 1.
                let tail = h*x/(x-next.x);
                path.arc = phi + tail + orbit_step(x,v,k,tail).x;
            }
            break;
        }
        phi += h;
        x = next.x;
        v = next.y;
        if ((b < 4.0) && (abs(v) > 0.02)) {
            // Factored first integral around x=2b/3. Preserve the sign of
            // the integrated velocity on BOTH sides of the turning point.
            let d = x - b*(2.0/3.0);
            v = sign(v)*sqrt(max(0.0,energy+d*d*(x/b+1.0/3.0)));
        }
    }
    return path;
}
