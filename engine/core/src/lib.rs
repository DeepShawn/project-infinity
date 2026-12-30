//! PROJECT ∞ core: everything here is platform-neutral and deterministic.
//!
//! Rules for this crate (and for every simulation crate built on it):
//! * no OS, DOM or clock access: time comes in as an argument;
//! * no `f64::sin` and friends: transcendental functions go through [`math::m`], which is `libm`
//!   on every target, so a simulation gives the same bits on WASM, x86-64 and AArch64.

pub mod cadence;
pub mod clock;
pub mod codec;
pub mod hash;
pub mod jobs;
pub mod math;
pub mod mesh;
pub mod noise;
pub mod poem;
pub mod rng;
pub mod save;

pub use codec::{Codec, DecodeError, Reader, Writer};
pub use hash::{StateHasher, mix64};
pub use math::*;
pub use rng::Rng;
