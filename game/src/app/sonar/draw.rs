mod scope;
use super::{Act, Bank, Hunt};
use crate::app::{
    pen::*,
    touch::{id, nth},
};
use inf_renderer::Align::{Center, Left, Right};
use std::f32::consts::TAU;
type Color = [f32; 3];
const NIGHT: Color = [0.015, 0.028, 0.055];
const AQUA: Color = [0.43, 0.91, 0.89];
const EMBER: Color = [1., 0.62, 0.35];
const LIGHT: Color = [0.71, 0.79, 0.91];
const PAIR: [Color; 2] = [AQUA, EMBER];
const NAMES: [&str; 3] = ["01  平面", "02  四轴", "03  折声"];
const EARS: [&str; 8] = ["X＋", "X−", "Y＋", "Y−", "Z＋", "Z−", "W＋", "W−"];

fn text(p: &mut Pen, x: f32, y: f32, width: f32, size: f32, s: &str, c: Color) {
    let k = (width / p.width(s, size).max(1.)).min(1.);
    p.text(x, y, size * k, s, Center, of(c, 1.));
}
#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Area {
    fn mid(self) -> f32 {
        self.x + self.w * 0.5
    }
}
impl Bank {
    pub(super) fn draw(&self, p: &mut Pen) -> Act {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let side = w > h * 1.12 && w >= 485.;
        let u =
            p.u.min(w / if side { 625. } else { 318. })
                .min(h / if side { 357. } else { 548. })
                .max(0.1);
        p.u = u;
        p.ui.rect(0., 0., p.w, p.h, 0., of(NIGHT, 1.));
        p.ui.glow(
            l + w * 0.2,
            t + h * 0.16,
            0.58 * w.max(h),
            of([0.04, 0.19, 0.27], 0.35),
        );
        p.ui.glow(
            l + w * 0.84,
            t + h * 0.81,
            0.51 * w.max(h),
            of([0.18, 0.09, 0.15], 0.3),
        );
        let mut result = Act::None;
        let head = t + 25. * u;
        if p.orb(id("ear-back"), l + 26. * u, head, 17. * u, Icon::Back, 0.)
            .clicked
        {
            result = Act::Back
        }
        if p.sign(id("ear-help"), l + w - 26. * u, head, 17. * u, "?", 0.)
            .clicked
        {
            result = if self.help { Act::Back } else { Act::Help }
        }
        let cw = if side {
            (w * 0.49).max(315. * u).min(454. * u)
        } else {
            (w - 22. * u).min(476. * u)
        };
        let cx = if side {
            l + w - cw - 12. * u
        } else {
            l + (w - cw) * 0.5
        };
        let title = if side { (l + cx) * 0.5 } else { l + w * 0.5 };
        p.spaced(
            title,
            head + 5. * u,
            17. * u,
            0.11,
            if self.hunt.is_some() {
                "盲听寻址"
            } else {
                "听见第四维"
            },
            Center,
            of(IVORY, 1.),
        );
        if self.help {
            self.help_panel(
                p,
                Area {
                    x: l,
                    y: t + 50. * u,
                    w,
                    h: h - 50. * u,
                },
            );
            return result;
        }
        let row_w = if side { cw - 42. * u } else { cw };
        let each = (row_w - 12. * u) / 3.;
        let row_y = if side { t + 7. * u } else { t + 53. * u };
        if let Some(h) = &self.hunt {
            let label = format!(
                "{}     第 {} 声 / {}",
                NAMES[self.field.stage],
                h.number(),
                self.field.traces.len()
            );
            text(
                p,
                cx + row_w * 0.5,
                row_y + 23. * u,
                row_w - 14. * u,
                14. * u,
                &label,
                LIGHT,
            );
        } else {
            for (i, name) in NAMES.iter().enumerate() {
                let x = cx + (each + 6. * u) * i as f32;
                if p.pill(
                    nth(id("ear-stage"), i),
                    x,
                    row_y,
                    each,
                    36. * u,
                    name,
                    self.field.stage == i,
                ) {
                    result = Act::Stage(i)
                }
                if self.book.record(i).is_some() {
                    p.ui.disc(x + each - 10. * u, row_y + 9. * u, 2.3 * u, of(AQUA, 1.))
                }
            }
        }
        let cy = if side {
            t + 50. * u + (h - 343. * u) * 0.5
        } else {
            t + h - 297. * u
        };
        let mut view = if side {
            Area {
                x: l + 5. * u,
                y: t + 50. * u,
                w: cx - l - 13. * u,
                h: h - 58. * u,
            }
        } else {
            Area {
                x: l + 5. * u,
                y: t + 96. * u,
                w: w - 10. * u,
                h: cy - t - 100. * u,
            }
        };
        self.scope(p, &mut view, &mut result);
        let header = self.result.unique() && self.hunt.is_none();
        let pad = if header { 42. * u } else { 0. };
        let gesture = p.press(id("ear-field"), view.x, view.y + pad, view.w, view.h - pad);
        if gesture.by[0] != 0. {
            result = Act::Rotate(gesture.by[0] / view.w * TAU)
        }
        let tap = p
            .touch
            .on(id("ear-field"))
            .filter(|finger| gesture.clicked && finger.tapped())
            .map(|finger| finger.pos);
        self.map(p, view, tap, &mut result);
        self.controls(
            p,
            Area {
                x: cx,
                y: cy,
                w: cw,
                h: 291. * u,
            },
            &mut result,
        );
        result
    }
    fn map(&self, p: &mut Pen, v: Area, tap: Option<[f32; 2]>, a: &mut Act) {
        let u = p.u;
        let stage = self.field.stage;
        let (n, groups) = (self.field.traces.len(), self.result.groups);
        let ready = self.result.unique();
        let middle = v.mid();
        if let Some(h) = &self.hunt {
            let (hint, color) = match h.verdict() {
                Some(true) => (format!("已找到  ·  第 {} 次定位命中", h.attempts()), AQUA),
                Some(false) => ("还差一点  ·  比较两行的读数".into(), EMBER),
                None if h.filter().is_some() => {
                    let n = self.field.traces.iter().filter(|t| h.lit(t)).count();
                    (format!("这只听筒指向 {n} 处"), AQUA)
                }
                None => ("找出青色声纹来自哪一点".into(), IVORY),
            };
            text(
                p,
                middle,
                v.y + 19. * u,
                v.w - 18. * u,
                15. * u,
                &hint,
                color,
            );
        } else if ready {
            let width = (v.w - 15. * u).min(253. * u);
            if p.pill(
                id("ear-hunt"),
                middle - width * 0.5,
                v.y,
                width,
                36. * u,
                &format!("全部 {n} 处可辨   ·   盲听寻址"),
                true,
            ) {
                *a = Act::Start;
            }
        } else {
            text(
                p,
                middle,
                v.y + 19. * u,
                v.w,
                16.5 * u,
                &format!("分出 {groups} 组   ·   共 {n} 处"),
                BRASS,
            );
        }
        let mut nearest = None;
        let mut distance = (22. * u).powi(2);
        let (left, right) = if stage == 0 { (0, 0) } else { (-1, 1) };
        let pair = self
            .hunt
            .as_ref()
            .map_or_else(|| self.compare(), |h| [usize::MAX, h.cursor()]);
        let pad = if ready && self.hunt.is_none() {
            18. * u
        } else {
            0.
        };
        let scale = (v.h - 75. * u - pad).min(v.w / (right - left + 1) as f32);
        let (sa, ca) = self.angle.sin_cos();
        for w in left..=right {
            let x = middle + v.w * w as f32 / 3.;
            let y = v.y + (v.h + pad) * 0.5 - 5. * u;
            let base = if stage == 0 {
                scale * 0.168
            } else {
                scale * 0.277
            };
            let project = |xyzw: [i8; 4]| {
                let [i, j, k, _] = xyzw.map(f32::from);
                let (dx, dy, dz) = if stage == 0 {
                    let (s, c) = (self.angle - 0.54).sin_cos();
                    (i * c - j * s, -(i * s + j * c), 0.)
                } else {
                    let deep = i * sa + k * ca;
                    (i * ca - k * sa, 0.38 * deep - 0.86 * j, deep + 0.42 * j)
                };
                [x + base * dx, y + base * dy, dz]
            };
            let tint = if self
                .hunt
                .as_ref()
                .is_some_and(|h| self.field.traces[h.cursor()].site[3] == w)
            {
                [0.86, 0.56, 0.34]
            } else if w < 0 {
                [0.21, 0.76, 0.81]
            } else if w > 0 {
                [0.46, 0.61, 0.96]
            } else {
                [0.29, 0.58, 0.88]
            };
            scope::dial(p, [x, y], scale, self.angle - 0.54, tint);
            let extent = if stage == 0 { 2 } else { 1 };
            for trace in self.field.traces.iter().filter(|q| q.site[3] == w) {
                let [sx, sy, _] = project(trace.site);
                for k in 0..if stage == 0 { 2 } else { 3 } {
                    if trace.site[k] != -extent {
                        continue;
                    }
                    let mut end = trace.site;
                    end[k] = extent;
                    let [ex, ey, _] = project(end);
                    p.ui.line(
                        sx,
                        sy,
                        ex,
                        ey,
                        0.80 * u,
                        of(LIGHT, if stage == 0 { 0.28 } else { 0.185 }),
                    );
                }
            }
            for (j, trace) in self
                .field
                .traces
                .iter()
                .enumerate()
                .filter(|(_, q)| q.site[3] == w)
            {
                let [sx, sy, depth] = project(trace.site);
                if let Some([tx, ty]) = tap {
                    let d = (tx - sx).powi(2) + (ty - sy).powi(2);
                    if d < distance {
                        nearest = Some(j);
                        distance = d;
                    }
                }
                let focused = self.hunt.as_ref().filter(|h| h.filter().is_some());
                let lit = focused.is_none_or(|h| h.lit(trace));
                let c = if self.result.clear[j] && lit {
                    AQUA
                } else {
                    LIGHT
                };
                if focused.is_some() && lit {
                    p.ui.ring(sx, sy, 4. * u, 1. * u, of(AQUA, 0.88));
                }
                let opacity = if pair.contains(&j) || !lit {
                    0.2
                } else {
                    (0.72 + 0.13 * depth).clamp(0.38, 1.)
                };
                p.ui.disc(sx, sy, (2.05 + 0.38 * depth) * u, of(c, opacity));
            }
            for (j, &at) in pair
                .iter()
                .enumerate()
                .skip(usize::from(self.hunt.is_some()))
            {
                let q = &self.field.traces[at];
                if q.site[3] != w {
                    continue;
                }
                let [sx, sy, _] = project(q.site);
                let color = PAIR[j];
                let phase = self
                    .fired
                    .filter(|(k, _)| *k == j)
                    .map_or(1., |(_, t)| ((p.time - t) as f32 / 1.1).clamp(0., 1.));
                p.ui.glow(sx, sy, 21. * u, of(color, 0.56));
                p.ui.ring(
                    sx,
                    sy,
                    (8. + 30. * phase) * u,
                    1.15 * u,
                    of(color, 1. - phase),
                );
                p.ui.ring(sx, sy, 7. * u, 1. * u, of(color, 0.77));
                p.ui.disc(sx, sy, 3.7 * u, of(color, 1.));
            }
            let legend = if stage == 0 {
                "X   ·   Y"
            } else {
                ["W −1", "W 0", "W +1"][(w + 1) as usize]
            };
            p.text(
                x,
                v.y + v.h - 24. * u,
                11.8 * u,
                legend,
                Center,
                of(LIGHT, 0.92),
            );
        }
        if tap.is_some() {
            if self.hunt.is_none() {
                *a = Act::Compare
            } else if let Some(i) = nearest {
                *a = Act::Guess(i)
            }
        }
        let note = if self.hunt.is_some() {
            "轻点选位置  ·  横拖转动"
        } else if ready {
            "横拖转动  ·  轻触换一对位置"
        } else {
            "青橙两点的读数相同  ·  轻触换一对"
        };
        text(p, middle, v.y + v.h - 5. * u, v.w, 11.8 * u, note, LIGHT);
    }
    fn controls(&self, p: &mut Pen, v: Area, a: &mut Act) {
        let (u, x, y, w) = (p.u, v.x, v.y, v.w);
        if let Some(h) = &self.hunt {
            self.guess_panel(p, v, h, a);
        } else {
            let title = if p.time < self.full_until {
                "听筒已满  ·  先点一次收回".into()
            } else {
                format!("选听筒    {} / {}", self.array.size(), self.field.budget())
            };
            p.text(
                x + 4. * u,
                y + 16. * u,
                13. * u,
                &title,
                Left,
                of(IVORY, 1.),
            );
            if self.field.stage == 2 {
                p.text(
                    x + w - 4. * u,
                    y + 16. * u,
                    12. * u,
                    if self.array.turn {
                        "出口沿 W"
                    } else {
                        "出口沿 Z"
                    },
                    Right,
                    of(BRASS, 1.),
                );
            }
            let bw = (w - 15. * u) / 4.;
            for i in 0..self.field.ports() {
                let label = self.receiver(i);
                let px = x + (bw + 5. * u) * (i % 4) as f32;
                let py = y + (27. + 46. * (i / 4) as f32) * u;
                if p.pill(
                    nth(id("ear-pick"), i),
                    px,
                    py,
                    bw,
                    38. * u,
                    label,
                    self.array.has(i),
                ) {
                    *a = Act::Socket(i)
                }
            }
            if self.field.stage == 0 {
                text(
                    p,
                    v.mid(),
                    y + 94. * u,
                    w,
                    13.5 * u,
                    "只用两只听筒，分清所有敲击点。",
                    LIGHT,
                )
            }
        }
        let (l, r) = (x + 59. * u, x + w);
        p.text(l, y + 131. * u, 11.4 * u, "位置", Left, of(LIGHT, 0.82));
        p.text(
            r,
            y + 131. * u,
            11.4 * u,
            "听筒读数  ·  毫秒",
            Right,
            of(LIGHT, 0.82),
        );
        let pair = self
            .hunt
            .as_ref()
            .map_or_else(|| self.compare(), |h| [h.cursor(); 2]);
        for j in 0..2 {
            let py = y + (141. + 45. * j as f32) * u;
            let color = PAIR[j];
            let pressed = p.press(nth(id("ear-sound"), j), x, py, w, 39. * u);
            if pressed.clicked {
                *a = Act::Ping(j)
            }
            let focus = self.fired.filter(|(k, _)| *k == j).map(|(_, t)| p.time - t);
            let bright = pressed.down || focus.is_some_and(|dt| dt < 1.);
            p.ui.rect(
                x,
                py,
                w,
                39. * u,
                9. * u,
                of(color, if bright { 0.18 } else { 0.064 }),
            );
            p.text(
                x + 9. * u,
                py + 24. * u,
                13.5 * u,
                if self.hunt.is_some() {
                    ["来信", "试声"][j]
                } else {
                    ["听甲", "听乙"][j]
                },
                Left,
                of(color, 1.),
            );
            let site = self.field.traces[pair[j]].site;
            let end = if self.field.stage == 0 { 2 } else { 4 };
            let tag = if self.hunt.is_some() && j == 0 {
                "？".to_owned()
            } else {
                site[..end]
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            text(p, l + 18. * u, py + 24. * u, 67. * u, 12.5 * u, &tag, color);
            let q = self.row(j);
            let width = (w - 120. * u) / 4.;
            let mut px = r - width * 0.5;
            for i in (0..q.len()).rev().filter(|&i| self.array.has(i)) {
                let tick = q[i] as f64;
                let angle = tick * 0.005;
                let strength = focus.map_or(0., |dt| {
                    if dt < angle {
                        0.
                    } else {
                        (1. - (dt - angle) / 0.32).max(0.) as f32
                    }
                });
                let count = if tick > 0. {
                    format!("{:.2}", tick * 0.25)
                } else {
                    "—".to_string()
                };
                if strength > 0. {
                    p.ui.glow(px, py + 20. * u, 22. * u, of(color, 0.65 * strength))
                }
                let matched = j == 1 && self.hunt.as_ref().is_some_and(|h| h.signal()[i] == q[i]);
                if matched {
                    p.ui.line(
                        px - 10. * u,
                        py + 31. * u,
                        px + 10. * u,
                        py + 31. * u,
                        1.25 * u,
                        of(AQUA, 0.85),
                    );
                }
                text(
                    p,
                    px,
                    py + 24. * u,
                    width - 3. * u,
                    13. * u,
                    &count,
                    if matched { AQUA } else { IVORY },
                );
                px -= width;
            }
            if self.array.size() == 0 {
                p.text(
                    r - 14. * u,
                    py + 24. * u,
                    12. * u,
                    "先选听筒",
                    Right,
                    of(LIGHT, 0.86),
                );
            }
        }
        if self.hunt.is_some() {
            return;
        }
        let py = y + 244. * u;
        if p.orb(
            id("ear-reset"),
            x + 21. * u,
            py + 20. * u,
            17. * u,
            Icon::Reset,
            0.,
        )
        .clicked
        {
            *a = Act::Reset
        }
        let button = (w - 54. * u) * 0.54;
        let gate = self.field.stage == 2;
        let mid = if gate {
            if self.array.turn {
                "门转回 Z"
            } else {
                "门转向 W"
            }
        } else {
            "换一对"
        };
        if p.pill(
            id("ear-change"),
            x + 47. * u,
            py,
            button,
            40. * u,
            mid,
            false,
        ) {
            *a = if gate { Act::Turn } else { Act::Compare }
        }
        let (name, ready) = if self.marked() {
            (
                if self.book.count() == 3 {
                    "带回声路"
                } else {
                    "下一阵"
                },
                true,
            )
        } else if self.result.unique() {
            ("记下声纹", true)
        } else {
            ("怎样分辨", false)
        };
        if p.pill(
            id("ear-save"),
            x + button + 54. * u,
            py,
            w - button - 54. * u,
            40. * u,
            name,
            ready,
        ) {
            *a = if ready { Act::Stamp } else { Act::Help }
        }
    }
    fn receiver(&self, i: usize) -> &'static str {
        if self.field.stage == 2 && i >= 6 {
            ["斜下", "斜上"][i - 6]
        } else {
            EARS[i]
        }
    }
    fn guess_panel(&self, p: &mut Pen, v: Area, h: &Hunt, a: &mut Act) {
        let (x, y, w, u) = (v.x, v.y, v.w, p.u);
        let channels = self.array.size();
        let gap = 6. * u;
        let bw = (w + gap) / channels as f32 - gap;
        for (j, i) in (0..8).filter(|&i| self.array.has(i)).enumerate() {
            let name = self.receiver(i);
            if p.pill(
                nth(id("ear-light"), i),
                x + (bw + gap) * j as f32,
                y,
                bw,
                39. * u,
                name,
                h.filter() == Some(i),
            ) {
                *a = Act::Light(i)
            }
        }
        let axes = if self.field.stage == 0 { 2 } else { 4 };
        let aw = (w + gap) / axes as f32 - gap;
        let locked = h.verdict() == Some(true);
        let site = self.field.traces[h.cursor()].site;
        for (i, &v) in site.iter().enumerate().take(axes) {
            let label = format!("{}  {v}", ["X", "Y", "Z", "W"][i]);
            let bx = x + (aw + gap) * i as f32;
            if locked {
                text(p, bx + aw * 0.5, y + 74. * u, aw, 14. * u, &label, AQUA)
            } else if p.pill(
                nth(id("ear-axis"), i),
                bx,
                y + 49. * u,
                aw,
                39. * u,
                &label,
                true,
            ) {
                *a = Act::Shift(i, 1)
            }
        }
        let hint = if locked {
            "时间全部相同   ·   点两行再听一次"
        } else {
            "点听筒看等时的点  ·  点坐标逐轴切换"
        };
        text(p, v.mid(), y + 108. * u, w - 8. * u, 12.4 * u, hint, LIGHT);
        let ww = (w - 8. * u) * 0.5;
        if p.pill(
            id("ear-leave"),
            x,
            y + 244. * u,
            ww,
            40. * u,
            "返回布阵",
            false,
        ) {
            *a = Act::Back;
        }
        let label = if locked {
            if h.number() == self.field.traces.len() {
                "全部找到"
            } else {
                "下一声"
            }
        } else {
            "定位"
        };
        if p.pill(
            id("ear-check"),
            x + ww + 8. * u,
            y + 244. * u,
            ww,
            40. * u,
            label,
            true,
        ) {
            *a = Act::Check
        }
    }
    fn help_panel(&self, p: &mut Pen, v: Area) {
        let u = p.u;
        let hints = if self.hunt.is_some() {
            [
                "青色是来信，橙色是你选的位置。",
                "点星图，或逐个点坐标切换 X、Y、Z、W。",
                "点听筒，圈出这一列时间相同的全部位置。",
                "轻触两行试听，声纹按接收时间放慢二十倍。",
                "静音也能解题。比较每一列毫秒数。",
                "两行完全相同，点「定位」核对，再听下一声。",
                "返回布阵时保留听筒，盲听进度不计入旅程。",
            ]
        } else {
            [
                "选几只听筒，让每处敲击都能被认出来。",
                "每个点都可能在同一时刻敲一下。听筒只记最早",
                "的一声，精确到四分之一毫秒。读数按按钮排列。",
                "轻触青、橙两行来听。播放时把间隔拉长二十倍。",
                "两处的读数只要有一项不同，就能分开。",
                "坐标按 X、Y、Z、W 排列。每幅小图是一层 W。",
                [
                    "想象一面镜子穿过两只听筒，哪些点彼此对称？",
                    "只在前三轴听，谁和你隔着一层 W 镜像重合？",
                    "听筒都在普通空间，试着转动另一侧的门。",
                ][self.field.stage],
            ]
        };
        let step = 30. * u;
        let top = v.y + v.h * 0.5 - 3. * step;
        for (j, s) in hints.iter().enumerate() {
            text(
                p,
                v.mid(),
                top + j as f32 * step,
                v.w - 30. * u,
                if j == 0 { 16.5 * u } else { 14. * u },
                s,
                if j == 0 {
                    BRASS
                } else if j == 6 {
                    AQUA
                } else {
                    IVORY
                },
            )
        }
    }
}
