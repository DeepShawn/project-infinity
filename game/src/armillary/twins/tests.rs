use super::*;
use crate::armillary::{dot, spin::Spin};

#[test]
fn signed_permutations_and_link_cubes() {
    let s = chart();
    let mut directed = 0;
    for h in 0..PORTS {
        let c = Course::new(h).unwrap();
        let mut codes = 0;
        for q in ports(c.neighbours()) {
            directed += 1;
            let [a, b, d] = c.corner(q).unwrap();
            assert!(a.abs() == 1 && b.abs() == 1 && d.abs() == 1);
            codes |= 1 << (4 * (a > 0) as i32 + 2 * (b > 0) as i32 + (d > 0) as i32);
            let reflection = c.opposite(q).unwrap();
            assert_ne!(reflection, q);
            assert_eq!(c.opposite(reflection), Some(q));
            for i in 0..4 {
                assert_eq!(
                    s.vertices[q][i] + s.vertices[reflection][i],
                    s.vertices[h][i]
                );
            }
            for r in ports(c.neighbours()) {
                let p = c.corner(r).unwrap();
                assert_eq!(
                    s.linked(q, r),
                    [a, b, d].iter().zip(p).filter(|(v, w)| **v != *w).count() == 1
                );
            }
        }
        assert_eq!(codes, 255);
        for i in 0..PORTS {
            let v = usize::from(frame(h).local[i]);
            assert_eq!(usize::from(frame(h).world[v]), i);
            for j in 0..PORTS {
                let w = usize::from(frame(h).local[j]);
                assert_eq!(
                    dot(s.vertices[i], s.vertices[j]),
                    dot(s.vertices[v], s.vertices[w])
                );
            }
        }
    }
    assert_eq!(directed, 192);
}

fn triangles(c: Course) -> Vec<Course> {
    let mut res = Vec::new();
    for a in ports(c.choices()) {
        let first = c.step(a).unwrap();
        assert_eq!(first.here(), a);
        assert_eq!(first.undo(), Some(c));
        assert!(first.choices() != 0);
        for b in ports(first.choices()) {
            let second = first.step(b).unwrap();
            assert_eq!(second.choices(), 1 << c.home());
            let last = second.step(c.home()).unwrap();
            for step in c.count()..last.count() {
                let turn = last.prefix(step).unwrap();
                for next in 0..PORTS {
                    assert_eq!(turn.step(next).is_some(), turn.choices() & (1 << next) != 0);
                }
            }
            res.push(last);
        }
    }
    res
}

#[test]
fn every_triangle_has_one_other_way_home() {
    let mut total = 0;
    let mut invitations = std::collections::BTreeSet::new();
    let mut near = 180.0_f64;
    for h in 0..PORTS {
        let start = Course::new(h).unwrap();
        assert_eq!(Course::read(&start.card()), Some(start));
        let paths = triangles(start);
        assert_eq!(paths.len(), 24);
        for first in paths {
            assert!(invitations.insert(first.card().to_code()));
            assert!(!first.solved());
            assert_eq!(first.blocked().count_ones(), 2);
            assert_eq!(first.choices().count_ones(), 6);
            let endings = triangles(first);
            assert_eq!(endings.len(), 14);
            let mut found = 0;
            for end in endings {
                total += 1;
                assert_eq!(end.prefix(3), Some(first));
                assert_eq!(end.choices(), 0);
                assert_eq!(end.here(), h);
                assert_eq!(end.solved(), Spin::lift(end.route()).raw() == [54, 0, 0, 0]);
                let p = Course::read(&end.card()).unwrap();
                if end.solved() {
                    found += 1;
                    assert_eq!(p, end);
                    for i in 3..6 {
                        assert_eq!(end.prefix(i).unwrap().clue(), end.stop(i + 1));
                    }
                } else {
                    assert_eq!(p, first);
                    assert_eq!(end.prefix(5).unwrap().clue(), None);
                    near = near.min(end.route().angle());
                }
            }
            assert_eq!(found, 1);
        }
    }
    assert_eq!(invitations.len(), 576);
    assert_eq!(total, 8064);
    assert!(near > 0.1);
    println!("Closest missed turn {near} · {total} complete journeys");
}

#[test]
fn only_replayable_responses() {
    let mut c = Course::default();
    assert_eq!(c.here(), 0);
    println!("lesson {}", c.card().to_code());
    for p in [2, 12, 1, 15, 22, 1] {
        c = c.step(p - 1).unwrap();
        if c.count() == 3 {
            println!("invite {}", c.card().to_code());
        }
    }
    assert!(c.solved());
    println!("reply {}", c.card().to_code());
    let valid = c.card();
    for i in 0..6 {
        for value in 0..=255 {
            let mut s = valid.clone();
            s.chunks[0].1[i] = value;
            if let Some(replayed) = Course::read(&s) {
                assert!(replayed.solved());
                assert_eq!(replayed.card().encode(), s.encode());
            }
        }
    }
    for piece in [
        &[1, 0, 11, 1, 1, 11][..],
        &[1, 0, 1],
        &[1, 0, 1, 11, 14],
        &[1, 0, 1, 11, 0, 22],
        &[1, 0, 1, 11, 11, 1],
        &[1, 0, 0, 0],
        &[],
        &[1, 0, 1, 11, 14, 21, 0],
    ] {
        let mut s = valid.clone();
        s.chunks[0].1 = piece.to_vec();
        assert!(Course::read(&s).is_none());
    }
    let mut s = valid.clone();
    s.chunks.push(s.chunks[0].clone());
    assert!(Course::read(&s).is_none());
    assert!(Course::new(usize::MAX).is_none());
    assert_eq!(c.corner(usize::MAX), None);
    assert_eq!(c.step(usize::MAX), None);
    assert_eq!(c.stop(usize::MAX), None);
}
