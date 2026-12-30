//! Interactive star chart. A tap is resolved against the last displayed
//! frame, not the positions that will be drawn at the end of this tick.
use super::{Cx, Done, Explore, Go, Home, Task};
use crate::{
    app::{
        pen::*,
        touch::{Key, id},
        work,
    },
    prism::{self, Aim, Mark, Route},
};
use inf_audio::Kind;
use inf_core::{V3, m};
use inf_renderer::{
    Align::{Center, Left},
    deep::Camera,
};

#[derive(Default)]
pub(super) struct Sky {
    marks: Vec<Mark>,
    bright: Vec<Mark>,
    selected: Option<u16>,
    pending: Option<u64>,
    searching: Option<u16>,
    route: Option<Box<Route>>,
    failed: bool,
    multi: bool,
    request: Option<Mark>,
    depart: bool,
    trace: bool,
    sparse: bool,
    pub roll: f64,
    far: f64,
}

impl Sky {
    pub fn reset(&mut self) {
        self.route = None;
        self.selected = None;
        self.request = None;
        self.depart = false;
        self.trace = false;
        self.sparse = false;
        self.failed = false;
    }
    pub fn done(&mut self, cx: &mut Cx, seed: u64, key: u64, d: &mut Done) -> bool {
        if !work::claim(&mut self.pending, key) {
            return false;
        }
        let found = self.searching.take();
        let Some(k) = self.selected else { return true };
        if found != Some(k) {
            // Several taps before a long worker completes collapse into
            // one request for the most recent point.
            self.search(cx, seed, k);
            return true;
        }
        match std::mem::replace(d, Done::Nothing) {
            Done::Landfall(r) if r.matches(seed, k) => self.route = Some(r),
            _ => self.failed = true,
        }
        true
    }
    fn search(&mut self, cx: &mut Cx, seed: u64, knot: u16) {
        if self.pending.is_none() {
            self.searching = Some(knot);
            self.pending = Some(cx.submit(Task::Landfall { seed, knot }));
        }
    }
    fn select(&mut self, cx: &mut Cx, seed: u64, m: Mark) {
        if self.selected == Some(m.id) && !self.failed {
            return;
        }
        self.reset();
        self.selected = Some(m.id);
        self.search(cx, seed, m.id);
        cx.play(Kind::Choose, 0.68, 0.9);
        cx.host.buzz(12)
    }
    pub fn input(&mut self, cx: &mut Cx, seed: u64, count: usize) {
        self.multi |= count > 1;
        if count == 0 {
            self.multi = false
        }
        let tap = cx.touch.free().find(|p| p.tapped()).map(|q| q.pos);
        if !self.multi
            && let Some(at) = tap
            && let Some(hit) = prism::hit(&self.marks, &self.bright, at, cx.u)
        {
            self.select(cx, seed, hit);
        }
        if cx.touch.back || cx.touch.struck(Key::Escape) {
            self.reset()
        }
    }
    pub fn plot(&mut self, aim: &Aim, peaks: &[V3], u: f32) {
        self.far = aim.eye.len();
        self.marks = aim.marks(peaks);
        let [w, h] = aim.size;
        let margin = if w <= h {
            (0.2 * h).max(64. * u)
        } else {
            54. * u
        };
        let inset = if w <= h { 0. } else { 0.30 * w };
        let strip = self
            .marks
            .iter()
            .filter(|m| m.at[0] > inset && m.at[0] < w - inset)
            .copied()
            .collect::<Vec<_>>();
        self.bright = prism::jewels(&strip, margin, h - margin, w, u);
    }
    pub fn show(&mut self, p: &mut Pen, visit: bool, alpha: f32) {
        let (w, h, u) = (p.w, p.h, p.u);
        let [sl, st, sr, sb] = p.safe;
        let portrait = h >= w;
        let t = p.time as f32;
        let mid = (w + sl - sr) * 0.5;
        let prev = p.ui.alpha;
        p.ui.alpha *= alpha;
        for m in &self.bright {
            let [x, y] = m.at;
            let pulse = 0.5 + 0.5 * (2.1 * t + 4.1 * m.id as f32).sin();
            let r = (1.62 + 0.46 * pulse) * u;
            let col = if m.id % 2 == 0 {
                [1., 0.83, 0.54]
            } else {
                [0.66, 0.87, 1.]
            };
            // The densest cores are nearly white, so the marker needs a
            // dark rim there and a light centre when passing a void.
            p.ui.glow(x, y, (25. + pulse * 10.) * u, of(col, 0.52));
            p.ui.disc(x, y, 4.5 * u, of(INK, 0.59));
            p.ui.ring(x, y, (7.7 + 0.5 * pulse) * u, 2.5 * u, of(INK, 0.36));
            p.ui.ring(x, y, (7.7 + 0.5 * pulse) * u, 0.88 * u, of(col, 0.88));
            p.ui.line2(x - 14. * u, y, x, y, 0.8 * u, of(col, 0.), of(col, 0.94));
            p.ui.line2(x, y, x + 14. * u, y, 0.8 * u, of(col, 0.94), of(col, 0.));
            p.ui.line2(x, y - 10. * u, x, y, 0.8 * u, of(col, 0.), of(col, 0.87));
            p.ui.line2(x, y, x, y + 10. * u, 0.8 * u, of(col, 0.87), of(col, 0.));
            p.ui.disc(x, y, r, of(IVORY, 1.));
        }
        if let Some(k) = self.selected {
            if let Some(Mark { at: [x, y], .. }) = self.marks.iter().copied().find(|m| m.id == k) {
                p.ui.glow(x, y, 30. * u, of(BRASS, 0.62));
                p.ui.disc(x, y, 2.8 * u, of(IVORY, 1.));
                p.ui.ring(x, y, 12. * u, 3.6 * u, of(INK, 0.8));
                p.ui.ring(x, y, 12. * u, 1.6 * u, of(BRASS, 1.));
                for i in 0..4 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_2 + t * 0.32;
                    p.ui.arc(x, y, 17.4 * u, 1.2 * u, a, a + 0.7, of(IVORY, 0.8))
                }
            }
            let width = (w - sl - sr - 26. * u).min(if portrait { 352. } else { 316. } * u);
            let x = mid - 0.5 * width;
            let y = h - sb - if portrait { 202. } else { 120. } * u;
            p.touch.area(id("prism-panel"), x, y, width, 106. * u);
            p.ui.shade(x, y, width, 106. * u, 16. * u, 14. * u, of(INK, 0.70));
            p.ui.grad(
                x,
                y,
                width,
                106. * u,
                16. * u,
                of([0.045, 0.095, 0.14], 0.97),
                of([0.03, 0.05, 0.09], 0.97),
            );
            p.ui.stroke(x, y, width, 106. * u, 16. * u, 0.8 * u, of(BRASS, 0.46));
            let l = x + 17. * u;
            if let Some(q) = &self.route {
                let name = format!("{}  /  {}", q.galaxy, q.name);
                let px =
                    (17. * u * ((width - 65. * u) / p.width(&name, 17. * u)).min(1.)).max(10. * u);
                p.text(l, y + 26. * u, px, &name, Left, of(IVORY, 1.));
                let caption = if q.radius > 0. {
                    format!(
                        "{} · 半径 {:.0} km · {} 颗卫星",
                        q.climate,
                        q.radius / 1000.,
                        q.moons
                    )
                } else {
                    "没有找到地表，可在星系中继续寻找".into()
                };
                let px = 12.5 * u * ((width - 33. * u) / p.width(&caption, 12.5 * u)).min(1.);
                p.text(l, y + 48. * u, px, &caption, Left, of(IVORY, 0.79));
                let bw = (width * 0.31).min(106. * u);
                if self.sparse {
                    p.text(
                        l,
                        y + 83. * u,
                        12. * u,
                        "星流太少，试试别处",
                        Left,
                        of(BRASS, 0.96),
                    );
                } else {
                    if p.pill(
                        id("prism-flow"),
                        x + 11. * u,
                        y + 59. * u,
                        bw,
                        38. * u,
                        "星河溯源",
                        false,
                    ) {
                        self.trace = true;
                    }
                    let notice = if width > 310. * u {
                        "保留原进度"
                    } else {
                        "临时航行"
                    };
                    p.text(mid, y + 82. * u, 11.3 * u, notice, Center, of(BRASS, 0.96));
                }
                if p.pill(
                    id("prism-go"),
                    x + width - bw - 11. * u,
                    y + 59. * u,
                    bw,
                    38. * u,
                    "出发",
                    true,
                ) {
                    self.depart = true
                }
            } else {
                let title = if self.failed {
                    "航线未能复算，请重新选点"
                } else {
                    "正在寻找落点…"
                };
                p.text(l, y + 41. * u, 16. * u, title, Left, of(IVORY, 0.96));
                p.text(
                    l,
                    y + 71. * u,
                    12. * u,
                    &format!("第 {} 星系团", k as usize + 1),
                    Left,
                    of(BRASS, 0.89),
                );
            }
            if p.orb(
                id("prism-close"),
                x + width - 24. * u,
                y + 24. * u,
                15. * u,
                Icon::Close,
                0.,
            )
            .clicked
            {
                self.reset()
            }
        } else if !visit && !self.bright.is_empty() {
            let can_fit = portrait || h - st - sb > 256. * u;
            if can_fit {
                let y = h - sb - if portrait { 122. } else { 30. } * u;
                let q = p.press(
                    id("prism-find"),
                    mid - 100. * u,
                    y - 23. * u,
                    200. * u,
                    40. * u,
                );
                p.spaced(
                    mid,
                    y,
                    12.5 * u,
                    0.14,
                    "轻触星点，寻找落点",
                    Center,
                    of(IVORY, if q.down { 1. } else { 0.82 }),
                );
                for side in [-1., 1.] {
                    let x = mid + side * 78. * u;
                    p.ui.disc(x, y - 4. * u, 1.5 * u, of(BRASS, 0.9));
                    p.ui.line2(
                        x,
                        y - 4. * u,
                        x + side * 18. * u,
                        y - 4. * u,
                        0.9 * u,
                        of(BRASS, 0.6),
                        of(BRASS, 0.),
                    );
                }
                if q.clicked {
                    self.request = self.bright.first().copied()
                }
            }
        }
        p.ui.alpha = prev;
    }
    pub fn selected(&self) -> bool {
        self.selected.is_some()
    }
    pub fn go(&mut self, cx: &mut Cx, seed: u64, aim: &Aim) -> Option<Go> {
        if let Some(v) = self.request.take() {
            self.select(cx, seed, v)
        }
        if std::mem::take(&mut self.trace)
            && let (Some(k), Some(route)) = (self.selected, &self.route)
        {
            if let Some(flow) = cx.r.infall(seed, usize::from(k))
                && let Some(peaks) = cx.r.knots(seed)
            {
                return Some(Go::Push(Box::new(super::waters::Waters::new(
                    flow,
                    route.as_ref().clone(),
                    peaks.to_vec(),
                    *aim,
                    k,
                ))));
            }
            // A sparse patch is still a valid departure point.
            self.sparse = true;
        }
        if std::mem::take(&mut self.depart)
            && let Some(route) = &self.route
        {
            let x = route.depart(cx.r.knots(seed)?, aim)?;
            let e = Explore::outing(x, &route.name);
            self.reset();
            return Some(Go::Push(Box::new(e)));
        }
        None
    }
    pub fn peek(&self) -> String {
        let route = self.route.as_ref();
        let prints = self
            .bright
            .iter()
            .map(|m| [m.id as f32, m.at[0], m.at[1]])
            .collect::<Vec<_>>();
        format!(
            r#"{{"points":{:?},"count":{},"selected":{},"ready":{},"failed":{},"planet":"{}","surface":"{:016x}","distance":{},"roll":{}}}"#,
            prints,
            self.marks.len(),
            self.selected.map_or(-1, i32::from),
            route.is_some(),
            self.failed,
            route.map_or("", |q| q.name.as_str()),
            route.map_or(0, |q| q.surface),
            self.far,
            self.roll
        )
    }
}

impl Home {
    pub(super) fn aim(&self, cx: &Cx) -> (Aim, Camera) {
        let (w, h) = (cx.w as f64, cx.h as f64);
        let ty = if h >= w { 0.62 } else { 0.42 };
        let tan = [ty * w / h, ty];
        let radius = if h >= w {
            (0.39 * w).min(0.208 * h)
        } else {
            (0.36 * h).min(0.204 * w)
        };
        let span = 2. * radius * ty / h;
        let far = (1.06 * (1. + 1. / (span * span)).sqrt() * self.far / 3.4).max(1.5);
        let (s, c) = m::sincos(self.turn[0]);
        let (sp, cp) = m::sincos(self.turn[1]);
        let back = V3 {
            x: s * cp,
            y: sp,
            z: c * cp,
        };
        let tangent = V3::Y.cross(back).norm();
        let (a, b) = m::sincos(self.sky.roll);
        let right = tangent * b + back.cross(tangent) * a;
        let axes = [right, back.cross(right), back];
        let eye = back * far;
        let aim = Aim {
            eye,
            axes,
            tan,
            size: [cx.w, cx.h],
        };
        (
            aim,
            Camera {
                eye,
                axes,
                tan,
                time: cx.time as f32,
            },
        )
    }
}
