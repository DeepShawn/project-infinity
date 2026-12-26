//! Mission control, shared by every platform. Changing the watch forecasts
//! but cannot sign a passage. Clock units are whole minutes for planning,
//! quarter minutes for travel. Only completed legs are durable.
use super::{
    Coast, FIRST, LAST, STEPS,
    voyage::{Check, Crossing, Leg, Log, Trip},
};

#[derive(Debug, Clone, Copy)]
pub struct Watch {
    log: Log,
    depart: u16,
    crossing: Option<Crossing>,
    paused: bool,
    hit: Option<Check>,
}

impl Watch {
    pub fn open(log: Log) -> Self {
        // The first view frames the incoming tide. Later views open at
        // actual arrival, with no wait imposed on the player.
        let depart = if log.next() == Some(Leg::Walk) {
            11 * 60 + 20
        } else {
            log.earliest()
        };
        Self {
            log,
            depart,
            crossing: None,
            paused: false,
            hit: None,
        }
    }
    pub fn log(self) -> Log {
        self.log
    }
    pub fn underway(self) -> bool {
        self.crossing.is_some()
    }
    pub fn paused(self) -> bool {
        self.paused
    }
    pub fn hit(self) -> Option<Check> {
        self.hit
    }
    pub fn finished(self) -> bool {
        self.log.next().is_none()
    }
    pub fn range(self) -> (u16, u16) {
        (
            self.log.earliest(),
            self.log
                .next()
                .map_or(self.log.earliest(), |l| LAST - l.minutes()),
        )
    }
    pub fn depart(self) -> u16 {
        self.depart
    }
    pub fn select(&mut self, when: u16) {
        if !self.underway() && !self.finished() {
            let (a, b) = self.range();
            self.depart = when.clamp(a, b);
            self.hit = None;
        }
    }
    pub fn previous(self) -> Option<Trip> {
        self.log.get(self.log.count().checked_sub(1)?)
    }
    pub fn trip(self) -> Trip {
        self.log
            .trip(self.depart)
            .or_else(|| self.previous())
            .expect("a current leg or the last recorded leg")
    }
    pub fn step(self) -> u16 {
        if self.finished() {
            return self.trip().leg.steps();
        }
        if let Some(h) = self.hit {
            return h.step;
        }
        self.crossing.map_or(0, |s| s.next_step().saturating_sub(1))
    }
    pub fn now(self) -> u16 {
        self.trip().depart * STEPS + self.step()
    }
    pub fn position(self, c: &Coast) -> Check {
        self.trip().check(c, self.step())
    }
    pub fn report(self, c: &Coast) -> Check {
        self.hit.unwrap_or_else(|| self.trip().forecast(c))
    }
    pub fn launch_or_pause(&mut self) {
        if self.underway() {
            self.paused = !self.paused;
        } else if !self.finished() {
            self.hit = None;
            self.crossing = Crossing::launch(self.log, self.depart);
            self.paused = false;
        }
    }
    /// Abort an unfinished passage. Editing an earlier departure discards
    /// one completed leg, reopening its original time on the same chart.
    pub fn edit(&mut self) {
        if self.crossing.take().is_none()
            && self.hit.is_none()
            && let Some(t) = self.log.undo()
        {
            self.depart = t.depart;
        }
        self.paused = false;
        self.hit = None;
    }
    pub fn rewind(&mut self, c: &Coast) {
        if let Some(s) = &mut self.crossing {
            s.rewind(5 * STEPS);
            self.paused = true;
        } else if let Some(h) = self.hit {
            self.launch_or_pause();
            if let Some(s) = &mut self.crossing {
                // Replay only the proven safe prefix. Never jump over a sounding.
                let _ = s.advance(
                    c,
                    &mut self.log,
                    (h.step + 1).saturating_sub(5 * STEPS).min(h.step),
                );
                self.paused = true;
            }
        }
    }
    pub fn advance(&mut self, c: &Coast, n: u16) -> Option<Check> {
        if self.paused {
            return None;
        }
        let result = self.crossing.as_mut()?.advance(c, &mut self.log, n)?;
        self.crossing = None;
        if result.obstacle.is_some() {
            self.hit = Some(result);
        } else {
            self.depart = self.log.earliest().max(FIRST);
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tide::voyage::Hazard;
    #[test]
    fn a_player_can_inspect_a_failure_then_travel_and_change_history() {
        let c = Coast::new().unwrap();
        let mut w = Watch::open(Log::default());
        assert_eq!(w.report(&c).obstacle, Some(Hazard::Flood));
        w.select(631);
        let fail = w.report(&c);
        assert!(fail.step > 22);
        w.launch_or_pause();
        assert_eq!(w.advance(&c, 200), Some(fail));
        assert_eq!(w.log().count(), 0);
        assert_eq!(w.position(&c), fail);
        w.rewind(&c);
        assert!(w.paused());
        assert!(w.step() + 20 <= fail.step);
        assert_eq!(w.advance(&c, 100), None);
        w.launch_or_pause();
        assert_eq!(w.advance(&c, 200), Some(fail));
        w.edit();
        for t in [420, 687, 746] {
            w.select(t);
            let prediction = w.report(&c);
            assert_eq!(prediction.obstacle, None);
            w.launch_or_pause();
            w.advance(&c, 34);
            w.select(500);
            assert_eq!(w.depart(), t);
            w.rewind(&c);
            assert!(w.paused());
            assert_eq!(w.step(), 13);
            w.edit();
            assert!(!w.underway());
            w.launch_or_pause();
            assert_eq!(w.advance(&c, 200), Some(prediction));
            assert_eq!(w.now(), prediction.point.tick);
            w = Watch::open(Log::unpack(&c, &w.log().pack()).unwrap());
        }
        assert!(w.finished());
        assert_eq!(w.position(&c).point.index, 0);
        w.launch_or_pause();
        assert!(!w.underway());
        w.edit();
        assert_eq!(w.depart(), 746);
        assert_eq!(w.trip().leg, Leg::Return);
        assert_eq!(w.range().0, 702);
        w.edit();
        assert_eq!(w.depart(), 687);
        w.edit();
        w.select(0);
        assert_eq!(w.depart(), FIRST);
    }
}
