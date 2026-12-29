//! A tap toggles only the handle that was under the finger at contact.
//! Pressing the track can move the handle under that same finger before
//! release. A second frame must not turn the seek into a second action.
use crate::{app::touch::Pointer, sandbox::DETENT};

#[derive(Default)]
pub(super) struct Lever {
    first: Option<(i64, f64)>,
}

pub(super) struct Command {
    pub value: f64,
    pub toggle: bool,
}

impl Lever {
    pub fn read(
        &mut self,
        finger: Option<&Pointer>,
        current: f64,
        mid: f32,
        half: f32,
        unit: f32,
    ) -> Option<Command> {
        let Some(f) = finger.filter(|p| !p.lost) else {
            self.first = None;
            return None;
        };
        if f.fresh || self.first.is_none_or(|(id, _)| id != f.id) {
            self.first = Some((f.id, current));
        }
        let (_, start) = self.first?;
        if f.up {
            self.first = None;
        }
        let knob = mid - start as f32 * half;
        let still = !f.moved && (f.pos[1] - f.start[1]).abs() <= if f.mouse { 5. } else { 11. };
        if still && f.age < 0.3 && (f.start[1] - knob).abs() < 24. * unit {
            return f.up.then_some(Command {
                value: if start == 0. { DETENT } else { 0. },
                toggle: true,
            });
        }
        if !f.up && still && f.age <= 0.12 {
            return None;
        }
        let value = f64::from(((mid - f.pos[1]) / half.max(1.)).clamp(-1., 1.));
        let tolerance = if still && f.age < 0.3 { 0.12 } else { 0.055 };
        let value = [0., DETENT, -DETENT]
            .into_iter()
            .find(|&d| (d - value).abs() < if d == 0. { tolerance } else { 0.055 })
            .unwrap_or(value);
        Some(Command {
            value,
            toggle: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::touch::{Event, Touch};

    /// Deliver one gesture with the host clock running independently
    /// of the number and duration of the pictures.
    fn run(start: f64, from: f32, to: f32, ms: u32, frames: u32, cancel: bool) -> (f64, usize) {
        let mut t = Touch::default();
        t.now = 1.;
        let x = 18.;
        let id = 42;
        let mut control = Lever::default();
        let mut value = start;
        let mut toggled = 0;
        let layout = |t: &mut Touch| {
            t.area(9, 0., 0., 40., 300.);
            t.end();
        };
        layout(&mut t);
        t.event(&Event::Down {
            id,
            x,
            y: from,
            mouse: false,
            button: 0,
        });
        for picture in 1..=frames + 1 {
            t.now = 1. + f64::from(ms * picture) / (1000. * f64::from(frames + 1));
            if picture == 1 && from != to {
                t.event(&Event::Move { id, x, y: to });
            }
            if picture > frames {
                t.event(&if cancel {
                    Event::Cancel { id }
                } else {
                    Event::Up { id, x, y: to }
                });
            }
            t.begin(0.016);
            if let Some(action) = control.read(t.on(9), value, 150., 120., 1.) {
                value = action.value;
                toggled += usize::from(action.toggle);
            }
            layout(&mut t)
        }
        (value, toggled)
    }

    #[test]
    fn releasing_over_the_stopped_handle_does_not_restart_time() {
        for frames in [0, 1, 2, 5, 12] {
            for ms in [5, 90, 121, 158, 205, 223, 250, 299, 310, 349] {
                for initial in [DETENT, -DETENT, 1.] {
                    assert_eq!(run(initial, 150., 150., ms, frames, false), (0., 0));
                }
                assert_eq!(run(DETENT, 110., 150., ms, frames, false), (0., 0));
                assert_eq!(run(DETENT, 110., 190., ms, frames, false), (-DETENT, 0));
            }
        }
    }

    #[test]
    fn genuine_taps_toggle_once_and_cancel_never_toggles() {
        for frames in [0, 1, 4, 10] {
            assert_eq!(run(DETENT, 110., 110., 215, frames, false), (0., 1));
            assert_eq!(run(0., 150., 150., 215, frames, false), (DETENT, 1));
            assert_eq!(run(0., 150., 150., 215, frames, true), (0., 0));
            assert_eq!(run(0., 150., 150., 380, frames, false), (0., 0));
        }
    }
}
