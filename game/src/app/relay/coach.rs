//! A cue describes the next physical input. It is only drawn over the
//! corresponding pose; a free camera can always return to that gaze.
use super::{From, Relay};
use crate::{
    app::pen::*,
    chamber::{Chamber, Target},
    session::reel::Move,
};

fn direction([dx, dy]: [i8; 2]) -> String {
    let horizontal = if dx > 0 {
        "右"
    } else if dx < 0 {
        "左"
    } else {
        ""
    };
    let vertical = if dy > 0 {
        "上"
    } else if dy < 0 {
        "下"
    } else {
        ""
    };
    format!("{horizontal}{vertical}")
}

impl Relay {
    pub(super) fn cue_hint(&self, p: &mut Pen, offset: bool) -> Option<String> {
        if self.from != From::Practice
            || self.seek.is_some()
            || self.failed.is_some()
            || offset
            || self.film().verified()
            || self.film().session().now().done
        {
            return None;
        }
        if self.running {
            return Some(
                if self.until.is_some() {
                    "演示中 · 到下一步时自动暂停"
                } else {
                    "连续播放 · 随时可以停下"
                }
                .into(),
            );
        }
        let t = self.film().elapsed();
        let Some((k, cue)) = self.cues.iter().enumerate().find(|(_, c)| c.at == t) else {
            return Some("左右箭头找关键动作 · 点「看一步」试走".into());
        };
        let c = self.film().session().now();
        let action = match cue.kind {
            Move::Walk(dir) => format!("在屏幕左半边向{}推", direction(dir)),
            Move::Tap(tap) => {
                crate::app::play::mark_tap(p, tap);
                let target = c.me().and_then(|a| c.target(a, Chamber::aim(a, tap)));
                match target {
                    Some(Target::Thing(_)) => "点「我来试」，继续后轻点金圈",
                    Some(Target::Gate(_)) => "轻点眼前的门框",
                    Some(Target::Lever(_)) => "轻点拉杆",
                    _ => "轻点金圈中心",
                }
                .into()
            }
            Move::Drop => "点向下的箭头，放下手里的东西".into(),
            Move::Throw => "向前投出".into(),
            Move::Hop => "跨入另一条时间线".into(),
            Move::Reverse { to, fork } => {
                let mode = if fork {
                    "选「留下这条线」"
                } else {
                    "打开沙漏"
                };
                format!("{mode}，回到第 {to} 拍")
            }
            Move::Turn(i) => if i > 0 {
                "向右拖动底部圆环，转入第四维"
            } else {
                "向左拖动底部圆环，切换方向"
            }
            .into(),
            Move::Lean(dir) => format!("把重力罗盘拖向{}方", direction(dir)),
            Move::Law(0, value) => format!("打开律仪，把引力调到 {value:.2}"),
            Move::Law(_, _) => "打开律仪改写法则".into(),
            Move::Sew(_, _) => "连接两扇门，改变前方的路".into(),
            Move::Unsew(_) => "断开这扇门".into(),
            Move::Survey(0) => "在测站甲留印".into(),
            Move::Survey(_) => "在测站乙留印".into(),
            Move::Strike(255) => "空一拍".into(),
            Move::Strike(n) => format!("敲第 {} 口钟", u16::from(n) + 1),
        };
        Some(format!("{}/{}　{action}", k + 1, self.cues.len()))
    }
}
