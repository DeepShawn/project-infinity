//! Local instrument. This observer can see completed submissions but cannot
//! advance a simulation or choose the rendering quality.
use super::{Cx, Display, Go, Governor, Host, Power, Reply, Screen, pen::*, touch::*};
use inf_core::cadence::{Log, Reading, Sample};
use inf_renderer::{Align, Look};
mod chart;
mod storage;
const KEY: &str = "pace";
#[derive(Default)]
pub(super) struct Diary {
    log: Log,
    loaded: bool,
    running: bool,
    dirty: bool,
    unreadable: bool,
}
fn backend(name: &str) -> u8 {
    storage::API
        .iter()
        .position(|s| s.eq_ignore_ascii_case(name))
        .unwrap_or(0) as u8
}
fn scene(screen: &str) -> u8 {
    storage::SCENES
        .iter()
        .position(|s| s.0 == screen)
        .unwrap_or(0) as u8
}
impl Diary {
    pub(super) fn active(&self) -> bool {
        self.running
    }
    pub(super) fn warning(&mut self) {
        if self.running {
            self.log.warning()
        }
    }
    fn open(&mut self, host: &dyn Host) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Some(file) = host.read_disk(KEY) {
            if let Some(v) = storage::unpack(&file) {
                self.log = v
            } else {
                self.unreadable = true
            }
        }
    }
    /// Discard no elapsed time when the user is reviewing the graph.
    /// Persist whole seconds only, on a boundary away from the measurement.
    pub(super) fn suspend(&mut self, host: &mut dyn Host) {
        self.log.cut();
        if self.dirty && !self.log.seconds().is_empty() {
            host.write_disk(KEY, Some(&storage::pack(&self.log)));
            self.dirty = false;
        }
    }
    fn clear(&mut self, host: &mut dyn Host) {
        *self = Self {
            loaded: true,
            ..Self::default()
        };
        host.write_disk(KEY, None);
    }
    fn toggle(&mut self, host: &mut dyn Host) {
        self.suspend(host);
        if !self.unreadable {
            self.running = !self.running
        }
    }
    fn record(&mut self, clock: f64, sample: Sample) {
        if !clock.is_finite() || !(0.0..u64::MAX as f64 / 1e6).contains(&clock) {
            self.log.cut();
            return;
        }
        self.log.submit((clock * 1e6).round() as u64, sample);
        self.dirty = true;
    }
    pub(super) fn finish(
        &mut self,
        host: &mut dyn Host,
        r: &Display,
        gov: &Governor,
        screen: &str,
        before: u64,
    ) {
        if matches!(screen, "guide" | "settings" | "rates" | "offline" | "") {
            self.suspend(host);
        } else if r.presented() != before {
            let now = host.clock();
            let (w, h) = r.scene_size();
            self.record(
                now,
                Sample {
                    scene: scene(screen),
                    backend: backend(r.names().0),
                    quality: gov.tier as u8,
                    pressure: match gov.power() {
                        Power::Normal => 0,
                        Power::Economise => 1,
                        Power::Hot => 2,
                        Power::Critical => 3,
                    },
                    width: w.clamp(1, u16::MAX as u32) as u16,
                    height: h.clamp(1, u16::MAX as u32) as u16,
                },
            );
        }
    }
}

// Samples are suspended in this screen. Take one immutable copy on entry,
// so looking at the chart requires no repeated sort or save-file accesses.
#[derive(Default)]
pub(super) struct Meter {
    ready: bool,
    running: bool,
    bad: bool,
    confirm: bool,
    bins: Vec<inf_core::cadence::Second>,
    stats: Reading,
    peak: u32,
    first: u64,
    selected: usize,
    notice: Option<(&'static str, f32)>,
}
#[derive(Clone, Copy, Default)]
enum Action {
    #[default]
    None,
    Back,
    Toggle,
    Clear,
    Erase,
    Export,
    Slowest,
}
impl Meter {
    fn refresh(&mut self, d: &Diary) {
        self.bins = d.log.seconds().iter().copied().collect();
        self.stats = d.log.reading().unwrap_or_default();
        self.first = d.log.elapsed_us() / 1_000_000 + 1 - self.bins.len() as u64;
        self.peak = self.bins.iter().map(|s| s.frames).max().unwrap_or(0);
        self.selected = self.bins.len().saturating_sub(1);
        self.running = d.running;
        self.bad = d.unreadable;
        self.ready = true;
    }
    fn controls(&mut self, p: &mut Pen, a: chart::Layout) -> Action {
        let u = a.u;
        let x = a.mid();
        let y = a.end() - 55. * u;
        let esc = p.touch.struck(Key::Escape) || p.touch.back;
        if self.confirm {
            chart::label(
                p,
                x,
                a.t + a.h * 0.45,
                a.w,
                20. * u,
                "停止并清空帧率记录？",
                BRASS,
                1.,
            );
            chart::label(
                p,
                x,
                a.t + a.h * 0.45 + 34. * u,
                a.w,
                14. * u,
                "只删除本机记录，保留游戏进度。",
                IVORY,
                0.88,
            );
            let left = p.pill(
                id("pace-cancel"),
                x - 140. * u,
                y,
                130. * u,
                40. * u,
                "保留",
                true,
            );
            let right = p.pill(
                id("pace-erase"),
                x + 10. * u,
                y,
                130. * u,
                40. * u,
                "清空",
                false,
            );
            if esc || left || right {
                self.confirm = false
            }
            return if right && !left && !esc {
                Action::Erase
            } else {
                Action::None
            };
        }
        let back = p
            .orb(
                id("back"),
                a.l + 18. * u,
                a.t + 27. * u,
                18. * u,
                Icon::Back,
                0.,
            )
            .clicked;
        chart::label(
            p,
            x,
            a.t + 34. * u,
            130. * u,
            19. * u,
            "帧率记录",
            IVORY,
            1.,
        );
        let status = if self.running {
            "记录中"
        } else if self.bins.is_empty() {
            "已关闭"
        } else {
            "已暂停"
        };
        let status = if self.bins.is_empty() {
            status.into()
        } else {
            format!("{} · {} 秒", status, self.bins.len())
        };
        let available = (a.w * 0.5 - 54. * u).min(168. * u);
        chart::label(
            p,
            a.l + a.w - available * 0.5,
            a.t + 32. * u,
            available,
            12.5 * u,
            &status,
            if self.running { BRASS } else { BLUE },
            0.94,
        );
        let empty = self.bins.is_empty();
        if !empty {
            chart::plot(p, a, self)
        } else {
            chart::empty(p, a, self.running, self.bad)
        }
        let note = self.notice.map(|v| v.0).unwrap_or(if empty {
            "仅存本机 · 默认关闭"
        } else {
            "拖动看每秒 · 金点表示间隔超过 100 ms"
        });
        chart::label(
            p,
            x,
            a.end() - 70. * u,
            a.w - 5. * u,
            12. * u,
            note,
            IVORY,
            0.79,
        );
        let mut action = Action::None;
        let name = if self.running {
            "暂停"
        } else if empty {
            "开始"
        } else {
            "继续"
        };
        if self.bad {
            if p.pill(
                id("pace-clear"),
                x - 78. * u,
                y,
                156. * u,
                40. * u,
                "清空",
                false,
            ) {
                action = Action::Clear
            }
        } else if empty {
            if p.pill(
                id("pace-toggle"),
                x - 78. * u,
                y,
                156. * u,
                40. * u,
                name,
                true,
            ) {
                action = Action::Toggle
            }
        } else {
            let width = a.w.min(492. * u);
            let gap = 8. * u;
            let w = (width - 3. * gap) * 0.25;
            for (i, (key, text, op)) in [
                ("pace-toggle", name, Action::Toggle),
                ("pace-stall", "最长帧", Action::Slowest),
                ("pace-csv", "导出", Action::Export),
                ("pace-clear", "清空", Action::Clear),
            ]
            .into_iter()
            .enumerate()
            {
                if p.pill(
                    id(key),
                    x - width * 0.5 + i as f32 * (gap + w),
                    y,
                    w,
                    40. * u,
                    text,
                    i == 0,
                ) {
                    action = op
                }
            }
        }
        if back || esc { Action::Back } else { action }
    }
}
impl Screen for Meter {
    fn name(&self) -> &'static str {
        "rates"
    }
    fn peek(&self) -> String {
        let s = self.stats;
        let at = self.bins.get(self.selected);
        format!(
            r#"{{"active":{},"bad":{},"confirm":{},"seconds":{},"pictures":{},"p50":{},"p5":{},"peak":{},"slow":{},"index":{},"frames":{},"gap":{},"scene":"{}","backend":"{}","alerts":{},"tierChanges":{}}}"#,
            self.running,
            self.bad,
            self.confirm,
            s.seconds,
            s.pictures,
            s.median,
            s.fifth,
            s.peak_gap_us,
            s.slow,
            self.selected,
            at.map_or(0, |r| r.frames),
            at.map_or(0, |r| r.worst_us),
            at.map_or("", |r| storage::SCENES[r.last.scene as usize].0),
            at.map_or("", |r| storage::API[r.last.backend as usize]),
            s.alerts,
            s.changes
        )
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if !self.ready {
            cx.meter.open(cx.host);
            cx.meter.suspend(cx.host);
            self.refresh(cx.meter);
        }
        if let Some((_, t)) = &mut self.notice {
            *t -= cx.dt;
            if *t <= 0. {
                self.notice = None
            }
        }
        let mut go = Go::Stay;
        let a = chart::Layout::measure(cx.w, cx.h, cx.safe, cx.u);
        let mut p = cx.pen();
        p.u = a.u;
        p.sphere(a.mid(), a.t + a.h * 0.43, a.h.max(a.w) * 0.66, 0.063, 0.);
        match self.controls(&mut p, a) {
            Action::None => {}
            Action::Back => go = Go::Pop(Reply::Left),
            Action::Toggle => {
                cx.meter.toggle(cx.host);
                self.running = cx.meter.running;
                self.notice = Some((
                    if self.running {
                        "离开设置后开始计时"
                    } else {
                        "已暂停，继续后接着记录"
                    },
                    3.,
                ))
            }
            Action::Clear => self.confirm = true,
            Action::Erase => {
                cx.meter.clear(cx.host);
                self.refresh(cx.meter);
                self.notice = Some(("本机帧率记录已清空", 3.))
            }
            Action::Export => {
                let ok = cx
                    .host
                    .export("infinity-fps.csv", storage::csv(&cx.meter.log).as_bytes());
                self.notice = Some((
                    if ok {
                        "已请求导出 CSV 表格"
                    } else {
                        "设备没有接收表格"
                    },
                    3.,
                ));
            }
            Action::Slowest => {
                self.selected = self
                    .bins
                    .iter()
                    .position(|s| s.worst_us == self.stats.peak_gap_us)
                    .unwrap_or(0);
                self.notice = Some(("已定位到最长提交间隔结束的那一秒", 3.));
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
#[cfg(test)]
mod tests;
