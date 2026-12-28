//! The emitter slides along the measured path, at the selected instant.
//! Listening is read-only: the instrument never advances the simulation.
use super::*;
use crate::app::strand::MINT;
use inf_physics::rigid::acoustics::{Paths, Point, listen};

const WALL: [f32; 3] = [0.014, 0.026, 0.056];
const EMBER: [f32; 3] = [1., 0.56, 0.32];
pub(super) struct Scope {
    eye: Eye,
    line: Reading,
    mark: u8,
    solo: Option<usize>,
    yaw: i16,
    turning: Option<(i64, i16)>,
    paths: Paths,
    slow: bool,
    fired: Option<f64>,
    pulses: u32,
    guide: bool,
    pub(super) sonar: bool,
}
impl Scope {
    pub(super) fn new(s: &Session, eye: Eye, line: Reading) -> Self {
        let mut m = Self {
            eye,
            line,
            mark: 0,
            solo: None,
            yaw: 0,
            turning: None,
            paths: Paths::default(),
            slow: false,
            fired: None,
            pulses: 0,
            guide: false,
            sonar: false,
        };
        m.read(s);
        m
    }
    fn distance(&self) -> f64 {
        self.line.distance() * f64::from(self.mark) / 16.
    }
    fn read(&mut self, s: &Session) {
        let ear = Point {
            space: self.eye.0,
            pos: self.eye.1,
        };
        self.paths = if let Some((space, pos)) = self.line.point(self.distance()) {
            listen(&s.now().ar, ear, Point { space, pos })
        } else {
            Paths::default()
        };
        self.fired = None;
        self.solo = None;
    }
    fn span(&self) -> f64 {
        self.paths.arrivals().last().map_or(0., |q| q.seconds())
    }
    fn stretch(&self) -> f64 {
        if self.slow {
            (1.45 / self.span().max(1e-6)).clamp(1., 24.)
        } else {
            1.
        }
    }
    fn select(&mut self, p: &mut Pen, slot: Option<usize>) {
        self.solo = slot;
        self.ring(p);
    }
    fn hear(&self, i: usize) -> bool {
        self.solo.is_none_or(|index| index == i)
    }
    /// Rotate just the receiver. The simulation, the listener's chart
    /// and the position of the source along the ruler all stay fixed.
    fn axes(&self) -> [V4; 2] {
        let [right, back] = [self.eye.2.c[0], self.eye.2.c[2]];
        let (s, c) = inf_core::m::sincos(f64::from(self.yaw).to_radians());
        [right * c + back * s, back * c - right * s]
    }
    fn balance(&self, a: &inf_physics::rigid::acoustics::Arrival) -> f32 {
        sound::pan(a, self.axes()[0], self.eye.3)
    }
    fn turn(&mut self, p: &mut Pen, radius: f32) -> bool {
        let Some(f) = p.touch.on(id("knock-map")).copied() else {
            self.turning = None;
            return false;
        };
        if f.fresh {
            self.turning = None;
        }
        let dx = f.pos[0] - f.start[0];
        if self.turning.is_none() && dx.abs() > 9. * p.u {
            self.turning = Some((f.id, self.yaw));
            self.fired = None;
            if !f.up {
                p.sound.push(Snd::CancelPending);
            }
        }
        let Some((owner, base)) = self.turning else {
            return f.moved;
        };
        if f.id != owner {
            return true;
        }
        if f.lost {
            self.yaw = base;
            self.turning = None;
            return true;
        }
        self.yaw = turned(base, dx / radius.max(1.));
        if f.up {
            self.turning = None;
            self.ring(p);
        }
        true
    }
    fn aim(&self, a: &inf_physics::rigid::acoustics::Arrival, radius: f32) -> [f32; 2] {
        let [right, back] = self.axes();
        let d = radius * (a.seconds() / self.span().max(0.001)) as f32;
        [
            d * a.direction.dot(right) as f32,
            d * a.direction.dot(back) as f32,
        ]
    }
    fn listen_at(&mut self, p: &mut Pen, [x, y]: [f32; 2], radius: f32, panel: [f32; 3]) {
        let u = p.u;
        let tapped = p.press(
            id("knock-map"),
            x - radius,
            y - radius,
            2. * radius,
            2. * radius,
        );
        let [left, top, width] = panel;
        // One continuous hit region, without minimum button sizes extending
        // over neighboring rows. A map tip has a larger target than the row.
        let rows = p.press(id("knock-rows"), left, top + 27.5 * u, width, 115. * u);
        if self.turn(p, radius) {
            return;
        }
        if tapped.clicked && !self.paths.arrivals().is_empty() {
            let mut tips = [[0.; 2]; inf_physics::rigid::acoustics::VOICES];
            let n = self.paths.arrivals().len();
            for (tip, a) in tips.iter_mut().zip(self.paths.arrivals()) {
                *tip = self.aim(a, radius);
            }
            let choice = select_tip(
                &tips[..n],
                [tapped.at[0] - x, tapped.at[1] - y],
                26. * u,
                self.solo,
            );
            if choice != self.solo {
                self.select(p, choice);
            }
        } else if rows.clicked {
            let at = (rows.at[1] - top - 27.5 * u) / (23. * u);
            if (0.0..self.paths.arrivals().len() as f32).contains(&at) {
                let row = at.floor() as usize;
                self.select(p, (self.solo != Some(row)).then_some(row));
            }
        }
    }
    fn ring(&mut self, p: &mut Pen) {
        p.sound.push(Snd::CancelPending);
        let (right, size) = (self.axes()[0], self.eye.3);
        if let Some(cmd) = sound::knock(&self.paths, right, size, self.stretch(), self.solo) {
            p.sound.push(cmd);
            self.fired = Some(p.time);
            self.pulses += 1;
        }
    }
    pub(super) fn peek(&self) -> String {
        let a = self.paths.arrivals();
        let length = a.iter().map(|v| v.length).collect::<Vec<_>>();
        let image = a.iter().map(|v| v.apparent).collect::<Vec<_>>();
        let time = a.iter().map(|v| v.seconds()).collect::<Vec<_>>();
        let pan = a.iter().map(|v| self.balance(v)).collect::<Vec<_>>();
        let hops = a.iter().map(|v| v.hops).collect::<Vec<_>>();
        format!(
            r#"{{"mark":{},"solo":{},"yaw":{},"pan":{pan:?},"guide":{},"pulses":{},"stretch":{},"length":{length:?},"image":{image:?},"time":{time:?},"hops":{hops:?},"limited":{}}}"#,
            self.mark,
            self.solo.map_or(0, |i| i + 1),
            self.yaw,
            self.guide,
            self.pulses,
            self.stretch(),
            self.paths.limited
        )
    }
    pub(super) fn draw(&mut self, p: &mut Pen, s: &Session) -> bool {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let side = w >= h * 1.23;
        let u =
            p.u.min(w / if side { 630. } else { 342. })
                .min(h / if side { 364. } else { 532. });
        p.u = u;
        p.dim(id("knock-shade"), 1.);
        p.ui.rect(0., 0., p.w, p.h, 0., of(WALL, 1.));
        p.ui.glow(
            l + w * 0.26,
            t + h * 0.32,
            w.max(h) * 0.6,
            of([0.04, 0.13, 0.24], 0.45),
        );
        let mid = l + 0.5 * w;
        let head = t + 28. * u;
        if p.orb(id("knock-back"), l + 27. * u, head, 17. * u, Icon::Back, 0.)
            .clicked
            || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            if self.guide {
                self.guide = false;
                return false;
            }
            return true;
        }
        if p.sign(id("knock-guide"), l + w - 27. * u, head, 17. * u, "?", 0.)
            .clicked
        {
            self.guide = !self.guide
        }
        if self.guide {
            p.text(
                mid,
                head + 5. * u,
                17. * u,
                "叩门  ·  声路",
                Align::Center,
                of(IVORY, 1.),
            );
        } else {
            p.text(
                mid - 66. * u,
                head + 5. * u,
                17. * u,
                "叩门",
                Align::Center,
                of(IVORY, 1.),
            );
            if p.pill(
                id("sonar"),
                mid - 29. * u,
                head - 17. * u,
                128. * u,
                34. * u,
                "听见第四维  〉",
                false,
            ) {
                self.sonar = true;
                self.fired = None;
                p.sound.push(Snd::CancelPending)
            }
        }
        if self.guide {
            let rows = [
                (
                    "发声点",
                    "白点是你。把刻度拨到最左侧，听自己的敲击从门后回来。向右拖，改在量尺经过的位置敲。",
                ),
                (
                    "方位",
                    "横拖圆图转头，松手听。向右拖半个直径，前方的声音会转到左耳。点亮点或读数单听，再点合听。重叠时可连点。",
                ),
                (
                    "两种长度",
                    "尺长把沿路各段换算到你这边。声程直接加各段的本地米数。声速每秒三百四十三米。内圈表示早到，竖直和第四轴会投影到图心。",
                ),
                (
                    "听见几声",
                    "只追踪穿过至多四扇门的直达声，显示最早五条。墙会遮挡，箱子不挡声。慢放只拉开到达间隔。",
                ),
            ];
            let width = (w - 40. * u).min(480. * u);
            for (j, (title, body)) in rows.iter().enumerate() {
                let y = t + 77. * u + (h - 69. * u) * j as f32 / 4.;
                let left = mid - width * 0.5;
                p.text(
                    left,
                    y,
                    14. * u,
                    title,
                    Align::Left,
                    of(if j % 2 == 0 { BRASS } else { MINT }, 1.),
                );
                p.para(
                    left + 76. * u,
                    y,
                    width - 76. * u,
                    13.6 * u,
                    1.35,
                    body,
                    Align::Left,
                    of(IVORY, 0.92),
                );
            }
            return false;
        }
        let controls = (w - 32. * u).min(if side {
            (w * 0.50).min(435. * u)
        } else {
            448. * u
        });
        let x = if side {
            l + w - controls - 16. * u
        } else {
            mid - controls * 0.5
        };
        let y = if side {
            t + 51. * u + 0.5 * (h - 358. * u)
        } else {
            t + h - 307. * u
        };
        let pane_w = if side { x - l - 8. * u } else { w };
        let pane_h = if side { h - 55. * u } else { y - t - 52. * u };
        let centre = [l + pane_w / 2., t + 52. * u + pane_h * 0.5];
        let radius = ((pane_h.min(pane_w) - 52. * u) * 0.5).min(240. * u);
        self.listen_at(p, centre, radius, [x, y, controls]);
        self.polar(p, centre, radius);
        self.panel(p, s, x, y, controls);
        false
    }
    fn pulse(&self, p: &Pen, time: f64) -> f32 {
        self.fired.map_or(0., |t| {
            let age = p.time - t - time * self.stretch();
            if age < 0. {
                0.
            } else {
                (1. - age as f32 / 0.32).max(0.)
            }
        })
    }
    fn polar(&self, p: &mut Pen, [x, y]: [f32; 2], radius: f32) {
        let u = p.u;
        let soft = of(BLUE, 0.30);
        for i in 1..=4 {
            p.ui.ring(x, y, radius * i as f32 / 4., u, soft)
        }
        for i in 0..48 {
            let a = std::f32::consts::TAU * i as f32 / 48.;
            let (dx, dy) = a.sin_cos();
            let tip = radius + if i % 6 == 0 { 6. } else { 2.5 } * u;
            p.ui.line(
                x + radius * dx,
                y + radius * dy,
                x + tip * dx,
                y + tip * dy,
                u,
                soft,
            );
        }
        p.ui.line(x - radius, y, x + radius, y, u, soft);
        p.ui.line(x, y - radius, x, y + radius, u, soft);
        let head = match self.yaw {
            0 => "前   ·   横拖转头".to_owned(),
            n if n < 0 => format!("前   ·   向左 {}°", -n),
            n => format!("前   ·   向右 {n}°"),
        };
        let lag = if let Some(i) = self.solo {
            let pan = self.balance(&self.paths.arrivals()[i]);
            if pan.abs() < 0.001 {
                "后   ·   双耳同时".to_owned()
            } else {
                let first = if pan > 0. { "右耳" } else { "左耳" };
                format!(
                    "后   ·   {first}先到 {:.3} ms",
                    1000. * inf_audio::ear_delay(pan)
                )
            }
        } else {
            "后".to_owned()
        };
        for (label, k) in [(&head, -1.), (&lag, 1.)] {
            p.text(
                x,
                y + k * (radius + 16. * u) + 4. * u,
                11.3 * u,
                label,
                Align::Center,
                of(IVORY, 0.86),
            );
        }
        for (k, label) in [(-1., "左"), (1., "右")] {
            p.text(
                x + k * (radius + 15. * u),
                y + 4. * u,
                11.3 * u,
                label,
                Align::Center,
                of(IVORY, 0.65),
            );
        }
        for (i, a) in self.paths.arrivals().iter().enumerate().rev() {
            let [dx, dy] = self.aim(a, radius);
            if !self.hear(i) {
                p.ui.line(x, y, x + dx, y + dy, u, of(BLUE, 0.2));
                p.ui.ring(x + dx, y + dy, 4. * u, u, of(BLUE, 0.42));
                continue;
            }
            if self.solo == Some(i) {
                p.ui.ring(x + dx, y + dy, 12. * u, 1.25 * u, of(BRASS, 0.9));
            }
            let color = if dy > 0. { EMBER } else { MINT };
            let q = self.pulse(p, a.seconds());
            p.ui.line(x, y, x + dx, y + dy, 1.1 * u, of(color, 0.6));
            // On this time plot the radial coordinate measures the
            // remaining delay projected onto the horizontal plane.
            if let Some(t) = self.fired {
                let after = p.time - t;
                let delay = a.seconds() * self.stretch();
                if after >= 0. && after < delay {
                    let left = (1. - after / delay) as f32;
                    let rad = ((dx * dx + dy * dy).sqrt() / u).max(1.);
                    let from = (left + 18. / rad).min(1.);
                    let (cx, cy) = (x + dx * left, y + dy * left);
                    p.ui.line(
                        x + dx * from,
                        y + dy * from,
                        cx,
                        cy,
                        1.6 * u,
                        of(color, 0.94),
                    );
                    p.ui.glow(cx, cy, 17. * u, of(color, 0.92));
                    p.ui.disc(cx, cy, 2.7 * u, of(IVORY, 0.98));
                }
            }
            p.ui.glow(
                x + dx,
                y + dy,
                (13. + 22. * q) * u,
                of(color, 0.5 + q * 0.4),
            );
            p.ui.ring(x + dx, y + dy, (5. + 9. * q) * u, 1.2 * u, of(color, 0.86));
            p.ui.disc(x + dx, y + dy, 2.4 * u, of(color, 1.));
        }
        p.ui.disc(x, y, 3.3 * u, of(IVORY, 1.));
    }
    fn panel(&mut self, p: &mut Pen, s: &Session, x: f32, y: f32, w: f32) {
        let u = p.u;
        let line = |p: &mut Pen, dy: f32, values: [&str; 4], c: [f32; 3]| {
            for (i, v) in values.iter().enumerate() {
                let cx = x + w * [0.10, 0.36, 0.60, 0.87][i];
                let px = (12.5 * u).min((w * 0.22) / p.width(v, 1.).max(0.01));
                p.text(cx, y + dy * u, px, v, Align::Center, of(c, 0.96));
            }
        };
        line(p, 15., ["经过", "尺长 m", "声程 m", "到达 ms"], BRASS);
        p.ui.line(x, y + 25. * u, x + w, y + 25. * u, u, of(IVORY, 0.17));
        for (j, a) in self.paths.arrivals().iter().enumerate() {
            let pos = 43. + 23. * j as f32;
            let col = if a.direction.dot(self.eye.2.c[2]) > 0. {
                EMBER
            } else {
                MINT
            };
            let q = if self.hear(j) {
                self.pulse(p, a.seconds())
            } else {
                0.
            };
            let col = if self.solo == Some(j) {
                BRASS
            } else if self.hear(j) {
                col
            } else {
                [0.54, 0.63, 0.71]
            };
            p.ui.rect(
                x,
                y + (pos - 14.) * u,
                w,
                20. * u,
                4. * u,
                of(
                    col,
                    if self.solo == Some(j) { 0.15 } else { 0.03 } + q * 0.22,
                ),
            );
            let gate = if a.hops == 0 {
                "直达".into()
            } else {
                format!("{} 门", a.hops)
            };
            line(
                p,
                pos,
                [
                    &gate,
                    &format!("{:.2}", a.apparent),
                    &format!("{:.2}", a.length),
                    &format!("{:.2}", a.seconds() * 1000.),
                ],
                col,
            );
        }
        let empty = self.paths.arrivals().is_empty();
        if empty {
            p.text(
                x + w * 0.5,
                y + 77. * u,
                14. * u,
                "没有找到可达的声路",
                Align::Center,
                of(IVORY, 0.87),
            );
        }
        let note = if empty {
            "拨动刻度，换个发声点试试".into()
        } else if let Some(i) = self.solo {
            format!("单听第 {} 路  ·  再点读数合听", i + 1)
        } else if self.paths.limited {
            "点读数单听  ·  只记录最早的五路声".into()
        } else {
            "点读数单听  ·  声速 343 m/s".into()
        };
        p.text(
            x + w * 0.5,
            y + 158. * u,
            11.3 * u,
            &note,
            Align::Center,
            of(IVORY, 0.75),
        );
        // Pen::press expands the round targets to 40 u. Keep the slider
        // clear of that full hit area, not only the painted circles.
        let a = x + 36. * u;
        let width = w - 72. * u;
        let cy = y + 218. * u;
        let minus = p
            .sign(id("knock-minus"), x + 14. * u, cy, 15. * u, "−", 0.)
            .clicked;
        let plus = p
            .sign(id("knock-plus"), x + w - 14. * u, cy, 15. * u, "+", 0.)
            .clicked;
        let drag = p.press(id("knock-at"), a, cy - 17. * u, width, 34. * u);
        let now = self.mark;
        if drag.clicked || drag.down {
            self.mark = ((drag.at[0] - a) / width * 16.).round().clamp(0., 16.) as u8
        }
        if minus {
            self.mark = self.mark.saturating_sub(1)
        }
        if plus {
            self.mark = (self.mark + 1).min(16)
        }
        if self.mark != now {
            p.sound.push(Snd::CancelPending);
            self.read(s);
        }
        for i in 0..=16 {
            let h = u * if i % 4 == 0 { 8. } else { 4. };
            let x = a + width * i as f32 / 16.;
            if self.mark == i {
                p.ui.disc(x, cy, 5. * u, of(BRASS, 1.))
            } else {
                p.ui.line(x, cy - h, x, cy + h, u, of(IVORY, 0.55))
            }
        }
        let label = if self.mark == 0 {
            "发声点  ·  原地".into()
        } else {
            format!("发声点  ·  沿尺 {:.2} 米", self.distance())
        };
        p.text(
            x + w * 0.5,
            y + 191. * u,
            13.8 * u,
            &label,
            Align::Center,
            of(IVORY, 1.),
        );
        let title = if self.slow {
            format!("间隔 ×{:.1}", self.stretch())
        } else {
            "原速".into()
        };
        let foot = y + 250. * u;
        let cut = w * 0.43;
        if p.pill(id("knock-speed"), x, foot, cut, 40. * u, &title, false) {
            self.fired = None;
            self.slow = !self.slow;
            p.sound.push(Snd::CancelPending)
        }
        // Avoid the normal button sound: the recorded onset should only be the strike.
        let start = x + cut + 10. * u;
        let width = x + w - start;
        let press = p.press(id("knock-fire"), start, foot, width, 40. * u);
        p.ui.rect(
            start,
            foot,
            width,
            40. * u,
            20. * u,
            of(
                BRASS,
                if empty {
                    0.31
                } else if press.down {
                    0.80
                } else {
                    1.
                },
            ),
        );
        p.text(
            start + width * 0.5,
            foot + (20. + 15. * 0.36) * u,
            15. * u,
            if self.solo.is_none() {
                "敲一下"
            } else {
                "再听这一路"
            },
            Align::Center,
            of(INK, 1.),
        );
        if press.clicked && !empty {
            self.ring(p)
        }
    }
}

/// One radius under the finger turns the listener by a quarter turn.
/// Quantise the endpoint instead of individual move events, so an identical
/// gesture has the same outcome on a slow and a high refresh rate display.
fn turned(base: i16, radii: f32) -> i16 {
    let turns = (radii.clamp(-4., 4.) * 18.).round() as i16;
    (base + turns * 5 + 180).rem_euclid(360) - 180
}

/// The nearest visible tip wins. Repeated taps on coincident projections
/// visit each path in arrival order before returning to the complete mix.
fn select_tip(
    tips: &[[f32; 2]],
    at: [f32; 2],
    radius: f32,
    selected: Option<usize>,
) -> Option<usize> {
    let dist2 = |q: [f32; 2], a: [f32; 2]| {
        let d = [q[0] - a[0], q[1] - a[1]];
        d[0] * d[0] + d[1] * d[1]
    };
    let nearest = tips
        .iter()
        .copied()
        .min_by(|a, b| dist2(*a, at).total_cmp(&dist2(*b, at)))?;
    if dist2(nearest, at) > radius * radius {
        return None;
    }
    let overlaps = |q: &[f32; 2]| dist2(*q, nearest) <= (radius / 5.).powi(2);
    let from = match selected {
        Some(i) if tips.get(i).is_some_and(overlaps) => i + 1,
        _ => 0,
    };
    (from..tips.len()).find(|&i| overlaps(&tips[i]))
}

#[cfg(test)]
mod tests {
    use super::select_tip;
    #[test]
    fn turning_uses_the_whole_finger_displacement() {
        use super::turned;
        assert_eq!(turned(0, 1.), 90);
        assert_eq!(turned(0, -1.), -90);
        assert_eq!(turned(0, 0.499), 45);
        assert_eq!(turned(90, -2.), -90);
        assert_eq!(turned(90, 1.), -180);
        assert_eq!(turned(-180, -1.), 90);
        assert_eq!(turned(-45, 4.), -45);
        assert_eq!(turned(0, f32::MAX), 0);
    }

    #[test]
    fn superposed_paths_can_each_be_isolated_and_combined_again() {
        let points = [[0., 0.], [0., 40.], [1., 1.], [0., -40.], [0., 0.]];
        let tap = |old| select_tip(&points, [2., 0.], 20., old);
        assert_eq!(tap(None), Some(0));
        assert_eq!(tap(Some(0)), Some(2));
        assert_eq!(tap(Some(2)), Some(4));
        assert_eq!(tap(Some(4)), None);
        assert_eq!(tap(Some(99)), Some(0));
        assert_eq!(select_tip(&points, [0., -36.], 20., Some(0)), Some(3));
        assert_eq!(select_tip(&points, [25., 0.], 20., Some(2)), None);
        assert_eq!(select_tip(&[], [0., 0.], 20., None), None);
    }
}
