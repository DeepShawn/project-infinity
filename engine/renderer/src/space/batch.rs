//! Runs in the sorted draw stream. A ring is an extra draw *after* its
//! planet. A caller passes only one side of a scene-copy barrier at a time.
pub(super) const STRIDE: u32 = 96;
pub(super) type Item = (bool, u32, bool);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Run {
    pub star: bool,
    pub offset: u32,
    pub count: u32,
    pub ring: Option<u32>,
}

pub(super) fn runs(mut items: &[Item], combine: bool) -> impl Iterator<Item = Run> + '_ {
    std::iter::from_fn(move || {
        let &(star, offset, mut ring) = items.first()?;
        let mut last = offset;
        let mut n = 1usize;
        while combine && !ring {
            let Some(&(kind, at, has_ring)) = items.get(n) else {
                break;
            };
            if star != kind || last.checked_add(STRIDE) != Some(at) {
                break;
            }
            n += 1;
            last = at;
            ring = has_ring;
        }
        items = &items[n..];
        Some(Run {
            star,
            offset,
            count: n as u32,
            ring: ring.then_some(last),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    // The reference emits a textured quad (0 or 1) and possibly a ring
    // (2). Code 3 is the shader that samples all preceding colour.
    fn check(v: &[Item], cut: usize) {
        let mut old = Vec::with_capacity(13);
        for &(star, at, ring) in &v[..cut] {
            old.push((u8::from(star), at));
            if ring {
                old.push((2, at));
            }
        }
        old.push((3, 0));
        for &(star, at, ring) in &v[cut..] {
            old.push((u8::from(star), at));
            if ring {
                old.push((2, at));
            }
        }
        for combine in [false, true] {
            let mut new = vec![];
            let mut draws = 0;
            for (i, part) in [&v[..cut], &v[cut..]].into_iter().enumerate() {
                if i == 1 {
                    new.push((3, 0));
                    draws += 1;
                }
                for run in runs(part, combine) {
                    assert!(run.count > 0);
                    for j in 0..run.count {
                        new.push((u8::from(run.star), run.offset + j * STRIDE));
                    }
                    draws += 1;
                    if let Some(at) = run.ring {
                        new.push((2, at));
                        draws += 1;
                    }
                }
            }
            assert_eq!(new, old, "input {v:?} barrier {cut}");
            assert!(draws <= old.len());
            if !combine {
                assert_eq!(draws, old.len());
            }
        }
    }
    #[test]
    fn all_short_orders_and_every_possible_lens_split() {
        let mut cases = 0;
        for len in 0..=6 {
            for mut code in 0..5usize.pow(len) {
                let mut offset = 16;
                let mut v = vec![];
                for _ in 0..len {
                    let flag = code % 5;
                    if flag == 4 {
                        offset += 32;
                    }
                    v.push((matches!(flag, 2 | 3), offset, matches!(flag, 1 | 3)));
                    code /= 5;
                    offset += STRIDE;
                }
                for cut in 0..=v.len() {
                    check(&v, cut);
                    cases += 1;
                }
            }
        }
        eprintln!("checked {cases} full painter orders");
        assert_eq!(cases, 131836);
    }
    #[test]
    fn no_address_wrap_or_noncontiguous_instance_is_combined() {
        let row = [
            (true, u32::MAX - 95, false),
            (true, 0, false),
            (true, 0, false),
            (true, 97, false),
        ];
        assert_eq!(runs(&row, true).count(), 4);
        for k in 0..=row.len() {
            check(&row, k);
        }
    }
    #[test]
    fn dense_clusters_and_rings_end_exactly_at_the_last_instance() {
        let v = (0..500)
            .map(|i| (false, 64 + i * STRIDE, i == 200 || i == 210))
            .collect::<Vec<_>>();
        let got = runs(&v, true).collect::<Vec<_>>();
        assert_eq!(
            got.iter().map(|r| r.count).collect::<Vec<_>>(),
            [201, 10, 289]
        );
        assert_eq!(got[0].ring, Some(64 + 200 * STRIDE));
        assert_eq!(got[1].ring, Some(64 + 210 * STRIDE));
        assert_eq!(got[2].ring, None);
        for k in 0..=v.len() {
            check(&v, k);
        }
    }
}
