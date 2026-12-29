//! A two-output interferometer. Coordinates on a travelling arm are
//! expressed in the local frame for a preview. Only a return to station
//! 01 recombines the arms. The dial uses the same spinor as scoring.
use super::{
    Act, Chart, Spin, Task,
    dial::{Dial, MINT, SUN},
    draw::Layout,
};
use crate::{
    app::{pen::*, touch::id},
    armillary::{Guide, Route, spin::exits},
};
use inf_core::{Quat, m};
use inf_renderer::Align::{Center, Left, Right};
use std::fmt::Write;

const AZURE: [f32; 3] = [0.29, 0.72, 1.];
const GLOW: [f32; 3] = [1., 0.715, 0.307];
const ASH: [f32; 3] = [0.017, 0.024, 0.061];

pub(super) fn path(r: Route) -> String {
    let mut s = String::from("01");
    for &i in r.hops() {
        let _ = write!(s, " · {:02}", i + 1);
    }
    s
}

impl Chart {
    fn delay(&self) -> f64 {
        if !self.mail() && self.plate.book.test() == Task::Bench {
            m::PI * 0.5 * f64::from(self.phase)
        } else {
            0.
        }
    }
    fn live_rotor(&self) -> Quat {
        if self.preview.is_none()
            && let Some(f) = self.flight
            && let Some(q) = Spin::transit(f.start, f.end, f64::from(smooth(f.t)))
        {
            return q;
        }
        Spin::lift(self.preview.unwrap_or(self.route())).rotor()
    }
    pub(super) fn lamps(&self, p: &mut Pen, d: Dial) {
        let u = p.u;
        let Dial { x, y, r } = d;
        let reference = Spin::lift(self.reference_arm()).rotor();
        let at = self.live_rotor();
        let phase = self.delay();
        let [gold, blue] = exits(reference, at, phase).map(|v| v as f32);
        let band = r * 0.465;
        p.ui.disc(x, y, band, of(ASH, 1.));
        // A screen with a quadratic phase delay. The two colours are
        // the complementary ports of each sample, not a stored pattern.
        let rings = 42;
        for j in (0..rings).rev() {
            let t = (f64::from(j) + 0.5) / f64::from(rings);
            let offset = phase + 2. * m::PI * (2.7 * t * t);
            let [a, b] = exits(reference, at, offset).map(|v| v as f32);
            let fade = 1. - 0.58 * t as f32;
            let tone = mix(AZURE, GLOW, a);
            let alpha = 0.10 + 0.58 * (a - b).abs().powi(2);
            p.ui.ring(
                x,
                y,
                band * 0.856 * t as f32,
                band * 0.95 / rings as f32 + 0.28,
                of(tone, alpha * fade),
            );
        }
        let pi = std::f32::consts::PI;
        for (i, level, color) in [(0., gold, GLOW), (1., blue, AZURE)] {
            let a0 = pi * (i - 0.5) + 0.060;
            let swept = pi - 0.12;
            p.ui.arc(x, y, band, 2. * u, a0, a0 + swept, of(color, 0.22));
            if level > 0.001 {
                p.ui.arc(x, y, band, 3. * u, a0, a0 + swept * level, of(color, 1.));
            }
        }
        // Two wells at the foci. Their radii are fixed and their
        // intensity follows the central phase (zero offset).
        let well = band * 0.268;
        for (sign, level, color) in [(-1., blue, AZURE), (1., gold, GLOW)] {
            let a = x + sign * band * 0.365;
            p.ui.disc(a, y, well * 1.08, of(ASH, 0.98));
            p.ui.ring(a, y, well, 1.1 * u, of(color, 0.72));
            p.ui.glow(a, y, well * 2.9, of(color, 0.85 * level));
            p.ui.glow(a, y, well * 1.45, of(color, level));
            p.ui.disc(a, y, well * 0.28, of(IVORY, level));
        }
        // A triad, projected down the depth axis. A 360° turn brings
        // every endpoint back even though the sign can now be opposite.
        let size = 0.226 * band;
        let pivot = y - band * 0.55;
        for (axis, c) in [
            (inf_core::v3(0., 0., 1.), AZURE),
            (inf_core::v3(0., 1., 0.), MINT),
            (inf_core::v3(1., 0., 0.), IVORY),
        ] {
            let goal = reference.rot(axis);
            let xi = x + size * (goal.y + 0.36 * goal.z) as f32;
            let yi = pivot - size * (goal.x + 0.29 * goal.z) as f32;
            p.ui.ring(xi, yi, (3.65 * u).min(size * 0.24), u, of(c, 0.83));
            let a = at.rot(axis);
            let i = x + size * (a.y + 0.36 * a.z) as f32;
            let j = pivot - size * (a.x + 0.29 * a.z) as f32;
            p.ui.line(x, pivot, i, j, 1.5 * u, of(c, 1.));
            p.ui.disc(i, j, 2.1 * u, of(c, 1.));
        }
        p.ui.disc(x, pivot, 1.4 * u, of(SUN, 1.));
        let offset = if self.mail() && self.desk.selecting() {
            format!("断 {:02}", self.desk.seal().unwrap().lost() + 1)
        } else if self.light() && self.plate.book.test() == Task::Bench {
            format!("φ {}°", 90 * u16::from(self.phase))
        } else if self.preview.is_some() {
            "试航".to_owned()
        } else if self.route().here().port() == 0 {
            "合束".to_owned()
        } else {
            "预读".to_owned()
        };
        let size = (13.3 * u).min(band * 0.212);
        p.text(x, y + band * 0.64, size, &offset, Center, of(IVORY, 0.98));
    }

    pub(super) fn light_state(&self) -> String {
        let task = self.plate.book.test();
        let r = self.route();
        let spin = Spin::lift(r);
        let arm = self.plate.arm();
        let reference = Spin::lift(arm);
        let guide = self.guidance().unwrap_or_default();
        let powers = exits(reference.rotor(), spin.rotor(), self.delay());
        let keep: [bool; 4] = std::array::from_fn(|i| self.plate.book.kept(Task::ALL[i]).is_some());
        let trial = self.preview.map_or([-1., -1.], |r| {
            exits(reference.rotor(), Spin::lift(r).rotor(), self.delay())
        });
        format!(
            r#"{{"light":true,"loop":false,"test":{},"count":{},"steps":{:?},"port":{},"raw":{:?},"spin":{:?},"arm":{:?},"reference":{:?},"phase":{},"power":{:?},"met":{},"marks":{},"kept":{:?},"help":{},"hint":{},"routes":{},"next":{},"trial":{},"trialPower":{:?},"warning":{}}}"#,
            task as u8,
            r.count(),
            r.hops(),
            r.here().port(),
            r.here().raw(),
            spin.raw(),
            arm.hops(),
            reference.raw(),
            self.phase,
            powers,
            self.aligned(),
            self.plate.book.count(),
            keep,
            self.help,
            self.hint,
            guide.count,
            guide.next,
            self.preview.map_or(-1, |v| v.here().port() as i32),
            trial,
            self.warning.is_some()
        )
    }
}

impl Chart {
    pub(super) fn interference(&self, p: &mut Pen, l: Layout, guide: Option<Guide>, act: &mut Act) {
        let Layout { x, y, w, u, .. } = l;
        let book = &self.plate.book;
        let task = book.test();
        let r = book.route();
        let seen = self.preview.unwrap_or(r);
        let met = self.aligned();
        let home = r.here().port() == 0;
        let end = r.count() == task.limit();
        if let Some(i) = p.choice(
            id("beam-stage"),
            x,
            y + 3. * u,
            w,
            38. * u,
            &["熄灯", "半明", "双生", "两圈", "试验台"],
            task as usize,
        ) {
            *act = Act::Pick(i)
        }
        for (i, t) in Task::ALL.iter().copied().enumerate() {
            if book.kept(t).is_some() {
                p.ui.disc(
                    x + w * (i as f32 + 0.5) / 5.,
                    y + 41. * u,
                    2.6 * u,
                    of(MINT, 1.),
                )
            }
        }
        let caption = match task {
            Task::Eclipse => "六步回 01，三根轴都复原。让金灯熄灭。",
            Task::Half => "六步回 01，白针仍指北，两灯各亮一半。",
            Task::Twin => "六步回 01。与参照路朝向相同，金灯熄灭。",
            Task::Double if r.count() < 6 => "先绕六步回 01，熄灭金灯。",
            Task::Double => "再绕六步点亮金灯。两圈只能共用 01 和 07。",
            Task::Bench => "闭环后可存作参照。点中央切换相位。",
        };
        l.line(p, 67., 15.3, caption, IVORY);
        let reference = self.plate.arm();
        let title = if r.count() == 0 && reference.count() > 0 {
            format!("参照  {}", path(reference))
        } else if r.count() == 0 {
            "01   ·   点亮星走，按住试航".to_string()
        } else if r.count() > 6 {
            let mut s = "后六步".to_string();
            for i in &r.hops()[6..] {
                let _ = write!(s, " · {:02}", i + 1);
            }
            s
        } else {
            path(r)
        };
        l.line(p, 98., 16., &title, SUN);
        let q = Spin::lift(seen).rotor();
        let [gold, blue] = exits(Spin::lift(reference).rotor(), q, self.delay());
        let station = if self.preview.is_some() {
            format!("试航 {:02}", seen.here().port() + 1)
        } else {
            format!("{} / {} 步", r.count(), task.limit())
        };
        for (xx, align, c, text) in [
            (x, Left, AZURE, format!("蓝 {:.1}%", 100. * blue)),
            (x + w * 0.50, Center, IVORY, station),
            (x + w, Right, SUN, format!("金 {:.1}%", 100. * gold)),
        ] {
            p.text(xx, y + 130. * u, 14.8 * u, &text, align, of(c, 1.));
        }
        let (line, tint) = if self.preview.is_some() {
            (
                format!("白针离北 {:.1}°  ·  松开取消试航", seen.angle()),
                MINT,
            )
        } else if let Some((s, _)) = self.warning {
            (s.to_owned(), RED)
        } else if met {
            (
                match task {
                    Task::Eclipse => "转过一圈，朝向复原，旋量变号。",
                    Task::Half => "白针没动，横轴翻转了半圈。",
                    Task::Twin => "三根轴完全重合，旋量却相反。",
                    _ => "两圈后，朝向与旋量一同复原。",
                }
                .to_owned(),
                MINT,
            )
        } else if let Some(g) = guide {
            if g.count == 0 {
                ("此路无解。撤回几步试试。".into(), RED)
            } else {
                (format!("下一步看青色星  ·  还剩 {} 条解", g.count), MINT)
            }
        } else if task == Task::Double
            && r.count() >= 6
            && !r
                .hops()
                .get(..6)
                .and_then(|v| Task::Eclipse.load(v))
                .is_some_and(|v| Task::Eclipse.solved(v))
        {
            ("第一圈金灯还亮着。请先熄灯。".into(), RED)
        } else if task == Task::Bench {
            (
                format!(
                    "参照 {} 步  ·  白针离北 {:.1}°",
                    reference.count(),
                    seen.angle()
                ),
                BLUE,
            )
        } else if end {
            (
                if !home {
                    "还没有回到 01。"
                } else if task == Task::Double {
                    "检查第二圈是否和第一圈重叠。"
                } else if task == Task::Half {
                    "白针朝向或灯光还不符。"
                } else {
                    "已回到 01，金灯还亮着。"
                }
                .into(),
                RED,
            )
        } else if task == Task::Eclipse && r.count() == 0 {
            ("试试沿同一条大圆直走，第三步到 07。".into(), BLUE)
        } else {
            (format!("白针离北 {:.1}°  ·  可点引航", r.angle()), BLUE)
        };
        p.ui.line(x, y + 148. * u, x + w, y + 148. * u, u, of(BLUE, 0.21));
        l.line(p, 177., 15., &line, tint);
        let recall = book.kept(task).is_some() && !met;
        let cells = if task == Task::Bench {
            5
        } else if recall {
            4
        } else {
            3
        };
        let width = (w - 8. * u * (cells - 1) as f32) / cells as f32;
        let mut button = |i: usize, key: &str, text: &str, hot: bool, action: Act| {
            if p.pill(
                id(key),
                x + i as f32 * (width + 8. * u),
                y + 196. * u,
                width,
                46. * u,
                text,
                hot,
            ) {
                *act = action
            }
        };
        button(0, "orbit-undo", "撤回", false, Act::Undo);
        button(1, "orbit-reset", "重走", false, Act::Reset);
        if task == Task::Bench {
            button(
                2,
                "beam-keep",
                "存参照",
                home && r.count() != 0,
                Act::Capture,
            );
            button(3, "beam-swap", "换臂", false, Act::SwapArms);
            button(4, "beam-clear", "清参照", false, Act::Clear);
        } else if met {
            button(
                2,
                "orbit-next",
                if task == Task::Double {
                    "试验台"
                } else {
                    "下一题"
                },
                true,
                Act::Page(1),
            );
        } else {
            if end {
                button(2, "orbit-retry", "引航重试", true, Act::Retry)
            } else {
                button(
                    2,
                    "orbit-hint",
                    if self.hint { "关引航" } else { "引航" },
                    self.hint,
                    Act::Hint,
                )
            }
            if recall {
                button(3, "orbit-recall", "调回", true, Act::Recall)
            }
        }
    }
}
