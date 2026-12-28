//! Split specks into the scene copied through the lens and the foreground.
//! Specks are already relative to the eye. Keep the split in the ordinary
//! frame upload buffer. Additive points do not require depth sorting.
use super::{Hole, SpaceView, Speck, Stream, V3};

const STRIDE: usize = size_of::<Speck>();
type Run = (u32, u32);

pub(super) fn upload(stream: &mut Stream, v: &SpaceView, lens: bool) -> [Run; 2] {
    let Some(h) = v.hole.filter(|_| lens && !v.specks.is_empty()) else {
        return [(0, 0), (stream.push(v.specks), v.specks.len() as u32)];
    };
    let start = stream.push::<Speck>(&[]);
    stream.cpu.resize(start as usize + size_of_val(v.specks), 0);
    classify(
        &mut stream.cpu[start as usize..],
        start,
        v.specks,
        v.cam.eye,
        h,
    )
}

fn classify(out: &mut [u8], base: u32, points: &[Speck], eye: V3, hole: Hole) -> [Run; 2] {
    let toward = hole.pos - eye;
    let limit = toward.len2();
    let r2 = hole.horizon * hole.horizon;
    if limit <= r2 {
        return [(0, 0); 2];
    }
    let mut a = 0;
    let mut b = points.len();
    for q in points {
        let [x, y, z] = q.pos;
        let p = inf_core::v3(x as f64, y as f64, z as f64);
        if (p - toward).len2() <= r2 {
            continue;
        }
        // Signed distance from the plane perpendicular to the sightline
        // at the hole. An off-axis grain need not be behind the hole just
        // because its *distance to the eye* is greater.
        let at = if p.dot(toward) >= limit {
            a += 1;
            a - 1
        } else {
            b -= 1;
            b
        };
        out[at * STRIDE..(at + 1) * STRIDE].copy_from_slice(bytemuck::bytes_of(q));
    }
    [
        (base, a as u32),
        (base + (b * STRIDE) as u32, (points.len() - b) as u32),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::v3;
    #[test]
    fn a_moving_lens_splits_the_actual_upload_without_reordering_the_world() {
        let eye = v3(1e12, -1e12, 3e11);
        let hole = Hole {
            pos: eye + v3(3., 0., -4.),
            horizon: 1.,
            axis: V3::Y,
            glow: 0.,
        };
        let q = |id, p| Speck {
            pos: p,
            tint: [id, 0, 0, 255],
        };
        let p = [
            q(1, [0., 9., -2.]),
            q(2, [5., 0., -6.]),
            q(3, [3., 0., -4.2]),
            q(4, [1., 0., -3.]),
            q(5, [3., 8., -4.]),
        ];
        let mut bytes = [0u8; 5 * STRIDE];
        let batches = classify(&mut bytes, 32, &p, eye, hole);
        assert_eq!(batches, [(32, 2), (32 + 3 * STRIDE as u32, 2)]);
        let ids: Vec<_> = bytes
            .chunks_exact(STRIDE)
            .map(|chunk| bytemuck::pod_read_unaligned::<Speck>(chunk).tint[0])
            .collect();
        assert_eq!(ids, [2, 5, 0, 4, 1]);
        assert_eq!(classify(&mut bytes, 0, &p, hole.pos, hole), [(0, 0); 2]);
        assert_eq!(p[0].tint[0], 1);
    }
}
