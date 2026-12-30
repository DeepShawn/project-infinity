//! Geometry with one more direction in it.
//!
//! The player lives in a three-dimensional slice of R⁴. This crate knows what that slice looks
//! like ([`slice`]), which shapes there are to be sliced ([`polytope`]), how a whole 4D shape can
//! be seen at once ([`project`]), and how to build mazes that a 3D being cannot solve ([`maze`]).

pub mod chiral;
pub mod fit;
pub mod maze;
pub mod polytope;
pub mod project;
pub mod slice;
pub mod transport;

pub use polytope::{Kind, Polytope};
pub use slice::{Hyperplane, Section};
