//! Platform-owned copies. The game can ask about availability and request
//! an action. The host owns the storage transaction and any change of build.
use super::{Cx, Go, Reply, Screen, pen::*, touch::*};
use inf_renderer::{Align, Look};

pub struct Edition {
    pub build: String,
    pub candidate: String,
    pub ready: u32,
    pub total: u32,
    pub phase: String,
}

impl Edition {
    fn whole(&self) -> bool {
        self.total != 0 && self.ready == self.total
    }
    fn next(&self) -> bool {
        !self.candidate.is_empty()
    }
    fn changing(&self) -> bool {
        matches!(
            self.phase.as_str(),
            "inspect" | "download" | "applying" | "repairing" | "checking"
        )
    }
    fn line(&self) -> &'static str {
        match self.phase.as_str() {
            "inspect" => "正在核对本机副本…",
            "checking" => "正在检查更新，可继续游玩",
            "download" => "正在下载，仍可继续游玩",
            "repairing" => "正在重新下载缺少的文件…",
            "applying" => "正在保存进度，随后重开",
            "disabled" => "当前环境未启用离线保存",
            "busy" => "请先关闭其他游戏和实验室标签页",
            "nosave" => "进度未写入，已取消重开",
            "failed" => "未能核验，请检查网络或储存空间",
            "stale" => "副本与当前版本不同，请重新打开",
            "offline" => "暂时无法联网检查新版本",
            _ if self.next() => "新版本已备好，重开后生效",
            _ if !self.whole() || self.phase == "damaged" => "副本缺件，联网后可尝试修复",
            "current" => "已是最新版本",
            _ => "离线副本已备好",
        }
    }
}

#[derive(Default)]
pub struct Offline {
    asked: bool,
    status: Option<Edition>,
}
impl Screen for Offline {
    fn name(&self) -> &'static str {
        "offline"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        None
    }
    fn peek(&self) -> String {
        let Some(state) = &self.status else {
            return "{}".into();
        };
        format!(
            r#"{{"ready":{},"total":{},"pending":{},"phase":"{}"}}"#,
            state.ready,
            state.total,
            state.next(),
            state.phase
        )
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if !self.asked {
            cx.host.install("inspect");
            self.asked = true;
        }
        self.status = cx.host.edition();
        let Some(state) = &self.status else {
            return Go::Pop(Reply::Left);
        };
        let mut act = None;
        let mut leave = false;
        {
            let mut p = cx.pen();
            let [sl, st, sr, sb] = p.safe;
            let (w, h) = (p.w - sl - sr, p.h - st - sb);
            let u = p.u.min(w / 334.).min(h / 308.);
            p.u = u;
            let c = sl + w * 0.5;
            let y = st + h * 0.49;
            let gap = ((h / u - 308.) / 3.).clamp(0., 50.);
            let dim = of(IVORY, 0.68);
            let good = [0.48, 0.84, 0.85];
            let tint = if state.whole() { good } else { BRASS };
            let apply = state.phase == "applying";
            p.sphere(
                c,
                y,
                (w.max(h) * 0.42).max(194. * u),
                0.09,
                p.time as f32 * 0.14,
            );
            p.spaced(
                c,
                st + 36. * u,
                18. * u,
                0.19,
                "离线与更新",
                Align::Center,
                of(IVORY, 1.),
            );
            if !apply {
                leave = p
                    .orb(
                        id("back"),
                        sl + 30. * u,
                        st + 30. * u,
                        18. * u,
                        Icon::Back,
                        0.,
                    )
                    .clicked
                    || p.touch.struck(Key::Escape)
                    || p.touch.back;
            }
            // Notches are one per file from the actual manifest.
            let top = y - (43. + gap * 0.6) * u;
            let count = state.total.min(96);
            if count != 0 {
                let step = (272. / count as f32).min(19.) * u;
                for i in 0..count {
                    let x = c + (i as f32 - 0.5 * (count - 1) as f32) * step;
                    let present = i * state.total < state.ready * count;
                    let l = if present { 6. } else { 3. } * u;
                    p.ui.line(
                        x,
                        top - l,
                        x,
                        top + l,
                        1.7 * u,
                        if present { of(tint, 0.92) } else { dim },
                    );
                }
            }
            p.text(
                c,
                top - 24. * u,
                16. * u,
                &format!("掌中无限   {}", state.build),
                Align::Center,
                of(IVORY, 0.97),
            );
            let detail = if state.total == 0 {
                "尚未确认离线文件".into()
            } else {
                format!("已缓存   {} / {}   个文件", state.ready, state.total)
            };
            p.text(c, top + 30. * u, 13. * u, &detail, Align::Center, dim);
            p.text(
                c,
                y + 22. * u,
                16. * u,
                state.line(),
                Align::Center,
                of(tint, 1.),
            );
            let note = if state.next() {
                format!("新版   {}", state.candidate)
            } else if state.whole() {
                "浏览器清理储存空间后需要重新下载".into()
            } else {
                "请在有网络时打开游戏".into()
            };
            p.text(c, y + 48. * u, 13. * u, &note, Align::Center, dim);
            if !state.changing() && state.phase != "disabled" {
                let by = y + (78. + gap) * u;
                let fix = state.total > state.ready || state.phase == "damaged";
                let two = state.next() || fix;
                let x = if two { c - 151. * u } else { c - 83. * u };
                if p.pill(
                    id("check"),
                    x,
                    by,
                    if two { 134. } else { 166. } * u,
                    43. * u,
                    "检查更新",
                    !two,
                ) {
                    act = Some("check");
                }
                if two {
                    let (key, label) = if state.next() {
                        ("apply", "保存并重开")
                    } else {
                        ("repair", "修复副本")
                    };
                    if p.pill(id(key), c - 6. * u, by, 157. * u, 43. * u, label, true) {
                        act = Some(key)
                    }
                }
            }
        }
        cx.show(&[], Look::default(), false);
        if leave {
            return Go::Pop(Reply::Left);
        }
        if let Some(action) = act {
            cx.host.install(action)
        }
        Go::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn starting_and_partial_downloads_are_never_described_as_complete() {
        let mut e = Edition {
            build: "test".into(),
            candidate: String::new(),
            phase: "inspect".into(),
            ready: 0,
            total: 0,
        };
        assert!(!e.whole() && e.changing());
        e.phase = "failed".into();
        e.total = 19;
        e.ready = 18;
        assert!(!e.whole() && !e.changing() && !e.line().contains("已备好"));
        e.ready = 19;
        e.phase = "checking".into();
        assert!(e.whole() && e.changing() && e.line().contains("可继续游玩"));
        e.candidate = "next".into();
        e.phase = "nosave".into();
        assert!(e.whole() && e.next() && e.line().contains("已取消重开"));
    }
}
