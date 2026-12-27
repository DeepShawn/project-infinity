//! Convex press fitting of two solid cross-sections in the same frame.
//! The witness measures how far a corner crosses one supporting plane.
//! This is a containment test, not a Euclidean distance to the nearest edge.
use crate::Section;
use inf_core::V3;

#[derive(Debug, Clone, Copy, Default)]
pub struct Contact {
    pub corner: V3,
    pub foot: V3,
    pub distance: f64,
    /// True for a missing piece of the second solid rather than an overhang.
    pub missing: bool,
}

fn probe(a: &Section, b: &Section, missing: bool, best: &mut Contact) -> Option<()> {
    if a.verts.len() < 4 || b.faces.len() < 4 {
        return None;
    }
    for face in &b.faces {
        let n = face.normal;
        if !n.len2().is_finite() || (n.len2() - 1.).abs() > 1e-6 {
            return None;
        }
        let plane = b.verts.get(face.start as usize)?.dot(n);
        for &corner in &a.verts {
            let distance = corner.dot(n) - plane;
            if !distance.is_finite() {
                return None;
            }
            if distance > best.distance {
                *best = Contact {
                    corner,
                    foot: corner - n * distance,
                    distance,
                    missing,
                };
            }
        }
    }
    Some(())
}

/// Both inputs must be closed, convex, full-dimensional sections with
/// outward unit normals. Containment in one direction alone permits a
/// smaller piece to pass. Check the opposite inclusion as well.
pub fn contact(piece: &Section, mould: &Section) -> Option<Contact> {
    let mut out = Contact::default();
    probe(piece, mould, false, &mut out)?;
    probe(mould, piece, true, &mut out)?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use crate::{Hyperplane, Kind, Polytope, Section, fit::contact};
    use inf_core::{Sim4, V4};

    fn cube(scale: f64, offset: f64) -> Section {
        let mut out = Section::default();
        let a = Sim4 {
            s: scale,
            t: V4::X * offset,
            ..Sim4::ID
        };
        assert!(Polytope::new(Kind::Cell8).section(&Hyperplane::at_w(0.), &a, &mut out));
        out
    }
    #[test]
    fn cutting_through_four_vertices_does_not_split_straight_edges() {
        let cut = Hyperplane::at_w(0.);
        let rotation = inf_core::Rot4::plane(2, 3, -inf_core::m::TAU / 24.);
        let mut oct = Section::default();
        let t = Sim4 {
            r: rotation.mat(),
            ..Sim4::ID
        };
        assert!(Polytope::new(Kind::Cell16).section(&cut, &t, &mut oct));
        let signature = oct.signature();
        assert_eq!(
            (signature.corners, signature.faces, oct.verts.len()),
            (6, 8, 24),
            "{signature:?}"
        );
    }
    #[test]
    fn a_smaller_piece_is_not_a_fit() {
        let large = cube(1., 0.);
        let small = cube(0.7, 0.);
        let p = contact(&small, &large).unwrap();
        assert!(p.missing && (p.distance - 0.15).abs() < 1e-10);
        let q = contact(&large, &small).unwrap();
        assert!(!q.missing && (p.distance - q.distance).abs() < 1e-12);
        assert!(contact(&small, &small).unwrap().distance < 1e-10);
        assert!(contact(&small, &Section::default()).is_none());
    }
    #[test]
    fn equal_volume_does_not_hide_a_sideways_slip() {
        let a = cube(1., 0.23);
        let b = cube(1., 0.);
        assert!((a.volume() - b.volume()).abs() < 1e-8);
        let hit = contact(&a, &b).unwrap();
        assert!((hit.distance - 0.23).abs() < 1e-12);
        assert!(((hit.corner - hit.foot).len() - 0.23).abs() < 1e-12);
    }
}
