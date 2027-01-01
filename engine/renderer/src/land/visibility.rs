//! Conservative rejection of a *loaded* patch. The exploration layer's
//! wider envelope is also used for trees, buildings and tasks that don't
//! have a mesh yet. This tighter test applies only to the triangles in
//! land.wgsl. Neither streaming decisions nor grass depend on this result.
use crate::deep::Cam;
use inf_core::{V3, v3};
use inf_universe::planet::Tile;

/// Relative to the same centre as the uploaded positions. Half-edges
/// rather than an inverse transform keep the per-frame test small.
#[derive(Clone, Copy)]
pub(super) struct Bounds {
    center: V3,
    half: [V3; 3],
    magnitude: f64,
}

pub(super) struct Frustum {
    planes: [V3; 5],
    margin: f64,
    displacement_pad: f64,
}

fn xyz(a: [f32; 4]) -> V3 {
    v3(a[0] as f64, a[1] as f64, a[2] as f64)
}

impl Bounds {
    pub(super) fn new(tile: &Tile) -> Self {
        Self::over(tile, &tile.verts)
    }
    pub(super) fn over<'a>(
        tile: &Tile,
        vertices: impl IntoIterator<Item = &'a inf_universe::planet::Vert>,
    ) -> Self {
        let up = tile.center.norm();
        // In planet::cube_dir, increasing u varies Z on the two X
        // faces, and X on the other four. Either sign gives the same box.
        let edge = if tile.id.face <= 1 { V3::Z } else { V3::X };
        let side = up.cross(edge).norm();
        let (right, side, up) = if side.len2() > 0.99 {
            (side.cross(up).norm(), side, up)
        } else {
            (V3::X, V3::Y, V3::Z)
        };
        let mut lo = V3::splat(f64::MAX);
        let mut hi = -lo;
        // All vertices, including the skirts used to cover LOD transitions
        // and the water vertices moved up to the surface at generation time.
        for v in vertices {
            let [x, y, z] = v.pos.map(f64::from);
            let q = v3(x, y, z);
            let p = v3(q.dot(right), q.dot(side), q.dot(up));
            lo = lo.min_v(p);
            hi = hi.max_v(p);
        }
        let middle = (hi + lo) * 0.5;
        let ext = (hi - lo) * 0.5;
        let center = right * middle.x + side * middle.y + up * middle.z;
        Self {
            center,
            half: [right * ext.x, side * ext.y, up * ext.z],
            magnitude: hi.abs().max_v(lo.abs()).len(),
        }
    }
}

impl Frustum {
    pub(super) fn new(cam: &Cam) -> Self {
        // Use the axes, slopes and rounded offset actually sent to WGSL.
        // project() has an infinite depth range; no arbitrary far plane.
        let forward = -xyz(cam.back);
        let (right, top) = (xyz(cam.right), xyz(cam.top));
        let (tx, ty) = (cam.right[3] as f64, cam.top[3] as f64);
        Self {
            planes: [
                forward,
                forward * tx + right,
                forward * tx - right,
                forward * ty + top,
                forward * ty - top,
            ],
            // Allow for f32 add, dot, divide and multiply in projection,
            // including cancellation when the camera is inside a patch.
            margin: (1. + tx.max(ty)) * 32. * f32::EPSILON as f64,
            displacement_pad: 0.,
        }
    }

    /// Tide shifts the vertices after the static bounds were computed.
    /// The support of a displacement ball on a clip normal n is r |n|.
    pub(super) fn displaced(mut self, amplitude: f64) -> Self {
        if amplitude > 0. {
            let largest = self
                .planes
                .iter()
                .map(|n| n.len2())
                .fold(0., f64::max)
                .sqrt();
            self.displacement_pad = largest * (amplitude * 1.0001 + 0.002);
        }
        self
    }

    /// Reject only when one clip plane excludes the entire convex box.
    /// A triangle can span the viewport without any vertex inside it.
    pub(super) fn misses(&self, b: &Bounds, offset: [f32; 4]) -> bool {
        let shift = xyz(offset);
        let center = b.center + shift;
        let scale = shift.abs().dot(V3::splat(1.)) + b.magnitude + 1.;
        let pad = self.margin * scale + self.displacement_pad;
        let [x, y, z] = b.half;
        self.planes
            .iter()
            .any(|n| n.dot(center) + n.dot(x).abs() + n.dot(y).abs() + n.dot(z).abs() < -pad)
    }
}

#[cfg(test)]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod images;
