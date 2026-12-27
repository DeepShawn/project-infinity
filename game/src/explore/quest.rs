//! Seven laws lie scattered over the scales. Each is guarded by chambers; who has walked them may
//! rewrite that law in a universe of their own.

use super::{path::*, *};

/// What is known about one of the seven, wherever its universe may be.
pub struct Law { pub name: &'static str, /** One character for the instrument. */ pub sign: &'static str, pub line: &'static str, /** What one may do afterwards. */ pub gift: &'static str, /** Indices into [`crate::levels::STAGES`]. */ pub rooms: &'static [usize] }
pub const LAWS: [Law; 7] = [
    Law { name: "引力", sign: "引", line: "它就在你第一次落脚的地方。", gift: "改写引力的强弱与形状", rooms: &[0, 4, 12] },
    Law { name: "空间", sign: "空", line: "抬头，那颗月亮上有一扇门。", gift: "改写星系旋臂的缠绕", rooms: &[1, 2, 3] },
    Law { name: "时间", sign: "时", line: "星系的中心，时间几乎停住。", gift: "让时间走得更快，或者倒流", rooms: &[7, 8, 9] },
    Law { name: "维度", sign: "维", line: "脚边的晶体里，藏着另一个方向。", gift: "看见万物的第四个坐标", rooms: &[5, 6] },
    Law { name: "光", sign: "光", line: "在一个原子里，光被借走又归还。", gift: "改写光速与光的颜色", rooms: &[11, 13] },
    Law { name: "生命", sign: "生", line: "穿过质子，那片宇宙里也有海。", gift: "改写物质变得有生命的难易", rooms: &[10] },
    Law { name: "自我", sign: "我", line: "一直向内，直到再次看见自己。", gift: "宇宙的边界对你不再是边界", rooms: &[14, 15] },
];
/// Where a law can be found in the universe that belongs to a seed.
#[derive(Clone, Debug, PartialEq)]
pub struct Core { pub law: usize, pub path: Path, pub lg: f64 }
pub fn cores(home: u64, own: Option<Rules>) -> Vec<Core> {
    let first = |ring: u32| { let (s, r) = universe(home, ring, own); Path { ring, ..cradle(s, &r) } };
    let here = first(0);
    let place = Place::new(home, own, here.clone());
    let moon = match here.body { Some(Where::Planet(i)) if place.planet().is_some_and(|p| !p.moons.is_empty()) => Some(Where::Moon(i, 0)), b => b };
    let ground = |p: &Path, n: u64| Path { spot: Place::new(home, own, Path { spot: None, ..p.clone() }).land.map(|l| arrive(&l, n)), ..p.clone() };
    let heart = Path { star: Some(HEART), body: Some(Where::Star(0)), spot: None, ..here.clone() };
    let hole = Place::new(home, own, heart.clone()).hole().unwrap_or(1e-2);
    vec![
        Core { law: 0, path: here.clone(), lg: 0.25 },
        Core { law: 1, path: ground(&Path { body: moon, ..here.clone() }, 5), lg: 0.25 },
        Core { law: 2, path: heart, lg: m::log10(hole * AU * 9.0) },
        Core { law: 3, path: here.clone(), lg: -5.0 },
        Core { law: 4, path: here.clone(), lg: -9.95 },
        Core { law: 5, path: first(1), lg: 0.25 },
        Core { law: 6, path: Path { ring: 0, ..Path::default() }, lg: LW + 0.12 },
    ]
}
/// Which chambers of a law have been walked: how many, of how many.
pub fn walked(law: usize, solved: &dyn Fn(&str) -> bool) -> (usize, usize) { let r = LAWS[law].rooms; (r.iter().filter(|i| solved(crate::levels::STAGES[**i].id)).count(), r.len()) }
pub fn known(law: usize, solved: &dyn Fn(&str) -> bool) -> bool { let (a, b) = walked(law, solved); a == b }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_law_has_a_place_and_every_main_room_belongs_to_one() {
        let c = cores(7, None);
        assert_eq!(c.iter().map(|c| c.law).collect::<Vec<_>>(), (0..7).collect::<Vec<_>>());
        assert_eq!(c, cores(7, None));
        // The moon is another ground than the planet, and the heart holds a black hole.
        assert!(c[1].path != c[0].path && c[1].path.spot.is_some());
        assert!(Place::new(7, None, c[2].path.clone()).hole().is_some());
        assert_eq!(c[5].path.ring, 1);
        let mut rooms: Vec<usize> = LAWS.iter().flat_map(|l| l.rooms.iter().copied()).collect();
        rooms.sort();
        assert_eq!(rooms, (0..crate::levels::LAW_ROOMS).collect::<Vec<_>>());
        let field = &crate::levels::STAGES[crate::levels::LAW_ROOMS..];
        assert_eq!(field.iter().map(|s| s.id).collect::<Vec<_>>(), ["horizon", "spindle", "chime", "tower"]);
        for stage in field {
            let l = crate::levels::build(stage);
            let optical = !crate::survey::stations(&l).unwrap().is_empty();
            let score = crate::chime::Score::parse(&l).unwrap();
            match stage.id {
                "horizon" | "spindle" => assert!(optical && !score.active()),
                "chime" => assert!(!optical && score.periods == [3, 4] && l.plates.is_empty()),
                "tower" => assert!(!optical && score.periods == [4, 6, 8] && l.plates.len() == 2),
                _ => panic!("unclassified field room {}", stage.id),
            }
        }
    }
}
