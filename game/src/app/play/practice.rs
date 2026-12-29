//! Only the request and preparation belong to the owner's room. A completed
//! recording is opened as a separate viewer over this unchanged pause menu.
use super::*;

#[derive(Default)]
pub(super) enum Practice {
    #[default]
    Idle,
    Thinking(u64),
    Ready(Vec<u8>),
    Failed,
    Trying(Option<([i16; 2], Target)>),
}

impl Practice {
    pub(super) fn receive(&mut self, id: u64, result: &mut Done) -> bool {
        if !matches!(*self, Self::Thinking(n) if n == id) {
            return false;
        }
        *self = match result {
            Done::Lesson(bytes) => Self::Ready(std::mem::take(bytes)),
            _ => Self::Failed,
        };
        true
    }

    pub(super) fn panel(&mut self, cx: &mut Cx, stage: usize) -> Option<Go> {
        match self {
            Self::Idle => return None,
            Self::Ready(data) => {
                if let Some(viewer) = Relay::practice(data, stage) {
                    *self = Self::Idle;
                    return Some(Go::Push(Box::new(viewer)));
                }
                *self = Self::Failed;
            }
            _ => {}
        }
        let mut p = cx.pen();
        let [l, t, r, b] = p.safe;
        let (x, y, u) = ((p.w + l - r) * 0.5, (p.h + t - b) * 0.5, p.u);
        p.dim(id("lesson-panel"), 0.76);
        p.sphere(x, y - 68. * u, 34. * u, 0.8, p.time as f32 * 0.6);
        let waiting = matches!(self, Self::Thinking(_));
        let message = if waiting {
            "先知在试走这间房"
        } else {
            "这次没走通，请再试一次"
        };
        p.text(
            x,
            y + 8. * u,
            17. * u,
            message,
            Align::Center,
            of(IVORY, 1.),
        );
        if p.pill(
            id("lesson-stop"),
            x - 64. * u,
            y + 32. * u,
            128. * u,
            40. * u,
            if waiting { "取消" } else { "返回" },
            false,
        ) || p.touch.struck(Key::Escape)
            || p.touch.back
        {
            *self = Self::Idle;
        }
        Some(Go::Stay)
    }
}

pub(crate) fn mark_tap(p: &mut Pen, tap: [i16; 2]) {
    let tan = lens(p.w, p.h);
    let dx = (f64::from(tap[0]) / TAP / tan[0]) as f32;
    let dy = (f64::from(tap[1]) / TAP / tan[1]) as f32;
    let (x, y) = (p.w * (1. + dx) * 0.5, p.h * (1. - dy) * 0.5);
    let r = 17. * p.u;
    p.ui.ring(x, y, r + 1., 3.3, of(INK, 0.55));
    p.ui.ring(x, y, r, 1.6, of(BRASS, 1.));
    for (i, j) in [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)] {
        p.ui.line(
            x + r * 0.8 * i,
            y + r * 0.8 * j,
            x + r * 1.28 * i,
            y + r * 1.28 * j,
            1.6,
            of(IVORY, 1.),
        );
    }
}

impl Play {
    pub(in crate::app) fn try_step(&mut self, cue: Option<reel::Cue>) {
        let marker = cue.and_then(|c| {
            let reel::Move::Tap(tap) = c.kind else {
                return None;
            };
            self.aimed(tap).map(|target| (tap, target))
        });
        self.practice = Practice::Trying(marker)
    }
    pub(super) fn practising(&self) -> bool {
        matches!(self.practice, Practice::Trying(_))
    }
    fn aimed(&self, tap: [i16; 2]) -> Option<Target> {
        let a = self.s.me()?;
        self.s.now().target(a, Chamber::aim(a, tap))
    }
    /// Show only the spot a real tap would still hit. Never steer the player
    /// or copy the recorded input into their independently simulated attempt.
    pub(super) fn draw_pointer(&mut self, cx: &mut Cx, walk: [f32; 2]) {
        let Practice::Trying(Some((tap, target))) = self.practice else {
            return;
        };
        if self.sheet != Sheet::None
            || walk != [0.; 2]
            || self.look != [0.; 2]
            || self.turn != 0.
            || !self.acts.is_empty()
            || self.s.outside.is_some()
            || self.aimed(tap) != Some(target)
        {
            self.practice = Practice::Trying(None);
            return;
        }
        mark_tap(&mut cx.pen(), tap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_or_late_lesson_cannot_take_over_another_room() {
        let mut t = Practice::Thinking(15);
        let mut d = Done::Lesson(vec![2, 4]);
        assert!(!t.receive(17, &mut d));
        t = Practice::Idle;
        assert!(!t.receive(15, &mut d));
        t = Practice::Thinking(16);
        assert!(!t.receive(15, &mut d));
        assert!(t.receive(16, &mut d));
        assert!(matches!(t,Practice::Ready(v) if v==vec![2,4]));
        assert!(Relay::practice(&[], 2).is_none());
    }
}
