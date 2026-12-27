use super::*;
use inf_universe::{rules::Rules, system::System};

fn sample(start: u64, g: f64) -> (u64, Fauna) {
    let s = (start..start + 10000)
        .find_map(|k| {
            let s = System::new(k, &Rules::home());
            let garden = s.garden()?;
            Some(s.planets[garden].land.clone())
        })
        .unwrap();
    (s.seed, Fauna::of(&s, g, &[]))
}

#[test]
fn one_real_world_reproduces_every_winner_and_each_transmission() {
    let (seed, f) = sample(0, 1.);
    assert!(Origin::at(seed, &f, ROLES.len()).is_none());
    for kind in 0..ROLES.len() {
        let start = Origin::at(seed, &f, kind).unwrap();
        let start_again = Origin::from_bytes(&start.to_bytes()).unwrap();
        let family = start_again.follow();
        assert_eq!(start, start_again);
        assert!(family.confirms(seed, &f));
        assert!(!family.confirms(seed.wrapping_add(1), &f));
        let bytes = family.to_bytes();
        assert!(bytes.len() < 180 * 1024);
        let copy = Family::from_bytes(&bytes).unwrap();
        assert_eq!(family, copy);
        let mut copied = 0;
        let mut both = 0;
        let mut changes = 0;
        for t in (0..AGES).rev() {
            let row = &family.rows[t];
            for part in 0..GENES {
                let now = family.at(t, part).unwrap();
                if t == AGES - 1 {
                    assert_eq!(now.body, f.kinds[kind].gene)
                }
                if t == 0 {
                    assert!(!now.changed);
                    continue;
                }
                let p = family.at(t - 1, part).unwrap();
                let link = row.links[now.slot as usize];
                assert_eq!(
                    p.slot,
                    if link.second & (1 << part) == 0 {
                        link.a
                    } else {
                        link.b
                    }
                );
                assert_eq!(now.changed, now.body.0[part] != p.body.0[part]);
                if now.changed {
                    changes += 1
                }
            }
            if t == 0 {
                continue;
            }
            for (k, link) in row.links.iter().enumerate() {
                if k < 3 {
                    assert_eq!(family.rows[t - 1].bodies[link.a as usize], row.bodies[k]);
                    assert_eq!(link.a, link.b);
                    copied += 1;
                }
                if link.a != link.b && link.second != 0 {
                    both += 1;
                }
            }
        }
        assert_eq!(copied, 3 * (AGES - 1));
        assert!(both > 100 && changes > 0);
        assert!(family.at(AGES, 0).is_none() && family.at(0, GENES).is_none());
        println!(
            "host={seed} role={kind} bytes={} edits={changes} crosses={both}",
            bytes.len()
        );
    }
}

#[test]
fn first_reunion_is_symmetric_and_does_not_cross_missing_generations() {
    let (seed, f) = sample(111, 0.8);
    let mut family = Origin::at(seed, &f, 1).unwrap().follow();
    for row in &mut family.trail {
        row[0] = 3;
        row[1] = 3;
    }
    assert_eq!(family.junction(0, 1), None);
    assert_eq!(family.junction(0, 0), None);
    assert_eq!(family.junction(0, GENES), None);
    for row in &mut family.trail[..40] {
        row[1] = 8;
    }
    assert_eq!(family.junction(1, 0), None);
    family.trail[7][1] = 3;
    family.trail[16][1] = 3;
    assert_eq!(
        family.junction(0, 1),
        Some(Junction {
            together: 16,
            apart: 39
        })
    );
    assert_eq!(family.junction(1, 0), family.junction(0, 1));
}

#[test]
fn malformed_worker_messages_stop_before_following_a_slot() {
    let (seed, f) = sample(12, 1.4);
    let start = Origin::at(seed, &f, 2).unwrap();
    let family = start.follow();
    let n = start.to_bytes().len();
    let bytes = family.to_bytes();
    for length in [0, n, bytes.len() / 2, bytes.len() - 1] {
        assert!(Family::from_bytes(&bytes[..length]).is_err());
    }
    let mut bad = family.clone();
    bad.rows[17].links[3].a = FOLK as u8;
    assert!(Family::from_bytes(&bad.to_bytes()).is_err());
    let mut bad = family.clone();
    bad.rows[32].links[21].second = 1 << GENES;
    assert!(Family::from_bytes(&bad.to_bytes()).is_err());
    let mut bad = bytes;
    bad[n] = 255;
    assert!(Family::from_bytes(&bad).is_err());
    let mut bad = start;
    bad.world.temp = f64::NAN;
    assert!(Origin::from_bytes(&bad.to_bytes()).is_err());
}

#[test]
fn count_playable_pairs_on_multiple_planets() {
    let mut offers = 0;
    let mut branches = 0;
    let mut unranked = 0;
    let mut longest = 0;
    let mut best = 0;
    for (i, g) in [0.33, 0.6, 1., 1.8, 2.5].into_iter().enumerate() {
        let (seed, f) = sample((i * 500) as u64, g);
        for kind in 0..ROLES.len() {
            let family = Origin::at(seed, &f, kind).unwrap().follow();
            assert!(family.confirms(seed, &f));
            let mut count = 0;
            for a in 0..GENES {
                for b in 0..a {
                    let Some(j) = family.junction(a, b) else {
                        continue;
                    };
                    let middle = family.at(j.together, a).unwrap();
                    assert_eq!(middle.slot, family.at(j.together, b).unwrap().slot);
                    if !middle.winner {
                        unranked += 1
                    }
                    let span = j.apart - j.together;
                    longest = longest.max(span);
                    if span >= 3 && j.together > 0 {
                        count += 1
                    }
                }
            }
            branches += 1;
            offers += usize::from(count > 0);
            best = best.max(count);
            println!("{seed} g={g} kind={kind} choices={count}");
        }
    }
    println!(
        "branches={branches} offers={offers} non-champions={unranked} longest={longest} max-choices={best}"
    );
    assert!(offers > 0 && unranked > 0);
}
