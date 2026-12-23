//! Seeds as verse: every 30-bit universe has exactly one name of the form
//! 「沉默的鲸群在雾中遗忘灯火」, and that sentence is enough to rebuild the universe.

use crate::mix64;

const ADJ: &str = "沉默透明古老漂泊温柔孤独燃烧失重遥远发光迟到易碎无名倒悬冰冷金色青铜半醒折叠潮湿永恒微小巨大盲目流浪寂静颤抖蓝色空心早逝重生未来消逝旋转弯曲柔软锋利迷路远古苍白深红赤足善良疲惫饥饿好奇骄傲谦卑匿名沉睡清醒初生衰老平行对称残缺圆满轻盈沉重自由忠诚虚构真实最后";
const NOUN: &str = "星云鲸群恒星石像信使园丁水手诗人钟表灯塔蝴蝶狐狸飞鸟鹿群孩子巨人幽灵国王旅人工匠渔夫猎人僧侣舞者歌者画师囚徒牧人棋手骑士女巫医师学者彗星行星月亮太阳黑洞尘埃光子引力火山冰川河流山脉森林沙漠海洋风暴雷电雪花种子果实古树青苔蘑菇珊瑚水母章鱼乌鸦白鹤蜘蛛蚁群齿轮";
const PLACE: &str = "雾中深海月下雨夜镜中梦里井底云端山巅雪原荒漠废墟花园迷宫走廊阁楼港口车站桥上岸边林间洞穴火中冰下风里掌心瞳孔耳畔墙后门外窗前屋顶塔尖湖面河底峡谷草原田野孤岛极地赤道边境远方故乡异乡黎明黄昏午夜正午春天盛夏深秋寒冬昨日明天此刻永夜极昼虚空星际彼岸原点尽头缝隙";
const VERB: &str = "遗忘寻找拥抱守护点燃埋葬呼唤等待追逐雕刻编织吞噬孕育聆听凝视折断修补收集放飞播种丈量计算证明描绘抄写阅读翻译背叛原谅亲吻触碰唤醒催眠囚禁释放交换偷走归还借来传递掩盖揭开推动托起拆解重建复制抹去记住怀念想象梦见遇见错过跟随带走留下打磨冶炼驯服喂养解开缝合仰望";
const OBJ: &str = "灯火时间名字影子回声光芒黑夜星辰潮汐钥匙镜子书信地图沙漏琴弦花瓣羽毛贝壳骨头心跳呼吸眼泪微笑谎言真理秘密誓言记忆梦境命运因果维度宇宙银河轨道重力速度温度颜色声音形状边界起点终点碎片灰烬火焰雨滴雪山石头琥珀水晶黄金白银铁链绳索风筝纸船木马面具王冠战争和平自己";

pub const BITS: u32 = 30;
pub const MASK: u32 = (1 << BITS) - 1;

fn word(list: &str, i: u32) -> String { list.chars().skip(i as usize * 2).take(2).collect() }
fn find(list: &str, a: char, b: char) -> Option<u32> {
    let mut it = list.chars();
    let mut i = 0;
    while let (Some(x), Some(y)) = (it.next(), it.next()) { if x == a && y == b { return Some(i) } i += 1 }
    None
}
// A small Feistel network, so neighbouring seeds read nothing alike.
fn round(x: u32, k: u64) -> u32 { (mix64(x as u64 ^ (k << 32) ^ 0x1F2E_3D4C) & 0x7FFF) as u32 }
fn scramble(s: u32) -> u32 { let (mut l, mut r) = (s >> 15 & 0x7FFF, s & 0x7FFF); for k in 0..4 { (l, r) = (r, l ^ round(r, k)) } l << 15 | r }
fn unscramble(s: u32) -> u32 { let (mut l, mut r) = (s >> 15 & 0x7FFF, s & 0x7FFF); for k in (0..4).rev() { (l, r) = (r ^ round(l, k), l) } l << 15 | r }

/// The verse that names `seed` (only its low 30 bits count).
pub fn poem(seed: u32) -> String {
    let c = scramble(seed & MASK);
    let f = |k: u32| c >> (6 * k) & 63;
    format!("{}的{}在{}{}{}", word(ADJ, f(4)), word(NOUN, f(3)), word(PLACE, f(2)), word(VERB, f(1)), word(OBJ, f(0)))
}
fn parse_verse(s: &str) -> Option<u32> {
    let c: Vec<char> = s.chars().filter(|c| !c.is_whitespace() && !"，。、,.「」《》“”\"'".contains(*c)).collect();
    if c.len() != 12 || c[2] != '的' || c[5] != '在' { return None }
    let i = [find(ADJ, c[0], c[1])?, find(NOUN, c[3], c[4])?, find(PLACE, c[6], c[7])?, find(VERB, c[8], c[9])?, find(OBJ, c[10], c[11])?];
    Some(unscramble(i.iter().fold(0, |a, v| a << 6 | v)))
}
/// Any text names a universe: a verse gives exactly its seed, digits give that number, and
/// anything else (a name, a birthday, a line of a song) is hashed.
pub fn seed_from_text(s: &str) -> u32 {
    let s = s.trim();
    if let Some(v) = parse_verse(s) { return v }
    if let Ok(n) = s.parse::<u64>() { if n <= MASK as u64 { return n as u32 } }
    let mut h = 0x6A09_E667_F3BC_C908u64;
    for c in s.chars() { h = mix64(h ^ c as u64) }
    h as u32 & MASK
}
/// Every character a verse can contain, for the font subset.
pub fn alphabet() -> impl Iterator<Item = char> { [ADJ, NOUN, PLACE, VERB, OBJ, "的在"].into_iter().flat_map(|s| s.chars()) }

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test] fn word_lists_have_64_distinct_words() {
        for (n, l) in [("ADJ", ADJ), ("NOUN", NOUN), ("PLACE", PLACE), ("VERB", VERB), ("OBJ", OBJ)] {
            let w: Vec<String> = (0..l.chars().count() as u32 / 2).map(|i| word(l, i)).collect();
            assert_eq!(l.chars().count(), 128, "{n} has {} words", w.len());
            let set: HashSet<_> = w.iter().collect();
            assert_eq!(set.len(), 64, "{n} repeats a word");
        }
    }
    #[test] fn verse_round_trips() {
        for s in (0..MASK).step_by(1_000_003).chain([0, 1, MASK]) { let p = poem(s); assert_eq!(seed_from_text(&p), s, "{p}"); assert_eq!(p.chars().count(), 12) }
        assert_eq!(seed_from_text(" 「沉默的鲸群 在雾中遗忘灯火。」"), seed_from_text("沉默的鲸群在雾中遗忘灯火"));
    }
    #[test] fn numbers_and_free_text_are_seeds_too() {
        assert_eq!(seed_from_text("12345"), 12345);
        assert_eq!(seed_from_text("妈妈"), seed_from_text("妈妈"));
        assert_ne!(seed_from_text("妈妈"), seed_from_text("爸爸"));
        assert!(seed_from_text("99999999999999999999999") <= MASK);
    }
}
