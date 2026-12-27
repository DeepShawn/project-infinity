use super::*;
use inf_core::V3;
use inf_dimension::fit::contact;

/// Independent construction: intersect each real 4D edge with the observer,
/// including vertices on the plane and edges wholly inside it.
fn crossing(body: &Polytope, q: Pose, h: &Hyperplane) -> Vec<V3> {
    let t = orient(q);
    let vertices: Vec<_> = body.verts.iter().map(|&v| t.point(v)).collect();
    let mut corners = Vec::new();
    for &v in &vertices {
        if h.depth(v).abs() < 1e-9 {
            corners.push(h.project(v));
        }
    }
    for &[i, j] in &body.edges {
        let (a, b) = (vertices[i as usize], vertices[j as usize]);
        let (x, y) = (h.depth(a), h.depth(b));
        if x.min(y) < -1e-9 && x.max(y) > 1e-9 {
            corners.push(h.project(a.lerp(b, x / (x - y))));
        }
    }
    corners
}
#[test]
fn every_pose_checked_against_4d_edges() {
    let mut total = 0;
    for k in STONES {
        let body = Polytope::new(k);
        for pose in poses() {
            let piece = Cast::cut(&body, pose);
            assert!(piece.matches(&piece), "{k:?} {pose:?}");
            for (h, sec) in planes(&body).iter().zip(&piece.0) {
                assert!(sec.volume() > 0.0);
                let points = crossing(&body, pose, h);
                let covers =
                    |a: &[V3], b: &[V3]| a.iter().all(|&x| b.iter().any(|&y| (x - y).len() < 1e-7));
                assert!(
                    covers(&sec.verts, &points) && covers(&points, &sec.verts),
                    "{k:?} {pose:?} {} {} {}",
                    h.origin.w,
                    sec.verts.len(),
                    points.len()
                );
                total += 1;
            }
        }
    }
    assert_eq!(total, 4116);
}
#[test]
fn same_middle_but_different_ends() {
    let body = Polytope::new(Kind::Cell8);
    let a = Cast::cut(&body, [2, 0, 0]);
    let b = Cast::cut(&body, [-2, 0, 0]);
    let c = a.fit(&b).unwrap();
    println!("opposite slants {:?}", c.map(|f| f.distance));
    assert!(c[1].distance < 1e-10);
    // In the XW plane intersect the tilted square with a horizontal line.
    // The two sections are mirror images. Their offset is xmin + xmax.
    let (cos, sin) = (3.0f64.sqrt() / 2., 0.5);
    for i in [0, 2] {
        let w = planes(&body)[i].origin.w.abs();
        let expected = ((0.5 - w * sin) / cos + (w * cos - 0.5) / sin).abs();
        assert!(expected > 0.04 && (c[i].distance - expected).abs() < 1e-10);
    }
    assert!(!a.matches(&b));
}
#[test]
fn symmetry_is_a_solution() {
    let body = Polytope::new(Kind::Cell8);
    let a = Cast::cut(&body, [3, 1, 2]);
    let b = Cast::cut(&body, [-3, 1, 2]);
    for i in 0..3 {
        assert!(contact(&a.0[i], &b.0[i]).unwrap().distance < 1e-10);
    }
    assert!(a.matches(&b));
}
