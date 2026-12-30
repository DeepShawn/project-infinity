//! Procedural worlds at every scale. Everything here is a pure function of a seed.
//!
//! The chain is `web → galaxy → system → planet → (matter) → atom → nucleus`, and the density
//! field inside a nucleus is again a [`web`], grown from the next seed: the scale axis is a loop.

pub mod atom;
pub mod eclipse;
pub mod fft;
pub mod galaxy;
pub mod names;
pub mod parallax;
pub mod planet;
pub mod ranging;
pub mod repeater;
pub mod rules;
pub mod stars;
pub mod system;
pub mod tide;
pub mod web;

/// Black-body colour in linear RGB, normalised to its brightest channel (Tanner Helland's fit).
pub fn blackbody(k: f64) -> [f32; 3] {
    use inf_core::m;
    let t = k.clamp(1000.0, 40_000.0) / 100.0;
    let c = |v: f64| (v / 255.0).clamp(0.0, 1.0);
    let r = if t <= 66.0 { 1.0 } else { c(329.698_727 * m::pow(t - 60.0, -0.133_204_76)) };
    let g = if t <= 66.0 { c(99.470_803 * m::ln(t) - 161.119_568) } else { c(288.122_17 * m::pow(t - 60.0, -0.075_514_85)) };
    let b = if t >= 66.0 { 1.0 } else if t <= 19.0 { 0.0 } else { c(138.517_731 * m::ln(t - 10.0) - 305.044_793) };
    [r, g, b].map(|v| m::pow(v, 2.2) as f32)
}
