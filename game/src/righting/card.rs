//! A sealed challenge contains a target, never the creator's strokes.
//! A reply is accepted only after replaying it on the described mechanism.
use super::{Course, Dock, Flight, Kind, LIMIT, POINTS, Shape};
use inf_core::save::{Kind as Format, Save, tag};

pub const KEY: &[u8; 4] = b"KEEL";

impl Flight {
    /// Lock the current stroke count and net turn. A path with zero net
    /// turn would be solvable without moving, so it isn't a puzzle.
    pub fn seal(&self) -> Option<Dock> {
        if !self.dock.editable() || !self.track.closed() || self.track.area() == 0 {
            return None;
        }
        Some(Dock {
            kind: Kind::Invite,
            closed: self.dock.closed,
            area: i8::try_from(self.track.area()).ok()?,
            budget: self.track.used,
        })
    }
    pub fn card(&self, reply: bool) -> Option<Save> {
        if reply && !self.solved() {
            return None;
        }
        let dock = if self.dock.editable() {
            self.seal()?
        } else {
            self.dock
        };
        let mut data = vec![1];
        match dock.kind {
            Kind::Level(n) => data.extend([0, n]),
            Kind::Transfer(c) => {
                data.extend([1, c.home() as u8, c.stop(1)? as u8, c.stop(2)? as u8]);
            }
            Kind::Invite => {
                data.extend([2, (dock.area + 16) as u8, dock.budget]);
                data.extend(dock.closed.to_le_bytes());
            }
            Kind::Maker => return None,
        }
        if reply {
            data.extend(self.track.path().iter().map(|p| p.id()));
        }
        let mut file = Save::new(Format::World);
        file.chunks.push((tag(KEY), data));
        Some(file)
    }
    pub fn read(file: &Save) -> Option<Self> {
        if file.kind != Format::World || file.chunks.len() != 1 {
            return None;
        }
        let [1, data @ ..] = file.raw(KEY)? else {
            return None;
        };
        let (dock, path) = match data {
            [0, n, path @ ..] => (Dock::level(usize::from(*n))?, path),
            [1, h, a, b, path @ ..] => {
                let home = usize::from(*h);
                let course = Course::new(home)?
                    .step(usize::from(*a))?
                    .step(usize::from(*b))?
                    .step(home)?;
                (Dock::transfer(course)?, path)
            }
            [2, code, budget, a, b, c, d, path @ ..] => {
                let closed = u32::from_le_bytes([*a, *b, *c, *d]);
                if *code > 32
                    || *code == 16
                    || *budget < 4
                    || usize::from(*budget) > LIMIT
                    || *budget % 2 != 0
                    || closed & 1 != 0
                    || closed >> POINTS != 0
                {
                    return None;
                }
                (
                    Dock {
                        kind: Kind::Invite,
                        closed,
                        area: *code as i8 - 16,
                        budget: *budget,
                    },
                    path,
                )
            }
            _ => return None,
        };
        if path.len() > dock.limit() {
            return None;
        }
        let mut flight = Self::new(dock);
        flight.remaining()?;
        for &i in path {
            if !flight.step(Shape::at(i)?) {
                return None;
            }
        }
        (path.is_empty() || flight.solved()).then_some(flight)
    }
}
