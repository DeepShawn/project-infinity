//! Cold starts without a display clock. One round is one chance to
//! refill the same 16 slots; it is not a time or a device measurement.
use super::*;
use inf_core::{Rng, v3};
use inf_universe::planet::{Air, Climate};

#[derive(Debug, Default)]
struct Result {
    sky: usize,
    local: usize,
    settled: usize,
    tiles: usize,
    draw: Vec<TileId>,
}
struct Site<'a> {
    land: &'a Land,
    eye: V3,
    floor: f64,
    look: V3,
    fine: f64,
}
impl Site<'_> {
    fn at(&self, cache: &HashSet<TileId>, ahead: bool) -> Choice {
        plan(
            self.land,
            self.eye,
            self.floor,
            self.look,
            self.fine,
            &|t| cache.contains(&t),
            ahead,
        )
    }
    fn trace(&self, ahead: bool, accept: usize) -> Result {
        let mut ready = HashSet::new();
        let mut live = Vec::new();
        let mut result = Result::default();
        let mut seen = false;
        let mut local = false;
        for n in 0..1200 {
            let c = self.at(&ready, ahead);
            if ahead {
                let basic = self.at(&ready, false);
                assert_eq!(
                    c.solid(),
                    basic.solid(),
                    "no earlier reveal with the same cache"
                );
                assert_eq!(
                    c.draw, basic.draw,
                    "a missing sibling can never expose new geometry"
                );
            }
            if !seen && !c.draw.is_empty() {
                result.sky = n;
                seen = true;
            }
            if !local && c.solid() {
                result.local = n;
                local = true;
            }
            if c.want.is_empty() && live.is_empty() {
                result.settled = n;
                result.tiles = ready.len();
                result.draw = c.draw;
                return result;
            }
            for (_, t) in c.want {
                if live.len() >= IN_FLIGHT {
                    break;
                }
                assert!(!ready.contains(&t));
                if !live.contains(&t) {
                    live.push(t)
                }
            }
            // Late batches can arrive ahead of earlier ones.
            if accept < 16 && !live.is_empty() {
                live.reverse();
            }
            for t in live.drain(..accept.min(live.len())) {
                assert!(ready.insert(t));
            }
        }
        panic!("terrain never settled")
    }
}

fn planet() -> Land {
    let mut r = Rng::new(3);
    Land::new(
        3,
        "试".into(),
        Climate::Rock,
        5.0e6,
        250.,
        0.2,
        Air::new(Climate::Rock, 0., 250., &mut r),
    )
}

#[test]
fn sibling_prefetch_does_not_change_the_planet() {
    let world = planet();
    let mut rounds = [0; 2];
    for (i, dir) in [
        V3::Z,
        v3(1., 1., 1.).norm(),
        v3(-0.41, 0.83, 0.421).norm(),
        v3(0.13, -0.17, 1.).norm(),
    ]
    .into_iter()
    .enumerate()
    {
        let floor = [0., 0., 765., 233.][i];
        for fine in [1.05, 0.85, 0.62, 0.42] {
            let site = Site {
                land: &world,
                eye: dir * (world.radius + floor + 1.75),
                floor,
                look: frame(dir)[2],
                fine,
            };
            let [a, b] = [false, true].map(|flag| site.trace(flag, 16));
            eprintln!(
                "eye {i} quality {fine} first {}/{} local {}/{} all {}/{} count {}/{}",
                a.sky, b.sky, a.local, b.local, a.settled, b.settled, a.tiles, b.tiles
            );
            assert_eq!(a.draw, b.draw);
            assert!(b.sky <= a.sky);
            assert!(b.local <= a.local);
            assert!(b.settled <= a.settled);
            assert!(b.tiles <= a.tiles);
            rounds[0] += a.local;
            rounds[1] += b.local;
        }
    }
    assert!(rounds[1] < rounds[0]);
}
#[test]
fn out_of_order_deliveries_cannot_leave_a_gap() {
    let world = planet();
    let site = Site {
        land: &world,
        eye: V3::Z * (world.radius + 2.),
        floor: 0.,
        look: V3::Y,
        fine: 1.05,
    };
    let reference = site.trace(false, 16);
    let reverse = site.trace(true, 3);
    assert_eq!(reverse.draw, reference.draw);
    assert!(reverse.tiles <= reference.tiles);
}

#[test]
fn approaching_from_orbit_keeps_the_old_request_order() {
    let l = planet();
    for dir in [V3::X, v3(1., 1., 1.).norm()] {
        for alt in [4100., 12_000., 100_000., l.radius] {
            let site = Site {
                land: &l,
                eye: dir * (l.radius + alt),
                floor: 0.,
                look: -dir,
                fine: 0.42,
            };
            let mut cache = HashSet::new();
            for _ in 0..8 {
                let cold = site.at(&cache, false);
                let warm = site.at(&cache, true);
                assert_eq!(cold.draw, warm.draw);
                assert_eq!(cold.want, warm.want);
                cache.extend(cold.want.into_iter().map(|(_, t)| t).take(IN_FLIGHT));
            }
        }
    }
}

#[test]
fn walking_turning_and_missing_batches_keep_the_same_coverage() {
    let l = planet();
    let mut cache = HashSet::new();
    let mut live = Vec::new();
    let mut mismatched = 0;
    let mut on_foot = 0;
    let mut previous = HashSet::new();
    let mut extra = 0;
    let mut used = 0;
    // Cross the junction of three cube faces, change tier while the
    // camera turns, and deliver only part of each queue in reverse.
    for i in 0..320 {
        let offset = (i as f64 - 160.) * 0.93 / l.radius;
        let dir = v3(1. + offset, 1. - offset * 0.6, 1.).norm();
        let floor = 260. + i as f64 * 0.15;
        let basis = frame(dir);
        let angle = i as f64 * 0.032;
        let (s, c) = (m::sin(angle), m::cos(angle));
        let site = Site {
            land: &l,
            eye: dir * (l.radius + floor + 1.72),
            floor,
            look: (basis[2] * c + basis[0] * s - dir * 0.03).norm(),
            fine: [1.05, 0.62, 0.85, 0.42][i / 80],
        };
        let cold = site.at(&cache, false);
        let warm = site.at(&cache, true);
        assert_eq!(cold.draw, warm.draw);
        assert_eq!(cold.solid(), warm.solid());
        if warm.solid() {
            on_foot += 1;
            assert!(!cold.draw.is_empty());
        }
        let immediate = cold.want.iter().map(|w| w.1).collect::<HashSet<_>>();
        if live.len() < IN_FLIGHT {
            for (big, t) in warm.want {
                if live.len() == IN_FLIGHT {
                    break;
                }
                assert!(!cache.contains(&t));
                if !live.contains(&t) {
                    if !immediate.contains(&t) {
                        assert!(big >= URGENT);
                        extra += 1;
                    }
                    live.push(t);
                }
            }
        }
        let now: HashSet<_> = live.iter().copied().collect();
        assert_eq!(now.len(), live.len());
        assert!(now.len() <= IN_FLIGHT);
        if !previous.is_empty() && !now.is_empty() && previous != now {
            mismatched += 1;
        }
        previous = now;
        if i % 7 != 0 {
            if i % 2 == 0 {
                live.reverse();
            }
            for t in live.drain(..(3 + i % 8).min(live.len())) {
                if i % 17 != 0 {
                    assert!(cache.insert(t));
                    used += 1;
                }
            }
        }
    }
    eprintln!(
        "walk saved {used}, queued ahead {extra}, tail changed {mismatched}, supported {on_foot}"
    );
    assert!(extra > 0 && mismatched > 50 && on_foot > 80);
}
