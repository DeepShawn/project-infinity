//! A single ray, picked with the same camera axes as the lens pass.
//! The circular inset compresses radius, never azimuth. It uses the f64
//! orbit, independently of the renderer's resolution and step budget.
use inf_core::{V3, m};
use inf_physics::photon::{self, End, Flight, Sample};

pub struct Reading {
    pub observer: f64,
    pub angle: f64,
    pub shadow: f64,
    pub flight: Flight,
    pub trace: Vec<[f32; 2]>,
}
/// Radial compactification: infinity at the rim, the horizon at 1/4
/// and the photon sphere at 1/3. The emitter starts at the bottom.
fn compact(s: Sample) -> [f32; 2] {
    let r = 1. / (1. + 3. * s.inverse);
    let (a, b) = m::sincos(s.phi);
    [(r * a) as f32, (r * b) as f32]
}

pub fn inspect(
    offset: V3,
    horizon: f64,
    [right, up, back]: [V3; 3],
    uv: [f64; 2],
) -> Option<Reading> {
    let observer = offset.len() / horizon;
    let shadow = photon::shadow(observer)?;
    let direction = (right * uv[0] + up * uv[1] - back).norm();
    if direction.len2() < 0.5 {
        return None;
    }
    // atan2 preserves angular precision close to a radial ray, including
    // on the far side of an observer beneath the photon sphere.
    let towards = offset.norm();
    let angle = m::atan2(direction.cross(towards).len(), direction.dot(towards));
    let mut trace = Vec::with_capacity(160);
    let mut last: Option<Sample> = None;
    let flight = photon::trace(observer, angle, |s| {
        if last.is_none_or(|p| s.phi - p.phi >= 0.039 || (s.inverse - p.inverse).abs() >= 0.025) {
            trace.push(compact(s));
            last = Some(s);
        }
    })?;
    if last.is_none_or(|s| s.phi != flight.last.phi || s.inverse != flight.last.inverse) {
        trace.push(compact(flight.last));
    }
    Some(Reading {
        observer,
        angle,
        shadow,
        flight,
        trace,
    })
}
impl Reading {
    pub fn state(&self) -> &'static str {
        match self.flight.end {
            End::Horizon => "horizon",
            End::Infinity => "infinity",
            End::Unresolved => "open",
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::v3;
    const AXES: [V3; 3] = [V3::X, V3::Y, V3::Z];
    #[test]
    fn picking_follows_the_camera_and_the_apparent_rim() {
        let normal = v3(0., 0., -1.);
        for r in [1.01, 1.4, 1.5, 2., 6., 12., 53., 250., 1000.] {
            let a = photon::shadow(r).unwrap();
            for (da, side) in [(-1e-6, "horizon"), (1e-6, "infinity")] {
                let (s, c) = m::sincos(a + da);
                let axes = [v3(c, 0., s), V3::Y, v3(-s, 0., c)];
                let p = inspect(normal * r, 1., axes, [0., 0.]).unwrap();
                assert_eq!(p.state(), side);
                assert!((p.observer - r).abs() < 1e-10 && (p.angle - a - da).abs() < 1e-12);
                assert!((p.shadow - a).abs() < 1e-12);
                let [x, y] = p.trace.last().copied().unwrap();
                let radius = (x * x + y * y).sqrt();
                assert!((radius - if side == "horizon" { 0.25 } else { 1. }).abs() < 1e-5);
                assert!(p.trace.len() <= 1100);
                assert!(
                    p.trace
                        .iter()
                        .all(|[x, y]| (0.06249..1.0001).contains(&(x * x + y * y)))
                );
            }
        }
        for [x, y] in [[0., 0.], [0.4, -0.2], [-1.1, 0.7]] {
            let target = v3(x, y, -1.).norm() * 39.;
            let p = inspect(target, 0.5, AXES, [x, y]).unwrap();
            assert!(p.angle < 1e-12);
            assert_eq!(p.state(), "horizon");
        }
    }
    #[test]
    fn measured_ray_does_not_depend_on_scene_units() {
        let d = v3(0.1, -0.2, -10.);
        let at = [0.34, 0.22];
        let original = inspect(d, 0.9, AXES, at).unwrap();
        for k in [0.0001, 3., 1e7] {
            let copy = inspect(d * k, 0.9 * k, AXES, at).unwrap();
            assert_eq!(copy.state(), original.state());
            assert!((copy.angle - original.angle).abs() < 1e-12);
            assert!((copy.flight.last.phi - original.flight.last.phi).abs() < 1e-9);
        }
        for r in [0., -1., f64::INFINITY, f64::NAN, 12.] {
            assert!(inspect(d, r, AXES, at).is_none());
        }
    }
}
