//! The beginning: a universe in the palm of a hand.

use super::{Cx, Go, Screen, atlas::Atlas, explore::Explore, pen::*, play, sandbox::Sandbox, settings::Settings, touch::*, work::{Done, Task}};
use inf_audio::Cmd;
use inf_core::{V3, m, v3};
use inf_renderer::{Align, Layer, Look, deep::{Camera, WebView}};

pub struct Home { mail: super::inbox::Inbox, seed: u64, request: Option<u64>, t: f32, turn: [f64; 2], spin: f64, far: f64, heard: bool, visit: Option<Vec<u8>> }
impl Home { pub fn new(seed: u64) -> Home { Home { mail: Default::default(), seed, request: None, t: 0.0, turn: [0.3, 0.25], spin: 0.06, far: 3.4, heard: false, visit: None } } }
impl Screen for Home {
    fn name(&self) -> &'static str { "home" }
    fn event(&mut self, cx: &mut Cx, e: &Event) { self.mail.event(cx, e) }
    fn back(&mut self, cx: &mut Cx, _: &super::Reply) {
        self.heard = false;
        self.mail = Default::default();
        self.visit = cx.host.load("visit");
        if self.seed != cx.profile.seed {
            self.seed = cx.profile.seed;
            self.request = None;
        }
    }
    fn done(&mut self, cx: &mut Cx, id: u64, d: &mut Done) -> bool {
        // Returning from a visit can leave a web for an entirely different
        // seed in the queue. Only the request made by this screen is ours.
        if !super::work::claim(&mut self.request, id) { return false }
        if let Done::Web(w) = d {
            cx.r.deep.add_web(&cx.r.gpu, self.seed, w);
            cx.gov.reset();
        }
        true
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        // Check the actual GPU cache. Deep exploration and memory warnings
        // may have evicted this web since the last visit to the title.
        let ready = cx.r.deep.has_web(self.seed);
        if !ready && self.request.is_none() {
            let (grid, count) = [(32, 24_000), (64, 60_000), (64, 110_000), (64, 220_000)][cx.gov.tier];
            self.request = Some(cx.submit(Task::Web { seed: self.seed, grid, count }));
        }
        if !self.heard { self.visit = cx.host.load("visit"); self.heard = true; cx.sound.push(Cmd::Pad { root: 41.2, scale: 4, bright: 0.45, gain: 0.55 }); cx.sound.push(Cmd::Space(1.0)); cx.sound.push(Cmd::Choir(vec![])); cx.sound.push(Cmd::Dive { at: 0.0, gain: 0.0 }) }
        // Never gate navigation on the asynchronous sky.
        self.t += cx.dt;
        let g = cx.touch.gesture();
        if g.n > 0 { self.spin = (g.pan[0] * 0.006) as f64 / cx.dt.max(0.004) as f64; self.turn[1] = (self.turn[1] + g.pan[1] as f64 * 0.005).clamp(-1.3, 1.3) }
        self.spin += (0.06 - self.spin) * (1.0 - m::exp(-1.8 * cx.dt as f64));
        self.turn[0] -= self.spin * cx.dt as f64;
        self.far = (self.far * m::exp(-g.zoom as f64)).clamp(1.6, 6.0);
        let mut go = Go::Stay;
        let mut read = false;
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
            if !ready { let a = p.time as f32; p.sphere(0.5 * w, 0.45 * h, 60.0 * u, 0.7, a * 1.4); }
            let a = smooth((t - 0.9) / 1.6);
            let b = smooth((t - 1.8) / 1.2);
            // Upright, the name stands above the glass and the ways in below it; sideways, to its left and right.
            let (x, y) = if tall { (0.5 * w, st + 0.13 * h) } else { (0.19 * w, 0.5 * h) };
            p.spaced(x, y, if tall { 34.0 } else { 27.0 } * u, 0.55, "掌中无限", Align::Center, of(IVORY, a));
            p.spaced(x, y + 26.0 * u, 11.0 * u, if away { 0.33 } else { 0.7 }, if away { "旅程副本" } else { "PROJECT ∞" }, Align::Center, of(BRASS, 0.85 * a));
            let item = |p: &mut Pen, i: usize, n: usize, k: &str, s: &str| {
                let (x, yy) = if tall { (w * (0.5 + (i as f32 - 0.5 * (n as f32 - 1.0)) * 0.235), h - sb - 64.0 * u) } else { (0.81 * w, 0.52 * h + (i as f32 - 0.5 * (n as f32 - 1.0)) * (0.19 * h).min(64.0 * u)) };
                p.word(id(k), x, yy, 18.0 * u, 0.25, s, of(IVORY, 0.95 * b))
            };
            if b > 0.05 {
                if item(&mut p, 0, 4, "explore", "探索") { enter = true }
                if item(&mut p, 1, 4, "table", "沙盒") { table = true }
                if item(&mut p, 2, 4, "rooms", "谜题") { go = Go::Push(Box::new(Atlas::new(&super::Profile::default()))) }
                if item(&mut p, 3, 4, "studio", "创作") { studio = true }
                p.ui.alpha = b;
                read = p.orb(id("inbox"), sl + 30.0 * u, st + 32.0 * u, 17.0 * u, Icon::Open, 0.0).clicked;
                if p.pill(id("letter"), sl+56.0*u,st+16.0*u,89.0*u,32.0*u,"落星信差",false) {go=Go::Push(Box::<super::letter::Post>::default())}
                if p.pill(id("harbor"), sl+153.0*u,st+16.0*u,68.0*u,32.0*u,"渡星",false)
                    && let Some(h)=super::harbor::Harbor::new(p.time.to_bits()) {go=Go::Push(Box::new(h))}
                if p.orb(id("set"), w - sr - 30.0 * u, st + 32.0 * u, 17.0 * u, Icon::Gear, 0.0).clicked { go = Go::Push(Box::new(Settings::new())) }
                if update && p.pill(id("update"), x - 58. * u, y + 44. * u, 116. * u, 37. * u, "新版已备好", true) {
                    go = Go::Push(Box::<super::offline::Offline>::default())
                }
                p.ui.alpha = 1.0;
                if visit && p.word(id("resume"), 0.5 * w, h - sb - if tall { 124.0 } else { 24.0 } * u, 15.0 * u, 0.2, "继续上次的房间", of(BRASS, 0.95 * b)) { go = Go::Stay; if let Some(q) = self.visit.take().and_then(|v| play::interrupted(&v)) { go = Go::Push(q) } }
            }
        }
        if let Some(g) = self.mail.draw(cx, read) { go = g; enter = false; table = false; studio = false }
        if enter { go = Go::Push(Box::new(Explore::new(self.seed, cx.host.load("explore")))) }
        if table { go = Go::Push(Box::new(Sandbox::open(cx.host.load("sandbox"), self.seed, cx.gov.tier))) }
        if studio { go = Go::Push(Box::new(super::studio::Studio::resume(cx.host, false))) }
        if let Go::Push(s) = &go && s.name() == "atlas" { go = Go::Push(Box::new(Atlas::new(cx.profile))) }
        if let Go::Push(s) = &go && s.name() == "chamber" && self.visit.is_none() { cx.host.save("visit", None) }
        let ty = if cx.h > cx.w { 0.62 } else { 0.42 };
        let tan = [ty * (cx.w / cx.h) as f64, ty];
        let far = self.far * (0.62 / ty) * if cx.h > cx.w { (0.36 / tan[0]).max(1.0) } else { 1.0 };
        let (s, c) = m::sincos(self.turn[0]);
        let (sp, cp) = m::sincos(self.turn[1]);
        let back = v3(s * cp, sp, c * cp);
        let right = V3::Y.cross(back).norm();
        let cam = Camera { eye: back * far + v3(0.0, -0.06, 0.0), axes: [right, back.cross(right), back], tan, time: cx.time as f32 };
        let grow = 0.02 + 0.98 * m::pow((self.t as f64 / 9.0).min(1.0), 1.3);
        let look = Look { tan: tan.map(|v| v as f32), time: cx.time as f32, ..Look::default() };
        if ready { cx.show(&[Layer::Web(WebView { key: self.seed, cam, fade: smooth(t / 1.5), growth: grow as f32, hue: 0.0, bright: 1.0, glass: true })], look, false) } else { cx.show(&[], look, false) }
        go
    }
}
