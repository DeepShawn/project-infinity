//! Trails for the sixty-day experiment, independent of redraw frequency.
//! Replay only a freshly opened observation, never a user-supplied large world.
//! The first frame is tick one, after the zero-duration setup command.
use super::{Eye, Line, Painter, World};
use crate::dark_star::{DAYS, PULSE_DAY, detector};
use inf_core::V4;
use inf_spacetime::World as _;

struct Day {
    pos: [V4; 4],
    digest: u64,
}

pub(super) struct Register {
    paths: Vec<Vec<Day>>,
    bodies: [u32; 4],
}
impl Register {
    fn take(w: &World) -> Option<Self> {
        let lines = &w.many.lines;
        if !(1..=2).contains(&lines.len())
            || w.now().bodies.len() != 4
            || lines[0].time.start() != 0
        {
            return None;
        }
        let bodies = std::array::from_fn(|i| w.now().bodies[i].id);
        let mut paths = Vec::with_capacity(lines.len());
        for (i, line) in lines.iter().enumerate() {
            if line.time.end() != DAYS as u64 + 1 {
                return None;
            }
            if i == 1
                && (line.parent != Some(0)
                    || line.born != PULSE_DAY as u64 + 1
                    || line.time.start() != line.born)
            {
                return None;
            }
            let mut state = None;
            let mut path = Vec::with_capacity(DAYS + 1);
            for tick in 1..=line.time.end() {
                let source = if tick < line.time.start() {
                    &lines[0]
                } else {
                    line
                };
                // At the fork the child is restored from its own snapshot.
                if tick == line.time.start() {
                    state = None
                }
                source.time.follow(&mut state, tick);
                let (at, realm) = state.as_ref()?;
                let c = &realm.cosmos;
                if *at != tick || c.bodies.len() != 4 || !c.bodies.iter().map(|b| b.id).eq(bodies) {
                    return None;
                }
                let pos = std::array::from_fn(|j| c.bodies[j].pos);
                path.push(Day {
                    pos,
                    digest: c.hash(),
                });
            }
            paths.push(path);
        }
        Some(Self { paths, bodies })
    }
    /// Do not draw a recorded orbit on top of a revised history.
    fn aligned(&self, w: &World) -> bool {
        let lines = &w.many.lines;
        let t = w.tick();
        if self.paths.len() != lines.len()
            || !lines.iter().all(|l| l.time.end() == DAYS as u64 + 1)
            || t == 0
            || t > DAYS as u64 + 1
            || w.now().bodies.len() != 4
        {
            return false;
        }
        let day = t as usize - 1;
        let active = w.many.active;
        if self.paths[active][day].digest != w.now().hash() {
            return false;
        }
        if self.paths.len() == 2 {
            if w.twin != Some(1 - active)
                || lines[1].parent != Some(0)
                || lines[1].born != PULSE_DAY as u64 + 1
            {
                return false;
            }
            if let Some(g) = w.ghost()
                && (g.bodies.len() != 4 || self.paths[1 - active][day].digest != g.hash())
            {
                return false;
            }
        }
        true
    }
    /// Compare the original track with the launched track of the SAME
    /// recovered system. This is not the separation of two mirror models.
    fn difference(&self, day: usize) -> Option<u16> {
        let sent = self.paths.first()?.get(day)?;
        let reference = self.paths.get(1)?.get(day)?;
        (0..3)
            .flat_map(|i| {
                detector(sent.pos[i])
                    .into_iter()
                    .zip(detector(reference.pos[i]))
            })
            .map(|(a, b)| a.abs_diff(b))
            .max()
    }
    fn paint(&self, w: &World, eye: &Eye, show_ghost: bool, lines: &mut Vec<Line>) {
        let day = (w.tick() as usize - 1).min(DAYS);
        let focus = eye
            .focus
            .and_then(|id| self.bodies.iter().position(|k| *k == id));
        let selected = w.many.active;
        for (k, list) in self.paths.iter().enumerate() {
            let active = k == selected;
            if !active && !show_ghost {
                continue;
            }
            let start = if active { 0 } else { PULSE_DAY };
            let ink = if active {
                [1., 0.72, 0.33]
            } else {
                [0.34, 0.72, 1.]
            };
            for t in start..day {
                if !active && t % 5 == 4 {
                    continue;
                }
                let strength = (t + 1) as f32 / day as f32;
                let a = if active { 0.35 + 0.55 * strength } else { 0.72 };
                for i in 0..4 {
                    if focus == Some(i) {
                        continue;
                    }
                    let point = |d: usize| {
                        let mut q = list[d].pos[i];
                        if let Some(f) = focus {
                            q += self.paths[selected][day].pos[f] - self.paths[selected][d].pos[f]
                        }
                        q.xyz()
                    };
                    let begin = point(t);
                    let end = point(t + 1);
                    if (begin - end).len2() < 1e-18 {
                        continue;
                    }
                    lines.push(Line {
                        a: begin,
                        b: end,
                        width: if active { 1.65 } else { 1.25 },
                        fade: 1.,
                        color: [ink[0], ink[1], ink[2], a],
                    });
                }
            }
        }
    }
}
impl Painter {
    pub(crate) fn remember_dark(&mut self, w: &World) -> bool {
        self.register = Register::take(w);
        self.register.as_ref().is_some_and(|r| r.aligned(w))
    }
    pub(crate) fn detector_gap(&self, w: &World) -> Option<u16> {
        let register = self.register.as_ref()?;
        if !register.aligned(w) {
            return None;
        }
        register.difference(w.tick() as usize - 1)
    }
    pub(crate) fn registered(&self) -> bool {
        self.register.is_some()
    }
    pub(super) fn retire_changed(&mut self, w: &World) {
        if self.register.as_ref().is_some_and(|r| !r.aligned(w)) {
            self.register = None
        }
    }
    pub(super) fn draw_register(&mut self, w: &World, eye: &Eye) -> bool {
        if let Some(s) = self.register.as_ref()
            && s.aligned(w)
        {
            s.paint(w, eye, self.show_ghost, &mut self.lines);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dark_star::{Guess, Instrument, Stage, sandbox};
    use inf_physics::cosmos::Cmd;

    #[test]
    fn launch_and_reference_are_different_at_the_same_day() {
        let k = Guess {
            x: -2,
            z: 4,
            mass: 2,
            side: -1,
        };
        let w = sandbox(Stage::Fourth, k, Instrument::PushW(2), 0).unwrap();
        let eye = Eye::new(&w.recipe, w.now());
        let (mut w, eye) = World::load(&w.save(&eye), 0).unwrap();
        let mut p = Painter::new();
        assert!(p.remember_dark(&w));
        assert_eq!(p.detector_gap(&w), Some(19));
        assert!(p.draw_register(&w, &eye));
        let full = p.lines.len();
        assert!(full > 240 && full <= 480);
        p.lines.clear();
        p.show_ghost = false;
        assert!(p.draw_register(&w, &eye));
        assert_eq!(p.lines.len(), 240);
        p.show_ghost = true;
        let before = w.now().hash();
        w.enter(1);
        assert_ne!(w.now().hash(), before);
        assert_eq!(p.detector_gap(&w), Some(19));
        w.look_at(17);
        assert_eq!(w.tick(), 17);
        p.watch(&w, 0.);
        assert_eq!(p.detector_gap(&w), Some(0));
        p.lines.clear();
        assert!(p.draw_register(&w, &eye));
        assert_eq!(p.lines.len(), 64);
        w.enter(0);
        w.look_at(61);
        assert_eq!(w.now().hash(), before);
        assert_eq!(p.detector_gap(&w), Some(19));
        w.look_at(31);
        w.act(Cmd::Remove(w.now().bodies[1].id));
        assert_eq!(w.many.lines.len(), 3);
        assert_eq!(p.detector_gap(&w), None);
        p.watch(&w, 0.);
        assert!(!p.registered());
        assert!(!p.draw_register(&w, &eye));
    }
}
