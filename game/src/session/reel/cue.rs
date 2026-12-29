//! Stops in elapsed input time. A rewind changes the room's own tick, but
//! occupies no input time. Its marker refers to the last frame *before* it.
use super::{Act, Cmd, Reel};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub at: u64,
    pub kind: Move,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Walk([i8; 2]),
    Tap([i16; 2]),
    Drop,
    Throw,
    Hop,
    Reverse { to: u64, fork: bool },
    Turn(i16),
    Lean([i8; 2]),
    Law(u8, f64),
    Sew(u16, u16),
    Unsew(u16),
    Survey(u8),
    Strike(u8),
}

impl Reel {
    /// Describe the gestures that the solver really supplied. No stage IDs,
    /// hand-set time codes or inferred future states are needed for the stops.
    /// A run can represent many ticks of one movement.
    pub fn cues(&self) -> Vec<Cue> {
        let mut motion = vec![];
        let mut actions = vec![];
        let mut base = 0;
        for (i, segment) in self.recording.segments.iter().enumerate() {
            let range = segment.actions.range();
            if i > 0 {
                actions.push(Cue {
                    at: base,
                    kind: Move::Reverse {
                        to: range.start,
                        fork: segment.fork,
                    },
                });
            }
            let (mut turn, mut lean, mut walking) = (0, [0, 0], false);
            for &(t, ref v) in segment.actions.iter() {
                let at = base + (t - range.start);
                let action = match v.act {
                    Act::Tap => Some(Move::Tap(v.tap)),
                    Act::Drop => Some(Move::Drop),
                    Act::Throw => Some(Move::Throw),
                    Act::Hop => Some(Move::Hop),
                    Act::None => None,
                };
                let command = v.cmds.first().map(|cmd| match *cmd {
                    Cmd::Law(k, value) => Move::Law(k, value),
                    Cmd::Sew(a, b) => Move::Sew(a, b),
                    Cmd::Unsew(a) => Move::Unsew(a),
                    Cmd::Survey(n) => Move::Survey(n),
                    Cmd::Strike(n) => Move::Strike(n),
                });
                let spin = v.turn.signum();
                let moving = v.walk != [0, 0];
                if moving && !walking {
                    motion.push(Cue {
                        at,
                        kind: Move::Walk(v.walk),
                    });
                }
                // At the precise instant of a time cut the previous life
                // is still active, so a simultaneous cut has priority.
                if let Some(kind) = command
                    .or(action)
                    .or_else(|| (spin != 0 && spin != turn).then_some(Move::Turn(spin)))
                    .or_else(|| (v.tilt != [0, 0] && v.tilt != lean).then_some(Move::Lean(v.tilt)))
                    && actions.last().is_none_or(|c| c.at != at)
                {
                    actions.push(Cue { at, kind });
                }
                (turn, lean, walking) = (spin, v.tilt, moving);
            }
            base += range.end - range.start;
        }
        // In a purely locomotor room (wall gravity) show the beginnings of
        // the walks. In more complex rooms don't stop for every stride.
        if actions.is_empty() { motion } else { actions }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::record_lesson;
    use crate::levels::STAGES;
    use inf_spacetime::World;

    #[test]
    fn every_annotated_stop_can_be_reached_and_taken_over() {
        let mut count = 0;
        for (i, stage) in STAGES.iter().enumerate() {
            let bytes = record_lesson(i).expect(stage.id);
            let r = Reel::read(&bytes).expect(stage.id);
            assert_eq!(r.source().number(), Some(i));
            assert!(r.claimed_win());
            let cues = r.cues();
            assert!(!cues.is_empty() && cues.windows(2).all(|w| w[0].at < w[1].at));
            assert!(cues.last().unwrap().at < r.ticks());
            let mut f = r.clone().start().unwrap();
            let mut replays = 0;
            for cue in &cues {
                while f.elapsed() < cue.at {
                    let budget = (cue.at - f.elapsed()).min(8) as usize;
                    assert!(!f.advance(budget).unwrap());
                }
                assert_eq!(f.elapsed(), cue.at);
                let at = f.session().now();
                assert!(!at.done);
                if let Move::Reverse { to, fork } = cue.kind {
                    assert!(at.tick > to);
                    assert_eq!(r.cuts().nth(replays), Some((cue.at, fork)));
                    replays += 1;
                }
                // A takeover is a real live session at this point. The
                // transfer must not advance an extra tick or the next life.
                let mut slow = r.clone().start().unwrap();
                while slow.elapsed() < cue.at {
                    assert!(!slow.advance(1).unwrap());
                }
                let visitor = slow.take();
                assert_eq!(visitor.now().hash(), at.hash());
                assert_eq!(visitor.now().lives.len(), at.lives.len());
                count += 1;
            }
            while !f.advance(13).unwrap() {}
            assert!(f.verified() && f.session().now().done);
            assert_eq!(replays, r.turns());
            println!(
                "{}: {} steps, {} stops, {} bytes",
                stage.id,
                r.ticks(),
                cues.len(),
                bytes.len()
            );
        }
        println!("Checked {count} handovers");
        assert!(record_lesson(STAGES.len()).is_none());
    }
}
