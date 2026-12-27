//! Permission is separate from an actual signal. Samples live for a small
//! fraction of a second in the device clock, regardless of simulation speed.
pub const TILT: u8 = 1;
pub const SPIN: u8 = 2;
const EXPIRY: f64 = 0.26;
const QUIET: f64 = 3.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Off,
    Asking,
    Waiting,
    Live,
    Denied,
    Silent,
}
impl State {
    pub fn failed(self) -> bool {
        matches!(self, Self::Denied | Self::Silent)
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Asking => "asking",
            Self::Waiting => "waiting",
            Self::Live => "live",
            Self::Denied => "denied",
            Self::Silent => "silent",
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Action {
    Start(bool),
    Stop,
    None,
}

#[derive(Default)]
pub struct Motion {
    pub tilt: Option<[f32; 3]>,
    pub spin: Option<[f32; 3]>,
    turn_at: f64,
    down_at: f64,
    state: State,
    quiet_from: f64,
    channels: u8,
    wanted: u8,
    prompt: bool,
    attached: bool,
    /// Changes when a prior neutral pose is no longer comparable.
    pub basis: u32,
}
impl Motion {
    pub fn watch(&mut self, channels: u8) -> State {
        self.wanted |= channels;
        self.signal(channels)
    }
    pub fn signal(&self, channels: u8) -> State {
        if self.state == State::Waiting
            && (channels & TILT != 0 && self.tilt.is_some()
                || channels & SPIN != 0 && self.spin.is_some())
        {
            State::Live
        } else {
            self.state
        }
    }
    /// Only called synchronously from a control the user just activated.
    pub fn request(&mut self, channels: u8) {
        self.prompt = true;
        self.wanted |= channels;
    }
    pub fn clear(&mut self) {
        self.basis = self.basis.wrapping_add(1);
        self.spin = None;
        self.tilt = None;
    }
    pub(super) fn decide(&mut self, now: f64, hidden: bool) -> Action {
        let want = std::mem::take(&mut self.wanted);
        let prompt = std::mem::take(&mut self.prompt);
        let old = self.channels;
        self.channels = want;
        if hidden || want == 0 {
            if self.state != State::Off {
                self.clear();
            }
            self.state = State::Off;
            self.channels = 0;
        } else if prompt || self.state == State::Off || (self.state.failed() && old != want) {
            self.clear();
            self.attached = true;
            self.state = State::Asking;
            return Action::Start(prompt);
        } else if self.state == State::Waiting {
            if self.signal(want) == State::Live || old != want {
                self.quiet_from = now
            } else if now - self.quiet_from >= QUIET {
                self.clear();
                self.state = State::Silent;
            }
        }
        if self.attached && (self.state == State::Off || self.state.failed()) {
            self.attached = false;
            Action::Stop
        } else {
            Action::None
        }
    }
    pub(super) fn permission(&mut self, now: f64, ok: bool) {
        if self.state != State::Asking {
            return;
        }
        self.state = if ok { State::Waiting } else { State::Denied };
        self.quiet_from = now;
    }
    pub(super) fn sample(&mut self, now: f64, kind: u8, v: [f32; 3]) {
        if self.state != State::Waiting || self.channels & kind == 0 || !now.is_finite() {
            return;
        }
        let bound = if kind == SPIN { 64. } else { 16. };
        if !v.iter().all(|x| x.is_finite() && x.abs() <= bound) {
            return;
        }
        if kind == SPIN {
            self.spin = Some(v);
            self.turn_at = now
        } else {
            if now - self.down_at > EXPIRY || now < self.down_at {
                self.basis = self.basis.wrapping_add(1)
            }
            self.tilt = Some(v);
            self.down_at = now;
        }
        self.quiet_from = now;
    }
    pub(super) fn expire(&mut self, now: f64) {
        if self.tilt.is_some() && !(0.0..=EXPIRY).contains(&(now - self.down_at)) {
            self.tilt = None;
            self.basis = self.basis.wrapping_add(1)
        }
        if self.spin.is_some() && !(0.0..=EXPIRY).contains(&(now - self.turn_at)) {
            self.spin = None
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_callback_is_not_a_permission_result() {
        let mut m = Motion::default();
        m.request(TILT);
        assert_eq!(m.decide(1., false), Action::Start(true));
        m.sample(1.1, TILT, [1.; 3]);
        assert_eq!(m.watch(TILT), State::Asking);
        assert_eq!(m.decide(91., false), Action::None);
        m.permission(92., false);
        assert_eq!(m.watch(TILT), State::Denied);
        assert_eq!(m.decide(92., false), Action::Stop);
        m.sample(93., TILT, [1.; 3]);
        assert_eq!(m.tilt, None);
        m.request(TILT);
        assert_eq!(m.decide(94., false), Action::Start(true));
        m.permission(95., true);
        m.watch(TILT);
        assert_eq!(m.decide(98.1, false), Action::Stop);
        assert_eq!(m.watch(TILT), State::Silent);
        assert_eq!(m.decide(99., false), Action::None);
        assert_eq!(m.decide(100., false), Action::None);
        assert_eq!(m.signal(TILT), State::Off);
    }
    #[test]
    fn channels_expire_independently_and_cannot_resume_from_old_samples() {
        let mut m = Motion::default();
        m.watch(TILT | SPIN);
        assert_eq!(m.decide(0., false), Action::Start(false));
        m.permission(0., true);
        m.sample(1., SPIN, [1.; 3]);
        m.sample(1.2, TILT, [0.25; 3]);
        let initial = m.basis;
        for x in [f32::NAN, f32::INFINITY, 200.] {
            m.sample(1.22, TILT, [x; 3]);
            m.sample(1.22, SPIN, [x; 3]);
        }
        m.expire(1.3);
        assert_eq!(m.tilt, Some([0.25; 3]));
        assert_eq!(m.spin, None);
        assert_eq!(m.watch(SPIN), State::Waiting);
        assert_eq!(m.watch(TILT), State::Live);
        m.expire(1.6);
        assert!(m.tilt.is_none());
        assert_ne!(m.basis, initial);
        m.sample(1.7, SPIN, [1.; 3]);
        assert_eq!(m.decide(1.7, true), Action::Stop);
        m.permission(2., true);
        m.sample(2., SPIN, [1.; 3]);
        assert!(m.spin.is_none());
        m.watch(SPIN);
        assert_eq!(m.decide(3., false), Action::Start(false));
        m.permission(3., true);
        m.sample(3., TILT, [1.; 3]);
        assert!(m.tilt.is_none());
        m.sample(3., SPIN, [1.; 3]);
        m.clear();
        assert!(m.spin.is_none());
        assert_eq!(m.decide(3.1, false), Action::Stop);
    }
}
