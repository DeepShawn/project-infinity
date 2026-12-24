//! Living as one of the animals: what the hands do, and what one feels.

use super::{Cx, explore::Explore, pen::*, touch::{Key, id}};
use crate::explore::ride::Wish;
use inf_audio::Kind;
use inf_life::{fauna::Role, herd::Mood};
use inf_renderer::Align;

/// What the hands want while one is an animal.
#[derive(Default)]
pub struct Will { act: bool, up: bool, down: bool, call: bool, /** Time is being taken back. */ pub back: bool, beat: f32, told: bool, dead: bool }

/// The first words in a new body, by the way it lives.
const FIRST: [&str; 5] = [
    "你成了它们中的一员。\n推动左边的圆，跑起来，整群会跟着你跑。", "高处的叶子，只有你够得到。\n推动左边的圆，迈开步子。", "对你来说，草就是森林。\n推动左边的圆，跑。",
    "饿的时候，世界由距离组成。\n慢慢靠近，再把圆推到底，扑上去。", "按住「升」，离开地面。\n抬头就向上飞，低头就俯冲。",
];

impl Explore {
    pub(super) fn riding(&self) -> bool { self.c.beasts.ride.is_some() }
    /// Leaves one's own body.
    pub(super) fn become_it(&mut self, cx: &mut Cx, id: u32) {
        if !self.c.beasts.mount(&self.x, id) { return }
        self.pet = None;
        self.will = Will::default();
        self.said.clear();
        self.x.goal = None;
        self.way = None;
        cx.play(Kind::Arrive, 0.9, 0.8);
        cx.host.buzz(30);
    }
    pub(super) fn leave_it(&mut self, cx: &mut Cx) {
        self.c.beasts.dismount(&mut self.x);
        self.will = Will::default();
        self.said.clear();
        cx.play(Kind::Arrive, 0.7, 1.2);
    }
    /// Lets the animal feel what the hands want, before it lives on; and the player what it feels.
    pub(super) fn drive(&mut self, cx: &mut Cx, s: &crate::explore::Steer) {
        let Some(r) = &self.c.beasts.ride else { return };
        let (role, dead, since, me) = (r.role, r.dead(), r.since, r.last);
        let k = &cx.touch;
        let w = &mut self.will;
        let on = |v: Key| k.key(v) as i32 as f64;
        let rise = (w.up as i32 as f64 + on(Key::Space)).min(1.0) - (w.down as i32 as f64 + on(Key::X)).min(1.0);
        let wish = Wish { rise: if role == Role::Flyer { rise } else { 0.0 }, act: w.act || k.key(Key::F) || role != Role::Flyer && k.key(Key::Space), run: k.key(Key::Shift) };
        if w.call || k.struck(Key::R) { w.call = false; self.c.beasts.speak() }
        let w = &mut self.will;
        self.c.beasts.steer(&mut self.x, s, wish, cx.dt as f64);
        // A heart that beats faster the nearer they come.
        if let Some((_, d)) = self.c.beasts.after_me(&self.x).first() && !dead && !w.back {
            w.beat -= cx.dt;
            if w.beat <= 0.0 { let near = (1.0 - *d / 90.0).clamp(0.0, 1.0) as f32; w.beat = 1.1 - 0.75 * near; cx.play(Kind::Land, 0.25 + 0.55 * near, 0.55); cx.host.buzz(8 + (22.0 * near) as u32) }
        }
        if since > 1.4 && !w.told { w.told = true; if cx.profile.once(21 + role as u8) { cx.keep(); self.say(FIRST[role as usize]) } }
        let w = &mut self.will;
        if dead != w.dead { w.dead = dead; if dead { self.said.clear(); cx.play(Kind::Deny, 1.0, 0.6); cx.host.buzz(120) } else { cx.play(Kind::Bell, 0.8, 1.1) } }
        if me.mood == Mood::Eat && me.since < cx.dt as f64 * 1.5 { cx.host.buzz(40) }
    }
    /// The instruments of an animal. Returns whether one wants to leave it.
    pub(super) fn body(&mut self, p: &mut Pen) -> bool {
        let Some(r) = &self.c.beasts.ride else { return false };
        let (w, h, u) = (p.w, p.h, p.u);
        let [_, _, sr, sb] = p.safe;
        let b = r.last;
        let (role, dead) = (r.role, r.dead());
        let a = smooth((r.since as f32 - 0.5) / 0.8);
        let was = p.ui.alpha;
        p.ui.alpha = was * a;
        let axes = self.x.land_axes();
        let see = |c: inf_core::V3| { let z = -c.dot(axes[2]); (z > 0.3).then(|| [0.5 * w * (1.0 + (c.dot(axes[0]) / z / self.tan[0]) as f32), 0.5 * h * (1.0 - (c.dot(axes[1]) / z / self.tan[1]) as f32), (1.0 / z / self.tan[1]) as f32 * 0.5 * h]) };
        // ---- whoever is after one: a red arc towards it ----
        for (c, d) in self.c.beasts.after_me(&self.x).iter().take(3) {
            let near = (1.0 - *d as f32 / 110.0).clamp(0.12, 1.0);
            let (x, y) = (c.dot(axes[0]) as f32, c.dot(axes[2]) as f32);
            let t = y.atan2(x);
            let q = 0.40 * w.min(h);
            for i in 0..3 { let k = i as f32; p.ui.arc(0.5 * w, 0.5 * h, q + 5.0 * u * k, 2.6 - 0.6 * k, t - 0.30 * near, t + 0.30 * near, of(RED, near * (0.85 - 0.25 * k))) }
        }
        // ---- what it is after ----
        if !dead && let Some((c, d, size, lies)) = self.c.beasts.before_me(&self.x) && let Some([x, y, k]) = see(c) {
            let q = (size as f32 * k * 1.15).clamp(12.0 * u, 0.4 * h);
            let t = p.time as f32 * 0.5;
            for i in 0..3 { let s = t + i as f32 * 2.094; p.ui.arc(x, y, q, 1.4, s, s + 0.8, of(BRASS, 0.75)) }
            p.text(x, y - q - 8.0 * u, 11.5 * u, &if lies { "可以吃了".into() } else { format!("{d:.0} 米") }, Align::Center, of(BRASS, 0.95));
        }
        // ---- the hands ----
        let (x, y) = (w - sr - 62.0 * u, h - sb - 118.0 * u);
        let big = 31.0 * u;
        let will = &mut self.will;
        (will.act, will.up, will.down, will.back) = (false, false, false, false);
        if !dead {
            // Breath is the outer arc, a full belly the inner one.
            let from = std::f32::consts::FRAC_PI_2;
            for (v, r, c) in [(b.fresh, big + 9.0 * u, BRASS), (b.belly, big + 4.5 * u, IVORY)] { p.ui.arc(x, y, r, 1.0, 0.0, std::f32::consts::TAU, of(IVORY, 0.10)); if v > 0.004 { p.ui.arc(x, y, r, 2.4, from, from + v as f32 * std::f32::consts::TAU * 0.9999, of(if v < 0.2 { RED } else { c }, 0.9)) } }
            let lies = role == Role::Hunter && self.c.beasts.before_me(&self.x).is_some_and(|q| q.3 && q.1 < 6.0);
            let word = match role { Role::Flyer => "升", Role::Hunter if !lies => "扑", _ => "吃" };
            let q = p.sign(id("act"), x, y, big, word, if b.mood == Mood::Eat || b.mood == Mood::Graze && b.bow > 0.5 { 1.0 } else { 0.0 });
            if role == Role::Flyer { will.up = q.down } else { will.act = q.down }
            if role == Role::Flyer && b.air > 0.3 { will.down = p.sign(id("dive"), x - 66.0 * u, y + 34.0 * u, 20.0 * u, "降", 0.0).down }
            else if p.sign(id("call"), x - 66.0 * u, y + 34.0 * u, 20.0 * u, "唤", 0.0).clicked { will.call = true }
        }
        let mut leave = false;
        if dead {
            p.caption(0.5 * w, 0.30 * h, 17.0 * u, w - 80.0 * u, "它死了。\n按住下面的沙漏，把时间拨回去。", smooth((b.since as f32 - 0.8) / 1.0) * if p.touch.on(id("undo")).is_some() { 0.0 } else { 1.0 });
            leave = p.word(id("leave"), 0.5 * w, 0.30 * h + 92.0 * u, 13.0 * u, 0.1, "离开这具身体", of(BRASS, 0.9));
        }
        let (bx, by, br) = if dead { (0.5 * w, h - sb - 150.0 * u, 30.0 * u) } else { (x + 14.0 * u, y + 74.0 * u, 18.0 * u) };
        let left = self.c.beasts.herd.as_ref().map_or(0.0, |h| h.memory());
        let q = p.orb(id("undo"), bx, by, br, Icon::Hourglass, (left / 70.0).min(1.0) as f32);
        self.will.back = q.down && left > 0.3 || p.touch.key(Key::Z);
        if self.will.back { p.text(bx, by - br - 9.0 * u, 11.0 * u, &format!("还能倒流 {left:.0} 秒"), if dead { Align::Center } else { Align::Right }, of(BRASS, 0.95)); }
        p.ui.alpha = was;
        leave
    }
    /// Name, and how it is.
    pub(super) fn who(&self) -> Option<(String, String)> {
        let r = self.c.beasts.ride.as_ref()?;
        let k = self.c.beasts.fauna.as_ref()?.kinds.get(r.kind)?;
        let b = &r.last;
        let mood = match b.mood { Mood::Dead => "死去", Mood::Flee | Mood::Chase => "奔跑", Mood::Stalk => "潜行", Mood::Walk => "行走", Mood::Fly => if b.beat > 0.3 { "振翅" } else { "滑翔" }, Mood::Eat | Mood::Graze => "进食", _ => "静立" };
        Some((k.title(), if b.mood == Mood::Fly { format!("{mood} · 离地 {:.0} 米 · 每秒 {:.0} 米", b.high, b.speed) } else { format!("{mood} · 每秒 {:.1} 米", b.speed) }))
    }
}
