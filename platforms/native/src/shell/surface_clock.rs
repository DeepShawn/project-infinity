//! On Android a logical Window can outlive its native surface. Winit's
//! Resumed/Suspended delimit use of that surface. Resized does not.
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SurfaceClock {
    #[default]
    Absent,
    /// May still be waiting for usable dimensions immediately after InitWindow.
    Pending,
    Empty(Instant),
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Next {
    Ignore,
    CheckAt(Instant),
    Activate,
    Draw,
}

impl SurfaceClock {
    pub(super) fn resume(&mut self) {
        *self = Self::Pending;
    }
    pub(super) fn suspend(&mut self) {
        *self = Self::Absent;
    }
    pub(super) fn retry_at(self) -> Option<Instant> {
        if let Self::Empty(t) = self {
            Some(t)
        } else {
            None
        }
    }
    pub(super) fn check(&mut self, size: (u32, u32), now: Instant) -> Next {
        if *self == Self::Absent {
            return Next::Ignore;
        }
        if size.0 == 0 || size.1 == 0 {
            // Do not let unrelated input postpone recovery indefinitely.
            let deadline = self.retry_at().filter(|t| *t > now).unwrap_or(now + POLL);
            *self = Self::Empty(deadline);
            Next::CheckAt(deadline)
        } else if *self == Self::Ready {
            Next::Draw
        } else {
            *self = Self::Ready;
            Next::Activate
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LANDSCAPE: (u32, u32) = (1250, 650);

    #[test]
    fn a_native_window_can_have_no_area_after_two_frames() {
        let mut state = SurfaceClock::default();
        let start = Instant::now();
        state.resume();
        assert_eq!(state.check((650, 1250), start), Next::Activate);
        for _ in 0..2 {
            assert_eq!(state.check((650, 1250), start), Next::Draw);
        }
        assert_eq!(state.check((0, 650), start), Next::CheckAt(start + POLL));
        let halfway = start + POLL / 2;
        assert_eq!(state.check((0, 0), halfway), Next::CheckAt(start + POLL));
        assert_eq!(
            state.check((1250, 0), start + POLL),
            Next::CheckAt(start + POLL * 2)
        );
        assert_eq!(state.check(LANDSCAPE, start + POLL * 2), Next::Activate);
        assert_eq!(state.retry_at(), None);
        assert_eq!(state.check(LANDSCAPE, start + POLL * 2), Next::Draw);
    }

    #[test]
    fn no_late_redraw_may_reopen_a_destroyed_surface() {
        let mut state = SurfaceClock::default();
        let now = Instant::now();
        assert_eq!(state.check(LANDSCAPE, now), Next::Ignore);
        for dims in [(0, 0), LANDSCAPE] {
            state.resume();
            state.check(dims, now);
            state.suspend();
            assert_eq!(state.retry_at(), None);
            assert_eq!(state.check(LANDSCAPE, now + POLL), Next::Ignore);
        }
        state.resume();
        assert_eq!(state.check((0, 0), now), Next::CheckAt(now + POLL));
        assert_eq!(state.check(LANDSCAPE, now + POLL / 2), Next::Activate);
    }
}
