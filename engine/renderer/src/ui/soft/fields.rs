//! Small, dense scientific plots. Evaluate the same geometry in screen
//! coordinates. Retain the zero contours and contacts at reduced resolution.
use super::{Quad, len, mix, smooth};

#[inline]
fn band(x: f32, w: f32) -> f32 {
    1. - smooth((x - x.round()).abs() / w.max(0.001))
}

pub(super) fn paint(kind: u8, c: &mut [f32; 4], q: &Quad, point: [f32; 2], half: [f32; 2]) -> f32 {
    let [scale, b, range, _] = q.p;
    let [x, y] = point;
    let pixel = 1. / half[0].max(1.);
    let (u, v) = (x * pixel, -y * pixel);
    let radius = len(u, v);
    if radius > 1. + pixel {
        return 0.;
    }
    let [i, j, k, l] = q.uv;
    let color = match kind {
        6 => eclipse(u / 0.64, -v / 0.64, i, j, k, l, pixel / 0.64),
        // The optional compute scan only queues a quad if the real
        // spectrum is ready. Its CPU counterpart uses selectable probes.
        10 => jacobi(u * range, v * range, pixel * range, scale, b, q.uv),
        11 => {
            let wave = |x: f32, y: f32, age: f32| {
                if age < 0. {
                    return 0.;
                }
                let distance = len(u - x, v - y);
                let t = distance * 4. - age * 0.25;
                (0.072 + 0.2 * band(t, 0.012 + 3. * pixel)) / (1. + 4.6 * distance * distance)
            };
            let a = wave(i, j, scale);
            let b = wave(k, l, b);
            let ring = 0.045 * band(6. * radius, 0.02 + 4. * pixel);
            [
                10. + 255. * (a + 0.22 * b + ring),
                16. + 255. * (0.60 * a + 0.8 * b + ring),
                24. + 255. * (0.21 * a + b + ring),
            ]
        }
        12 => lens(u * range, v * range, pixel * range, q.uv, scale),
        _ => return 0.,
    };
    c[..3].copy_from_slice(&color);
    0.5 + (1. - radius) / pixel
}

fn eclipse(x: f32, y: f32, mx: f32, my: f32, size: f32, light: f32, pixel: f32) -> [f32; 3] {
    let radial = len(x, y);
    let limb = len(x - mx, y - my) - size;
    let alpha = smooth(0.5 + limb / pixel);
    let rim = (1. - radial * radial).max(0.).sqrt();
    let on = smooth(0.5 + (1. - radial) / pixel);
    let halo = 1. / (1. + (radial - 1.).max(0.) * 15.);
    let shade = 1. / (1. + limb.abs() * 7.);
    std::array::from_fn(|d| {
        let warm = [255., 139., 51.][d];
        let front = [5., 7., 12.][d] + [6., 10., 22.][d] * shade;
        let field = [5., 10., 18.][d] + warm * halo * (0.22 + 0.35 * (1. - light));
        mix(
            front,
            mix(field, mix(warm, [255., 247., 196.][d], rim), on),
            alpha,
        )
    })
}

/// C = 2Ω marks the zero-velocity curve. Use the analytic gradient
/// for its screen-space width, including near the two singularities.
fn jacobi(x: f32, y: f32, pixel: f32, c: f32, mu: f32, pose: [f32; 4]) -> [f32; 3] {
    let [ux, uy, left, right] = pose;
    let (u, v) = (x * ux + y * uy, -x * uy + y * ux);
    let a = u + mu;
    let b = a - 1.;
    let d1 = len(a, v);
    let d2 = len(b, v);
    let m1 = (1. - mu) / d1.max(0.025);
    let m2 = mu / d2.max(0.025);
    let f = m1 / d1.max(0.025).powi(2);
    let g = m2 / d2.max(0.025).powi(2);
    let speed = u * u + v * v + 2. * (m1 + m2) - c;
    let slope = 2. * len(u - a * f - b * g, v * (1. - f - g));
    let width = (slope * pixel).max(8. * pixel * pixel).max(0.00001);
    let bound = 1. - smooth(0.5 + speed / (2. * width));
    let ridge = 1. / (1. + (speed / width).powi(2));
    let stripe = band((u + v) * 7.5 + 0.5, 0.065 + 6. * pixel);
    let (limb, rgb) = if d1 < d2 {
        (d1 / left.max(0.001), [255., 156., 38.])
    } else {
        (d2 / right.max(0.001), [255., 74., 21.])
    };
    let light = (1. - limb * limb).max(0.).sqrt();
    let atmosphere = 1. / (1. + (limb - 1.).max(0.) * 4.);
    let contour = 0.25 / (1. + speed.abs() * 1.4);
    std::array::from_fn(|d| {
        let sea = [5., 17., 27.][d] + contour * [18., 145., 183.][d];
        let land = [61., 29., 28.][d] + [33., 12., 8.][d] * stripe;
        let glow = atmosphere * mix(rgb[d], [255., 239., 195.][d], light);
        mix(sea, land, bound) + ridge * [232., 156., 97.][d] + glow
    })
}

/// Thin-lens equation at the pixel, evaluated for the two moving masses.
/// The source is one disc with a compact knot, independent of image count.
fn lens(x: f32, y: f32, pixel: f32, params: [f32; 4], mu: f32) -> [f32; 3] {
    let [sx, sy, x1, x2] = params;
    let (a, b) = (x - x1, x - x2);
    let d = (a * a + y * y).max(0.00001);
    let e = (b * b + y * y).max(0.00001);
    let p = (1. - mu) / d;
    let q = mu / e;
    let u = x - p * a - q * b;
    let v = y * (1. - p - q);
    let (dx, dy) = (u - sx, v - sy);
    let r2 = dx * dx + dy * dy;
    let blur = pixel * (1. + p + q).min(10.);
    let core = 0.0017 / (0.0012 + blur * blur + r2);
    let knot = 0.00041 / (0.00047 + blur * blur + (dx - 0.096).powi(2) + (dy + 0.036).powi(2));
    let gas = 0.018 / (0.018 + dx * dx + dy * dy * 4.);
    // The stars are fixed in the source plane, so parities and arcs
    // change with the observer even when the clock is stopped.
    let (tx, ty) = (u * 9., v * 9.);
    let key = (tx.floor() as i32 as u32).wrapping_mul(747796405)
        ^ (ty.floor() as i32 as u32).wrapping_mul(2891336453);
    let grain = (key ^ (key >> 16)).wrapping_mul(2246822519);
    let star = if grain & 7 == 0 {
        let a = tx - tx.floor() - 0.2 - ((grain >> 8) & 255) as f32 * 0.0023;
        let b = ty - ty.floor() - 0.2 - ((grain >> 16) & 255) as f32 * 0.0023;
        0.0014 / (0.0022 + a * a + b * b + blur * blur * 8.)
    } else {
        0.
    };
    let dust = 1. / (1. + 10. * (v + 0.28 * u).powi(2));
    std::array::from_fn(|d| {
        [4., 9., 20.][d]
            + [4., 17., 23.][d] * dust
            + [33., 114., 174.][d] * gas
            + [83., 174., 240.][d] * star
            + [254., 209., 118.][d] * core
            + [211., 122., 203.][d] * knot
    })
}
