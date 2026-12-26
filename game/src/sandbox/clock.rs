//! The display clock is not part of a timeline. A different refresh rate
//! changes which pictures we draw, not the duration of a gravity step.
use super::{COST, World, price, speed};

const HZ: f64 = 60.0;
const STEP: f64 = 1.0 / HZ;

#[derive(Default)]
pub struct Clock {
    // Fractional number of a tick, never accumulated across suspension.
    remainder: f64,
}

impl Clock {
    pub fn advance(&mut self, w: &mut World, elapsed: f64) {
        w.clear_events();
        if w.goal.is_some() {
            self.remainder = 0.;
            w.on(0.);
            w.compare();
            return;
        }
        if !elapsed.is_finite() || elapsed <= 0. {
            return;
        }
        if speed(w.lever) == 0. {
            self.remainder = 0.;
            // The active line stands still. A newly selected twin may need
            // several frames to reconstruct the same instant.
            w.on(0.);
            w.compare();
            return;
        }
        self.remainder += elapsed.min(0.1) * HZ;
        let ticks = (self.remainder + 1e-7).floor() as u32;
        self.remainder = (self.remainder - ticks as f64).max(0.);
        let mut budget = COST[w.tier];
        for i in 0..ticks {
            // Prefer slower apparent time to large unstable integration steps
            // or an unbounded backlog. Always advance at least one owed step.
            let cost = price(w.now()) * w.now().substeps.max(1) as f64 + w.thought();
            if i != 0 && cost > budget {
                w.limited = true;
                break;
            }
            budget -= cost;
            let open = w.seal.is_some_and(|s| s.holds.is_none());
            w.on(STEP);
            // Events from *every* tick of the frame stay available to the ear,
            // the camera and the courier, including an impact on the first one.
            w.compare();
            if open && w.seal.is_some_and(|s| s.holds.is_some()) {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        courier::Spark,
        sandbox::{
            DETENT,
            scenes::{Recipe, find},
        },
    };
    use inf_spacetime::World as _;

    fn setup() -> World {
        World::new(Recipe::new(find("moon").unwrap(), 7, 600), 0)
    }

    #[test]
    fn the_same_collision_survives_refresh_rates_and_extra_redraws() {
        let run = |hz: u32| {
            let mut c = Clock::default();
            let mut w = setup();
            let mut hit = None;
            for _ in 0..hz * 5 {
                c.advance(&mut w, 0.);
                assert!(w.happened.is_empty());
                c.advance(&mut w, 1. / hz as f64);
                if hit.is_none() {
                    hit = Spark::best(&w.happened, w.unit);
                }
            }
            assert_eq!(w.tick(), 300);
            (w.now().hash(), hit.unwrap())
        };
        let reference = run(60);
        for rate in [10, 24, 30, 45, 90, 120, 144] {
            assert_eq!(run(rate), reference, "{rate} Hz");
        }
    }

    #[test]
    fn redraw_is_inert_and_seeking_still_works_without_time() {
        let mut w = setup();
        let mut c = Clock::default();
        for bad in [0., -1., f64::INFINITY, f64::NAN] {
            w.live(bad);
            c.advance(&mut w, bad);
        }
        assert_eq!(w.tick(), 0);
        c.advance(&mut w, 5.0);
        assert_eq!(w.tick(), 6);
        let was = w.now().hash();
        w.lever = 0.;
        c.advance(&mut w, 1.);
        assert_eq!(w.tick(), 6);
        w.look_at(0);
        assert_eq!(w.tick(), 0);
        w.lever = DETENT;
        for _ in 0..24 {
            c.advance(&mut w, 1. / 240.);
        }
        assert_eq!((w.tick(), w.now().hash()), (6, was));
    }
}
