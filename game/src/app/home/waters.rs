//! On the way from the home sky to a planet, examine both currents through
//! a sphere centred on the chosen density maximum. Time is the Zel'dovich
//! growth parameter in this web, never a reconstructed clock on the planet.
use crate::{
    app::{
        Cx, Go, Reply, Screen,
        explore::Explore,
        pen::*,
        touch::{Key, id},
    },
    prism::{Aim, Route},
};
use inf_audio::Kind;
use inf_core::{Quat, V3, m};
use inf_renderer::{
    Align::Center,
    Layer, Look,
    deep::{Camera, WebView},
};
use inf_universe::web::infall::{Infall, LAST, Proof};
mod glass;

const IN: [f32; 3] = [0.99, 0.72, 0.35];
const OUT: [f32; 3] = [0.32, 0.87, 0.90];

pub(super) struct Waters {
    route: Route,
    points: Vec<V3>,
    origin: Aim,
    slot: u16,
    sky: Infall,
    axes: [V3; 3],
    zoom: f64,
    tick: u16,
    note: &'static str,
    found: Option<(Proof, u16)>,
}

impl Waters {
    pub(super) fn new(sky: Infall, route: Route, points: Vec<V3>, origin: Aim, slot: u16) -> Self {
        Self {
            route,
            points,
            slot,
            origin,
            sky,
            axes: origin.axes,
            zoom: 1.,
            tick: 0,
            note: "",
            found: None,
        }
    }
    fn change(&mut self, to: u16) {
        if self.tick != to {
            self.note = "";
            self.tick = to.min(LAST);
        }
    }
    /// Simultaneous crossings are one event even when two different
    /// directions cross on the same tick.
    fn step(&mut self, forward: bool) {
        let keys = self.sky.currents.iter().flat_map(|c| c.events);
        let to = if forward {
            keys.filter(|&t| t > self.tick).min().unwrap_or(LAST)
        } else {
            keys.filter(|&t| t < self.tick).max().unwrap_or(0)
        };
        self.change(to)
    }
    fn submit(&mut self, answer: Proof) -> bool {
        if self.sky.evidence(self.tick) == Some(answer) {
            self.found = Some((answer, self.tick));
            self.note = "";
            true
        } else {
            self.note = match answer {
                Proof::Together => "找一刻，金与蓝都正好是 6",
                Proof::Apart => "要一边超过 6，另一边还不到 6",
            };
            false
        }
    }
    fn action(&mut self, p: &mut Pen) -> (bool, Option<Proof>) {
        let [l, _, r, b] = p.safe;
        let u = p.u;
        let w = (p.w - l - r - 24. * u).min(432. * u);
        let mid = (p.w + l - r) / 2.;
        let x = mid - w / 2.;
        let y = p.h - b - 54. * u;
        let sy = y - 29. * u;
        let edge = (w * 0.215).min(76. * u);
        // This strip is never available for camera gestures.
        p.touch.area(id("flow-strip"), x, sy - 22. * u, w, 96. * u);
        let mut v = f64::from(self.tick);
        if p.slider(
            id("flow-time"),
            x + edge + 11. * u,
            sy,
            w - 2. * edge - 22. * u,
            &mut v,
            0.,
            f64::from(LAST),
            None,
        ) {
            self.change(v.round() as u16);
        }
        if p.pill(
            id("flow-prev"),
            x,
            sy - 20. * u,
            edge,
            40. * u,
            "前一拍",
            false,
        ) || p.touch.struck(Key::Left)
        {
            self.step(false)
        }
        if p.pill(
            id("flow-next"),
            x + w - edge,
            sy - 20. * u,
            edge,
            40. * u,
            "后一拍",
            false,
        ) || p.touch.struck(Key::Right)
        {
            self.step(true)
        }
        let half = (w - 10. * u) / 2.;
        let right = x + w - half;
        let mut go = false;
        let mut submit = None;
        if let Some((_, tick)) = self.found {
            if p.pill(id("flow-then"), x, y, half, 43. * u, "回到证据", false) {
                self.change(tick)
            }
            go = p.pill(id("flow-sail"), right, y, half, 43. * u, "循星出发", true);
        } else if p.pill(id("flow-together"), x, y, half, 43. * u, "同刻", false) {
            submit = Some(Proof::Together)
        } else if p.pill(id("flow-apart"), right, y, half, 43. * u, "错开", false) {
            submit = Some(Proof::Apart)
        }
        (go, submit)
    }
    fn header(&mut self, p: &mut Pen) -> bool {
        let [l, t, r, b] = p.safe;
        let u = p.u;
        let mid = (p.w + l - r) / 2.;
        let y = t + 30. * u;
        let compact = p.h - t - b < 480. * u;
        let back = p
            .orb(id("back"), l + 28. * u, y, 19. * u, Icon::Back, 0.)
            .clicked
            || p.touch.back
            || p.touch.struck(Key::Escape);
        if p.pill(
            id("flow-reset"),
            p.w - r - 66. * u,
            y - 19. * u,
            59. * u,
            38. * u,
            "重看",
            false,
        ) {
            self.change(0);
            self.axes = self.origin.axes;
            self.zoom = 1.;
            self.note = "";
            self.found = None;
        }
        let caption = if compact {
            format!("星河溯源   {} / 1000", self.tick)
        } else {
            "星河溯源".into()
        };
        p.spaced(
            mid,
            y + 5. * u,
            if compact { 14. } else { 19. } * u,
            0.13,
            &caption,
            Center,
            of(IVORY, 0.98),
        );
        let bars = y + if compact { 36. } else { 52. } * u;
        let width = (p.w - l - r - 20. * u).min(420. * u);
        let counts = self.sky.counts(self.tick);
        for i in 0..2 {
            let c = [IN, OUT][i];
            let cx = mid + (if i == 0 { -1. } else { 1. }) * width * 0.25;
            let n = counts[i];
            let legend = format!("{}   {} / 12", ["入", "出"][i], n);
            p.spaced(
                cx,
                bars,
                if compact { 14. } else { 17. } * u,
                0.08,
                &legend,
                Center,
                of(c, 1.),
            );
            let step = (width * 0.4 / 12.).min(12. * u);
            for j in 0..12 {
                let offset = if j < 6 { -0.24 } else { 0.24 };
                let x = cx + step * (j as f32 - 5.5 + offset);
                p.ui.rect(
                    x - 0.32 * step,
                    bars + 8. * u,
                    0.64 * step,
                    3. * u,
                    1.5 * u,
                    of(c, if j < n { 1. } else { 0.2 }),
                );
            }
        }
        if !compact {
            let label = format!(
                "第 {} 星系团    ·    生长 {} / 1000",
                self.slot + 1,
                self.tick
            );
            p.text(
                mid,
                bars + 38. * u,
                12.5 * u,
                &label,
                Center,
                of(IVORY, 0.79),
            );
        }
        let msg = if !self.note.is_empty() {
            self.note
        } else {
            match self.found {
                Some((Proof::Together, _)) => "同刻 · 有一拍，两边恰好都是 6",
                Some((Proof::Apart, _)) => "错开 · 一边已过 6，另一边还不到 6",
                None => "金入蓝出，能否同刻各过 6 束？",
            }
        };
        let px = if compact { 12.5 } else { 14. };
        let py = p.h - b - if compact { 116. } else { 124. } * u;
        p.text(
            mid,
            py,
            px * u,
            msg,
            Center,
            of(if self.note.is_empty() { IVORY } else { BRASS }, 1.),
        );
        if !compact && self.found.is_none() && self.note.is_empty() {
            p.text(
                mid,
                py - 26. * u,
                11.5 * u,
                "拖动时间，或逐拍查看穿越",
                Center,
                of(IVORY, 0.68),
            );
        }
        back
    }
}
impl Screen for Waters {
    fn name(&self) -> &'static str {
        "infall"
    }
    fn peek(&self) -> String {
        let result = match self.found {
            None => 0,
            Some((Proof::Together, _)) => 1,
            Some((Proof::Apart, _)) => 2,
        };
        format!(
            r#"{{"knot":{},"tick":{},"area":{},"counts":{:?},"result":{},"note":"{}","held":{},"surface":"{:016x}","zoom":{},"axis":{:?}}}"#,
            self.slot,
            self.tick,
            self.sky.radius,
            self.sky.counts(self.tick),
            result,
            self.note,
            self.found.map_or(0, |(_, tick)| tick),
            self.route.surface,
            self.zoom,
            self.axes[2].arr()
        )
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        let g = cx.touch.gesture();
        if g.n > 0 {
            let [right, up, back] = self.axes;
            let q = Quat::from_rotvec(
                (up * (-f64::from(g.pan[0])) + right * (-f64::from(g.pan[1]))) * 0.008
                    + back * f64::from(g.twist),
            );
            self.axes = self.axes.map(|axis| q.rot(axis).norm());
        }
        self.zoom = (self.zoom * m::exp(f64::from(g.zoom))).clamp(0.62, 1.28);
        let old = self.sky.counts(self.tick);
        let (go, submit) = self.action(&mut cx.pen());
        if let Some(answer) = submit {
            let ok = self.submit(answer);
            cx.play(if ok { Kind::Goal } else { Kind::Deny }, 0.7, 1.);
            if ok {
                cx.host.buzz(20)
            }
        } else if old != self.sky.counts(self.tick) {
            cx.play(
                Kind::Glass,
                0.34,
                if old[0] != self.sky.counts(self.tick)[0] {
                    1.2
                } else {
                    0.82
                },
            );
        }
        let camera = self.paint(&mut cx.pen());
        let back = self.header(&mut cx.pen());
        // A graphics reset can evict a web while its puzzle is still
        // open. The 24 captured traces remain available to play.
        let key = self.route.seed;
        let live =
            cx.r.knots(key).and_then(|a| a.get(usize::from(self.slot))) == Some(&self.sky.centre);
        let layers = [Layer::Web(WebView {
            key,
            cam: camera,
            fade: 1.,
            growth: f32::from(self.tick) / f32::from(LAST),
            hue: 0.,
            bright: 0.10,
            dial: false,
            glass: false,
        })];
        let look = Look {
            bloom: 0.08,
            tan: camera.tan.map(|z| z as f32),
            ..Default::default()
        };
        cx.show(if live { &layers } else { &[] }, look, false);
        if back {
            return Go::Pop(Reply::Left);
        }
        if go
            && self.found.is_some()
            && let Some(x) = self.route.depart(&self.points, &self.origin)
        {
            return Go::Swap(Box::new(Explore::outing(x, &self.route.name)));
        }
        Go::Stay
    }
}
