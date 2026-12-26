//! The field post. Keeps one local quest. Opening someone else's diagram,
//! previewing the exit or leaving early cannot complete the commission.
mod delivery;
pub(super) use delivery::Delivery;

use super::{
    Cx, Go, Host, Reply, Screen,
    explore::Explore,
    pen::*,
    play::{Origin, Play},
    sandbox::Sandbox,
    studio::Studio,
    touch::{Key, id},
};
use crate::{
    courier::{KEY, Letter, Spark},
    draft::{Plan, cell, ink},
};
use inf_audio::{Cmd, Kind};
use inf_renderer::{Align, Look};

fn read(host: &dyn Host) -> Letter {
    host.load(KEY).and_then(|b| Letter::unpack(&b)).unwrap_or_default()
}

pub(super) fn collect(host: &mut dyn Host, hit: Spark) {
    host.save(KEY, Some(&Letter::collect(hit).pack()));
}

#[derive(Default)]
pub(super) struct Post {
    mail: Letter,
    open: bool,
    waiting: bool,
    retry: bool,
    dirty: bool,
}

pub(super) fn energy(e: f64) -> String {
    format!("{e:.2e} J")
}

fn diagram(p: &mut Pen, plan: &Plan, x: f32, y: f32, u: f32, done: bool) {
    for z in (0..3).rev() {
        let height = y + (1.0 - z as f32) * 46.0 * u;
        let ink = [BLUE, IVORY, BRASS][z];
        for j in 0..7 {
            for i in 0..7 {
                let tile = plan.paper[cell(i, j, z)];
                let cx = x + (i as f32 - j as f32) * 11.2 * u;
                let cy = height + (i as f32 + j as f32 - 6.) * 4.7 * u;
                let colour = if [ink::GOAL, ink::START].contains(&tile) { BRASS } else { ink };
                let a = match tile {
                    ink::EMPTY => 0.18,
                    ink::WALL => 0.65,
                    _ => 1.0,
                };
                for k in 0..if tile == ink::WALL { 3 } else { 1 } {
                    let y = cy - (k as f32) * 2.3 * u;
                    p.ui.line(cx - 8.9 * u, y, cx, y - 3.45 * u, 1.05 * u, of(colour, a));
                    p.ui.line(cx, y - 3.45 * u, cx + 8.9 * u, y, 1.05 * u, of(colour, a));
                }
                if tile == ink::START || tile == ink::GOAL {
                    p.ui.glow(cx, cy, 20. * u, of(colour, 0.64));
                    p.ui.disc(cx, cy, 3. * u, of(IVORY, 1.));
                }
            }
        }
    }
    if done {
        let (x, y) = (x + 92. * u, y - 38. * u);
        p.ui.disc(x, y, 19. * u, of(INK, 0.96));
        p.ui.ring(x, y, 19. * u, 1.2 * u, of(BRASS, 0.95));
        p.icon(Icon::Check, x, y, 10. * u, of(BRASS, 1.0))
    }
}

fn orbit(p: &mut Pen, x: f32, y: f32, u: f32, spark: Option<Spark>, layers: u8, calm: bool) {
    let time = if calm { 0.8 } else { p.time as f32 };
    let orbit =
        |a: f32, radius: f32| (x + radius * (a.cos() * 0.90 + a.sin() * 0.21), y + radius * (-a.cos() * 0.35 + a.sin() * 0.44));
    p.ui.glow(x, y, 127. * u, of([0.22, 0.45, 0.74], 0.17));
    for ring in 0..3 {
        let r = (78. + ring as f32 * 18.) * u;
        for i in 0..84 {
            if i % 4 == 0 && ring != 1 {
                continue;
            }
            let a = std::f32::consts::TAU / 84.;
            let (x1, y1) = orbit(i as f32 * a, r);
            let (x2, y2) = orbit((i + 1) as f32 * a, r);
            p.ui.line(x1, y1, x2, y2, 1.0 * u, of(if ring == 1 { BRASS } else { BLUE }, if ring == 1 { 0.62 } else { 0.22 }))
        }
    }
    p.sphere(x, y, 48. * u, 0.88, time * 0.18);
    let n = spark.map_or(0, |s| s.filters());
    for i in 0..n {
        let (cx, cy) = orbit(std::f32::consts::TAU * (i as f32 + 0.5) / n as f32, 114. * u);
        p.ui.disc(cx, cy, 2. * u, of(if i < layers { IVORY } else { BLUE }, if i < layers { 0.95 } else { 0.3 }))
    }
    for (a, clr) in [(time * 0.55, BRASS), (2.45 - time * 0.37, BLUE)] {
        for i in 0..18 {
            let f = i as f32 / 18.;
            let (cx, cy) = orbit(a - f * 0.6, 96. * u);
            p.ui.disc(cx, cy, (1.8 - 1.6 * f) * u, of(clr, 0.7 * (1. - f)));
        }
        let (x, y) = orbit(a, 96. * u);
        p.ui.glow(x, y, 24. * u, of(clr, 0.77));
        p.ui.disc(x, y, 4. * u, of(IVORY, 0.95));
    }
}

impl Post {
    fn store(&mut self, host: &mut dyn Host) {
        if self.dirty {
            host.save(KEY, Some(&self.mail.pack()));
            self.dirty = false;
        }
    }
    fn paper(&mut self, p: &mut Pen, calm: bool) -> Action {
        let (w, h) = (p.w, p.h);
        let [l, t, r, b] = p.safe;
        let (aw, ah) = (w - r - l, h - b - t);
        let wide = aw > ah * 1.2;
        let u = p.u.min(if wide { (aw / 686.).min(ah / 339.) } else { (aw / 348.).min(ah / 565.) });
        let mid = l + aw * 0.5;
        let (left, right, y, art) = if wide {
            (mid - 154. * u, mid + 145. * u, t + 0.5 * ah - 150. * u, t + ah * 0.54)
        } else {
            (mid, mid, t + ah * 0.5 - 36. * u, t + ah * 0.5 - 114. * u)
        };
        let stage = self.mail.step();
        p.ui.grad(0., 0., w, h, 0., of([0.034, 0.057, 0.096], 1.), of([0.020, 0.020, 0.034], 1.));
        p.ui.glow(left, art, 350. * u, of([0.08, 0.17, 0.29], 0.28));
        for i in 1..97 {
            let a = i as f32;
            let k = if calm { 1.0 } else { 0.77 + 0.23 * (a * 1.36 + p.time as f32 * 0.6).sin() };
            p.ui.disc((a * 194.11).rem_euclid(w), (a * a * 3.83).rem_euclid(h), 0.8 * u, of(IVORY, 0.30 * k))
        }
        if p.orb(id("back"), l + 32. * p.u, t + 32. * p.u, 17. * p.u, Icon::Back, 0.).clicked
            || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            return Action::Back;
        }
        let top = art - if wide { 135. } else { 126. } * u;
        p.spaced(left, top, 22. * u, 0.23, "落星信差", Align::Center, of(IVORY, 1.));
        p.spaced(
            left,
            top + 23. * u,
            11. * u,
            0.21,
            if stage == 3 { "希安 · 回信已送达" } else { "希安 · 书卷时代" },
            Align::Center,
            of(BRASS, 0.95),
        );
        if let Some(board) = self.mail.board() {
            diagram(p, board, left, art + 5. * u, u, stage == 3)
        } else {
            orbit(p, left, art + 6. * u, u, self.mail.spark, self.mail.layers, calm)
        }
        let col = |i| if stage >= i { BRASS } else { BLUE };
        for (i, name) in ["取火", "落星", "回信"].into_iter().enumerate() {
            let x = right + (i as f32 - 1.) * 98. * u;
            if i != 0 {
                p.ui.line(x - 71. * u, y, x - 29. * u, y, 1., of(col(i), 0.38))
            }
            p.spaced(x, y + 5. * u, 13. * u, 0.16, name, Align::Center, of(col(i), if stage >= i { 1.0 } else { 0.60 }));
            if stage == i {
                p.ui.disc(x, y + 16. * u, 1.7 * u, of(BRASS, 1.))
            }
            if stage > i {
                p.icon(Icon::Check, x - 24. * u, y, 6. * u, of(BRASS, 1.0))
            }
        }
        let line = |p: &mut Pen, n: f32, px: f32, text: &str, c, alpha| {
            let size = (px * u).min((320. * u) / p.width(text, px * u).max(1.) * px * u);
            p.text(right, y + n * u, size, text, Align::Center, of(c, alpha));
        };
        line(p, 57., 19., ["借一场星雨", "留下旧址，保住八成房屋", "走到另一段历史", "两座希安，终于相通"][stage], IVORY, 1.);
        let mut choice = Action::Stay;
        match stage {
            0 => {
                line(p, 96., 14., "「我们读过火从天而降的故事。", IVORY, 0.82);
                line(p, 124., 14., "你能从别的宇宙，捎来一粒火种吗？」", IVORY, 0.82);
                line(p, 159., 12.5, "进入独立沙盒，等两颗行星相撞。", BRASS, 0.95);
                line(p, 181., 12.5, "也可以改变它们的轨道，亲手制造碰撞。", BRASS, 0.95);
            }
            1 => {
                let hit = self.mail.spark.unwrap();
                let mut layers = self.mail.layers as f64;
                let n = f64::from(hit.filters());
                if p.orb(id("remove-layer"), right - 123. * u, y + 119. * u, 15. * u, Icon::Minus, 0.).clicked {
                    layers = (layers - 1.).max(0.)
                }
                if p.orb(id("add-layer"), right + 123. * u, y + 119. * u, 15. * u, Icon::Plus, 0.).clicked {
                    layers = (layers + 1.).min(n)
                }
                p.slider(id("filters"), right - 88. * u, y + 119. * u, 176. * u, &mut layers, 0., n, None);
                let layers = layers.round().clamp(0., n) as u8;
                if layers != self.mail.layers {
                    self.mail.adjust(layers);
                    self.dirty = true;
                    p.play(Kind::Tick, 0.6, 0.9 + 0.025 * layers as f32)
                }
                line(p, 88., 13., &format!("{}   →   {}", energy(hit.joules), energy(hit.arrive(self.mail.layers))), BRASS, 1.);
                line(p, 158., 13., &format!("{} 层滤膜 · 每层只透过十分之一", self.mail.layers), IVORY, 0.94);
                let hint = match self.mail.result.as_ref() {
                    Some(r) if r.ruins == r.old => "未增加旧址，试着减少滤膜。",
                    Some(_) => "损失太大，试着再添几层滤膜。",
                    None => "调整能量后，去希安按住投递星火。",
                };
                line(p, 184., 12.5, hint, BLUE, 0.96)
            }
            _ => {
                let r = self.mail.result.as_ref().unwrap();
                line(
                    p,
                    92.,
                    14.,
                    &format!("住屋 {} → {}   ·   新增旧址 {} 处", r.before, r.after, r.ruins.saturating_sub(r.old)),
                    BRASS,
                    1.,
                );
                if stage == 2 {
                    line(p, 125., 13.5, "眼前的街道被墙截断了，出口在 W+。", IVORY, 0.88);
                    line(p, 150., 13.5, "轻点底部圆盘，把第四维转到手边。", IVORY, 0.88);
                    line(p, 175., 13.5, "向右走到 W+，再向前寻找金光。", IVORY, 0.88);
                } else {
                    line(p, 126., 14., "「你经过的地方，如今有了两条路。", IVORY, 0.9);
                    line(p, 151., 14., "我们在另一条路上，收到了你的信。」", IVORY, 0.9);
                    line(p, 181., 12.5, "这张城印可以改画，也可以寄给别人。", BLUE, 0.95);
                }
            }
        }
        if p.pill(
            id("send-star"),
            right - 122. * u,
            y + 211. * u,
            244. * u,
            44. * u,
            ["进入「撞出月亮」", "降落希安", "走进城印", "打开回信图纸"][stage],
            true,
        ) {
            choice = Action::Next
        }
        if stage == 0 {
            line(p, 286., 11.5, "任务不会改写你的个人沙盒和探索记录", IVORY, 0.64)
        } else if p.word(
            id("read-again"),
            if stage == 3 { right - 67. * u } else { right },
            y + 286. * u,
            13. * u,
            0.16,
            if stage == 1 { if self.retry { "再点一次重新取火" } else { "重新取火" } } else { "回到两生街" },
            of(BRASS, 0.86),
        ) {
            if stage == 1 && !self.retry {
                self.retry = true
            } else if stage == 1 {
                self.retry = false;
                choice = Action::Repeat
            } else {
                choice = Action::Visit
            }
        }
        if stage == 3 && p.word(id("walk-again"), right + 67. * u, y + 286. * u, 13. * u, 0.16, "重走城印", of(BRASS, 0.86)) {
            choice = Action::Replay
        }
        choice
    }
}
enum Action {
    Stay,
    Back,
    Next,
    Repeat,
    Visit,
    Replay,
}
impl Screen for Post {
    fn name(&self) -> &'static str {
        "letter"
    }
    fn peek(&self) -> String {
        let l = &self.mail;
        let r = l.result.as_ref();
        format!(
            r#"{{"stage":{},"joules":{:.6e},"filters":{},"before":{},"after":{},"ruins":{},"sealed":{}}}"#,
            l.step(),
            l.spark.map_or(0., |s| s.joules),
            l.layers,
            r.map_or(0, |r| r.before),
            r.map_or(0, |r| r.after),
            r.map_or(0, |r| r.ruins),
            l.sealed
        )
    }
    fn hide(&mut self, cx: &mut Cx) {
        self.store(cx.host)
    }
    fn back(&mut self, cx: &mut Cx, reply: &Reply) {
        if self.waiting && matches!(reply, Reply::Solved) && self.mail.board().is_some() {
            self.mail.sealed = true;
            self.dirty = true;
            self.store(cx.host);
            cx.play(Kind::Goal, 0.83, 1.05)
        }
        self.waiting = false;
        self.open = false;
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if !self.open {
            self.mail = read(cx.host);
            self.open = true;
            cx.sound.push(Cmd::Pad { root: 55., scale: 1, bright: 0.62, gain: 0.38 });
            cx.sound.push(Cmd::Choir(vec![]));
            cx.sound.push(Cmd::Dive { at: 0., gain: 0. });
        }
        let calm = cx.profile.calm;
        let action = self.paper(&mut cx.pen(), calm);
        if !cx.touch.held(id("filters")) {
            self.store(cx.host)
        }
        cx.show(&[], Look::default(), false);
        let hunt = || Go::Push(Box::new(Sandbox::hunt(cx.gov.tier)));
        match action {
            Action::Stay => Go::Stay,
            Action::Back => Go::Pop(Reply::Left),
            Action::Repeat => hunt(),
            Action::Visit => Go::Push(Box::new(Explore::delivery(self.mail.clone()))),
            Action::Next | Action::Replay => match if matches!(action, Action::Replay) { 2 } else { self.mail.step() } {
                0 => hunt(),
                1 => Go::Push(Box::new(Explore::delivery(self.mail.clone()))),
                2 => {
                    let Ok(level) = self.mail.board().unwrap().level() else { return Go::Stay };
                    self.waiting = true;
                    Go::Push(Box::new(Play::new(level, Origin::Courier)))
                }
                _ => Go::Push(Box::new(Studio::guest(self.mail.board().unwrap().clone()))),
            },
        }
    }
}
