//! One physics engine for galaxies, molecules and falling crates.
//!
//! * [`cosmos`]: long-range forces between bodies, with collisions, tides and black holes;
//! * [`force`]: the law of force itself, as data that players can rewrite;
//! * [`orbit`]: orbital elements and prediction;
//! * [`swarm`]: many particles with short-range forces: molecules, or primitive life;
//! * [`rigid`]: rigid bodies whose native space has four dimensions.

pub mod caustic;
pub mod cosmos;
pub mod echo;
pub mod force;
pub mod ink;
pub mod jacobi;
pub mod membrane;
pub mod orbit;
pub mod photon;
pub mod returning;
pub mod righting;
pub mod rigid;
pub mod swarm;
pub mod sling;
