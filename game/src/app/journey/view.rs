//! Review a file before changing the active journey.
use super::{Pack, Summary, stamp::Mark, switch};
use crate::app::panel::Area;
use crate::app::{Cx, Go, Reply, Screen, pen::*, touch::*};
use inf_renderer::{Align, Look};

pub(in crate::app) struct Passage {
    pack: Option<Pack>,
    stamp: Option<Mark>,
    incoming: bool,
    confirm: bool,
    finished: bool,
    page: usize,
    pages: usize,
    note: &'static str,
}

fn duration(hours: f64) -> String {
    if hours < 1. / 60. {
        "不足 1 分钟".into()
    } else if hours < 1. {
        format!("{} 分钟", (hours * 60.) as u32)
    } else if hours >= 1000. {
        format!("{} 小时", hours as u64)
    } else {
        format!("{hours:.1} 小时")
    }
}

impl Passage {
    pub(in crate::app) fn current(cx: &Cx) -> Self {
        let pack = Pack::collect(cx.host, cx.profile);
        let note = if pack.is_none() {
            "有记录过大或无法读取，未生成文件"
        } else {
            ""
        };
        Self {
            pack,
            incoming: false,
            stamp: None,
            confirm: false,
            finished: false,
            page: 0,
            pages: 1,
            note,
        }
    }
    pub(in crate::app) fn incoming(data: &[u8]) -> Option<Self> {
        let pack = Pack::read(data)?;
        Some(Self {
            pack: Some(pack),
            incoming: true,
            stamp: None,
            confirm: false,
            finished: false,
            page: 0,
            pages: 1,
            note: "",
        })
    }
}

#[derive(PartialEq, Eq)]
enum Action {
    None,
    Back,
    Stamp,
    Export,
    Switch,
    Confirm,
    Abort,
}

impl Screen for Passage {
    fn name(&self) -> &'static str {
        "journey"
    }
    fn chapter(&self) -> String {
        if self.stamp.is_some() { "stamp" } else { "carry" }.into()
    }
    fn checkpoint(&self) -> Option<&'static str> {
        None
    }
    fn peek(&self) -> String {
        let empty = Summary::default();
        let s = self.pack.as_ref().map_or(&empty, |p| &p.info);
        format!(
            r#"{{"preview":{},"confirm":{},"exportable":{},"tick":{},"bodies":{},"hash":"{:016x}","rooms":{},"marks":{},"drafts":{},"scripts":{},"charts":{},"coast":{},"plate":{},"casts":{},"claims":{},"pins":{},"shores":{},"reefs":{},"bows":{},"rays":{},"ears":{},"tapes":{},"duets":{},"rings":{},"spins":{},"letter":{},"flights":{},"rifts":{},"lenses":{},"half":{},"page":{},"pages":{},"dark":{},"depth":{},"second":{},"courier":{},"cities":{},"visit":{},"omitted":{},"stamp":{}}}"#,
            self.incoming,
            self.confirm,
            self.pack.is_some(),
            s.world.map_or(0, |v| v.0),
            s.world.map_or(0, |v| v.1),
            s.digest,
            s.rooms,
            s.marks,
            s.drafts,
            s.scripts,
            s.charts,
            s.coast,
            s.plate,
            s.casts.unwrap_or(0),
            s.claims.unwrap_or(0),
            s.pins.unwrap_or(0),
            s.shores.unwrap_or(0),
            s.rocks.unwrap_or(0),
            s.bows.unwrap_or(0),
            s.rays.unwrap_or(0),
            s.ears.unwrap_or(0),
            s.tapes.unwrap_or(0),
            s.duets,
            s.rings.map_or(-1, |n| n as i32),
            s.spins.map_or(-1, |n| n as i32),
            s.letter.map_or(-1, i32::from),
            s.flights.map_or(-1, |n| n as i32),
            s.rifts.map_or(-1, |n| n as i32),
            s.lenses.map_or(-1, |n| n as i32),
            s.half.map_or(-1, |n| n as i32),
            self.page,
            self.pages,
            s.dark.map_or(-1, |n| n as i32),
            s.depth.map(i32::from).unwrap_or(-1),
            s.second.map(i32::from).unwrap_or(-1),
            s.courier,
            s.cities,
            s.visit.as_ref().map_or(0, |v| v.1),
            s.omitted,
            Mark::summary(self.stamp.as_ref())
        )
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        let away = cx.host.cabin().away();
        let available = cx.host.cabin().available();
        let mut action = Action::None;
        let mut go = Go::Stay;
        {
            let mut p = cx.pen();
            let [sl, st, sr, sb] = p.safe;
            let (w, h) = (p.w - sl - sr, p.h - st - sb);
            let u = p.u.max(1.).min(w / 324.).min(h / 322.);
            p.u = u;
            let (x, y) = (sl + 0.5 * w, st + 0.5 * h);
            let a = p.time as f32 * 0.11;
            p.sphere(x, y, w.max(h) * 0.45, 0.14, a);
            let pressed = p.touch.back || p.touch.struck(Key::Escape);
            if let Some(mark) = &mut self.stamp {
                if mark.draw(&mut p, Area::new(sl, st, w, h)) {
                    self.stamp = None;
                }
            } else if self.confirm {
                p.dim(id("protect"), 0.58);
                p.panel(x - 158. * u, y - 116. * u, 316. * u, 232. * u);
                p.spaced(
                    x,
                    y - 67. * u,
                    17. * u,
                    0.15,
                    "替换之前的副本？",
                    Align::Center,
                    of(IVORY, 1.),
                );
                for (i, line) in [
                    "新行囊会替换已带入的旅程。",
                    "副本内的修改将丢失，建议先导出。",
                    "本机原来的旅程会保留。",
                ]
                .iter()
                .enumerate()
                {
                    p.text(
                        x,
                        y + (-27. + 23. * i as f32) * u,
                        13. * u,
                        line,
                        Align::Center,
                        of(if i == 1 { RED } else { IVORY }, 0.91),
                    );
                }
                let cancel = p.pill(
                    id("decline"),
                    x - 129. * u,
                    y + 52. * u,
                    116. * u,
                    38. * u,
                    "取消",
                    true,
                );
                let yes = p.pill(
                    id("replace-journey"),
                    x + 13. * u,
                    y + 52. * u,
                    116. * u,
                    38. * u,
                    "替换副本",
                    false,
                );
                if pressed || cancel {
                    action = Action::Abort
                } else if yes {
                    action = Action::Switch
                }
            } else {
                let wide = w > h && w > 485. * u;
                let cx = if wide {
                    x + (0.19 * w).min(150. * u)
                } else {
                    x
                };
                let dy = ((h - 320. * u) * 0.36).clamp(0., 82. * u);
                let extra = if wide { 0. } else { dy };
                let top = y - 148. * u - extra;
                let title = if self.incoming {
                    "行囊预览"
                } else if away {
                    "旅程副本"
                } else {
                    "本机旅程"
                };
                let tint = if away || self.incoming { BLUE } else { BRASS };
                let left = if wide {
                    x - (0.285 * w).min(215. * u)
                } else {
                    x
                };
                if self.pack.is_some()
                    && (p.pill(
                        id("postmark"),
                        if wide {
                            left - 36. * u
                        } else {
                            sl + w - 82. * u
                        },
                        if wide { y - 148. * u } else { st + 8. * u },
                        72. * u,
                        40. * u,
                        "星印",
                        false,
                    ) || p.touch.struck(Key::G))
                {
                    action = Action::Stamp;
                }
                if wide || extra > 50. * u {
                    let r = if wide { 56. * u } else { extra * 0.56 };
                    let yy = if wide {
                        y - 22. * u
                    } else {
                        top + extra * 0.76
                    };
                    p.sphere(left, yy, r, 0.86, a * 2.);
                    p.ui.ring(left, yy, r + 9. * u, 0.9 * u, of(tint, 0.5));
                    let (sn, cs) = a.sin_cos();
                    p.ui.disc(
                        left + (r + 9. * u) * cs,
                        yy + (r + 9. * u) * sn,
                        3.5 * u,
                        of(tint, 1.),
                    );
                }
                let yt = if wide {
                    y + 82. * u
                } else {
                    top + extra * 1.78 + 22. * u
                };
                p.spaced(left, yt, 20. * u, 0.27, title, Align::Center, of(IVORY, 1.));
                let y0 = if wide {
                    y - 115. * u
                } else {
                    top + 2. * extra + 58. * u
                };
                let empty = Summary::default();
                let s = self.pack.as_ref().map_or(&empty, |q| &q.info);
                let detail = if self.pack.is_some() {
                    vec![
                        ("足迹", format!("{} 道谜题 · {} 处坐标", s.rooms, s.marks)),
                        (
                            "探索",
                            format!(
                                "{} · {} 份编年",
                                if s.explore { "已启程" } else { "未启程" },
                                s.cities
                            ),
                        ),
                        (
                            "沙盒",
                            s.world.map_or_else(
                                || "未保存".to_owned(),
                                |(t, b)| format!("{b} 颗天体 · 第 {t} 拍"),
                            ),
                        ),
                        (
                            "创作",
                            format!("{} 张图纸 · {} 篇律文", s.drafts, s.scripts),
                        ),
                        (
                            "信差",
                            ["待取火", "已取火", "待回信", "已送达"][s.courier.min(3)].into(),
                        ),
                    ]
                } else {
                    vec![]
                };
                let mut detail = detail;
                if let Some(n) = s.half {
                    detail.push(("月影入城", format!("半食 {n} / 3")));
                }
                if let Some(n) = s.lenses {
                    detail.push(("一星五影", format!("摄得 {n} / 5")));
                }
                if let Some(n) = s.rifts {
                    detail.push(("先到的我", format!("收齐 {n} / 6")));
                }
                if let Some(n) = s.flights {
                    detail.push(("引力渡口", format!("送达 {n} / 5")));
                }
                if let Some(n) = s.letter {
                    detail.push((
                        "断星来信",
                        match n {
                            0 => "起草",
                            1 => "已封题",
                            _ => "已复通",
                        }
                        .into(),
                    ));
                }
                if let Some(n) = s.spins {
                    detail.push(("再转一圈", format!("干涉 {n} / 4")));
                }
                if let Some(n) = s.rings {
                    detail.push(("万象星盘", format!("回环 {n} / 4")));
                }
                if let Some(n) = s.dark {
                    detail.push(("暗星天平", format!("{n} / 3")));
                }
                if let Some(k) = s.depth {
                    let d = crate::meridian::sky::au(k);
                    let value = match s.second {
                        Some(q) => format!("{d:.2} / {:.2} 天文单位", crate::meridian::sky::au(q)),
                        None => format!("测得 {d:.2} 天文单位"),
                    };
                    detail.push(("第七星", value));
                }
                if let Some(n) = s.tapes {
                    detail.push(("逆潮", format!("单灯 {n} 岸 · 双灯书签 {} 份", s.duets)));
                }
                if let Some(n) = s.ears {
                    detail.push(("听见第四维", format!("已辨认 {n} 阵 · 共三阵")));
                }
                if let Some(n) = s.rays {
                    detail.push(("归光钟", format!("已校准 {n} 次 · 共三次")));
                }
                if let Some(n) = s.bows {
                    detail.push(("一箭双界", format!("已抵达 {n} 站 · 共三站")));
                }
                if let Some(n) = s.rocks {
                    detail.push(("绘海", format!("手绘 {n} 格礁石")));
                }
                if let Some(n) = s.shores {
                    detail.push(("相位海", format!("已通过 {n} 座海岸 · 共三座")));
                }
                if let Some(n) = s.pins {
                    detail.push(("星路", format!("截面已固定 {n} 个信号")));
                }
                if let Some(n) = s.claims {
                    detail.push(("世界校样", format!("已复算 {n} 题 · 共三题")));
                }
                if let Some(n) = s.casts {
                    detail.push(("四维拓印", format!("已收 {n} 枚 · 共四枚")));
                }
                if s.plate {
                    detail.push(("三城同刻", "有底片 · 打开时复算".into()));
                }
                if s.coast > 0 {
                    detail.push(("潮汐信标", format!("已过 {} 段 · 共三段", s.coast)));
                }
                if s.charts > 0 {
                    detail.push(("渡星", format!("{} 张航图", s.charts)));
                }
                if let Some((name, tick)) = &s.visit {
                    detail.push(("续行", format!("{name} · 第 {tick} 拍")));
                }
                // Keep a full expedition legible instead of shrinking the
                // type with each new instrument. Page changes never write.
                let paged = detail.len() > 6;
                if paged {
                    self.pages = detail.len().div_ceil(5);
                    self.page = self.page.min(self.pages - 1);
                    let y = y0 + 82. * u + 0.2 * dy;
                    if p.pill(
                        id("list-prev"),
                        cx - 128. * u,
                        y,
                        82. * u,
                        38. * u,
                        "上页",
                        false,
                    ) || p.touch.struck(Key::Left)
                    {
                        self.page = (self.page + self.pages - 1) % self.pages;
                    }
                    if p.pill(
                        id("list-next"),
                        cx + 46. * u,
                        y,
                        82. * u,
                        38. * u,
                        "下页",
                        false,
                    ) || p.touch.struck(Key::Right)
                    {
                        self.page = (self.page + 1) % self.pages;
                    }
                    p.text(
                        cx,
                        y + 23. * u,
                        13. * u,
                        &format!("{} / {}", self.page + 1, self.pages),
                        Align::Center,
                        of(tint, 1.),
                    );
                }
                let (shown, stride) = if paged {
                    let start = self.page * 5;
                    (
                        &detail[start..(start + 5).min(detail.len())],
                        17.35 * u + 0.05 * dy,
                    )
                } else {
                    (
                        &detail[..],
                        (104. * u + 0.2 * dy) / (detail.len().saturating_sub(1).max(1) as f32),
                    )
                };
                for (i, (label, value)) in shown.iter().enumerate() {
                    let yy = y0 + stride * i as f32;
                    p.text(
                        cx - 128. * u,
                        yy,
                        (14. * u).min(stride * 0.87),
                        label,
                        Align::Left,
                        of(tint, 0.9),
                    );
                    p.text(
                        cx + 128. * u,
                        yy,
                        (14. * u)
                            .min(stride * 0.87)
                            .min(196. * u / value.chars().count().max(1) as f32),
                        value,
                        Align::Right,
                        of(IVORY, 0.94),
                    );
                    p.ui.line(
                        cx - 128. * u,
                        yy + 8. * u,
                        cx + 128. * u,
                        yy + 8. * u,
                        0.65 * u,
                        of(IVORY, 0.13),
                    );
                }
                let yy = y0 + 139. * u + 0.2 * dy;
                let line = if !self.note.is_empty() {
                    self.note.to_string()
                } else if s.omitted {
                    "记录不全或非内置房间 · 未随行".to_string()
                } else if self.incoming {
                    format!("{} · 保留本机旅程", duration(s.hours))
                } else {
                    format!("{} · 来信留在本机", duration(s.hours))
                };
                p.text(
                    cx,
                    yy,
                    12. * u,
                    &line,
                    Align::Center,
                    of(if self.note.is_empty() { IVORY } else { BRASS }, 0.80),
                );
                let left = cx - 129. * u;
                if self.incoming {
                    if p.pill(
                        id("carry"),
                        left,
                        yy + 19. * u,
                        258. * u,
                        43. * u,
                        "进入这份旅程",
                        true,
                    ) {
                        action = if available {
                            Action::Confirm
                        } else {
                            Action::Switch
                        }
                    }
                } else if self.pack.is_some()
                    && p.pill(
                        id("pack"),
                        left,
                        yy + 19. * u,
                        258. * u,
                        43. * u,
                        "导出行囊文件",
                        true,
                    )
                {
                    action = Action::Export
                }
                if available && !self.incoming {
                    let label = if away {
                        "切回本机旅程"
                    } else {
                        "继续上次的副本"
                    };
                    if p.word(
                        id("switch-journey"),
                        cx,
                        yy + 90. * u,
                        15.5 * u,
                        0.11,
                        label,
                        of(BRASS, 0.98),
                    ) {
                        action = Action::Switch
                    }
                } else {
                    let s = if self.incoming {
                        "设备设置不变，退出预览不会导入"
                    } else {
                        "在另一台设备打开文件即可预览"
                    };
                    p.text(
                        cx,
                        yy + 87. * u,
                        12.5 * u,
                        s,
                        Align::Center,
                        of(IVORY, 0.69),
                    );
                }
                if pressed
                    || p.orb(
                        id("back"),
                        sl + 28. * u,
                        st + 28. * u,
                        17. * u,
                        Icon::Back,
                        0.,
                    )
                    .clicked
                {
                    action = Action::Back
                }
            }
        }
        if !self.finished {
            match action {
                Action::Back => go = Go::Pop(Reply::Left),
                Action::Stamp => {
                    if let Some(file) = self.pack.as_ref() {
                        let current = if self.incoming {
                            Pack::collect(cx.host, cx.profile)
                        } else {
                            None
                        };
                        self.stamp = Some(Mark::open(file, current.as_ref(), self.incoming, away));
                    }
                }
                Action::Confirm => self.confirm = true,
                Action::Abort => self.confirm = false,
                Action::Switch => {
                    if switch(
                        cx.host,
                        cx.profile,
                        if self.incoming {
                            self.pack.take()
                        } else {
                            None
                        },
                    ) {
                        self.finished = true;
                        cx.keep();
                        go = Go::Home;
                    } else {
                        self.confirm = false;
                        self.note = "未能切换，当前旅程已保留";
                        // A failed preview must never be mistaken for a switch.
                        if self.incoming {
                            self.incoming = false;
                            self.pack = Pack::collect(cx.host, cx.profile)
                        }
                    }
                }
                Action::Export => {
                    self.note = match self.pack.as_ref().and_then(Pack::encode) {
                        None => "文件超过限制，未能导出",
                        Some(b) if cx.host.export("infinity-journey.infinity", &b) => {
                            "已交给系统，请在设备上确认保存"
                        }
                        _ => "设备未接受文件，请重试",
                    }
                }
                Action::None => {}
            }
        }
        cx.show(
            &[],
            Look {
                vignette: 0.,
                ..Look::default()
            },
            false,
        );
        go
    }
}
