//! Choices about the device and the hand that holds it.

use super::{Cx, Go, Power, Profile, Reply, Screen, TIER_NAMES, pen::*, touch::*};
use inf_renderer::{Align, Look};

#[derive(Default)]
pub struct Settings {
    confirm: bool,
    cleared: f32,
    signal: super::motion::State,
    trying: bool,
}

impl Settings {
    pub fn new() -> Self {
        Self::default()
    }
}

fn clear_journey(q: &mut Profile) {
    *q = Profile {
        quality: q.quality,
        sound: q.sound,
        music: q.music,
        sense: q.sense,
        buzz: q.buzz,
        gyro: q.gyro,
        flip: q.flip,
        calm: q.calm,
        ..Default::default()
    };
}

/// Lay out the hit areas first. There are at most eight rows in portrait and
/// four in landscape, including phones with a cutout on either end.
struct Layout {
    center: f32,
    bottom: f32,
    left: f32,
    width: f32,
    right: f32,
    edge: f32,
    first: f32,
    row: f32,
    split: bool,
    unit: f32,
}

impl Layout {
    fn new(w: f32, h: f32, [sl, st, sr, sb]: [f32; 4], u: f32, motion: bool) -> Self {
        let (aw, ah) = ((w - sl - sr).max(1.), (h - st - sb).max(1.));
        let u = u.min(aw / 368.).min(ah / 310.);
        let center = sl + aw * 0.5;
        let split = ah < 510. * u || aw > ah * 1.16;
        let rows = if split {
            4.
        } else if motion {
            8.
        } else {
            7.
        };
        let pad = if aw < 530. * u && split { 10. } else { 24. };
        let span = (aw - 2. * pad * u).min(if split { 790. } else { 456. } * u);
        let left = center - span * 0.5;
        let edge = center + span * 0.5;
        let gap = (span * 0.078).clamp(16. * u, 64. * u);
        let width = if split {
            ((span - gap) * 0.55).max(202. * u)
        } else {
            span
        };
        let right = if split { left + width + gap } else { left };
        let row = ((ah - 148. * u) / rows).min(68. * u);
        let first = st + 0.5 * (ah - (rows - 1.) * row) + 4. * u;
        Self {
            center,
            bottom: h - sb,
            left,
            width,
            right,
            edge,
            first,
            row,
            split,
            unit: u,
        }
    }
}

impl Screen for Settings {
    fn name(&self) -> &'static str {
        "settings"
    }

    fn peek(&self) -> String {
        format!(
            r#"{{"motion":"{}","confirm":{},"cleared":{}}}"#,
            self.signal.code(),
            self.confirm,
            self.cleared > 0.0
        )
    }

    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.cleared = (self.cleared - cx.dt).max(0.0);
        use super::motion::{SPIN, State};
        let mut q = cx.profile.clone();
        if (q.gyro || self.trying) && cx.host.caps().motion {
            self.signal = cx.touch.motion.signal(SPIN);
            if self.signal.failed() {
                q.gyro = false;
                self.trying = false;
            } else if self.signal == State::Live {
                q.gyro = true;
                self.trying = false;
            }
        }
        let old_tier = cx.gov.tier;
        let choice = cx.gov.choice();
        let reason = if cx.gov.is_paper() {
            "纸上星海 · 暂用"
        } else if cx.gov.constrained() {
            match cx.gov.power() {
                Power::Hot | Power::Critical => "设备过热 · 暂用",
                Power::Economise => "系统节能 · 暂用",
                _ => "内存不足 · 暂用",
            }
        } else if !cx.gov.auto && choice as usize != old_tier {
            "恢复中 · 暂用"
        } else if choice != q.quality {
            "本次运行"
        } else if cx.gov.auto {
            "自动调节"
        } else {
            "当前画质"
        };
        let status = if self.cleared > 0.0 {
            "旅程已清除，设置已保留".to_owned()
        } else {
            format!("{reason}「{}」", TIER_NAMES[old_tier])
        };
        let (backend, adapter) = cx.r.names();
        let (rw, rh) = cx.r.scene_size();
        let timing = if cx.gov.ms > 0.0 {
            format!(" · {:.0} 毫秒", cx.gov.ms)
        } else {
            String::new()
        };
        let info = |card: &str| {
            format!(
                "{}{}{} · {rw}×{rh}{timing}",
                backend,
                if card.is_empty() { "" } else { " · " },
                card
            )
        };
        let adapter = [
            info(adapter),
            info(&adapter.chars().take(20).chain(['…']).collect::<String>()),
            info(""),
        ];
        let offline = cx.host.edition().is_some();
        let (motion, lab) = (cx.host.caps().motion, cx.host.caps().lab);
        let (mut wants, mut leave, mut wipe, mut change_tier) = (false, false, false, false);
        let mut go = Go::Stay;
        let recording = cx.meter.active();
        {
            let mut p = cx.pen();
            let l = Layout::new(p.w, p.h, p.safe, p.u, motion);
            let (c, u, x, bw) = (l.center, l.unit, l.left, l.width);
            p.u = u;
            let [sl, st, sr, sb] = p.safe;
            let (w, h) = (p.w - sl - sr, p.h - st - sb);
            let turn = p.time as f32 * 0.25;
            p.sphere(c, st + 0.44 * h, w.max(h) * 0.46, 0.10, turn);
            let back = p.touch.struck(Key::Escape) || p.touch.back;
            if self.confirm {
                // No live sliders, navigation or destructive shortcut behind the sheet.
                p.dim(id("veil"), 0.6);
                let y = st + 0.5 * h;
                let d = (w - 28. * u).min(360. * u);
                p.panel(c - d * 0.5, y - 104. * u, d, 208. * u);
                p.spaced(
                    c,
                    y - 58. * u,
                    18. * u,
                    0.12,
                    "清除旅程？",
                    Align::Center,
                    of(IVORY, 1.0),
                );
                for (i, line) in [
                    "将清除探索、编年、关卡、星路和信差。",
                    "保留沙盒、律文、题册和设备设置。",
                    "这一步无法撤销。",
                ]
                .iter()
                .enumerate()
                {
                    p.text(
                        c,
                        y + (-21. + 22. * i as f32) * u,
                        13. * u,
                        line,
                        Align::Center,
                        of(if i == 2 { RED } else { IVORY }, 0.83),
                    );
                }
                let cancel = p.pill(
                    id("dismiss"),
                    c - 130. * u,
                    y + 44. * u,
                    116. * u,
                    37. * u,
                    "取消",
                    true,
                );
                let erase = p.pill(
                    id("confirm"),
                    c + 14. * u,
                    y + 44. * u,
                    116. * u,
                    37. * u,
                    "确认清除",
                    false,
                );
                wipe = erase && !cancel && !back;
                self.confirm = !(cancel || back || wipe);
            } else {
                if p.pill(
                    id("rates"),
                    sl + w - 107. * u,
                    st + 13. * u,
                    94. * u,
                    34. * u,
                    if recording { "记录中" } else { "帧率记录" },
                    recording,
                ) {
                    go = Go::Push(Box::<super::rates::Meter>::default())
                }
                p.spaced(
                    c,
                    st + 35. * u,
                    20. * u,
                    0.5,
                    "设置",
                    Align::Center,
                    of(IVORY, 1.0),
                );
                p.text(
                    c,
                    st + 61. * u,
                    12. * u,
                    &status,
                    Align::Center,
                    of(BRASS, 0.90),
                );
                let label = |p: &mut Pen, at: f32, y: f32, s: &str| {
                    p.text(at, y + 5. * u, 14.5 * u, s, Align::Left, of(IVORY, 0.88));
                };
                let y = l.first;
                let offset = if bw >= 260. * u {
                    label(&mut p, x, y, "画质");
                    58. * u
                } else {
                    0.
                };
                let names = [
                    TIER_NAMES[0],
                    TIER_NAMES[1],
                    TIER_NAMES[2],
                    TIER_NAMES[3],
                    "自动",
                ];
                if let Some(i) = p.choice(
                    id("tier"),
                    x + offset,
                    y - 16. * u,
                    bw - offset,
                    32. * u,
                    &names,
                    choice as usize,
                ) {
                    q.quality = i as u8;
                    change_tier = true;
                }
                let mut y = y + l.row;
                for (k, name, v, hi) in [
                    ("snd", "音量", &mut q.sound, 1.0),
                    ("mus", "音乐", &mut q.music, 1.0),
                    ("sen", "灵敏度", &mut q.sense, 2.5),
                ] {
                    label(&mut p, x, y, name);
                    let mut d = *v as f64;
                    let sense = hi > 2.0;
                    if p.slider(
                        id(k),
                        x + 73. * u,
                        y,
                        bw - 85. * u,
                        &mut d,
                        if sense { 0.3 } else { 0.0 },
                        hi,
                        sense.then_some(1.0),
                    ) {
                        *v = d as f32
                    }
                    y += l.row;
                }
                if l.split {
                    y = l.first + if motion { 0. } else { 0.5 * l.row };
                    let mid = (l.left + bw + l.right) * 0.5;
                    p.ui.line(mid, l.first, mid, l.first + 3. * l.row, 1., of(BRASS, 0.18));
                }
                let short = l.edge - l.right < 196. * u;
                let sw = if short { 52. } else { 68. } * u;
                for (k, name, brief, v) in [
                    ("buz", "振动", "振动", &mut q.buzz),
                    ("gyr", "转动手机来环视", "转动环视", &mut q.gyro),
                    ("flp", "反向拖动视角", "反向拖动", &mut q.flip),
                    ("clm", "减弱闪动与晃动", "减弱闪动", &mut q.calm),
                ] {
                    if k == "gyr" && !motion {
                        continue;
                    }
                    let mut name = if short { brief } else { name };
                    let gyro = k == "gyr";
                    if gyro {
                        name = match self.signal {
                            State::Silent => "无信号 · 可拖动",
                            State::Denied => "未授权 · 可拖动",
                            State::Waiting => "等待读数",
                            State::Asking => "等待授权",
                            _ => name,
                        };
                    }
                    label(&mut p, l.right, y, name);
                    if p.pill(
                        id(k),
                        l.edge - sw,
                        y - 15. * u,
                        sw,
                        30. * u,
                        if gyro && (self.trying || (*v && self.signal != State::Live)) { "取消" }
                        else if *v { "开" } else if gyro && self.signal.failed() { "重试" } else { "关" },
                        *v && (!gyro || self.signal == State::Live),
                    ) {
                        if gyro {
                            wants = !*v && !self.trying;
                            self.trying = wants;
                            self.signal = if wants { State::Asking } else { State::Off };
                            *v = false;
                        } else { *v = !*v; }
                    }
                    y += l.row;
                }
                let gap = if offline { (0.31 * w).min(154. * u) }
                    else if lab { (0.22 * w).min(120. * u) } else { 0. };
                let y = l.bottom - 41. * u;
                if lab
                    && p.word(
                        id("lab"),
                        c - gap,
                        y,
                        14. * u,
                        0.16,
                        "技术实验室",
                        of(BRASS, 0.95),
                    )
                {
                    leave = true
                }
                if offline && p.word(id("offline"), c, y, 14. * u, 0.1, "离线与更新", of(IVORY, 0.90)) {
                    go = Go::Push(Box::<super::offline::Offline>::default())
                }
                if p.word(
                    id("wipe"),
                    c + gap,
                    y,
                    13. * u,
                    0.10,
                    "清除进度",
                    of(IVORY, 0.68),
                ) {
                    self.confirm = true
                }
                if let Some(line) = adapter
                    .iter()
                    .find(|line| p.width(line, 10.5 * u) <= w - 32. * u)
                {
                    p.text(
                        c,
                        l.bottom - 11. * u,
                        10.5 * u,
                        line,
                        Align::Center,
                        of(IVORY, 0.54),
                    );
                }
                if p.orb(
                    id("back"),
                    sl + 30. * u,
                    st + 30. * u,
                    18. * u,
                    Icon::Back,
                    0.0,
                )
                .clicked
                    || back
                {
                    go = Go::Pop(Reply::Left)
                }
            }
        }
        if wants {
            cx.touch.motion.request(SPIN)
        } else if (self.trying || q.gyro) && motion && matches!(go, Go::Stay) {
            cx.touch.motion.watch(SPIN);
        }
        if leave {
            cx.host.lab()
        }
        if wipe {
            clear_journey(&mut q);
            for k in ["visit", "explore", "annals", crate::courier::KEY, crate::braid::exposure::SLOT, crate::ripple::SLOT,crate::reef::SLOT,crate::reef::INCOMING] {
                cx.host.save(k, None)
            }
            self.cleared = 3.0;
        }
        if change_tier {
            cx.gov.choose(q.quality);
            if cx.gov.tier < old_tier {
                cx.r.trim()
            }
            cx.r.set_quality(cx.gov.quality());
        }
        if q != *cx.profile {
            if (q.sound, q.music) != (cx.profile.sound, cx.profile.music) {
                cx.sound.push(inf_audio::Cmd::Level(q.sound, q.music))
            }
            *cx.profile = q;
            cx.keep();
        }
        cx.show(
            &[],
            Look {
                vignette: 0.0,
                ..Look::default()
            },
            false,
        );
        go
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_a_journey_keeps_all_device_preferences() {
        let mut q = Profile {
            quality: 1,
            gyro: true,
            calm: true,
            flip: true,
            buzz: false,
            sense: 1.65,
            sound: 0.17,
            music: 0.28,
            ..Profile::default()
        };
        let preferences = q.clone();
        q.solve("wake", 56, 1);
        q.cores = 12;
        q.once(3);
        clear_journey(&mut q);
        assert_eq!(q, preferences);
    }

    #[test]
    fn safe_areas_leave_distinct_rows_and_footer() {
        for (w, h, safe) in [
            (320., 568., [0., 20., 0., 20.]),
            (568., 320., [42., 0., 36., 21.]),
            (844., 390., [64., 0., 44., 24.]),
            (390., 390., [0.; 4]),
            (1024., 768., [0.; 4]),
            (390., 844., [0., 59., 0., 34.]),
        ] {
            for motion in [false, true] {
                let l = Layout::new(
                    w,
                    h,
                    safe,
                    (f32::min(w, h) / 390.).clamp(0.82, 1.45),
                    motion,
                );
                let u = l.unit;
                assert!(l.row >= 40. * u && l.width >= 200. * u);
                assert!(l.edge - l.right >= 118. * u);
                let rows = if l.split {
                    4.
                } else if motion {
                    8.
                } else {
                    7.
                };
                assert!(l.first - safe[1] > 84. * u);
                assert!(l.first + (rows - 1.) * l.row < l.bottom - 85. * u);
            }
        }
    }
}
