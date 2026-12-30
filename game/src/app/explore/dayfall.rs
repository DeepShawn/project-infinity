//! In-street solar finder. Guidance is drawn over the live land layer.
//! Entering the lens never changes the walking camera or the sky's clock.
use crate::{
    app::{Cx, Go, Reply, pen::*, touch::*},
    explore::Explorer,
    tide::{BODY, SYSTEM},
    umbra::{
        LAST, Site,
        dayfall::{self, Shot},
        years,
    },
};
use inf_core::{V3, m};
use inf_renderer::{Align, Layer, Look};
use inf_universe::{eclipse::View, rules::Rules};

const GOLD: [f32; 3] = [1., 0.75, 0.44];
const GREEN: [f32; 3] = [0.43, 0.90, 0.76];

pub(in crate::app) struct Finder {
    name: String,
    place: V3,
    pub(super) open: bool,
    pub(super) run: bool,
    lens: bool,
    second: u16,
    elapsed: f32,
    radius: f32,
    note: &'static str,
}

impl Finder {
    pub(in crate::app) fn new(site: &Site, second: u16, open: bool) -> Self {
        Self {
            name: site.name.clone(),
            place: site.dir,
            open,
            run: false,
            lens: true,
            second,
            elapsed: 0.,
            radius: 1.,
            note: "",
        }
    }
    pub(super) fn can_open(&self, x: &Explorer) -> bool {
        x.feet.is_some()
            && x.mount.is_none()
            // A crystal appears automatically on the first walking tick.
            // Only leaning into the microscopic view leaves the street.
            && x.lg >= 0.2
            && x.goal.is_none()
            && x.route.is_empty()
            && x.here.rules == Rules::home()
            && x.here.path.body == Some(BODY)
            && x.here.system.as_ref().is_some_and(|s| s.seed == SYSTEM)
            && x.d() <= 24.
            && x.here
                .land
                .as_ref()
                .is_some_and(|l| dayfall::near(x.land_eye(), self.place, l.radius))
    }
    pub(super) fn activate(&mut self) {
        self.open = true;
        self.run = false;
        self.lens = true;
        self.note = "";
    }
    pub(super) fn tick(&mut self, x: &mut Explorer, dt: f32) {
        if !self.open {
            return;
        }
        if !self.can_open(x) {
            self.open = false;
            self.run = false;
            return;
        }
        if self.run {
            self.elapsed += dt * 6.;
            self.second = (self.second + self.elapsed as u16).min(LAST);
            self.elapsed = self.elapsed.fract();
            self.run = self.second < LAST;
        }
        x.pace = 0.;
        x.dawn = None;
        x.vel = 0.;
        x.years = years(self.second);
    }
    fn shot(&self, x: &Explorer) -> Shot {
        Shot {
            second: self.second,
            eye: x.land_eye(),
        }
    }
    fn view(&self, x: &Explorer) -> Option<View> {
        dayfall::view(x.here.system.as_ref()?, self.shot(x))
    }
    fn seek(&mut self, t: u16) {
        self.second = t.min(LAST);
        self.run = false;
        self.note = "";
    }

    pub(super) fn peek(&self, x: &Explorer) -> String {
        let v = self.view(x);
        let eye = x.land_eye();
        format!(
            r#","day":{{"open":{},"lens":{},"second":{},"run":{},"radius":{},"eye":{:?},"area":{},"can":{},"take":{},"note":"{}"}}"#,
            self.open,
            self.lens,
            self.second,
            self.run,
            self.radius,
            [eye.x, eye.y, eye.z],
            v.map_or(-1., |a| a.covered),
            self.can_open(x),
            v.is_some_and(dayfall::enough),
            self.note
        )
    }

    pub(super) fn frame(&mut self, cx: &mut Cx, x: &Explorer, solid: bool) -> Go {
        let mut p = cx.pen();
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let u = p.u.min(w / 314.).min(h / 283.);
        p.u = u;
        let width = w.min(490. * u);
        let c = l + w * 0.5;
        let left = c - width / 2.;
        let top = t + 8. * u;
        let bottom = t + h - 7. * u;
        // The projection's optical axis is the centre of the actual
        // framebuffer, even with asymmetric cutouts or a home indicator.
        let room = (p.h / 2. - top - 62. * u).min(bottom - p.h / 2. - 104. * u);
        self.radius = (0.315 * p.w.min(p.h)).min(room.max(24. * u)).min(238. * u);
        let colour = if self.lens { GOLD } else { IVORY };
        p.ui.grad(0., 0., p.w, top + 76. * u, 0., of(INK, 0.86), of(INK, 0.));
        p.ui.grad(
            0.,
            bottom - 124. * u,
            p.w,
            124. * u + b + 10. * u,
            0.,
            of(INK, 0.),
            of(INK, 0.95),
        );
        let mut back = p.touch.struck(Key::Escape) || p.touch.back;
        back |= p.pill(
            id("sun-walk"),
            left + 7. * u,
            top,
            78. * u,
            40. * u,
            "街上走",
            false,
        );
        let switch = p.pill(
            id("sun-view"),
            left + width - 85. * u,
            top,
            78. * u,
            40. * u,
            if self.lens {
                "看街景"
            } else {
                "对准日面"
            },
            false,
        );
        let view = self.view(x);
        let fit = view.is_some_and(dayfall::enough);
        p.spaced(
            c,
            top + 14. * u,
            14. * u,
            0.10,
            &self.name,
            Align::Center,
            of(colour, 0.95),
        );
        p.text(
            c,
            top + 36. * u,
            15. * u,
            &format!("19:{:02}:{:02}", 40 + self.second / 60, self.second % 60),
            Align::Center,
            of(IVORY, 0.97),
        );
        if self.lens && solid {
            let (x, y) = (p.w * 0.5, p.h * 0.5);
            let r = self.radius + 4. * u;
            p.ui.ring(x, y, r, 0.87 * u, of(if fit { GREEN } else { GOLD }, 0.52));
            for (dx, dy) in [(0., -1.), (0., 1.), (-1., 0.), (1., 0.)] {
                p.ui.line(
                    x + dx * (r - 3. * u),
                    y + dy * (r - 3. * u),
                    x + dx * (r + 6. * u),
                    y + dy * (r + 6. * u),
                    1.2 * u,
                    of(IVORY, 0.8),
                );
            }
        }
        let label = if !solid {
            "正在落地".into()
        } else if let Some(v) = view {
            let msg = if !self.note.is_empty() {
                self.note
            } else if fit {
                "正好半食，留影"
            } else {
                "目标 48.5% 至 51.5%"
            };
            format!("遮住 {:.2}%   ·   {msg}", 100. * v.covered)
        } else {
            "请回到广场".into()
        };
        p.text(
            c,
            bottom - 87. * u,
            13.5 * u,
            &label,
            Align::Center,
            of(if fit { GREEN } else { IVORY }, 1.),
        );
        let pos = left + 15. * u;
        let length = width - 30. * u;
        let row = bottom - 64. * u;
        let place = pos + length * self.second as f32 / LAST as f32;
        let key = id("sun-time");
        // Match the pills on a 320 px device. The next row starts 22 units below.
        p.touch.area(key, pos, row - 20. * u, length, 40. * u);
        p.ui.rect(pos, row - 1.5 * u, length, 3. * u, 1.5 * u, of(IVORY, 0.30));
        p.ui.rect(
            pos,
            row - 1.5 * u,
            place - pos,
            3. * u,
            1.5 * u,
            of(GOLD, 0.92),
        );
        for i in 0..=12 {
            let tx = pos + length * (i as f32 / 12.);
            let k = if i % 3 == 0 { 6. } else { 3. } * u;
            p.ui.line(tx, row - k, tx, row + k, u, of(IVORY, 0.58));
        }
        p.ui.disc(place, row, 6. * u, of(GOLD, 1.));
        p.ui.ring(place, row, 10. * u, 1. * u, of(IVORY, 0.71));
        let step = (width - 6. * u) / 4.;
        let mut button = |i: f32, id_, name, on| {
            p.pill(
                id(id_),
                left + 6. * u + i * step,
                bottom - 42. * u,
                step - 6. * u,
                42. * u,
                name,
                on,
            )
        };
        let less = button(0., "sun-less", "−1 秒", false);
        let play = button(
            1.,
            "sun-run",
            if self.run { "暂停" } else { "播放" },
            self.run,
        );
        let more = button(2., "sun-more", "+1 秒", false);
        let take = button(3., "sun-take", "留影", fit && solid);
        if back {
            self.run = false;
            self.open = false;
        } else if switch {
            self.lens = !self.lens;
            self.note = "";
        } else if let Some(f) = p.touch.on(key)
            && !f.lost
        {
            self.seek((((f.pos[0] - pos) / length).clamp(0., 1.) * LAST as f32).round() as u16)
        } else if less || p.touch.struck(Key::Left) {
            self.seek(self.second.saturating_sub(1))
        } else if more || p.touch.struck(Key::Right) {
            self.seek(self.second + 1)
        } else if play {
            self.run = !self.run;
            if self.run && self.second == LAST {
                self.second = 0;
            }
            self.elapsed = 0.;
            self.note = "";
        } else if take {
            self.run = false;
            if solid && fit && self.can_open(x) {
                return Go::Pop(Reply::Sun(self.shot(x)));
            }
            self.note = if view.is_some_and(|v| v.covered > 0.5) {
                "太暗，再露出一点"
            } else {
                "太亮，再遮住一点"
            };
            p.play(inf_audio::Kind::Deny, 0.51, 0.9);
        }
        Go::Stay
    }

    pub(super) fn aim(&self, layers: &mut [Layer<'_>], look: &mut Look, w: f32, h: f32) {
        if !self.lens || !self.open {
            return;
        }
        for layer in layers {
            let Layer::Land(land) = layer else { continue };
            let Some(s) = land.solar else { continue };
            let right = s.sun.cross(land.cam.eye.norm());
            let right = if right.len2() > 1e-20 {
                right.norm()
            } else {
                s.sun.any_perp()
            };
            land.cam.axes = [right, right.cross(s.sun), -s.sun];
            let f = m::sin(s.radius) / m::cos(s.radius) / (2. * self.radius.max(1.) as f64);
            land.cam.tan = [w as f64 * f, h as f64 * f];
            // Clear the local cloud layer for the filtered ray channel.
            // Air, geometry, eye position and both apparent sizes are retained.
            land.cloud = 0.;
            land.filtered = true;
            *look = Look::solar_filter(land.cam.tan);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        explore::Steer,
        umbra::{Plate, dayfall::tests::samples},
    };

    #[test]
    fn the_crystal_can_grow_beside_the_walker_without_closing_the_finder() {
        let (network, shots) = samples();
        for (i, v) in shots.iter().enumerate() {
            let (address, _) = network.street(Plate::default(), i).unwrap();
            let mut x = Explorer::at(&address);
            let mut f = Finder::new(&network.sites[i], v.second, true);
            assert!(x.seed.is_none());
            let start = x.feet.unwrap().dir;
            let walk = Steer {
                walk: [0., 0.5],
                ..Default::default()
            };
            for _ in 0..45 {
                f.tick(&mut x, 1. / 30.);
                x.step(1. / 30., &walk);
                assert!(f.open);
                assert_eq!(x.years, years(v.second));
            }
            assert!(x.seed.is_some());
            assert!(
                (x.feet.unwrap().dir - start).len() * x.here.land.as_ref().unwrap().radius > 3.
            );
            assert!(f.can_open(&x));
            assert!(f.view(&x).is_some_and(dayfall::enough));
            x.lg = -0.5;
            f.tick(&mut x, 0.02);
            assert!(!f.open);
            x.lg = 1.6;
            assert!(!f.can_open(&x));
        }
    }
}
