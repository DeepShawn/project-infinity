//! Space and time as data structures.
//!
//! [`gate`] describes how separate spaces are sewn together: a gate is an opening in one space
//! whose far side is another opening, anywhere, at any size and orientation, in four dimensions.
//! [`time`] gives any deterministic simulation pause, rewind, branching and replay.

pub mod gate;
pub mod light;
pub mod time;

pub use gate::{Crossing, Gate, GateNet, SpaceId};
pub use time::{Line, Multiverse, Timeline, World};
