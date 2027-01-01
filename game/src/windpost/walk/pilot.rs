//! An accessible one-cell step is a closed-loop controller. It can
//! request only the same quantised inputs as a joystick and a slice dial.
use super::Map;
use crate::chamber::{ANGLE, Actor, Input};
use inf_core::{V4, m};
use inf_dimension::maze::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    North,
    East,
    South,
    West,
    Across,
}
impl Move {
    pub const ALL: [Self; 5] = [
        Self::North,
        Self::East,
        Self::South,
        Self::West,
        Self::Across,
    ];
    pub fn axis(self, c: Cell) -> (usize, i32) {
        match self {
            Self::North => (1, 1),
            Self::South => (1, -1),
            Self::East => (0, 1),
            Self::West => (0, -1),
            Self::Across => (2, if c[2] == 0 { 1 } else { -1 }),
        }
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Walker {
    cell: Cell,
    goal: Option<(Cell, Move)>,
    twisting: i16,
    elapsed: u16,
    blocked: bool,
    moves: u32,
    crossed: u32,
}
impl Walker {
    pub fn at(&self) -> Cell {
        self.cell
    }
    pub fn heading(&self) -> Option<Move> {
        self.goal.map(|q| q.1)
    }
    pub fn moving(&self) -> bool {
        self.goal.is_some()
    }
    pub fn blocked(&self) -> bool {
        self.blocked
    }
    pub fn moves(&self) -> u32 {
        self.moves
    }
    pub fn crossed(&self) -> u32 {
        self.crossed
    }
    pub fn start(&mut self, map: &Map, direction: Move) -> bool {
        if self.moving() || self.blocked || self.cell == map.weave.maze.goal {
            return false;
        }
        let Some(to) = map.next(self.cell, direction) else {
            return false;
        };
        self.goal = Some((to, direction));
        self.twisting = 0;
        self.elapsed = 0;
        true
    }
    /// Re-evaluate before each physics tick. A failed or obstructed move
    /// cannot change the player's tile just because the clock advanced.
    pub fn drive(&mut self, map: &Map, a: &Actor) -> Input {
        let mut i = Input::default();
        let Some((to, direction)) = self.goal else {
            return i;
        };
        self.elapsed += 1;
        if self.elapsed > 240 {
            self.blocked = true;
            self.goal = None;
            return i;
        }
        let v = map.centre(to) - a.feet;
        let target = if direction == Move::Across {
            V4::X
        } else {
            V4::W
        };
        let [right, _, back, hidden] = a.frame.c;
        let bearing = |dir: V4| m::atan2(right.dot(dir), -back.dot(dir));
        let angle = |d: f64| (d.clamp(-0.124, 0.124) / ANGLE).round() as i16;
        i.look[1] = angle(-a.pitch);
        if hidden.dot(target).abs() < 1. - 1e-9 {
            // X and W can exchange places about the forward Z axis only.
            // Face the nearer of north and south before starting the turn.
            if self.twisting == 0 {
                let yaw = bearing(if back.z > 0. { -V4::Z } else { V4::Z });
                if yaw.abs() > 0.002 {
                    i.look[0] = angle(yaw);
                    return i;
                }
                self.twisting = angle(if right.dot(target) > 0. {
                    -0.075
                } else {
                    0.075
                });
            }
            // Releasing the ordinary dial settles on the nearest axis.
            if hidden.dot(target).abs() < 0.993 {
                i.turn = self.twisting;
            }
            return i;
        }
        let dx = v.dot(right);
        let forward = -v.dot(back);
        let dist = (dx * dx + forward * forward).sqrt();
        if dist < 0.036 {
            return i;
        }
        let yaw = bearing(v);
        if dist > 0.32 {
            i.look[0] = angle(yaw);
            if yaw.abs() > 0.06 {
                return i;
            }
        }
        let gain = 127. / dist.max(0.4);
        i.walk = [(gain * dx).round() as i8, (gain * forward).round() as i8];
        i
    }
    /// Called after applying the actual chamber input. Reaching the exit
    /// uses the ordinary goal sensor; intermediate cells require braking.
    pub fn measure(&mut self, map: &Map, a: &Actor, done: bool) -> bool {
        let Some((to, direction)) = self.goal else {
            return false;
        };
        let mut v = map.centre(to) - a.feet;
        v.y = 0.;
        if done {
            if to != map.weave.maze.goal || v.len() > 1. {
                return false;
            }
        } else if v.len() > 0.070 || a.vel.len() > 0.075 {
            return false;
        }
        self.moves = self.moves.saturating_add(1);
        self.crossed += u32::from(direction == Move::Across);
        self.goal = None;
        self.cell = to;
        self.elapsed = 0;
        true
    }
}
