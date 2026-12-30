//! The beginning: a universe in the palm of a hand.

use super::{
    Cx, Go, Screen,
    atlas::Atlas,
    explore::Explore,
    pen::*,
    play,
    sandbox::Sandbox,
    settings::Settings,
    touch::*,
    work::{Done, Task},
};
use inf_audio::Cmd;
use inf_core::m;
mod sky;
mod waters;
use inf_renderer::{Align, Layer, Look, deep::WebView};

pub struct Home {
    sky: sky::Sky,
    mail: super::inbox::Inbox,
    seed: u64,
    request: Option<u64>,
    t: f32,
    turn: [f64; 2],
    spin: f64,
    far: f64,
    heard: bool,
    visit: Option<Vec<u8>>,
}
impl Home {
    pub fn new(seed: u64) -> Home {
        Home {
            sky: sky::Sky::default(),
            mail: Default::default(),
            seed,
            request: None,
            t: 0.0,
            turn: [0.3, 0.25],
            spin: 0.06,
            far: 3.4,
            heard: false,
            visit: None,
        }
    }
}
impl Screen for Home {
    fn name(&self) -> &'static str {
        "home"
    }
    fn handles_back(&self) -> bool { self.mail.visible() }
    fn peek(&self) -> String {
        self.sky.peek()
    }
    fn event(&mut self, cx: &mut Cx, e: &Event) {
        self.mail.event(cx, e)
    }
    fn back(&mut self, cx: &mut Cx, _: &super::Reply) {
        self.heard = false;
        self.mail = Default::default();
        self.visit = cx.host.load("visit");
        if self.seed != cx.profile.seed {
            self.seed = cx.profile.seed;
            self.sky = sky::Sky::default();
            self.request = None;
        }
    }
    fn done(&mut self, cx: &mut Cx, id: u64, d: &mut Done) -> bool {
        // Returning from a visit can leave a web for an entirely different
        // seed in the queue. Only the request made by this screen is ours.
        if self.sky.done(cx, self.seed, id, d) {
            return true;
        }
        if !super::work::claim(&mut self.request, id) {
            return false;
        }
        if let Done::Web(w) = d {
            cx.r.add_web(self.seed, w);
            cx.gov.reset();
        }
        true
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        // Check the actual GPU cache. Deep exploration and memory warnings
        // may have evicted this web since the last visit to the title.
        let ready = cx.r.has_web(self.seed);
        if !ready && self.request.is_none() {
            let (grid, count) =
                [(32, 24_000), (64, 60_000), (64, 110_000), (64, 220_000)][cx.gov.tier];
            self.request = Some(cx.submit(Task::Web {
                seed: self.seed,
                grid,
                count,
            }));
        }
        if !self.heard {
            self.visit = cx.host.load("visit");
            self.heard = true;
            cx.sound.push(Cmd::Pad {
                root: 41.2,
                scale: 4,
                bright: 0.45,
                gain: 0.55,
            });
            cx.sound.push(Cmd::Space(1.0));
            cx.sound.push(Cmd::Choir(vec![]));
            cx.sound.push(Cmd::Dive { at: 0.0, gain: 0.0 })
        }
        // Never gate navigation on the asynchronous sky.
        self.t += cx.dt;
        let g = cx.touch.gesture();
        if ready && !self.mail.visible() {
            self.sky.input(cx, self.seed, g.n);
            self.sky.roll = (self.sky.roll + g.twist as f64).rem_euclid(m::TAU);
        }
        if g.n > 0 {
            self.spin = (g.pan[0] * 0.006) as f64 / cx.dt.max(0.004) as f64;
            self.turn[1] = (self.turn[1] + g.pan[1] as f64 * 0.005).clamp(-1.3, 1.3)
        }
        self.spin += (0.06 - self.spin) * (1.0 - m::exp(-1.8 * cx.dt as f64));
        self.turn[0] -= self.spin * cx.dt as f64;
        self.far = (self.far * m::exp(-g.zoom as f64)).clamp(1.6, 6.0);
        let (aim, cam) = self.aim(cx);
        let tan = cam.tan;
        let grow = 0.02 + 0.98 * smooth((self.t - 0.18) / 2.5);
        if let Some(peaks) = cx.r.knots(self.seed)
            && grow >= 0.99
        {
            self.sky.plot(&aim, peaks, cx.u)
        }
        let mut go = Go::Stay;
        let mut read = false;
        let mut chart = false;
        let has_wiki = cx.host.caps().wiki;
        let mut wiki = false;
        let (mut enter, mut table, mut studio) = (false, false, false);
        let t = self.t;
        let visit = self.visit.is_some();
        let away = cx.host.cabin().away();
        let update = cx.host.update_pending();
        {
            let mut p = cx.pen();
            let (w, h, u) = (p.w, p.h, p.u);
            let [sl, st, sr, sb] = p.safe;
            let tall = p.portrait();
            if !ready {
                let a = p.time as f32;
                p.sphere(0.5 * w, 0.45 * h, 60.0 * u, 0.7, a * 1.4);
            }
            let a = smooth((t - 0.1) / 0.85);
            let b = smooth((t - 0.33) / 0.84);
            // Upright, the name stands above the glass and the ways in below it; sideways, to its left and right.
            let (x, y) = if tall {
                (
                    (w + sl - sr) * 0.5,
                    st + (0.142 * (h - st - sb)).max(87. * u),
                )
            } else {
                (sl + 0.162 * (w - sl - sr), 0.49 * h)
            };
            p.spaced(
                x,
                y,
                if tall {
                    35. * u
                } else {
                    (27. * u).min((w - sl - sr) * 0.046)
                },
                0.46,
                "掌中无限",
                Align::Center,
                of(IVORY, a),
            );
            let route_width = (176. * u).min(if tall { w * 0.73 } else { (w - sl - sr) * 0.29 });
            let top = y - 4. * u;
            let route = p.press(
                id("braid"),
                x - route_width * 0.5,
                top,
                route_width,
                44. * u,
            );
            let route_y = y + 24. * u;
            let size = u.min(route_width / 176.);
            let caption = if away {
                "旅程副本  ·  星路"
            } else {
                "星路  ·  一星五影"
            };
            let c = mix(BRASS, IVORY, if route.down { 1. } else { 0.24 });
            let px = 14.2 * size;
            let length = p.width(caption, px);
            let span = (length + 57. * size).min(route_width);
            let left = x - span * 0.5;
            let top = route_y - 16. * size;
            p.ui.rect(left, top, span, 32. * size, 16. * size, of(INK, 0.68 * a));
            p.ui.stroke(
                left,
                top,
                span,
                32. * size,
                16. * size,
                size,
                of(c, if route.down { a } else { 0.44 * a }),
            );
            // The three sightlines meet at one point, as on the completed plate.
            let mark = left + 17. * size;
            for arm in [-1., 0., 1.] {
                p.ui.line(
                    mark + arm * 6. * size,
                    route_y + 6. * size,
                    mark,
                    route_y - 5. * size,
                    0.9 * size,
                    of(c, 0.83 * a),
                );
            }
            p.ui.glow(mark, route_y - 5. * size, 9. * size, of(BRASS, 0.58 * a));
            p.ui.disc(mark, route_y - 5. * size, 2. * size, of(IVORY, a));
            p.text(
                x + 3. * size,
                route_y + px * 0.36,
                px,
                caption,
                Align::Center,
                of(c, a),
            );
            p.icon(
                Icon::Next,
                left + span - 13. * size,
                route_y,
                5.2 * size,
                of(c, a),
            );
            if has_wiki && ready && !self.sky.selected() && !visit
                && if tall { y + 78. * u < h * 0.32 } else { route_width > 139. * u && h > 285. * u }
            {
                let hint = if tall { "游戏里长按返回或暂停查 Wiki" } else { "长按返回查 Wiki" };
                p.text(x, y + 62. * u, 12.8 * u, hint, Align::Center,
                    of(IVORY, 0.73 * smooth((t - 1.3) / 0.7)));
            }
            if route.clicked {
                p.play(inf_audio::Kind::Bell, 0.54, 0.72);
                go = Go::Push(Box::<super::braid::Voyage>::default());
            }
            let item = |p: &mut Pen, i: usize, n: usize, k: &str, s: &str| {
                let i_shift = i as f32 - 0.5 * (n as f32 - 1.);
                let icon = [Icon::Planet, Icon::Cube, Icon::Gate, Icon::Paint][i];
                let was = p.ui.alpha;
                p.ui.alpha = b;
                let (cx, cy, wide, high) = if tall {
                    let span = ((w - sl - sr - 14. * u) / 4.).min(132. * u);
                    (
                        (w + sl - sr) * 0.5 + i_shift * span,
                        h - sb - 55. * u,
                        span - 2. * u,
                        70. * u,
                    )
                } else {
                    let span = ((h - st - sb - 98. * u) / 4.).clamp(42. * u, 70. * u);
                    (
                        w - sr - 0.154 * (w - sl - sr),
                        st + (h - st - sb) * 0.52 + i_shift * span,
                        (125. * u).min((w - sl - sr) * 0.25),
                        span - 2. * u,
                    )
                };
                let press = p.press(id(k), cx - wide / 2., cy - high / 2., wide, high);
                let warm = p.touch.ease(
                    nth(id(k), 12),
                    if press.down {
                        1.
                    } else if press.hover {
                        0.44
                    } else {
                        0.
                    },
                    16.,
                    p.dt,
                );
                let (ix, iy, tx, ty) = if tall {
                    (cx, cy - 14. * u, cx, cy + 21. * u)
                } else {
                    (cx - 31. * u, cy, cx + 14. * u, cy + 6. * u)
                };
                p.ui.glow(
                    ix,
                    iy,
                    (20. + warm * 16.) * u,
                    of(BRASS, 0.08 + warm * 0.35),
                );
                p.icon(
                    icon,
                    ix,
                    iy,
                    (if tall { 11. } else { 9. } + warm) * u,
                    of(mix(BRASS, IVORY, warm), 0.93),
                );
                p.spaced(
                    tx,
                    ty,
                    17. * u,
                    0.24,
                    s,
                    Align::Center,
                    of(mix(IVORY, BRASS, warm), 0.96),
                );
                if tall && i + 1 < n {
                    let x = cx + 0.5 * wide + u;
                    p.ui.line2(
                        x,
                        cy - 18. * u,
                        x,
                        cy,
                        0.8 * u,
                        of(BRASS, 0.),
                        of(BRASS, 0.40),
                    );
                    p.ui.line2(
                        x,
                        cy,
                        x,
                        cy + 18. * u,
                        0.8 * u,
                        of(BRASS, 0.40),
                        of(BRASS, 0.),
                    );
                }
                if press.clicked {
                    p.play(inf_audio::Kind::Choose, 0.9, 0.8 + 0.07 * i as f32)
                }
                p.ui.alpha = was;
                press.clicked
            };
            if b > 0.05 {
                if ready {
                    self.sky.show(&mut p, visit, smooth((t - 2.48) / 0.64));
                }
                if item(&mut p, 0, 4, "explore", "探索") {
                    enter = true
                }
                if item(&mut p, 1, 4, "table", "沙盒") {
                    table = true
                }
                if item(&mut p, 2, 4, "rooms", "谜题") {
                    go = Go::Push(Box::new(Atlas::new(&super::Profile::default())))
                }
                if item(&mut p, 3, 4, "studio", "创作") {
                    studio = true
                }
                p.ui.alpha = b;
                read = p
                    .orb(
                        id("inbox"),
                        sl + 30.0 * u,
                        st + 32.0 * u,
                        17.0 * u,
                        Icon::Open,
                        0.0,
                    )
                    .clicked;
                // Compact the labels before sacrificing a touch target.
                // A narrow split window can tuck the handbook below Settings.
                let space = w - sl - sr;
                let beside = has_wiki && space >= 350. * u;
                let short = space < (if beside { 454. } else { 331. }) * u;
                let wiki_w = if short { 58. } else { 66. } * u;
                let lw = if short { 67. } else { 89. } * u;
                let hw = if short { 44. } else { 68. } * u;
                if p.pill(
                    id("letter"),
                    sl + 56.0 * u,
                    st + 16.0 * u,
                    lw,
                    32.0 * u,
                    "落星信差",
                    false,
                ) {
                    go = Go::Push(Box::<super::letter::Post>::default())
                }
                if p.pill(
                    id("harbor"),
                    sl + 64.0 * u + lw,
                    st + 16.0 * u,
                    hw,
                    32.0 * u,
                    "渡星",
                    false,
                ) && let Some(h) = super::harbor::Harbor::new(p.time.to_bits())
                {
                    go = Go::Push(Box::new(h))
                }
                let cx = 72. * u + lw + hw;
                let reserve = if beside { wiki_w + 8. * u } else { 0. };
                let cw = (space - cx - 55. * u - reserve).min(92. * u);
                if cw >= 40. * u {
                    chart = p.pill(
                        id("armillary"),
                        sl + cx,
                        st + 16. * u,
                        cw,
                        32. * u,
                        if cw >= 74. * u { "万象星盘" } else { "星盘" },
                        true,
                    );
                }
                if has_wiki {
                    let (left, y) = if beside {
                        (sl + cx + cw + 8. * u, st + 16. * u)
                    } else {
                        (w - sr - wiki_w - 6. * u, st + 62. * u)
                    };
                    wiki = p.pill(id("wiki"), left, y, wiki_w, 32. * u, "Wiki", false);
                }
                if p.orb(
                    id("set"),
                    w - sr - 30.0 * u,
                    st + 32.0 * u,
                    17.0 * u,
                    Icon::Gear,
                    0.0,
                )
                .clicked
                {
                    go = Go::Push(Box::new(Settings::new()))
                }
                if update
                    && p.pill(
                        id("update"),
                        x - 58. * u,
                        y + 44. * u,
                        116. * u,
                        37. * u,
                        "新版已备好",
                        true,
                    )
                {
                    go = Go::Push(Box::<super::offline::Offline>::default())
                }
                p.ui.alpha = 1.0;
                if visit
                    && !self.sky.selected()
                    && p.word(
                        id("resume"),
                        0.5 * w,
                        h - sb - if tall { 124.0 } else { 24.0 } * u,
                        15.0 * u,
                        0.2,
                        "继续上次的房间",
                        of(BRASS, 0.95 * b),
                    )
                {
                    go = Go::Stay;
                    if let Some(q) = self.visit.take().and_then(|v| play::interrupted(&v)) {
                        go = Go::Push(q)
                    }
                }
            }
        }
        if let Some(next) = self.sky.go(cx, self.seed, &aim) {
            go = next
        }
        if (wiki || (has_wiki && (cx.touch.struck(Key::H) || cx.touch.struck(Key::Help)))) && !self.mail.visible() {
            go = super::handbook(cx.host, "");
        }
        if chart {
            go = Go::Push(Box::new(super::armillary::Chart::open(cx.host, crate::armillary::SLOT)));
        }
        if let Some(g) = self.mail.draw(cx, read) {
            go = g;
            enter = false;
            table = false;
            studio = false
        }
        if enter {
            go = Go::Push(Box::new(Explore::new(self.seed, cx.host.load("explore"))))
        }
        if table {
            go = Go::Push(Box::new(Sandbox::open(
                cx.host.load("sandbox"),
                self.seed,
                cx.gov.tier,
            )))
        }
        if studio {
            go = Go::Push(Box::new(super::studio::Studio::resume(cx.host, false)))
        }
        if let Go::Push(s) = &go
            && s.name() == "atlas"
        {
            go = Go::Push(Box::new(Atlas::new(cx.profile)))
        }
        if let Go::Push(s) = &go
            && s.name() == "chamber"
            && self.visit.is_none()
        {
            cx.host.save("visit", None)
        }
        let look = Look {
            tan: tan.map(|v| v as f32),
            time: cx.time as f32,
            ..Look::default()
        };
        if ready {
            cx.show(
                &[Layer::Web(WebView {
                    key: self.seed,
                    cam,
                    fade: smooth(t / 1.5),
                    growth: grow,
                    hue: 0.0,
                    bright: 1.0,
                    dial: true,
                    glass: true,
                })],
                look,
                false,
            )
        } else {
            cx.show(&[], look, false)
        }
        go
    }
}
