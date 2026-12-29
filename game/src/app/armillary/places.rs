//! Addresses are stable: a saved voyage is a list of ports, not menu indices.
use super::super::{
    Cx, Screen, atlas, axiom, beacon, bezel, braid, dark_star, explore, harbor, imprint, journey,
    letter, loom, meridian, observatory, play, reef, ripple, sandbox, sling, sonar, studio,
    undertow,
};
use crate::armillary::PORTS;

pub(super) const GROUPS: [&str; 6] = ["寻星", "引力", "潮汐", "空间", "旅程", "造物"];
pub(super) const PLACES: [(&str, &str); PORTS] = [
    ("暗星天平", "从三颗亮星的轨道，找出看不见的第四颗。"),
    ("第七星", "借两座观测站，量出远星的距离。"),
    ("渡星", "调好初速，让探针穿过两段历史。"),
    ("一箭双界", "两条历史里的探针，能否同时进门？"),
    ("相位海", "让一座塔安静，另一座塔起浪。"),
    ("逆潮", "倒放海浪，找出发出求救声的灯塔。"),
    ("四维拓印", "从三道截面认出一枚四维晶体。"),
    ("无尽迷宫", "试着从第四维绕过眼前的墙。"),
    ("落星信差", "带一粒星火，给希安送去一处旧址。"),
    ("同一刻", "把三次发现叠在同一张底片上。"),
    ("绘海", "画下海岸，让朋友调出两座塔的潮差。"),
    ("折光工坊", "在折叠的空间里，寄出你设计的谜题。"),
    ("三城同刻", "三座城的光，能落在同一张底片上吗？"),
    ("归光钟", "让光绕过黑洞，再回到你的手中。"),
    ("世界校样", "修改引力，寻找八字轨道越界的时刻。"),
    ("星体沙盒", "创造星群、改变法则、分岔时间。"),
    ("潮汐信标", "等潮水退去，走到镜滩取回镜子。"),
    ("听见第四维", "转动听筒，辨认来自另一维的敲击。"),
    ("折叠房间", "走进二十间房，穿门、倒流、留下回声。"),
    ("合唱时钟", "敲响时钟，让两个节拍在金线相遇。"),
    ("无尽探索", "从星系到街巷，追溯一只动物的祖先。"),
    ("光行时邮局", "调慢光，把一段飞行倒着寄出去。"),
    ("房间工坊", "铺路、造门、试玩，把房间寄给朋友。"),
    ("旅程行囊", "备份这段旅程，或切换到另一段历史。"),
];

pub(super) fn group(i: usize) -> usize {
    i % 12 / 2
}
pub(super) fn page(g: usize) -> [usize; 4] {
    let k = g * 2;
    [k, k + 1, k + 12, k + 13]
}

pub(super) fn open(cx: &Cx, i: usize) -> Option<Box<dyn Screen>> {
    let h = &*cx.host;
    let seed = cx.profile.seed;
    Some(match i {
        0 => Box::new(dark_star::Watch::open(h)),
        1 => Box::new(meridian::Bridge::new(seed, h)),
        2 => Box::new(harbor::Harbor::new(cx.time.to_bits())?),
        3 => Box::new(sling::Range::open(h)),
        4 => Box::new(ripple::Coast::open(h)),
        5 => Box::new(undertow::Harbour::open(h, seed)),
        6 => Box::new(imprint::Desk::open(h)),
        7 => Box::new(play::Play::maze((cx.time * 1000.) as u64 ^ 0x4d, 0)),
        8 => Box::<letter::Post>::default(),
        9 => Box::<braid::Voyage>::default(),
        10 => Box::new(reef::Artist::new(h)),
        11 => Box::new(loom::Desk::author(h)),
        12 => Box::new(observatory::Desk::open(h)),
        13 => Box::new(bezel::Watch::open(h, bezel::Source::reference()?)),
        14 => Box::new(axiom::Desk::open(h)),
        15 => Box::new(sandbox::Sandbox::open(h.load("sandbox"), seed, cx.gov.tier)),
        16 => Box::new(beacon::Beacon::open(h)?),
        17 => Box::new(sonar::Bank::open(h)),
        18 => Box::new(atlas::Atlas::new(cx.profile)),
        19 => Box::new(play::Play::stage(
            crate::levels::STAGES.iter().position(|s| s.id == "chime")?,
        )),
        20 => Box::new(explore::Explore::new(seed, h.load("explore"))),
        21 => harbor::Harbor::office()?,
        22 => Box::new(studio::Studio::resume(h, false)),
        23 => Box::new(journey::Passage::current(cx)),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_six_pairs_of_sectors_partition_the_chart() {
        let mut entries = [false; PORTS];
        for g in 0..GROUPS.len() {
            for i in page(g) {
                assert_eq!(group(i), g);
                assert!(!std::mem::replace(&mut entries[i], true));
            }
        }
        assert!(entries.into_iter().all(|v| v));
        assert!(crate::levels::stage("chime").is_some());
    }
}
