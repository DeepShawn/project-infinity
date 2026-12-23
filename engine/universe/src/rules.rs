//! The constants of a universe. Ours are all one; the universes inside our atoms differ.

use inf_core::{Rng, codec_struct, m};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// Strength of gravity and exponent of its law, `F ∝ r^-power`.
    pub g: f64, pub power: f64,
    /// Speed of light, relative to ours in the same units.
    pub c: f64,
    /// How tightly galaxies wind.
    pub twist: f64,
    /// How readily matter becomes alive.
    pub life: f64,
    /// Direction in which light is tinted, in turns around the colour wheel, and how much.
    pub hue: f64, pub tint: f64,
    /// Where along the fourth axis the ground of every world is cut.
    pub w: f64,
    /// Depth in the chain of nested universes.
    pub depth: u32,
}
codec_struct!(Rules { g, power, c, twist, life, hue, tint, w, depth });
impl Rules {
    pub fn home() -> Rules { Rules { g: 1.0, power: 2.0, c: 1.0, twist: 1.0, life: 1.0, hue: 0.6, tint: 0.0, w: 0.0, depth: 0 } }
    /// Laws of the universe found inside a nucleus. Deeper universes stray farther from ours.
    pub fn nested(seed: u64, depth: u32) -> Rules {
        if depth == 0 { return Rules::home() }
        let mut r = Rng::new(seed ^ 0x1a35);
        let far = 1.0 - m::exp(-(depth as f64) * 0.6);
        let around = |r: &mut Rng, k: f64| m::exp(k * far * r.gauss().clamp(-2.0, 2.0));
        Rules {
            g: around(&mut r, 0.7),
            power: 2.0 + if r.chance(0.35 * far) { *r.pick(&[-0.25, 0.1, 0.2, -0.5]) } else { 0.0 },
            c: around(&mut r, 1.6).min(4.0),
            twist: r.range(1.0 - 0.8 * far, 1.0 + 1.2 * far),
            life: around(&mut r, 0.8),
            hue: r.f64(), tint: far * r.range(0.35, 1.0), w: 0.0, depth,
        }
    }
    /// Whether a universe with these laws can be computed at all.
    pub fn sane(&self) -> bool { let r = |v: f64, a: f64, b: f64| v >= a && v <= b; r(self.g, 0.02, 40.0) && r(self.power, 1.2, 2.9) && r(self.c, 0.005, 50.0) && r(self.twist, -8.0, 8.0) && r(self.life, 0.0, 50.0) && r(self.hue, 0.0, 1.0) && r(self.tint, 0.0, 1.0) && r(self.w, -100.0, 100.0) && self.depth < 1000 }
    /// A sentence for the traveller who has just arrived.
    pub fn describe(&self) -> String {
        if self.depth == 0 { return "这里的一切常数都等于一。".into() }
        let g = if self.g > 1.4 { "万物沉重" } else if self.g < 0.7 { "万物轻盈" } else { "引力如常" };
        let c = if self.c < 0.5 { "光走得很慢" } else if self.c > 2.0 { "光走得太快" } else { "光速如常" };
        let p = if self.power > 2.0 { "轨道永不闭合" } else if self.power < 2.0 { "远处的星仍拉着你" } else { "轨道是椭圆" };
        format!("第 {} 重宇宙：{g}，{c}，{p}。", self.depth)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn home_is_ours_and_deeper_is_stranger() {
        assert_eq!(Rules::nested(5, 0), Rules::home());
        let spread = |d| (0..200).map(|s| m::ln(Rules::nested(s, d).c).abs()).sum::<f64>();
        assert!(spread(4) > 1.3 * spread(1));
        assert!((0..100).all(|s| { let r = Rules::nested(s, 3); r.g > 0.05 && r.g < 20.0 && r.c > 0.01 }));
    }
}
