//! Names for things nobody has seen before.

use inf_core::Rng;

const HEAD: &str = "玄青苍赤素碧幽澄霁曜寒烬霜岚渊岫砚鸢";
const TAIL: &str = "霄冥圃穹墟泽蘅璃津洲原汀峤坞曦魄笙舟";
const GALAXY: &str = "漩涡纺锤风车草帽眼泪羽翼车轮贝壳螺旋琴弦";
const NUM: &str = "甲乙丙丁戊己庚辛壬癸";
const LAND: &str = "静忆雾风盐镜空初梦回";
const FORM: &str = "海原谷岸湾丘岭滩野渡";

fn ch(s: &str, r: &mut Rng) -> char { let v: Vec<char> = s.chars().collect(); *r.pick(&v) }

pub fn star(seed: u64) -> String { let mut r = Rng::new(seed ^ 0x57a7); [ch(HEAD, &mut r), ch(TAIL, &mut r)].iter().collect() }
pub fn planet(star: &str, i: usize) -> String { format!("{star}{}", NUM.chars().nth(i % 10).unwrap()) }
pub fn moon(planet: &str, i: usize) -> String { format!("{planet}·{}", ["一", "二", "三", "四", "五", "六"][i % 6]) }
pub fn galaxy(seed: u64) -> String {
    let mut r = Rng::new(seed ^ 0x6a1a);
    let w: Vec<char> = GALAXY.chars().collect();
    let i = r.below(w.len() as u32 / 2) as usize * 2;
    format!("{}{}{}星系", ch(HEAD, &mut r), w[i], w[i + 1])
}
pub fn land(seed: u64) -> String { let mut r = Rng::new(seed ^ 0x1a4d); [ch(LAND, &mut r), ch(FORM, &mut r)].iter().collect() }
/// Peoples name themselves after what they hear.
pub fn people(seed: u64) -> String {
    const A: &str = "阿伊乌塔萨诺洛卡弥娜尔奥";
    const B: &str = "兰维罗恩迦尼德玛瑟良图亚";
    let mut r = Rng::new(seed ^ 0x9e0);
    let mut s = String::new();
    s.push(ch(A, &mut r));
    s.push(ch(B, &mut r));
    if r.chance(0.4) { s.push(ch(B, &mut r)) }
    s
}
/// Every character this module can produce.
pub fn alphabet() -> String { [HEAD, TAIL, GALAXY, NUM, LAND, FORM, "一二三四五六·星系阿伊乌塔萨诺洛卡弥娜尔奥兰维罗恩迦尼德玛瑟良图亚"].concat() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn names_repeat_and_stay_inside_the_alphabet() {
        let a = alphabet();
        for i in 0..200 {
            let s = star(i);
            assert_eq!(s, star(i));
            for n in [&s, &planet(&s, i as usize), &moon(&s, 2), &galaxy(i), &land(i), &people(i)] { assert!(n.chars().all(|c| a.contains(c)), "{n}") }
        }
    }
}
