//! A moving transmitter leaves pulses on its actual post-transfer history.
//! Only B sees them. All time coordinates here are in the player's beats,
//! including fractional arrival times between two orbit samples.
use crate::harbor::{Dial, Flight, LENGTH, MISSIONS, STEP, Sky};
use inf_core::{V4, m, v4};
use inf_spacetime::light::{Cone, Contact, Direction, Event};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Task {
    Reverse,
    Duet,
    Trio,
    Free,
}

impl Task {
    pub const ALL: [Self; 4] = [Self::Reverse, Self::Duet, Self::Trio, Self::Free];
    pub fn name(self) -> &'static str {
        match self {
            Self::Reverse => "逆序",
            Self::Duet => "同刻",
            Self::Trio => "三影",
            Self::Free => "自选",
        }
    }
    fn initial(self) -> Dials {
        match self {
            Self::Reverse => Dials {
                speed: 28,
                bearing: 14,
                w: 0,
            },
            Self::Duet => Dials {
                speed: 12,
                bearing: 11,
                w: 0,
            },
            Self::Trio => Dials {
                speed: 17,
                bearing: 27,
                w: 0,
            },
            Self::Free => Dials {
                speed: 16,
                bearing: 18,
                w: 0,
            },
        }
    }
    fn send_times(self, start: u16) -> Vec<u16> {
        match self {
            Self::Reverse => vec![160, 226],
            Self::Duet => vec![120, 210],
            Self::Trio => vec![125, 200, 260],
            Self::Free => [1, 3, 5].map(|k| start + (LENGTH - start) * k / 6).to_vec(),
        }
    }
    pub fn axes(self) -> &'static [Axis] {
        use Axis::*;
        match self {
            Self::Reverse => &[Speed],
            Self::Duet => &[Bearing],
            Self::Trio => &[Bearing, Fourth],
            Self::Free => &[Speed, Bearing, Fourth],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Speed,
    Bearing,
    Fourth,
}
impl Axis {
    pub fn bounds(self) -> (i16, i16) {
        match self {
            Self::Speed => (4, 40),
            Self::Bearing => (0, 36),
            Self::Fourth => (-12, 12),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dials {
    /// Signal speed in increments of 0.25 AU/year. This is the messenger
    /// medium only. It never changes the gravitational solver or its clock.
    speed: i16,
    /// Along the orbit from the exit gate in 5 degree increments.
    bearing: i16,
    /// Elevation in the fourth dimension in increments of 0.10 AU.
    w: i16,
}
impl Dials {
    pub fn read(self, axis: Axis) -> i16 {
        match axis {
            Axis::Speed => self.speed,
            Axis::Bearing => self.bearing,
            Axis::Fourth => self.w,
        }
    }
    pub fn per_year(self) -> f64 {
        f64::from(self.speed) * 0.25
    }
    pub fn speed(self) -> f64 {
        self.per_year() * STEP
    }
    pub fn degrees(self) -> i16 {
        self.bearing * 5
    }
    pub fn fourth(self) -> f64 {
        f64::from(self.w) * 0.1
    }
    pub fn site(self, start: V4) -> V4 {
        let r = v4(start.x, 0., start.z, 0.).norm();
        let v = v4(-r.z, 0., r.x, 0.);
        let (s, c) = m::sincos(f64::from(self.degrees()) * m::PI / 180.);
        (r * c + v * s) * 1.25 + V4::Y * 0.14 + V4::W * self.fourth()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letter {
    pub send: Event,
    pub receive: Event,
}
impl Letter {
    pub fn range(self) -> f64 {
        (self.receive.x - self.send.x).len()
    }
    /// Intersection of the 4D wavefront with the 2D XZ plane containing the
    /// receiver. A negative squared radius is an empty slice, not a point.
    pub fn section(self, now: f64, speed: f64) -> Option<(V4, f64)> {
        if now < self.send.t {
            return None;
        }
        let delta = self.receive.x - self.send.x;
        let r = speed * (now - self.send.t);
        let square = r * r - delta.w * delta.w - delta.y * delta.y;
        (square >= 0.).then(|| {
            (
                v4(
                    self.send.x.x,
                    self.receive.x.y,
                    self.send.x.z,
                    self.receive.x.w,
                ),
                square.sqrt(),
            )
        })
    }
}

pub struct Post {
    pub task: Task,
    pub dials: Dials,
    pub flight: Flight,
    pub path: Vec<Event>,
    pub site: V4,
    pub letters: Vec<Letter>,
    /// Arrival at the fixed receiver for a hypothetical emission at each
    /// sample. This is for the chart. Scoring uses the actual pulse events.
    pub curve: Vec<f64>,
    /// Arrival-order history. Scrubbing the telescope never writes this.
    pub received: Vec<usize>,
    /// Signal propagation clock and telescope viewing time are independent.
    pub now: f64,
    pub focus: f64,
    pub images: Vec<Contact>,
    pub selected: usize,
    // A finite pulse can select one instant inside a continuous contact.
    pinpoint: Option<Event>,
    pub end: f64,
    pub start: f64,
    pub solved: bool,
    pub playing: bool,
}
impl Post {
    pub fn new(task: Task, own: (Sky, Dial)) -> Option<Self> {
        let flight = match task {
            Task::Free => Flight::new(own.0, own.1)?,
            _ => MISSIONS[task as usize].flight()?,
        }
        .complete()?;
        let start = flight.dial.gate();
        let path: Vec<_> = flight
            .route
            .iter()
            .enumerate()
            .filter(|(_, s)| s.line == 1)
            .map(|(i, s)| Event::new(i as f64, s.state.pos))
            .collect();
        if path.len() != usize::from(LENGTH - start + 1) {
            return None;
        }
        let dials = task.initial();
        let mut p = Self {
            task,
            dials,
            flight,
            path,
            site: V4::ZERO,
            letters: Vec::new(),
            curve: Vec::new(),
            received: Vec::new(),
            now: f64::from(start),
            focus: f64::from(start),
            images: Vec::new(),
            selected: 0,
            pinpoint: None,
            end: 0.,
            start: f64::from(start),
            solved: false,
            playing: false,
        };
        p.plan()?;
        Some(p)
    }
    fn plan(&mut self) -> Option<()> {
        self.site = self.dials.site(self.path[0].x);
        let c = self.dials.speed();
        let mut upper = f64::from(LENGTH);
        self.curve.clear();
        for e in &self.path {
            let r = e.t + (self.site - e.x).len() / c;
            if !r.is_finite() {
                return None;
            }
            self.curve.push(r);
            upper = upper.max(r);
        }
        if !upper.is_finite() || upper > 1e6 {
            return None;
        }
        self.end = upper + 1.;
        let station = [
            Event::new(self.start, self.site),
            Event::new(self.end, self.site),
        ];
        self.letters.clear();
        let start = self.flight.dial.gate();
        for when in self.task.send_times(start) {
            let send = *self.path.get(usize::from(when.checked_sub(start)?))?;
            let cone = Cone::new(send, c, Direction::Future)?;
            let receive = cone.contacts(&station)?.first()?.first;
            self.letters.push(Letter { send, receive });
        }
        self.stop();
        Some(())
    }
    pub fn axes(&self) -> &'static [Axis] {
        if self.task == Task::Free && self.flight.sky.course != 2 {
            &[Axis::Speed, Axis::Bearing]
        } else {
            self.task.axes()
        }
    }
    pub fn hint(&self) -> Option<(Axis, i16)> {
        match self.task {
            Task::Reverse => Some((Axis::Speed, 16)),
            Task::Duet => Some((Axis::Bearing, 18)),
            Task::Trio if self.dials.bearing != 32 => Some((Axis::Bearing, 32)),
            Task::Trio => Some((Axis::Fourth, 5)),
            Task::Free => None,
        }
    }
    pub fn adjust(&mut self, axis: Axis, n: i16) -> bool {
        let (lo, hi) = axis.bounds();
        if self.playing
            || !self.axes().contains(&axis)
            || !(lo..=hi).contains(&n)
            || self.dials.read(axis) == n
        {
            return false;
        }
        let old = self.dials;
        match axis {
            Axis::Speed => self.dials.speed = n,
            Axis::Bearing => self.dials.bearing = n,
            Axis::Fourth => self.dials.w = n,
        }
        if self.plan().is_none() {
            self.dials = old;
            let _ = self.plan();
            return false;
        }
        true
    }
    pub fn mean(&self) -> f64 {
        self.letters.iter().map(|l| l.receive.t).sum::<f64>() / self.letters.len() as f64
    }
    pub fn lag(&self) -> f64 {
        self.letters[1].receive.t - self.letters[0].receive.t
    }
    pub fn spread(&self) -> f64 {
        let times = || self.letters.iter().map(|l| l.receive.t);
        times().fold(f64::NEG_INFINITY, f64::max) - times().fold(f64::INFINITY, f64::min)
    }
    pub fn exposure(&self, t: f64) -> Vec<Contact> {
        Cone::new(
            Event::new(t, self.site),
            self.dials.speed(),
            Direction::Past,
        )
        .and_then(|q| q.contacts(&self.path))
        .unwrap_or_default()
    }
    pub fn look(&mut self, t: f64) {
        if !t.is_finite() {
            return;
        }
        self.focus = t.clamp(self.start, self.end);
        self.pinpoint = None;
        self.images = self.exposure(self.focus);
        self.selected = self.selected.min(self.images.len().saturating_sub(1));
    }
    pub fn selected_event(&self) -> Option<Event> {
        let h = self.images.get(self.selected)?;
        Some(
            self.pinpoint
                .filter(|e| e.t >= h.first.t - 1e-8 && e.t <= h.last.t + 1e-8)
                .unwrap_or(h.first),
        )
    }
    /// Focus on an actual receipt instead of assuming the mean observation
    /// contains any particular number of images on a player-created orbit.
    pub fn on_letter(&mut self, index: usize) -> Option<()> {
        if !self.finished() || self.playing {
            return None;
        }
        let l = *self.letters.get(index)?;
        let hits = self.exposure(l.receive.t);
        let at = hits
            .iter()
            .position(|h| h.first.t <= l.send.t + 1e-8 && h.last.t >= l.send.t - 1e-8)?;
        self.focus = l.receive.t;
        self.images = hits;
        self.selected = at;
        self.pinpoint = Some(l.send);
        Some(())
    }
    /// True position on the sampled line at the given medium time. No
    /// extrapolation: the light may outlive the recorded orbit.
    pub fn source(&self, time: f64) -> Option<V4> {
        if !(self.start..=f64::from(LENGTH)).contains(&time) {
            return None;
        }
        let i = (time - self.start) as usize;
        let e = self.path[i];
        let next = self.path.get(i + 1).unwrap_or(&e);
        Some(e.x.lerp(next.x, time - e.t))
    }
    pub fn stop(&mut self) {
        self.received.clear();
        self.now = self.start;
        self.solved = false;
        self.playing = false;
        self.selected = 0;
        self.look(self.mean());
    }
    /// Fractional emissions lie between two true records; visit the earlier
    /// one, except for numerical dust around an exact integral sample.
    pub fn visit(&mut self) -> Option<u16> {
        let t = self.selected_event()?.t;
        let time = (t + 1e-9).floor() as u16;
        self.flight.seek(time);
        Some(time)
    }
    pub fn reachable(&self) -> bool {
        match self.task {
            Task::Reverse => self.lag() <= -10.,
            Task::Duet => self.spread() <= 1.25 && self.exposure(self.mean()).len() >= 2,
            Task::Trio => self.spread() <= 1. && self.exposure(self.mean()).len() >= 3,
            Task::Free => false,
        }
    }
    pub fn launch(&mut self) {
        self.received.clear();
        self.now = self.start;
        self.solved = false;
        self.playing = true;
        self.selected = 0;
        self.look(self.now);
    }
    pub fn finished(&self) -> bool {
        self.received.len() == self.letters.len()
    }
    /// Process all arrivals in the interval, including ties. This is not a
    /// sampled distance threshold: pulses cannot skip a station at high speed.
    pub fn advance(&mut self, beats: f64) {
        if !self.playing || !beats.is_finite() || beats <= 0. {
            return;
        }
        self.now = (self.now + beats).min(self.end);
        let c = self.dials.speed();
        let before = self.received.len();
        for (i, l) in self.letters.iter().enumerate() {
            if self.received.contains(&i) || self.now < l.send.t {
                continue;
            }
            if (self.now - l.send.t) * c >= l.range() {
                self.received.push(i);
            }
        }
        if self.received.len() != before {
            self.received.sort_by(|a, b| {
                self.letters[*a]
                    .receive
                    .t
                    .total_cmp(&self.letters[*b].receive.t)
                    .then(a.cmp(b))
            });
        }
        if self.finished() {
            self.playing = false;
            self.solved = self.reachable();
            self.look(self.mean());
        } else {
            self.look(self.now);
        }
    }
}

#[cfg(test)]
mod tests;
