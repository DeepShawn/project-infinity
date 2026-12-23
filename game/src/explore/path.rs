//! Addresses. A place in the universe is a short list of choices, one per scale; everything that
//! is found there grows out of it.

use inf_core::{Quat, V3, codec_struct, hash, m};
use inf_universe::{rules::Rules, stars::StarId, system::{System, Where}, planet::Climate};

/// Metres in a light year, in the radius of a universe, and in the radius of a proton.
pub const LY: f64 = 9.460_73e15;
pub const WEB: f64 = 3.0e24;
pub const PROTON: f64 = 8.4e-16;
/// How many universes lie between a universe and itself, going inwards.
pub const RING: u32 = 3;
/// Decades of length from the rim of a universe to the rim of the one inside its protons.
pub fn once_around() -> f64 { m::log10(WEB / PROTON) }

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Path { pub ring: u32, pub knot: Option<u32>, pub star: Option<StarId>, pub body: Option<Where>, pub spot: Option<V3> }
codec_struct!(Path { ring, knot, star, body, spot });
/// A path together with how one looked at it: enough to stand there again, or to send someone.
#[derive(Clone, Debug, PartialEq)]
pub struct Address { pub seed: u64, pub rules: Option<Rules>, pub path: Path, pub outer: Vec<Path>, pub lg: f64, pub rot: Quat, pub years: f64, pub age: f64, pub fwd: V3, pub pitch: f64 }
codec_struct!(Address { seed, rules, path, outer, lg, rot, years, age, fwd, pitch });
impl Address {
    /// Whether every number in it can be a place. Addresses come from strangers.
    pub fn sane(&self) -> bool {
        let n = |v: &[f64], most: f64| v.iter().all(|x| x.is_finite() && x.abs() <= most);
        let path = |p: &Path| p.ring < RING && p.spot.is_none_or(|s| n(&s.arr(), 10.0) && s.len2() > 0.01);
        path(&self.path) && self.outer.len() <= 32 && self.outer.iter().all(path) && n(&[self.lg, self.pitch], 40.0) && n(&[self.years], 1e7) && n(&[self.age], 1e5) && n(&self.fwd.arr(), 10.0)
            && n(&[self.rot.x, self.rot.y, self.rot.z, self.rot.w], 2.0) && self.rot.dot(self.rot) > 0.1 && self.rules.is_none_or(|r| r.sane())
    }
}

/// Seed and laws of one of the universes on the ring. `own` replaces the laws of the first.
pub fn universe(seed: u64, ring: u32, own: Option<Rules>) -> (u64, Rules) {
    let k = ring % RING;
    let s = if k == 0 { seed } else { hash::seed(seed ^ 0x0153, k as u64) };
    (s, if k == 0 { own.unwrap_or(Rules::home()) } else { Rules::nested(s, k) })
}

/// A length in words people use for lengths of that size.
pub fn length(v: f64) -> String {
    let n = |x: f64, u: &str| if x >= 100.0 { format!("{x:.0} {u}") } else if x >= 10.0 { format!("{x:.1} {u}") } else { format!("{x:.2} {u}") };
    let ly = v / LY;
    let au = v / 1.495_978_707e11;
    if ly >= 1e8 { n(ly / 1e8, "亿光年") } else if ly >= 1e4 { n(ly / 1e4, "万光年") } else if ly >= 0.1 { n(ly, "光年") } else if au >= 0.05 { n(au, "天文单位") }
    else if v >= 1e7 { n(v / 1e7, "万千米") } else if v >= 1e3 { n(v / 1e3, "千米") } else if v >= 1.0 { n(v, "米") } else if v >= 0.01 { n(v * 100.0, "厘米") } else if v >= 1e-3 { n(v * 1e3, "毫米") } else if v >= 1e-6 { n(v * 1e6, "微米") }
    else if v >= 1e-9 { n(v * 1e9, "纳米") } else if v >= 1e-12 { n(v * 1e12, "皮米") } else { n(v * 1e15, "飞米") }
}
/// A stretch of time in words.
pub fn span(years: f64) -> String {
    let y = years.abs();
    let s = if y >= 1e8 { format!("{:.2} 亿年", y / 1e8) } else if y >= 1e4 { format!("{:.0} 万年", y / 1e4) } else if y >= 100.0 { format!("{y:.0} 年") } else if y >= 1.0 { format!("{y:.1} 年") } else if y * 365.25 >= 1.0 { format!("{:.1} 天", y * 365.25) } else if y * 8766.0 >= 1.0 { format!("{:.1} 小时", y * 8766.0) } else { format!("{:.0} 分钟", y * 525_960.0) };
    if years < 0.0 { format!("−{s}") } else { s }
}
pub fn about(s: &System, w: Where) -> (String, String) {
    use inf_physics::cosmos::BodyKind;
    match w {
        Where::Star(i) => {
            let t = &s.stars[i as usize];
            let kind = match t.kind { BodyKind::Hole => return (t.name.clone(), if t.mass > 1e4 { format!("黑洞 · {:.0} 万太阳质量", t.mass / 1e4) } else { format!("黑洞 · {:.1} 太阳质量", t.mass) }), BodyKind::Neutron => "中子星".into(), _ => format!("{} K", (t.temp / 10.0).round() * 10.0) };
            (t.name.clone(), format!("{kind} · {:.2} 太阳质量 · {} 颗行星", t.mass, s.planets.len()))
        }
        _ => {
            let Some(p) = s.planet(w) else { return (String::new(), String::new()) };
            let what = if matches!(w, Where::Moon(..)) && p.land.climate != Climate::Garden { "卫星" } else { p.land.climate.name() };
            (p.name.clone(), format!("{what} · 半径 {:.0} 千米 · {:.0} ℃", p.radius() / 1e3, p.land.temp - 273.0))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::Codec;
    #[test] fn the_ring_closes() {
        for own in [None, Some(Rules { g: 2.0, ..Rules::home() })] {
            let u: Vec<_> = (0..=RING).map(|k| universe(7, k, own)).collect();
            assert_eq!(u[0], u[RING as usize], "three times inwards leads back home");
            assert!(u[1].0 != u[0].0 && u[2].0 != u[1].0 && u[1].1 != u[2].1);
        }
        assert!((39.0..40.0).contains(&once_around()));
    }
    #[test] fn an_address_survives_a_letter() {
        let a = Address { seed: 5, rules: None, path: Path { ring: 1, knot: Some(3), star: Some(StarId { k: 2, x: -4, y: 0, z: 9 }), body: Some(Where::Moon(2, 1)), spot: Some(V3::Y) }, outer: vec![Path::default()], lg: 0.3, rot: Quat::ID, years: 2.5, age: 0.0, fwd: V3::X, pitch: -0.1 };
        assert_eq!(Address::from_bytes(&a.to_bytes()), Ok(a));
        assert_eq!((length(1.7).as_str(), length(3.0e24).as_str(), length(5e-15).as_str()), ("1.70 米", "3.17 亿光年", "5.00 飞米"));
    }
}
