//! A cast in the mail. Each of three solids is measured from thirteen
//! directions and their opposites. The envelope has no pose, turn log,
//! solution, or writable mesh.
use super::{Cast, Pose, STONES, orient, planes, poses};
use inf_core::{
    Codec, DecodeError, Reader, V3, Writer,
    save::{Kind, Save},
    v3,
};
use inf_dimension::Polytope;

pub const KEY: &[u8; 4] = b"CAST";
const EDITION: u8 = 1;
type Print = [u8; 26];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    edition: u8,
    stone: u8,
    prints: [Print; 3],
}
// Support distances fill the entire byte. Use a fixed-width field here
// instead of the integer codec's variable-width representation.
impl Codec for Card {
    fn enc(&self, w: &mut Writer) {
        w.u8(self.edition);
        w.u8(self.stone);
        for &v in self.prints.iter().flatten() {
            w.u8(v);
        }
    }
    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        let edition = r.u8()?;
        let stone = r.u8()?;
        let mut prints = [[0; 26]; 3];
        for p in &mut prints {
            p.copy_from_slice(r.take(26)?);
        }
        Ok(Self {
            edition,
            stone,
            prints,
        })
    }
}

fn axes() -> [V3; 13] {
    [
        V3::X,
        V3::Y,
        V3::Z,
        v3(1., 1., 0.),
        v3(1., -1., 0.),
        v3(1., 0., 1.),
        v3(1., 0., -1.),
        v3(0., 1., 1.),
        v3(0., 1., -1.),
        v3(1., 1., 1.),
        v3(1., 1., -1.),
        v3(1., -1., 1.),
        v3(1., -1., -1.),
    ]
    .map(V3::norm)
}

fn measure(verts: &[V3], directions: &[V3; 13]) -> Print {
    let mut out = [0; 26];
    for (pair, &n) in out.chunks_exact_mut(2).zip(directions) {
        let (mut lo, mut hi) = (0.0f64, 0.0f64);
        for &v in verts {
            let t = n.dot(v);
            lo = lo.max(-t);
            hi = hi.max(t);
        }
        let unit = |x: f64| (x * 251.372).round() as u8;
        pair[0] = unit(lo);
        pair[1] = unit(hi);
    }
    out
}

/// Fast feasibility filter. Blanks are sliced along their edges, without
/// building faces. Only the candidates matching all stamps need a full cut.
fn agrees(body: &Polytope, q: Pose, goal: &[Print; 3], directions: &[V3; 13]) -> bool {
    let t = orient(q);
    let mut v = [inf_core::V4::ZERO; 24];
    if body.verts.len() > v.len() {
        return false;
    }
    for (out, &source) in v.iter_mut().zip(&body.verts) {
        *out = t.point(source);
    }
    let mut points = Vec::with_capacity(body.edges.len());
    for (h, expected) in planes(body).iter().zip(goal) {
        points.clear();
        let w = h.origin.w;
        for &corner in &v[..body.verts.len()] {
            if (corner.w - w).abs() < 1e-9 {
                points.push(corner.xyz())
            }
        }
        for &[i, j] in &body.edges {
            let (a, b) = (v[i as usize], v[j as usize]);
            let (x, y) = (a.w - w, b.w - w);
            if x.min(y) < -1e-9 && x.max(y) > 1e-9 {
                points.push(a.lerp(b, x / (x - y)).xyz())
            }
        }
        if &measure(&points, directions) != expected {
            return false;
        }
    }
    true
}

impl Card {
    pub fn capture(body: &Polytope, piece: &Cast) -> Option<Self> {
        let stone = STONES.iter().position(|&k| k == body.kind)? as u8;
        let directions = axes();
        let prints = std::array::from_fn(|i| measure(&piece.0[i].verts, &directions));
        Some(Self {
            edition: EDITION,
            stone,
            prints,
        })
    }
    /// Choose the nearest legal solution to a precise solid, recomputing
    /// it from the measurements without consulting the sender's rotation.
    pub(super) fn nearest(
        &self,
        body: &Polytope,
        goal: &Cast,
        current: Pose,
        dials: usize,
    ) -> Option<Pose> {
        let directions = axes();
        poses()
            .filter(|q| q[dials..].iter().all(|&t| t == 0))
            .filter(|&q| {
                agrees(body, q, &self.prints, &directions) && Cast::cut(body, q).matches(goal)
            })
            .min_by_key(|q| (0..3).map(|i| q[i].abs_diff(current[i])).sum::<u8>())
    }
    pub fn save(&self) -> Save {
        let mut s = Save::new(Kind::Chamber);
        s.put(KEY, self);
        s
    }
    pub fn read(s: &Save) -> Option<(Polytope, Cast)> {
        if s.kind != Kind::Chamber || s.chunks.len() != 1 || s.raw(KEY)?.len() != 80 {
            return None;
        }
        let card = s.get::<Self>(KEY).ok()??;
        if card.edition != EDITION || card.save() != *s {
            return None;
        }
        let body = Polytope::new(*STONES.get(usize::from(card.stone))?);
        let directions = axes();
        let cut = poses().find_map(|q| {
            if !agrees(&body, q, &card.prints, &directions) {
                return None;
            }
            let cut = Cast::cut(&body, q);
            (Self::capture(&body, &cut)? == card).then_some(cut)
        })?;
        Some((body, cut))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_dimension::Kind as Shape;
    use std::collections::BTreeMap;

    #[test]
    fn no_wrong_mould_can_open_the_letter() {
        let mut distinct = 0;
        let dirs = axes();
        for k in STONES {
            let body = Polytope::new(k);
            let mut seen = BTreeMap::<_, (Pose, Cast)>::new();
            for pose in poses() {
                let cut = Cast::cut(&body, pose);
                let card = Card::capture(&body, &cut).unwrap();
                assert!(
                    agrees(&body, pose, &card.prints, &dirs),
                    "{k:?} {pose:?} edge mismatch"
                );
                if let Some((previous, other)) = seen.get(&card.prints) {
                    assert!(
                        cut.matches(other),
                        "{k:?} different geometry {previous:?}, {pose:?} shares one cast"
                    );
                } else {
                    seen.insert(card.prints, (pose, cut));
                }
            }
            println!("{k:?}: {} distinct impressions", seen.len());
            distinct += seen.len()
        }
        assert_eq!(distinct, 1_201);
    }
    #[test]
    fn import_reconstructs_the_solids_without_an_angle_or_a_mesh() {
        for k in STONES {
            let b = Polytope::new(k);
            let piece = Cast::cut(&b, [2, 1, -1]);
            let card = Card::capture(&b, &piece).unwrap();
            let wire = card.save().encode();
            assert!(wire.len() < 128);
            let s = Save::bounded(&wire, &[], 128).unwrap();
            assert_eq!(s.raw(KEY).unwrap().len(), 80);
            let (body, other) = Card::read(&s).unwrap();
            assert_eq!(body.kind, k);
            assert!(piece.matches(&other));
        }
    }
    #[test]
    fn impossible_or_noncanonical_impressions_are_refused() {
        let b = Polytope::new(Shape::Cell24);
        let valid = Card::capture(&b, &Cast::cut(&b, [2, 0, 1])).unwrap();
        let mut impossible = valid;
        impossible.prints[2][1] = 0;
        assert!(Card::read(&impossible.save()).is_none());
        assert!(Card::read(&Card { stone: 4, ..valid }.save()).is_none());
        assert!(
            Card::read(
                &Card {
                    edition: 0,
                    ..valid
                }
                .save()
            )
            .is_none()
        );
        let mut extra = valid.save();
        extra.put(b"TURN", &[0u8; 3]);
        assert!(Card::read(&extra).is_none());
    }
}
