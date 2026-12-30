//! The table on which universes are made.
//!
//! Three instruments: a lever for time at the right edge, up for faster and down for backwards; a
//! tray of matter at the bottom; and below it the tree of histories, along which any moment can be
//! touched again.

mod ruled;
mod compass;
mod needle;
mod lever;
mod wings;

use super::{Cx, Go, Reply, Screen, pen::*, scribe::{Order, Scribe}, touch::*, work::Done};
use crate::{explore::path::{length, span}, sandbox::{*, book::Shelf, realm, scenes::{self, Recipe, SCENES, WIDE}, view::{Painter, Plan}}};
use inf_audio::{Cmd as Sound, Kind, Tone};
use inf_core::{V3, V4, hash, m, save::Save};
use inf_physics::{cosmos::{*, Event}, force::Force};
use inf_renderer::Align;
use ruled::{Stage, fit};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sheet { None, Laws, Scenes, Keep, Book }
/// A finger that is making or throwing something. Places count from the middle of the picture.
struct Drag { id: i64, from: V3, to: V3, body: Option<u32> }

/// Additional experiments can never claim a persistent sandbox slot.
#[derive(Clone, Copy)]
enum Visit { Crossing, Trial, Dark, Narrows, Flutter }
impl Visit {
    fn name(self) -> &'static str {
        match self { Self::Crossing => "渡星沙盒", Self::Trial => "校样沙盒", Self::Dark => "暗星沙盒", Self::Narrows => "双星沙盒", Self::Flutter => "蝴蝶沙盒" }
    }
    fn file(self) -> &'static str {
        match self {
            Self::Crossing => "infinity-orbits.infinity",
            Self::Trial => "infinity-trial.infinity",
            Self::Dark => "infinity-dark.infinity",
            Self::Narrows => "infinity-binary.infinity",
            Self::Flutter => "infinity-flutter.infinity",
        }
    }
}
pub struct Sandbox {
    wings: Option<Box<wings::Table>>,
    clock: Clock,
    handle: lever::Lever,
    needle: needle::Needle,
    hunt: bool,
    visit: Option<Visit>,
    spark: Option<crate::courier::Spark>,
    guest: bool,
    pub w: World, eye: Eye, art: Painter, tan: [f64; 2], /** The part of the screen in which the universe is seen, and how far the desk is open. */ win: [f32; 4], open: f32, placed: bool, /** How much of the height is free of names. */ part: f64,
    desk: Option<Scribe>, stage: Stage, shelf: Option<Shelf>, pages: f32, /** A page was thrown away and the shelf has to be written down. */ lost_page: bool,
    /** The laws this scene began with. */ first: Laws, /** Whether the view still has to be fitted to the screen. */ fit: bool,
    tool: Option<usize>, size: [f64; TOOLS.len()], pick: Option<u32>, aim: bool, drag: Option<Drag>, plan: Plan,
    line_page: usize, sheet: Sheet, said: Vec<(String, f32)>, heard: bool, kept: f32, sing: f32, tray: f32, glide: f32, lean: bool, compass: compass::Compass, count: u32, notch: i32, buzz: u32, t: f32, taught: f32, loud: f32, spin: [f64; 2],
}
const EARTH: f64 = 3.003e-6;
const C: f64 = 63_241.077;
/// The bit in the profile that says the first words here have been read.
const TOLD: u8 = 20;
/// A mass in suns, compared with something one knows.
fn heavy(m: f64) -> String {
    let n = |v: f64| if v >= 100.0 { format!("{v:.0}") } else if v >= 10.0 { format!("{v:.1}") } else { format!("{v:.2}") };
    if m >= 1e8 { format!("{} 亿个太阳", n(m / 1e8)) } else if m >= 1e4 { format!("{} 万个太阳", n(m / 1e4)) } else if m >= 0.06 { format!("{} 个太阳", n(m)) } else if m >= 1.4e-4 { format!("{} 个木星", n(m / 9.546e-4)) } else if m >= EARTH * 0.05 { format!("{} 个地球", n(m / EARTH)) } else { format!("{} 个月球", n(m / 3.69e-8)) }
}
fn fast(au_per_year: f64) -> String { let v = au_per_year * 4.740_47; if v >= 3000.0 { format!("{:.1}% 光速", v / 2997.92458) } else if v >= 10.0 { format!("{v:.0} 千米/秒") } else { format!("{v:.2} 千米/秒") } }

impl Sandbox {
    fn of(w: World, eye: Eye) -> Sandbox {
        let far = eye.d();
        let size = std::array::from_fn(|i| m::ln(TOOLS[i].range(far, &w.unit).1));
        let first = Recipe { grains: 0, ..w.recipe }.build().laws;
        Sandbox { line_page:0, wings: None, needle: needle::Needle::default(), clock: Clock::default(), handle: lever::Lever::default(), hunt:false, visit:None, spark:None, guest: false, w, eye, first, fit: false, art: Painter::new(), tan: [0.3, 0.62], win: [0.0, 0.0, 1.0, 1.0], open: 0.0, placed: false, part: 0.86, desk: None, stage: Stage::default(), shelf: None, pages: 0.0, lost_page: false, tool: None, size, pick: None, aim: false, drag: None, plan: Plan::default(), sheet: Sheet::None, said: vec![], heard: false, kept: 0.0, sing: 0.0, tray: 0.0, glide: 0.0, lean: false, compass: compass::Compass::default(), count: 0, notch: 1, buzz: 0, t: 0.0, taught: 0.0, loud: 0.0, spin: [0.0; 2] }
    }
    /// Do not overwrite the player's world or the last received parcel.
    pub(super) fn crossing(w: &World, tier: usize) -> Option<Self> {
        let mut eye = Eye::new(&w.recipe, w.now());
        eye.rot = inf_core::Quat::axis_angle(V3::X, -1.08);
        eye.lg = m::log10(w.now().bodies.iter().map(|b| b.pos.xyz().len()).fold(1., f64::max)*3.15);
        let (w, eye) = World::load(&w.save(&eye), tier).ok()?;
        let mut s = Self::of(w, eye);
        s.visit = Some(Visit::Crossing);
        s.fit = true;
        s.taught = 9.;
        s.say("临时沙盒 · 时间已停。可拨动时间杆，想留住两条历史请导出文件。");
        Some(s)
    }
    /// The observation used an orthographic camera. Once inside, the
    /// ordinary perspective camera can orbit the mass and both histories.
    pub(super) fn dark(w:&World, tier:usize) -> Option<Self> {
        let mut s=Self::crossing(w,tier)?;
        s.visit=Some(Visit::Dark);
        s.art.remember_dark(&s.w);
        s.eye.rot=inf_core::Quat::axis_angle(V3::X,std::f64::consts::FRAC_PI_2);
        s.said.clear();
        s.say(if s.w.twin.is_some() {
            "第 60 天 · 下方两条时间线从第 16 天分开。拖动时间轴比较它们。"
        } else {
            "第 60 天 · 拖动视角看暗星。想带走这个宇宙，请导出文件。"
        });
        Some(s)
    }
    pub(super) fn binary(w: &World, tier: usize) -> Option<Self> {
        let mut s = Self::crossing(w, tier)?;
        s.visit = Some(Visit::Narrows);
        s.eye.rot = inf_core::Quat::axis_angle(V3::X, -std::f64::consts::FRAC_PI_2);
        s.said.clear();
        s.say(if s.w.twin.is_some() {
            "双星沙盒 · 两条历史从此刻分开。拨动时间杆比较它们。"
        } else {
            "双星沙盒 · 探针获得质量。拨动时间杆继续，离开前可导出。"
        });
        Some(s)
    }
    pub(super) fn experiment(mut w:World) -> Self {
        w.lever = 0.;
        let eye=Eye::new(&w.recipe, w.now());
        let mut s=Self::of(w,eye);
        s.visit=Some(Visit::Trial);
        s.fit = true;
        s.taught=9.;
        s.say("校样起点 · 拨动时间杆继续。临时沙盒需要手动导出。");
        s
    }
    pub(super) fn hunt(tier:usize) -> Self {
        let mut s=Self::start(scenes::find("moon").unwrap(),7,tier);
        s.hunt=true;
        s.taught=9.;
        s.said.clear();
        s
    }
    pub fn start(scene: usize, seed: u64, tier: usize) -> Sandbox {
        let w = World::new(Recipe::new(scene, seed, GRAINS[tier.min(3)]), tier);
        let eye = Eye::new(&w.recipe, w.now());
        let mut s = Sandbox::of(w, eye);
        s.fit = true;
        s.say(SCENES[scene].line);
        s
    }
    /// A system that was found while exploring.
    pub fn found(system: u64, rules: inf_universe::rules::Rules, tier: usize) -> Sandbox {
        let w = World::new(Recipe { rules, ..Recipe::new(scenes::find("system").unwrap(), system, GRAINS[tier.min(3)]) }, tier);
        let mut eye = Eye::new(&w.recipe, w.now());
        let far = w.now().bodies.iter().skip(1).map(|b| (b.pos - w.now().bodies[0].pos).len()).fold(0.1, f64::max);
        eye.lg = m::log10(far.min(8.0) * 2.4);
        let mut s = Sandbox::of(w, eye);
        s.fit = true;
        s.say("现在它在你手里了。");
        s
    }
    /// Goes on with what was left on the table, or begins something new.
    pub fn open(last: Option<Vec<u8>>, seed: u64, tier: usize) -> Sandbox {
        match last.and_then(|b| World::load(&b, tier).ok()) { Some((w, e)) => Sandbox::of(w, e), None => { let mut s = Sandbox::start(scenes::find("feast").unwrap(), seed, tier); s.sheet = Sheet::Scenes; s } }
    }
    pub fn visit(s: &Save, tier: usize) -> Option<Sandbox> {
        let (w,e) = World::from_save(s,tier)?;
        let mut x = Sandbox::of(w,e);
        x.guest = true;
        x.say("有人把一个宇宙交给了你。你可以看着它重演，也可以插手。");
        Some(x)
    }
    pub(super) fn received(s: &Save, tier: usize) -> Option<Sandbox> {
        let (w,e) = World::restore(s,tier).ok()?;
        let mut x = Sandbox::of(w,e);
        x.guest = true;
        x.say("来信独立保存，不会覆盖自己的沙盒。");
        Some(x)
    }
    pub(super) fn parcel(host: &dyn super::Host, tier: usize) -> Option<Sandbox> {
        let (w,e) = World::load(&host.load("parcel")?,tier).ok()?;
        let mut x = Sandbox::of(w,e);
        x.guest = true;
        Some(x)
    }
    fn slot(&self) -> &'static str { if self.guest { "parcel" } else { "sandbox" } }
    fn say(&mut self, s: &str) { if self.said.last().is_none_or(|t| t.0 != s) { self.said.push((s.into(), 0.0)); if self.said.len() > 3 { self.said.remove(0); } } }
    fn keep(&mut self, cx: &mut Cx) { if self.hunt || self.visit.is_some() {return} let b = self.w.save(&self.eye); cx.host.save(self.slot(), Some(&b)); self.kept = 0.0 }
    fn act(&mut self, c: Cmd) -> bool {
        match self.w.act(c) { Acted::Done => true, Acted::Forked => { self.say("过去变了。旧的未来还在，它成了另一条时间线。"); true } Acted::Full => { self.say("时间线已经太多。先在「存取」里放下一条。"); false } }
    }
    fn swap(&mut self, mut s: Sandbox) { s.guest = self.guest; s.hunt=self.hunt; s.visit=self.visit; let art = std::mem::take(&mut self.art); let (t, shelf, pages, open) = (self.taught, self.shelf.take(), self.pages, self.open); *self = s; self.art = art; self.art.clear(); (self.taught, self.pages, self.open, self.heard) = (t, pages, open, false); self.shelf = shelf.or(self.shelf.take()) }

    // ---- hands -----------------------------------------------------------------------------------------
    fn hands(&mut self, cx: &mut Cx) {
        let (u, dt) = (cx.u, cx.dt as f64);
        let (tan, [vx, vy, w, h]) = (self.tan, self.win);
        let px = [2.0 * tan[0] / w as f64, 2.0 * tan[1] / h as f64];
        let at = move |p: [f32; 2]| [(p[0] - vx - 0.5 * w) as f64 * px[0], (vy + 0.5 * h - p[1]) as f64 * px[1]];
        let k = (if cx.h > cx.w { 390.0 / cx.w } else { 700.0 / cx.w }).clamp(0.4, 1.6) as f64 * cx.profile.sense as f64;
        let g = cx.touch.gesture();
        let free: Vec<Pointer> = cx.touch.free().copied().collect();
        let tool = self.tool.map(|i| TOOLS[i]);
        let mid = self.eye.middle(self.w.now());
        let axes = self.eye.axes();
        // ---- two fingers: nearer, round, along ----
        if tool == Some(Tool::Stretch) {
            let by = g.zoom as f64 + if free.len() == 1 && free[0].moved { -free[0].by()[1] as f64 * 0.004 } else { 0.0 };
            if by.abs() > 1e-4 { let about = mid.ext(self.eye.w); self.act(Cmd::Stretch { about, by: m::exp(by.clamp(-0.4, 0.4)) }); self.loud = 1.0 }
        } else if g.zoom != 0.0 { self.eye.lg -= g.zoom as f64 / std::f64::consts::LN_10; self.eye.to = None }
        if g.n > 1 {
            self.drag = None;
            (self.stage.hand, self.stage.turn) = (None, None);
            self.eye.turn(0.0, 0.0, g.twist as f64);
            let by = [g.pan[0] as f64 * px[0], g.pan[1] as f64 * px[1]];
            if self.tool.is_some() { self.eye.turn(g.pan[0] as f64 * 0.0068 * k, g.pan[1] as f64 * 0.0068 * k, 0.0) } else { self.eye.at += (axes[1] * by[1] - axes[0] * by[0]) * self.eye.d() }
            self.spin = [0.0; 2];
        }
        // ---- one finger ----
        let one = free.len() == 1 && g.n <= 1;
        let grab = 30.0 * u as f64 * px[1];
        let heard = one && tool.is_none() && self.listen(&free[0], &at, grab);
        let probing = self.gauge(free.first().filter(|_| one && !heard && cx.touch.list.len() == 1), at);
        if let Some(q) = free.first().filter(|_| one && !heard && !probing) {
            let here = at(q.pos);
            let spot = self.eye.point(self.w.now(), here) - mid;
            // A quick touch may begin and end within one picture.
            if q.fresh && self.drag.is_none() {
                let start = self.eye.point(self.w.now(), at(q.start)) - mid;
                if tool.is_some_and(|t| t != Tool::Stretch) { self.drag = Some(Drag { id: q.id, from: start, to: start, body: None }) }
                else if let Some(b) = self.pick.and_then(|i| self.w.now().get(i)) {
                    let s = self.eye.see(self.w.now(), b.pos.xyz());
                    let a = at(q.start);
                    if s.z > 0.0 && (s.x - a[0]).hypot(s.y - a[1]) < grab.max(b.radius / s.z) || self.aim { let p = b.pos.xyz() - mid; self.drag = Some(Drag { id: q.id, from: p, to: p, body: Some(b.id) }) }
                }
            }
            match &mut self.drag {
                Some(d) if d.id == q.id => {
                    // What is thrown moves on while one aims.
                    if let Some(b) = d.body.and_then(|i| self.w.now().get(i)) { d.from = b.pos.xyz() - mid }
                    d.to = if q.moved { spot } else { d.from };
                    if q.up && !q.lost { let d = self.drag.take().unwrap(); if !q.moved && d.body.is_some() { self.touched(at(q.pos), grab) } else { self.release(d, cx) } } else if q.lost { self.drag = None }
                }
                _ => {
                    if q.tapped() || (q.up && !q.lost && !q.moved && q.mouse) { self.touched(here, grab); cx.play(Kind::Choose, if self.pick.is_some() { 0.8 } else { 0.3 }, 1.0) }
                    else if q.moved && tool != Some(Tool::Stretch) { self.stage.turn = None; let d = q.by().map(|v| v as f64 * 0.0068 * k); self.spin = d.map(|v| v / dt.max(0.004)) }
                }
            }
        } else if free.is_empty() { self.drag = None }
        // ---- keys ----
        let t = &cx.touch;
        let mine = self.desk.is_none() && !self.w.mind().is_some_and(|m| m.law.leans);
        let key = |a: Key, b: Key| if mine { t.key(a) as i32 as f64 - t.key(b) as i32 as f64 } else { 0.0 };
        self.spin[0] += (key(Key::Right, Key::Left) + key(Key::D, Key::A)) * 6.0 * dt;
        self.eye.lg -= (key(Key::W, Key::S) + key(Key::Equal, Key::Minus)) * 0.7 * dt;
        self.spin[1] += key(Key::Down, Key::Up) * 6.0 * dt;
        if self.spin != [0.0; 2] { self.eye.turn(self.spin[0] * dt, self.spin[1] * dt, 0.0) }
        let rest = if free.is_empty() { 3.2 } else { 16.0 };
        self.spin = self.spin.map(|v| if v.abs() < 1e-3 { 0.0 } else { v * m::exp(-rest * dt) });
        if self.desk.is_none() && t.struck(Key::Space) { self.w.lever = if self.w.lever == 0.0 { DETENT } else { 0.0 } }
    }
    /// A finger has touched the picture and wants to know what is there.
    fn touched(&mut self, at: [f64; 2], grab: f64) {
        let best = self.under(at, grab);
        // Touched again, it moves into the middle.
        if best.is_some() && best == self.pick { self.eye.follow(best, self.w.now()); return }
        self.pick = best;
        self.aim = false;
    }
    fn under(&self, at: [f64; 2], grab: f64) -> Option<u32> {
        let c = self.w.now();
        c.bodies.iter().filter_map(|b| { let s = self.eye.see(c, b.pos.xyz()); if s.z <= 0.0 { return None } let r = b.radius / s.z; let l = (s.x - at[0]).hypot(s.y - at[1]); (l < r.max(grab)).then_some((if l < r { 0.0 } else { l } + s.z * 1e-9 - m::ln(b.mass.max(1e-20)) * grab * 0.012, b.id)) }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1)
    }
    fn release(&mut self, d: Drag, cx: &mut Cx) {
        let mid = self.eye.middle(self.w.now());
        let pull = d.to - d.from;
        if let Some(id) = d.body {
            if pull.len() < self.eye.d() * 0.03 { return }
            let c = self.w.now();
            let Some(b) = c.get(id) else { return };
            let base = c.dominant(b.pos, Some(id)).map_or(V4::ZERO, |b| b.vel);
            let vel = base + (pull / (self.w.rate * 2.0)).ext(0.0);
            self.aim = false;
            if self.act(Cmd::Launch { id, vel }) { cx.play(Kind::Throw, 0.9, 1.0); self.buzz = self.buzz.max(14) }
            return;
        }
        let Some(i) = self.tool else { return };
        let (p, size) = (mid + d.from, m::exp(self.size[i]));
        self.count += 1;
        let seed = hash::seed(self.w.recipe.seed ^ self.count as u64, self.w.tick()) as u32;
        match TOOLS[i] {
            Tool::Gate => {
                // Where the hand let go: a door as wide as the pull.
                let r = if pull.len() > self.eye.d() * 0.03 { pull.len() } else { size };
                if self.w.open_gate(p.ext(self.eye.w), r) { cx.play(Kind::Door, 1.0, 0.8); self.say("一扇门开在两条时间线之间。飞进去的，会出现在另一边。"); self.tool = None } else { self.say("时间线已经太多。先在「存取」里放下一条。") }
            }
            t => if let Some(c) = make(&self.w, &self.eye, t, size, p, pull, seed) {
                let (what, mass) = if let Cmd::Add(b) = &c { (b.kind, b.mass) } else { (BodyKind::Core, 0.0) };
                if self.act(c) {
                    // What rules the scene is what one looks at.
                    if self.eye.focus.and_then(|f| self.w.now().get(f)).is_some_and(|f| mass > 2.0 * f.mass) { let id = self.w.now().bodies.last().map(|b| b.id); self.eye.follow(id, self.w.now()) }
                    let (k, g, f) = match what { BodyKind::Star => (Kind::Star, 0.9, 1.0), BodyKind::Hole => (Kind::Fall, 0.7, 0.7), BodyKind::Neutron => (Kind::Glass, 0.8, 1.6), BodyKind::Core => (Kind::Arrive, 0.8, 0.9), _ => (Kind::Drop, 0.9, 1.0) }; cx.play(k, g, f); self.buzz = self.buzz.max(10) }
            }
        }
    }
    /// What would happen if the finger let go now.
    fn foresee(&mut self) {
        let c = self.w.now();
        let mid = self.eye.middle(c);
        let (steps, dt) = (if self.w.tier == 0 { 100 } else { 160 }, self.w.rate * 14.0 / if self.w.tier == 0 { 100.0 } else { 160.0 });
        let path = |p: V4, v: V4, skip: Option<u32>| { let mut o = vec![p.xyz()]; o.extend(c.predict_beside(p, v, steps, dt, skip, self.eye.focus).iter().map(|p| p.xyz())); o };
        let mut plan = Plan::default();
        if let Some(d) = &self.drag {
            let pull = d.to - d.from;
            let p = mid + d.from;
            if pull.len() > self.eye.d() * 0.03 { (plan.from, plan.to) = (Some(p), Some(mid + d.to)) }
            if let Some(b) = d.body.and_then(|i| c.get(i)) { if plan.from.is_some() { let base = c.dominant(b.pos, Some(b.id)).map_or(V4::ZERO, |b| b.vel); plan.path = path(b.pos, base + (pull / (self.w.rate * 2.0)).ext(0.0), Some(b.id)) } }
            else if let Some(i) = self.tool {
                let size = m::exp(self.size[i]);
                match (TOOLS[i], make(&self.w, &self.eye, TOOLS[i], size, p, pull, 1)) {
                    (_, Some(Cmd::Add(b))) => { plan.ball = Some((p, b.radius, look_of(b.kind))); plan.path = path(b.pos, b.vel, None) }
                    (_, Some(Cmd::Cloud { pos, vel, radius, .. })) | (_, Some(Cmd::Galaxy { pos, vel, radius, .. })) => { plan.ring = Some((p, radius)); plan.path = path(pos, vel, None) }
                    (Tool::Gate, _) => { plan.ring = Some((p, if pull.len() > self.eye.d() * 0.03 { pull.len() } else { size })); (plan.from, plan.to) = (None, None) }
                    _ => {}
                }
            }
        } else if let Some(b) = self.pick.and_then(|i| c.get(i)).filter(|b| c.bodies.len() > 1 && Some(b.id) != self.eye.focus && b.kind != BodyKind::Core) { plan.path = path(b.pos, b.vel, Some(b.id)) }
        self.plan = plan;
    }

    // ---- instruments -------------------------------------------------------------------------------------
    /// What the desk covers when it is open: its place on the screen.
    fn desk_at(p: &Pen) -> [f32; 4] {
        let ([sl, st, sr, sb], u) = (p.safe, p.u);
        if p.portrait() { let bh = (0.585 * p.h).max(330.0 * u).min(0.72 * p.h); let bw = (p.w - 8.0 * u).min(560.0 * u); [0.5 * (p.w - bw), p.h - bh, bw, bh - 4.0 * u - sb] }
        else { let bw = (0.5 * p.w).clamp(330.0 * u, 460.0 * u); [p.w - bw - sr - 4.0 * u, st + 5.0 * u, bw, p.h - st - sb - 10.0 * u] }
        .map(|v| if v.is_finite() { v } else { sl })
    }
    /// The part of the screen that is free for the instruments: left, top, right and bottom.
    fn room(&self, p: &Pen) -> [f32; 4] {
        let [sl, st, sr, sb] = p.safe;
        let (r, b) = (p.w - sr, p.h - sb);
        let [x, y, _, _] = Sandbox::desk_at(p);
        let k = smooth(self.open);
        if p.portrait() { [sl, st, r, b + (y - b) * k] } else { [sl, st, r + (x - r) * k, b] }
    }
    /// The observation begins after the zero-duration setup. The lever
    /// must stop at the same initial conditions as the draggable ruler.
    fn advance_clock(&mut self, dt: f64) {
        self.clock.advance(&mut self.w, dt);
        if self.w.lever < 0. && self.art.registered() {
            let first = self.w.many.cur().start().max(1);
            if self.w.tick() <= first {
                self.w.lever = 0.;
                if self.w.tick() < first {
                    self.w.look_at(first);
                }
            }
        }
    }
    /// The lever of time.
    fn lever(&mut self, p: &mut Pen, y0: f32, y1: f32) {
        let (u, x) = (p.u, self.room(p)[2] - 22.0 * p.u);
        let (mid, half) = (0.5 * (y0 + y1), 0.5 * (y1 - y0) - 12.0 * u);
        let q = p.press(id("lever"), x - 28.0 * u, y0, 50.0 * u, y1 - y0);
        if q.fresh { p.play(Kind::Grab, 0.5, 1.2) }
        if let Some(action) = self.handle.read(p.touch.on(id("lever")), self.w.lever, mid, half, u) {
            self.w.lever = action.value;
            self.w.goal = None;
            if action.toggle { p.play(Kind::Tick, 1., 1.) }
        }
        let n = (self.w.lever / DETENT).round() as i32 + if self.w.lever == 0.0 { 10 } else { 0 };
        if n != self.notch { self.notch = n; if q.down { p.play(Kind::Tick, 0.9, if self.w.lever < 0.0 { 0.8 } else { 1.1 }); self.buzz = self.buzz.max(6) } }
        let dt = p.dt;
        let live = p.touch.ease(id("lever live"), if q.down || q.hover { 1.0 } else { 0.0 }, 7.0, dt);
        p.ui.shade(x - 7.0 * u, y0, 14.0 * u, y1 - y0, 7.0 * u, 16.0 * u, of(INK, 0.32 + 0.2 * live));
        p.ui.line(x, mid - half, x, mid + half, 1.0, of(IVORY, 0.32));
        let back = [0.45, 0.68, 1.0];
        for i in -3..=3 { let y = mid - half * i as f32 / 3.0; let l = if i == 0 { 9.0 } else { 5.0 } * u; p.ui.line(x - l, y, x + l, y, 1.2, of(if i < 0 { back } else if i == 0 { IVORY } else { BRASS }, 0.75)); if live > 0.01 && i != 0 { let s = ["×1", "×4", "×16"][i32::unsigned_abs(i) as usize - 1]; p.text(x - 34.0 * u, y + 3.6 * u, 10.0 * u, s, Align::Right, of(if i < 0 { back } else { BRASS }, 0.7 * live)); } }
        let y = mid - self.w.lever as f32 * half;
        let c = if self.w.lever < 0.0 { back } else { BRASS };
        p.ui.line(x, mid, x, y, 2.4, of(c, 0.9));
        p.ui.glow(x, y, 26.0 * u, of(c, 0.16 + 0.2 * live));
        p.ui.disc(x, y, 11.0 * u, of(INK, 0.94));
        p.ui.ring(x, y, 11.0 * u, 1.6, of(c, 0.95));
        p.icon(if self.w.lever == 0.0 { Icon::Pause } else if self.w.lever > 0.0 { Icon::Play } else { Icon::Undo }, x, y, 4.6 * u, of(IVORY, 0.95));
        let v = speed(self.w.lever);
        let s = if self.w.goal.is_some() { self.w.progress().map_or("".into(), |k| format!("{:.0}%", k * 100.0)) } else if v == 0.0 { "静止".into() } else { format!("{}{}", if v < 0.0 { "倒流 " } else if self.w.past() { "重演 " } else { "" }, if v.abs() >= 10.0 { format!("×{:.0}", v.abs()) } else { format!("×{:.1}", v.abs()) }) };
        if !s.is_empty() && live < 0.6 { p.text(x - 18.0 * u, y + 4.0 * u, 11.0 * u, &s, Align::Right, of(c, 0.9 * (1.0 - live))); }
        if self.w.limited && v > 1.2 { p.text(x - 18.0 * u, y + 18.0 * u, 9.5 * u, "已到极限", Align::Right, of(IVORY, 0.55)); }
    }
    /// The tree of histories. Returns its height.
    fn histories(&mut self, p: &mut Pen, y: f32) -> f32 {
        let (u, [l, _, r, _]) = (p.u, self.room(p));
        let mid = 0.5 * (l + r);
        let (l, r) = ((l + 26.0 * u).max(mid - 330.0 * u), (r - 26.0 * u).min(mid + 330.0 * u));
        let n = self.w.many.lines.len();
        // A 60-day observation would occupy only 20 px on the usual
        // 900-step ruler. Show the initial conditions at tick one and
        // keep both histories independently reachable with a finger.
        let measured = self.art.registered() && n <= 2;
        let gap = if measured { 24.0 } else { 10.0 } * u;
        let tall = (n - 1) as f32 * gap;
        let (first, minimum) = if measured { (1, crate::dark_star::DAYS as u64 + 1) } else { (0, 900) };
        let end = self.w.many.lines.iter().map(|l| l.time.end()).max().unwrap_or(0).max(minimum);
        let span = (end - first) as f32;
        let at = |t: u64| l + (r - l) * t.saturating_sub(first) as f32 / span;
        let lane = |i: usize| y - i as f32 * gap;
        p.ui.shade(l - 12.0 * u, y - tall - 9.0 * u, r - l + 24.0 * u, tall + 18.0 * u, 9.0 * u, 14.0 * u, of(INK, 0.72));
        let q = p.press(id("time"), l - 14.0 * u, y - tall - 16.0 * u, r - l + 28.0 * u, tall + 32.0 * u);
        if measured && end == minimum {
            for day in (0..=crate::dark_star::DAYS).step_by(10) {
                let x = at(day as u64 + 1);
                p.ui.line(x, y - tall - 5.0 * u, x, y + 5.0 * u, 0.9 * u, of(IVORY, 0.28));
            }
            if n == 2 {
                let x = at(self.w.many.lines[1].born);
                p.ui.line(x, y - tall - 9.0 * u, x, y + 9.0 * u, 1.2 * u, of(BRASS, 0.95));
            }
        }
        for (i, h) in self.w.many.lines.iter().enumerate() {
            let me = i == self.w.many.active;
            let c = if me { of(BRASS, 0.95) } else if self.w.twin == Some(i) { of([0.42, 0.66, 1.0], 0.8) } else { of(IVORY, 0.38) };
            let from = if h.parent.is_some() { at(h.born) } else { l };
            if let Some(j) = h.parent { p.ui.line(from, lane(j), from + 7.0 * u, lane(i), 1.2, c) }
            let x0 = if h.parent.is_some() { from + 7.0 * u } else { from };
            let x1 = at(h.time.end()).max(x0);
            p.ui.line(x0, lane(i), x1, lane(i), if me { 2.0 } else { 1.3 }, c);
            if me { p.ui.line(at(h.time.tick), lane(i), x1, lane(i), 2.6, of(INK, 0.55)) }
            p.ui.disc(x1, lane(i), 2.2 * u, c);
        }
        p.ui.line(at(0), y + 6.0 * u, r, y + 6.0 * u, 0.6, of(IVORY, 0.10));
        let (bx, by) = (at(self.w.tick()), lane(self.w.many.active));
        p.ui.glow(bx, by, 16.0 * u, of(BRASS, 0.3));
        p.ui.disc(bx, by, 5.2 * u, of(IVORY, 0.98));
        p.ui.ring(bx, by, 8.5 * u, 1.2, of(BRASS, 0.9));
        if q.down {
            if q.fresh {
                let i = ((y - q.at[1]) / gap).round().clamp(0.0, n as f32 - 1.0) as usize;
                if i != self.w.many.active && n > 1 { self.w.enter(i); self.pick = self.pick.filter(|i| self.w.now().get(*i).is_some()); p.play(Kind::Cross, 0.9, 1.0); self.said.clear(); self.said.push((format!("你走进了第 {} 条时间线。", i + 1), 0.0)) } else { p.play(Kind::Grab, 0.4, 1.0) }
            }
            if q.age > 0.1 || q.by != [0.0; 2] {
                let t = ((q.at[0] - l) / (r - l)).clamp(0.0, 1.0) * span;
                let tick = if measured { first + t.round() as u64 } else { t as u64 };
                self.w.lever = 0.0;
                self.w.look_at(tick.min(self.w.many.cur().end()));
            }
        }
        tall
    }
    /// Matter, laid out in a row that can be pushed along.
    fn matter(&mut self, p: &mut Pen, y: f32) {
        let (u, w) = (p.u, p.w);
        let step = 50.0 * u;
        let n = TOOLS.len() as f32;
        let (l, r) = (p.safe[0], w - p.safe[2]);
        let max = (n * step + 16.0 * u - (r - l)).max(0.0);
        let x0 = if max > 0.0 { l + 8.0 * u + 0.5 * step - self.tray } else { 0.5 * w - 0.5 * (n - 1.0) * step };
        p.touch.area(id("tray"), l, y - 24.0 * u, r - l, 52.0 * u);
        let mut by = p.touch.on(id("tray")).filter(|q| !q.up).map_or(0.0, |q| -q.by()[0]);
        let held = by != 0.0 || p.touch.held(id("tray"));
        for (i, t) in TOOLS.iter().enumerate() {
            let x = x0 + i as f32 * step;
            if x < l - step || x > r + step { continue }
            let q = p.press(nth(id("tool"), i), x - 0.48 * step, y - 22.0 * u, 0.96 * step, 48.0 * u);
            if q.down && max > 0.0 { by -= q.by[0] }
            let on = self.tool == Some(i);
            let dt = p.dt;
            let k = p.touch.ease(nth(id("tool on"), i), if on { 1.0 } else { 0.0 }, 12.0, dt);
            p.ui.disc(x, y, 19.0 * u, of(INK, 0.42 + 0.25 * k));
            p.ui.ring(x, y, 19.0 * u, 1.0 + 0.6 * k, of(mix(IVORY, BRASS, k), 0.22 + 0.7 * k));
            thing(p, *t, x, y, 10.5 * u, p.time as f32);
            p.text(x, y + 30.0 * u, 9.5 * u, match t { Tool::Make(k) => ["岩石", "海洋", "冰", "巨星", "恒星", "黑洞", "中子星"][match k { BodyKind::Rock => 0, BodyKind::Ocean => 1, BodyKind::Ice => 2, BodyKind::Gas => 3, BodyKind::Star => 4, BodyKind::Hole => 5, _ => 6 }], t => t.name() }, Align::Center, of(mix(IVORY, BRASS, k), 0.62 + 0.35 * k));
            if q.clicked && q.by[0].abs() < 6.0 && self.glide.abs() < 60.0 { self.tool = if on { None } else { Some(i) }; self.pick = None; self.aim = false; p.play(Kind::Tick, 1.0, if on { 0.8 } else { 1.15 }) }
        }
        if held || by != 0.0 { self.glide = by / p.dt.max(0.004) } else { self.glide *= (-4.0 * p.dt).exp() }
        self.tray = (self.tray + if by != 0.0 { by } else if held { 0.0 } else { self.glide * p.dt }).clamp(0.0, max);
        if max > 0.0 { for (x, a, dir) in [(l, self.tray, 1.0), (r, max - self.tray, -1.0)] { let a = (a / (30.0 * u)).min(1.0); if a > 0.0 { p.ui.line(x + dir * 9.0 * u, y - 5.0 * u, x + dir * 5.0 * u, y, 1.4, of(BRASS, 0.7 * a)); p.ui.line(x + dir * 5.0 * u, y, x + dir * 9.0 * u, y + 5.0 * u, 1.4, of(BRASS, 0.7 * a)) } } }
    }
    /// The size of what will be made.
    fn measure(&mut self, p: &mut Pen, y: f32) {
        let Some(i) = self.tool else { return };
        let t = TOOLS[i];
        let (u, w) = (p.u, p.w);
        let half = (0.5 * w - 66.0 * u).min(180.0 * u);
        p.ui.shade(0.5 * w - half - 8.0 * u, y - 24.0 * u, 2.0 * half + 16.0 * u, 42.0 * u, 12.0 * u, 16.0 * u, of(INK, 0.5));
        if t == Tool::Stretch { p.text(0.5 * w, y - 2.0 * u, 13.0 * u, "两指张合，或上下拖动：拉伸空间本身", Align::Center, of(IVORY, 0.9)); return }
        let (lo, _, hi) = t.range(self.eye.d(), &self.w.unit);
        let (lo, hi) = (m::ln(lo), m::ln(hi));
        self.size[i] = self.size[i].clamp(lo, hi);
        let v = m::exp(self.size[i]);
        let s = match t { Tool::Make(_) => heavy(v * self.w.unit.sun), _ => format!("半径 {}", length(v * self.w.unit.au * 1.495_978_707e11)) };
        p.text(0.5 * w - half, y - 9.0 * u, 12.5 * u, t.name(), Align::Left, of(IVORY, 0.95));
        p.text(0.5 * w + half, y - 9.0 * u, 12.0 * u, &s, Align::Right, of(BRASS, 0.95));
        p.slider(id("size"), 0.5 * w - half, y + 7.0 * u, 2.0 * half, &mut self.size[i], lo, hi, None);
    }
    /// What is known about the chosen body, and what can be done to it.
    fn card(&mut self, p: &mut Pen, y: f32) {
        let c = self.w.now();
        let Some(b) = self.pick.and_then(|i| c.get(i)).cloned() else { return };
        let (u, w) = (p.u, p.w);
        let un = self.w.unit;
        // Upright it lies above the tray; sideways in the corner, so that the middle stays free.
        let tall = p.portrait();
        let bw = if tall { (w - 28.0 * u).min(380.0 * u) } else { 262.0 * u };
        let bh = 92.0 * u;
        let (x, y) = if tall { (0.5 * (w - bw), y - bh) } else { (p.safe[0] + 16.0 * u, p.safe[1] + 62.0 * u) };
        p.touch.area(id("card"), x, y, bw, bh);
        p.ui.shade(x, y, bw, bh, 12.0 * u, 20.0 * u, of(INK, 0.55));
        p.ui.stroke(x, y, bw, bh, 12.0 * u, 0.8, of(BRASS, 0.28));
        let around = c.dominant(b.pos, Some(b.id));
        let v = around.map_or(b.vel, |a| b.vel - a.vel);
        let turn = around.and_then(|a| { let d = c.laws.shape.nearest(b.pos - a.pos); let mu = c.laws.big_g() * (a.mass + b.mass); let e = 0.5 * v.len2() - mu / d.len(); (matches!(c.laws.force, Force::Power(p) if p == 2.0) && e < 0.0).then(|| { let r = -mu / (2.0 * e); (m::TAU * (r * r * r / mu).sqrt(), a.kind) }) });
        p.text(x + 16.0 * u, y + 24.0 * u, 15.5 * u, kind_name(b.kind), Align::Left, of(IVORY, 0.97));
        p.text(x + bw - 16.0 * u, y + 24.0 * u, 12.5 * u, &heavy(b.mass * un.sun), Align::Right, of(BRASS, 0.95));
        let mut facts = vec![fast(v.len() * un.au / un.year)];
        if b.temp > 0.0 { facts.push(if b.temp >= 1e5 { format!("{:.0} 万度", b.temp / 1e4) } else { format!("{:.0} K", b.temp) }) }
        if let Some((t, k)) = turn { facts.push(format!("{}绕{}一周", span(t * un.year), kind_name(k))) }
        p.text(x + 16.0 * u, y + 42.0 * u, 11.5 * u, &facts.join(" · "), Align::Left, of(IVORY, 0.72));
        let many = self.w.many.lines.len() > 1;
        let acts: [(&str, Icon, bool); 6] = [("follow", Icon::Eye, self.eye.focus == Some(b.id)), ("throw", Icon::Throw, self.aim), ("ring", Icon::Rings, false), ("burst", Icon::Spark, false), ("send", Icon::Fork, false), ("drop", Icon::Trash, false)];
        let k = (bw - 32.0 * u) / 6.0;
        for (i, (key, icon, on)) in acts.into_iter().enumerate() {
            let (cx, cy) = (x + 16.0 * u + (i as f32 + 0.5) * k, y + 68.0 * u);
            let off = key == "send" && !many;
            if off { p.ui.alpha = 0.35 }
            let q = p.orb(id(key), cx, cy, 14.5 * u, icon, if on { 1.0 } else { 0.0 });
            p.ui.alpha = 1.0;
            if !q.clicked { continue }
            match key {
                "follow" => { self.eye.follow(if on { None } else { Some(b.id) }, self.w.now()); if !on { self.eye.to = Some(m::log10((b.radius * 9.0).max(self.eye.d() * 0.25))) } }
                "throw" => { self.aim = !self.aim; if self.aim { self.say("按住任何地方，朝你想要的方向拖，然后松手。") } }
                "ring" => { let (seed, r) = (self.w.tick() ^ b.id as u64, b.radius.max(self.eye.d() * 0.01)); let r = if b.kind == BodyKind::Hole { r * 1.4 } else { r }; self.act(Cmd::Ring { id: b.id, inner: r * 1.7, outer: r * 4.2, count: GRAINS[self.w.tier] / 5, tint: 0x01D8_C4A4, seed, tilt: 0.15 }); p.play(Kind::Bell, 0.7, 1.3) }
                "burst" => { self.act(Cmd::Burst(b.id)); p.play(Kind::Shatter, 1.0, 0.8); self.buzz = self.buzz.max(40) }
                "send" => { if many { let a = self.w.many.active; self.w.twin = self.w.twin.or((0..self.w.many.lines.len()).find(|i| *i != a)); if self.w.send(&[b.id]) { p.play(Kind::Cross, 1.0, 1.0); self.say("它离开了这里，出现在另一条时间线的同一刻。"); self.pick = None } } else { self.say("还没有另一条时间线。回到过去做点什么，历史就会分岔。") } }
                _ => { self.act(Cmd::Remove(b.id)); self.pick = None; p.play(Kind::Vanish, 0.8, 1.0) }
            }
        }
    }

    // ---- sheets --------------------------------------------------------------------------------------------
    fn sheets(&mut self, cx: &mut Cx) -> Go {
        let (mut next, mut share, mut export, mut import, mut motion, mut words): (Option<Sandbox>, bool, bool, bool, bool, bool) = (None, false, false, false, false, false);
        let (seed, tier) = (cx.profile.seed, cx.gov.tier);
        self.books(cx);
        if std::mem::take(&mut self.lost_page) { let b = self.shelf.as_ref().unwrap().store(); cx.host.save("scripts", Some(&b)) }
        let mut p = cx.pen();
        let (w, h, u) = (p.w, p.h, p.u);
        let [_, st, _, sb] = p.safe;
        p.dim(id("sheet"), if self.sheet == Sheet::Laws { 0.30 } else { 0.52 });
        if p.touch.clicked(id("sheet")) { self.sheet = Sheet::None }
        let flat = h < 480.0 * u && w > 640.0 * u;
        let (bw, bh) = ((w - 28.0 * u).min(if flat { 690.0 } else { 420.0 } * u), (h - st - sb - if flat { 24.0 } else { 40.0 } * u).min(590.0 * u));
        let (x, y) = (0.5 * (w - bw), st + 0.5 * (h - st - sb - bh));
        p.touch.area(id("body"), x, y, bw, bh);
        p.panel(x, y, bw, bh);
        let tab = match self.sheet { Sheet::Scenes => 0, Sheet::Laws => 1, Sheet::Book => 3, _ => 2 };
        if let Some(i) = p.choice(id("tab"), x + 18.0 * u, y + 14.0 * u, bw - 36.0 * u, 32.0 * u, &["开端", "法则", "存取", "律文"], tab) { self.sheet = [Sheet::Scenes, Sheet::Laws, Sheet::Keep, Sheet::Book][i] }
        let (l, r, top) = (x + 24.0 * u, x + bw - 24.0 * u, y + 58.0 * u);
        match self.sheet {
            Sheet::Book => if let Some(s) = self.shelves(&mut p, [l, top, r, y + bh - 14.0 * u], tier) { next = Some(s) },
            Sheet::Scenes => {
                let desk = self.visit.is_none() && !self.hunt && !self.guest;
                let count = SCENES.len()+usize::from(desk);
                let cols = if flat || bh-72.*u < count as f32*34. { 2 } else { 1 };
                let rows = count.div_ceil(cols);
                let row = ((bh - 72.0 * u) / rows as f32).min(52.0 * u);
                let wide = (r - l - (cols - 1) as f32 * 22.0 * u) / cols as f32;
                if desk {
                    let (i, k)=(SCENES.len(),rows);
                    let left=l+(i/k) as f32*(wide+22.*u);
                    let cy=top+(i%k) as f32*row+0.5*row;
                    let hh=(row-2.*u).min(41.*u).max(32.);
                    let half = (wide + 6.*u) * 0.5;
                    if p.pill(id("axiom"),left-6.*u,cy-hh*0.5,half,hh,"世界校样",true) {
                        return Go::Push(Box::new(super::axiom::Desk::open(cx.host)))
                    }
                    if p.pill(id("butterfly"),left+half,cy-hh*0.5,half,hh,"引力蝴蝶",true) {
                        self.flutter_open(true);
                        return Go::Stay
                    }
                }
                for (i, s) in SCENES.iter().enumerate() {
                    let (cx, cy) = (l + (i / rows) as f32 * (wide + 22.0 * u), top + (i % rows) as f32 * row + 0.5 * row);
                    let q = p.press(nth(id("scene"), i), cx - 8.0 * u, cy - 0.5 * row, wide + 16.0 * u, row);
                    if q.down || self.w.recipe.scene as usize == i { p.ui.rect(cx - 8.0 * u, cy - 0.5 * row + 1.0, wide + 16.0 * u, row - 2.0, 8.0 * u, of(BRASS, if q.down { 0.16 } else { 0.08 })) }
                    emblem(&mut p, s.id, cx + 12.0 * u, cy, (0.30 * row).min(13.0 * u));
                    let tiny=wide<195.*u || row<34.*u;
                    p.text(cx + 36.0 * u, cy + if tiny {4.5} else {-1.5}*u, 14.0 * u, s.name, Align::Left, of(IVORY, 0.95));
                    if !tiny { p.text(cx + 36.0 * u, cy + 13.0 * u, 10.5 * u, s.line, Align::Left, of(IVORY, 0.55)); }
                    if q.clicked { p.play(Kind::Arrive, 0.9, 1.0); let sd = if s.id == "system" { garden(seed) } else { hash::seed(seed, p.time.to_bits()) }; next = Some(Sandbox::start(i, sd, tier)) }
                }
            }
            Sheet::Laws => {
                let old = self.w.now().laws.clone();
                let mut q = old.clone();
                let (per, wide) = if flat { (4, 0.5 * (r - l) - 16.0 * u) } else { (8, r - l) };
                let step = ((bh - 76.0 * u) / if flat { 5.0 } else { 11.7 }).min(48.0 * u);
                let spot = |i: usize| (l + (i / per) as f32 * (wide + 32.0 * u), top + ((i % per) as f32 + 0.45) * step);
                // Gravity can be turned round: the slider is even around nothing at all.
                let g = |v: f64| v.signum() * (m::pow(12.0, v.abs()) - 1.0) / 11.0;
                let gi = |g: f64| g.signum() * m::ln(g.abs() * 11.0 + 1.0) / m::ln(12.0);
                let power = if let Force::Power(p) = q.force { Some(p) } else { None };
                let scale = self.eye.d();
                let rows: [(&str, &str, f64, f64, f64, f64, String); 6] = [
                    ("g", "引力", gi(q.g), -1.6, 1.9, 1.0, format!("{:.2}", q.g)),
                    ("pow", "随距离减弱", power.unwrap_or(2.0), 0.0, 4.0, if q.dim == 4 { 3.0 } else if q.dim == 2 { 1.0 } else { 2.0 }, power.map_or("律文".into(), |p| match (p * 100.0).round() as i32 { 0 => "不减弱".into(), 100 => "1/r".into(), 200 => "1/r²".into(), 300 => "1/r³".into(), 400 => "1/r⁴".into(), _ => format!("1/r^{p:.2}") })),
                    ("c", "光速", m::log10(q.c), -4.0, 0.5, m::log10(self.first.c), fast(q.c * C * self.w.unit.au / self.w.unit.year)),
                    ("grow", "空间膨胀", q.expansion * self.w.rate * 20.0, -1.0, 1.0, 0.0, format!("{:+.0}%/秒", q.expansion * self.w.rate * 100.0)),
                    ("drag", "阻力", (q.drag * self.w.rate * 2.0).sqrt(), 0.0, 1.0, 0.0, format!("{:.2}", q.drag * self.w.rate)),
                    ("pull", "向下的引力", q.pull.y * -self.w.rate * self.w.rate / scale, -1.0, 1.0, 0.0, format!("{:.2}", 0.0 - q.pull.y * self.w.rate * self.w.rate / scale)),
                ];
                for (i, (key, name, mut v, lo, hi, rest, s)) in rows.into_iter().enumerate() {
                    let (cx, cy) = spot(i);
                    p.text(cx, cy + 4.5 * u, 12.5 * u, name, Align::Left, of(IVORY, 0.92));
                    p.text(cx + wide, cy + 4.5 * u, 11.0 * u, &s, Align::Right, of(BRASS, 0.9));
                    if p.slider(id(key), cx + 84.0 * u, cy, wide - 160.0 * u, &mut v, lo, hi, Some(rest)) {
                        match key { "g" => q.g = g(v), "pow" => q.force = Force::Power((v * 50.0).round() / 50.0), "c" => q.c = m::pow(10.0, v), "grow" => q.expansion = v / (self.w.rate * 20.0), "drag" => q.drag = v * v / (self.w.rate * 2.0), _ => q.pull = V4::Y * (-v * scale / (self.w.rate * self.w.rate)) }
                    }
                }
                let rowed = |p: &mut Pen, i: usize, key: &str, name: &str, list: &[&str], cur: usize| { let (cx, cy) = spot(i); p.text(cx, cy + 4.5 * u, 12.5 * u, name, Align::Left, of(IVORY, 0.92)); p.choice(id(key), cx + 74.0 * u, cy - 14.0 * u, wide - 74.0 * u, 28.0 * u, list, cur) };
                if let Some(k) = rowed(&mut p, 6, "dim", "维度", &["二", "三", "四"], q.dim as usize - 2) { q.dim = k as u8 + 2; q.force = Force::Power([1.0, 2.0, 3.0][k]) }
                if let Some(k) = rowed(&mut p, 7, "hit", "碰撞", &["自然", "相融", "弹开", "穿过"], Collide::ALL.iter().position(|c| *c == q.collide).unwrap_or(0)) { q.collide = Collide::ALL[k] }
                let base = if flat { top + 4.0 * step } else { top + 8.0 * step };
                p.text(l, base + 0.45 * step + 4.5 * u, 12.5 * u, "空间的形状", Align::Left, of(IVORY, 0.92));
                let closed = matches!(q.shape, Shape::Torus(_));
                if let Some(k) = p.choice(id("shape"), l + 84.0 * u, base + 0.45 * step - 14.0 * u, (if flat { wide } else { r - l }) - 84.0 * u, 28.0 * u, &["无边", "首尾相接"], closed as usize) { q.shape = if k == 1 { Shape::Torus(self.eye.d() * 1.6) } else { Shape::Open } }
                let (tx, ty) = if flat { (l + wide + 32.0 * u, base) } else { (l, base + step) };
                if p.pill(id("lean"), tx, ty + 0.45 * step - 15.0 * u, 0.48 * wide, 30.0 * u, "重力罗盘", self.lean) { self.lean = !self.lean; if self.lean { motion = true } else { q.pull = V4::ZERO } }
                if p.pill(id("home"), tx + 0.52 * wide, ty + 0.45 * step - 15.0 * u, 0.48 * wide, 30.0 * u, "回到最初的法则", false) { q = self.first.clone(); self.lean = false }
                // The shape of the pull over distance.
                if !flat && ty + 1.05 * step + 40.0 * u < y + bh {
                    let (gx, gy, gw, gh) = (l, ty + 1.05 * step, r - l, (y + bh - 14.0 * u - ty - 1.05 * step).min(70.0 * u));
                    p.ui.line(gx, gy + gh, gx + gw, gy + gh, 0.8, of(IVORY, 0.3));
                    let most = (0..=20).map(|k| q.force.at(0.6 + 0.17 * k as f64).abs()).fold(1e-12, f64::max);
                    let f = |k: usize| { let r = 0.25 + 3.75 * k as f64 / 40.0; (q.force.at(r) / most).clamp(0.0, 1.0) as f32 };
                    for k in 0..40 { let x = |k: usize| gx + gw * k as f32 / 40.0; p.ui.line(x(k), gy + gh * (1.0 - f(k)), x(k + 1), gy + gh * (1.0 - f(k + 1)), 1.6, of(BRASS, 0.85)) }
                    p.text(gx + gw, gy + gh - 6.0 * u, 9.5 * u, "距离", Align::Right, of(IVORY, 0.5));
                    p.text(gx, gy - 4.0 * u, 9.5 * u, "引力", Align::Left, of(IVORY, 0.5));
                }
                if q != old {
                    if q.c < old.c && q.c < 2e-3 && old.c >= 2e-3 { self.say("光慢到逃不出恒星自己的引力时，恒星就成了黑洞。") }
                    if q.dim == 4 && old.dim != 4 { self.say("四维空间里，引力随距离的三次方减弱。没有一条轨道能长久。") }
                    if self.w.past() { self.say("过去变了。旧的未来还在，它成了另一条时间线。") }
                    if self.w.set_laws(q) == Acted::Full { self.say("时间线已经太多。先在「存取」里放下一条。") }
                    self.loud = self.loud.max(0.6);
                }
            }
            _ => {
                let bw2 = 0.48 * (r - l);
                share = p.pill(id("share"), l, top, bw2, 36.0 * u, "送给别人", false);
                words = p.pill(id("again"), r - bw2, top, bw2, 36.0 * u, "从头重演", false);
                export = p.pill(id("export"), l, top + 46.0 * u, bw2, 36.0 * u, "存成文件", false);
                import = p.pill(id("import"), r - bw2, top + 46.0 * u, bw2, 36.0 * u, "打开文件", false);
                // The 32-high pill has a 40-unit touch target. Reserve that
                // whole strip, then page the line list on short screens.
                let y0 = top + 107.0 * u;
                if !self.hunt && p.pill(id("flutter"),r-136.*u,y0-16.*u,136.*u,32.*u,"引力蝴蝶",false) {
                    self.flutter_open(false);
                    return Go::Stay
                }
                let first = y0 + 24.0 * u;
                let step = 42.0 * u;
                let rows = ((y + bh - 8.0 * u - first) / step).floor().max(1.) as usize;
                let pages = self.w.many.lines.len().div_ceil(rows).max(1);
                self.line_page = self.line_page.min(pages - 1);
                if pages > 1 {
                    let text = format!("换页 {}/{}",self.line_page+1,pages);
                    if p.pill(id("line-page"),l,y0-16.*u,(r-l-148.*u).min(132.*u),32.*u,&text,false) {
                        self.line_page = (self.line_page+1)%pages;
                    }
                } else {
                    p.text(l, y0+4.*u, 12.5 * u, "时间线", Align::Left, of(BRASS, 0.9));
                }
                let mut drop = None;
                let mut enter = None;
                for (i, t) in self.w.many.lines.iter().enumerate().skip(rows*self.line_page).take(rows) {
                    let cy = first + ((i%rows) as f32 + 0.5) * step;
                    let me = i == self.w.many.active;
                    let q = p.press(nth(id("line"), i), l - 6.0 * u, cy - 0.5 * step, r - l - 36.0 * u, step);
                    p.ui.disc(l + 6.0 * u, cy, 3.6 * u, of(if me { BRASS } else { IVORY }, if me { 1.0 } else { 0.4 }));
                    p.text(l + 20.0 * u, cy + 4.5 * u, 12.5 * u, &match t.parent { None => "最初的历史".to_string(), Some(k) => format!("第 {} 条 · 从第 {} 条分出", i + 1, k + 1) }, Align::Left, of(IVORY, if me { 0.97 } else { 0.7 }));
                    p.text(r - 34.0 * u, cy + 4.5 * u, 11.0 * u, &span(t.time.now.years * self.w.unit.year), Align::Right, of(BRASS, 0.75));
                    if q.clicked && !me { enter = Some(i) }
                    if i > 0 && !me && p.orb(nth(id("lose"), i), r - 10.0 * u, cy, 11.0 * u, Icon::Trash, 0.0).clicked { drop = Some(i) }
                }
                if let Some(i) = enter { self.w.enter(i); p.play(Kind::Cross, 0.9, 1.0); self.sheet = Sheet::None }
                if let Some(i) = drop && !self.w.drop_line(i) { self.say("还有别的历史从这一条里长出来，它不能消失。") }
            }
        }
        if p.orb(id("shut"), x + bw - 4.0 * u, y + 4.0 * u, 14.0 * u, Icon::Close, 0.0).clicked || p.touch.struck(Key::Escape) || p.touch.back { self.sheet = Sheet::None; p.touch.back = false }
        if words { self.w.look_at(0); self.w.lever = DETENT; self.sheet = Sheet::None }
        if share {
            let (code, told) = self.w.code(&self.eye, 7000);
            let l = cx.host.link(&code);
            let ok = cx.host.share(&format!("掌中无限 · {}", SCENES[self.w.recipe.scene as usize].name), &l);
            self.sheet = Sheet::None;
            self.say(match (ok, told) { (true, true) => "整段历史都装进了一条链接。谁拿着它，都能看着它重演。", (true, false) => "历史太长，链接里只有此刻。完整的历史可以存成文件。", _ => "这台设备不让我把地址交出去。" });
        }
        if export { let b = self.w.save(&self.eye); let n = if let Some(v) = self.visit { v.file().to_owned() } else { format!("掌中无限-{}.infinity", SCENES[self.w.recipe.scene as usize].name) }; if cx.host.export(&n, &b) { self.say("这个宇宙和它所有的时间线都在文件里了。") } self.sheet = Sheet::None }
        if import { cx.host.import() }
        if motion { self.start_compass(cx) }
        if let Some(s) = next { self.swap(s) }
        Go::Stay
    }

    // ---- sounds --------------------------------------------------------------------------------------------
    fn sounds(&mut self, cx: &mut Cx) {
        let c = self.w.now();
        let mut n = 0;
        for e in &self.w.happened {
            let (k, g, f, z) = match e { Event::Impact { vapour: true, .. } => (Kind::Boom, 0.9, 0.9, 35), Event::Impact { .. } => (Kind::Stone, 0.55, 0.7, 8), Event::Bounce { .. } => (Kind::Glass, 0.25, 1.1, 0), Event::Absorb { .. } => (Kind::Fall, 0.8, 0.6, 30), Event::HolesMerge { .. } => (Kind::Boom, 1.0, 0.5, 90), Event::Ignite { .. } => (Kind::Star, 1.0, 0.8, 25), Event::Collapse { .. } => (Kind::Boom, 1.0, 0.6, 70), Event::TidalBreak { .. } => (Kind::Shatter, 0.8, 0.6, 30) };
            n += 1;
            if n <= 3 { let p = 0.9 + 0.2 * ((self.w.tick() * 7 + n) % 10) as f32 / 10.0; cx.sound.push(Sound::Hit(inf_audio::Hit { kind: k, gain: g, pan: 0.0, pitch: f * p })); self.buzz = self.buzz.max(z) }
        }
        if !self.w.crossed.is_empty() { cx.play(Kind::Cross, 1.0, 1.0); self.buzz = self.buzz.max(25) }
        self.loud *= (-3.0 * cx.dt).exp();
        cx.sound.push(Sound::Dive { at: (-self.eye.lg * 0.5) as f32, gain: 0.35 * self.loud });
        cx.sound.push(Sound::Back(if self.w.lever < 0.0 && self.w.tick() > 0 { 0.7 } else { 0.0 }));
        self.sing -= cx.dt;
        if self.sing > 0.0 { return }
        self.sing = 0.3;
        // Orbits as chords: a body that goes round twice as often sounds an octave higher, so
        // orbits in resonance are in tune.
        let v = speed(self.w.lever).abs();
        let mut tones: Vec<(f64, Tone)> = vec![];
        if v > 0.0 && c.bodies.len() < 60 {
            for b in &c.bodies {
                let Some(a) = c.dominant(b.pos, Some(b.id)).filter(|a| a.mass > b.mass * 3.0) else { continue };
                let d = b.pos - a.pos;
                let r = d.len();
                let o = (b.vel - a.vel).len() / r.max(1e-300) / m::TAU * self.w.rate;
                if !(1e-3..1e3).contains(&o) { continue }
                let f = 220.0 * m::pow(2.0, m::log2(o).rem_euclid(1.0) + (m::log2(o) * 0.25).floor().clamp(-1.0, 1.0));
                let s = self.eye.see(c, b.pos.xyz());
                let loud = 0.05 * (1.0 - (r / (self.eye.d() * 3.0)).min(1.0)) * if s.z > 0.0 && s.x.abs() < self.tan[0] * 1.3 { 1.0 } else { 0.4 };
                if loud > 0.004 { tones.push((loud, Tone { freq: f as f32, gain: loud as f32, pan: (s.x / self.tan[0]).clamp(-1.0, 1.0) as f32 * 0.7 })) }
            }
            tones.sort_by(|a, b| b.0.total_cmp(&a.0));
            tones.truncate(5);
        }
        cx.sound.push(Sound::Choir(tones.into_iter().map(|t| t.1).collect()));
    }
}
/// The seed of a system with a living world, belonging to this universe.
fn garden(seed: u64) -> u64 { (0..400).map(|i| hash::seed(seed ^ 0x5157, i)).find(|s| { let y = inf_universe::system::System::new(*s, &inf_universe::rules::Rules::home()); y.stars.len() == 1 && y.planets.len() > 3 && y.planets.iter().any(|p| p.ring.is_some()) }).unwrap_or(seed) }
fn look_of(k: BodyKind) -> [f32; 3] { match k { BodyKind::Star => [1.0, 0.85, 0.6], BodyKind::Gas => [0.8, 0.62, 0.45], BodyKind::Ocean => [0.2, 0.4, 0.7], BodyKind::Ice => [0.8, 0.9, 1.0], BodyKind::Hole => [0.02, 0.02, 0.02], BodyKind::Neutron => [0.8, 0.9, 1.0], _ => [0.55, 0.45, 0.38] } }
/// A small picture of a kind of matter.
fn thing(p: &mut Pen, t: Tool, x: f32, y: f32, r: f32, time: f32) {
    let ball = |p: &mut Pen, r: f32, a: [f32; 3], b: [f32; 3]| { p.ui.grad(x - r, y - r, 2.0 * r, 2.0 * r, r, of(a, 1.0), of(b, 1.0)); p.ui.glow(x - 0.35 * r, y - 0.38 * r, 0.7 * r, of([1.0, 1.0, 1.0], 0.28)) };
    match t {
        Tool::Make(BodyKind::Star) => { p.ui.glow(x, y, r * 2.1, of([1.0, 0.75, 0.38], 0.75)); ball(p, 0.72 * r, [1.0, 0.95, 0.78], [1.0, 0.72, 0.36]) }
        Tool::Make(BodyKind::Gas) => { ball(p, r, [0.86, 0.70, 0.52], [0.50, 0.33, 0.22]); for (k, c) in [(-0.42f32, 0.5), (0.02, 0.35), (0.40, 0.5)] { let h = (1.0 - k * k).max(0.0).sqrt() * r * 0.96; p.ui.line(x - h, y + k * r, x + h, y + k * r, 0.17 * r, of([0.36, 0.20, 0.13], c)) } }
        Tool::Make(BodyKind::Ocean) => { ball(p, 0.86 * r, [0.36, 0.60, 0.90], [0.05, 0.16, 0.38]); p.ui.arc(x, y, 0.55 * r, 0.16 * r, 3.5, 4.7, of([0.9, 0.95, 1.0], 0.75)); p.ui.disc(x + 0.22 * r, y + 0.18 * r, 0.24 * r, of([0.32, 0.48, 0.24], 0.95)); p.ui.ring(x, y, 0.98 * r, 1.0, of([0.5, 0.75, 1.0], 0.4)) }
        Tool::Make(BodyKind::Rock) => { ball(p, 0.70 * r, [0.66, 0.56, 0.47], [0.24, 0.18, 0.15]); for (a, b, c) in [(0.2, 0.1, 0.16), (-0.25, 0.25, 0.11), (-0.05, -0.3, 0.09)] { p.ui.disc(x + a * r, y + b * r, c * r, of([0.2, 0.15, 0.13], 0.7)) } }
        Tool::Make(BodyKind::Ice) => { ball(p, 0.80 * r, [0.95, 0.99, 1.0], [0.45, 0.62, 0.78]); p.ui.line(x - 0.5 * r, y + 0.3 * r, x + 0.3 * r, y - 0.35 * r, 0.8, of([0.35, 0.5, 0.68], 0.8)) }
        Tool::Make(BodyKind::Hole) => { p.ui.glow(x, y, r * 1.5, of([1.0, 0.62, 0.3], 0.35)); p.ui.arc_tilt(x, y, 1.15 * r, 0.20 * r, 0.0, std::f32::consts::TAU, 0.30, -0.25, of([1.0, 0.75, 0.45], 0.95)); p.ui.disc(x, y, 0.56 * r, of([0.0, 0.0, 0.0], 1.0)); p.ui.ring(x, y, 0.60 * r, 1.2, of([1.0, 0.85, 0.6], 0.95)); p.ui.arc_tilt(x, y, 1.15 * r, 0.20 * r, 0.1, 3.04, 0.30, -0.25, of([1.0, 0.82, 0.55], 1.0)) }
        Tool::Make(_) => { let a = time * 2.2; let (s, c) = a.sin_cos(); for k in [-1.0, 1.0] { p.ui.line2(x, y, x + k * (0.45 + 0.15 * c) * 2.0 * r, y - k * (0.75 + 0.2 * s) * r, 0.22 * r, of([0.75, 0.88, 1.0], 0.95), of([0.5, 0.7, 1.0], 0.0)) } p.ui.glow(x, y, r, of([0.7, 0.85, 1.0], 0.8)); p.ui.disc(x, y, 0.28 * r, of([1.0, 1.0, 1.0], 1.0)) }
        Tool::Cloud => { for (a, b, c, k) in [(-0.35, 0.1, 0.9, [0.55, 0.65, 0.95]), (0.35, -0.12, 0.85, [0.95, 0.65, 0.6]), (0.0, 0.3, 0.7, [0.6, 0.9, 0.85])] { p.ui.glow(x + a * r, y + b * r, c * r * 1.3, of(k, 0.55)) } for k in 0..7 { let a = k as f32 * 2.4; let q = r * (0.25 + 0.1 * k as f32); p.ui.disc(x + a.cos() * q, y + a.sin() * q * 0.7, 0.9, of(IVORY, 0.9)) } }
        Tool::Galaxy => { p.ui.glow(x, y, 0.75 * r, of([1.0, 0.88, 0.66], 0.95)); for k in 0..2 { for i in 0..9 { let t = i as f32 / 9.0; let a = k as f32 * std::f32::consts::PI + t * 3.6 + time * 0.12; let q = r * (0.25 + 0.95 * t); p.ui.disc(x + a.cos() * q, y + a.sin() * q * 0.62, 1.3 * (1.0 - 0.5 * t), of([0.72, 0.82, 1.0], 0.95 - 0.5 * t)) } } }
        Tool::Gate => { p.ui.glow(x, y, 0.9 * r, of([0.5, 0.75, 1.0], 0.5)); let k = (time * 0.8).sin() * 0.35 + 0.6; p.ui.arc_tilt(x, y, r, 1.6, 0.0, std::f32::consts::TAU, k, 0.4, of(BRASS, 1.0)); p.ui.arc_tilt(x, y, 0.86 * r, 1.4, 0.0, std::f32::consts::TAU, 1.1 - k, -0.6, of([0.5, 0.75, 1.0], 0.95)) }
        _ => { let c = of(IVORY, 0.92); for (a, b) in [(-1.0f32, 0.0f32), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] { p.ui.line(x + a * 0.28 * r, y + b * 0.28 * r, x + a * 0.95 * r, y + b * 0.95 * r, 1.4, c); let (q, s) = (a * 0.95 * r, b * 0.95 * r); let (n, o) = (b * 0.26 * r, -a * 0.26 * r); p.ui.line(x + q, y + s, x + q * 0.72 + n, y + s * 0.72 + o, 1.4, c); p.ui.line(x + q, y + s, x + q * 0.72 - n, y + s * 0.72 - o, 1.4, c) } }
    }
}
/// A sign for each beginning.
fn emblem(p: &mut Pen, s: &str, x: f32, y: f32, r: f32) {
    let (b, i, tau) = (of(BRASS, 0.95), of(IVORY, 0.85), std::f32::consts::TAU);
    match s {
        "void" => p.ui.ring(x, y, r, 1.2, i),
        "system" => { p.ui.disc(x, y, 0.26 * r, b); for k in [0.6, 1.0] { p.ui.arc_tilt(x, y, k * r, 1.0, 0.0, tau, 0.5, -0.3, i) } p.ui.disc(x + 0.9 * r, y - 0.1 * r, 1.8, i) }
        "eight" => { for k in [-0.5, 0.5] { p.ui.ring(x + k * r, y, 0.5 * r, 1.2, i) } p.ui.disc(x - r, y, 2.4, b); p.ui.disc(x + r, y, 2.4, b); p.ui.disc(x, y, 2.4, b) }
        "clash" => { for (k, c) in [(-0.45, b), (0.45, i)] { p.ui.disc(x + k * r, y - k * 0.4 * r, 0.16 * r, c); p.ui.arc_tilt(x + k * r, y - k * 0.4 * r, 0.62 * r, 1.3, 0.3, 3.0, 0.5, k * 2.0, c); p.ui.arc_tilt(x + k * r, y - k * 0.4 * r, 0.62 * r, 1.3, 3.5, 6.1, 0.5, k * 2.0, c) } }
        "feast" => thing(p, Tool::Make(BodyKind::Hole), x, y, r * 0.95, 0.0),
        "moon" => { p.ui.disc(x - 0.2 * r, y, 0.6 * r, of([0.25, 0.42, 0.70], 1.0)); p.ui.disc(x + 0.62 * r, y - 0.5 * r, 0.26 * r, b); p.ui.line(x + 0.3 * r, y - 0.2 * r, x + 0.95 * r, y + 0.35 * r, 1.0, b); p.ui.line(x + 0.35 * r, y - 0.05 * r, x + 0.7 * r, y + 0.65 * r, 1.0, b) }
        "birth" => { p.ui.disc(x, y, 0.2 * r, b); for k in 0..12 { let a = k as f32 * 2.4; let q = r * (0.5 + 0.045 * k as f32); p.ui.disc(x + a.cos() * q, y + a.sin() * q * 0.6, 0.8 + 0.12 * k as f32, i) } }
        "rings" => { p.ui.disc(x, y, 0.42 * r, b); for k in [0.75, 0.9, 1.1] { p.ui.arc_tilt(x, y, k * r, 1.0, 0.0, tau, 0.32, -0.35, i) } }
        "swarm" => { for k in 0..16 { let a = k as f32 * 2.4; let q = r * (k as f32 / 16.0).sqrt(); p.ui.disc(x + a.cos() * q, y + a.sin() * q, 1.5 - 0.05 * k as f32, if k % 5 == 0 { b } else { i }) } }
        "four" => p.icon(Icon::Cube, x, y, r, b),
        _ => { p.ui.arc_tilt(x, y, r, 1.3, 0.0, tau, 0.55, 0.0, i); p.ui.arc_tilt(x, y - 0.05 * r, 0.42 * r, 1.3, 0.0, tau, 0.35, 0.0, b) }
    }
}

impl Screen for Sandbox {
    fn name(&self) -> &'static str { "sandbox" }
    fn chapter(&self) -> String {
        if self.wings.is_some() { return "flutter".into() }
        if self.hunt { return "letter".into() }
        match self.visit {
            Some(Visit::Trial) => "axiom",
            Some(Visit::Crossing) => "harbor",
            Some(Visit::Dark) => "dark",
            Some(Visit::Narrows) => "burn",
            Some(Visit::Flutter) => "flutter",
            None => "sandbox",
        }.into()
    }
    fn checkpoint(&self) -> Option<&'static str> { (!self.hunt && self.visit.is_none()).then_some(self.slot()) }
    fn optics_measure(&self) -> Option<String> {
        if self.wings.is_some() || self.w.lever != 0. || self.sheet != Sheet::None || self.desk.is_some() { return None }
        Some(format!(r#"{{"needle":{},"tick":{},"hash":"{:016x}","lg":{},"selected":{}}}"#,
            self.needle.peek(),self.w.tick(),inf_spacetime::World::hash(self.w.now()),self.eye.lg,self.pick.is_some()))
    }
    fn peek(&self) -> String {
        if let Some(table) = &self.wings {return table.peek(&self.w)}
        let c = self.w.now();
        let needle = self.needle.peek();
        let signal = if self.lean { self.compass.signal.code() } else { "off" };
        let [gx,gy] = self.compass.shown;
        let power = c.laws.pull.len();
        let observation = if self.art.registered() {
            let d = self.art.detector_gap(&self.w).map_or(-1, i32::from);
            format!(r#""lineGap":{d},"tracks":{},"twinPath":{},"#,self.art.show_trails,self.art.show_ghost)
        } else {String::new()};
        let active = self.lean;
        format!("{{{observation}\"needle\":{needle},\"compass\":{active},\"signal\":\"{signal}\",\"pad\":[{gx:.3},{gy:.3}],\"pull\":{power:.4},\"scene\":\"{}\",\"tick\":{},\"end\":{},\"years\":{:.6},\"bodies\":{},\"dust\":{},\"lines\":{},\"active\":{},\"twin\":{},\"lever\":{:.3},\"pick\":{},\"tool\":{},\"gate\":{},\"dim\":{},\"lg\":{:.3},\"hash\":\"{:016x}\",\"desk\":{},\"law\":{},\"over\":{},\"proof\":{}}}", SCENES[self.w.recipe.scene as usize].id, self.w.tick(), self.w.many.cur().end(), c.years, c.bodies.len(), c.dust.len(), self.w.many.lines.len(), self.w.many.active, self.w.twin.map_or(-1, |t| t as i64), self.w.lever, self.pick.map_or(-1, |t| t as i64), self.tool.map_or(-1, |t| t as i64), self.w.gate.is_some(), c.laws.dim, self.eye.lg, inf_spacetime::World::hash(c), self.desk.as_ref().map_or("null".into(), |d| d.peek()), self.w.mind().map_or("null".into(), |m| format!("{{\"name\":{},\"seconds\":{:.2},\"broken\":{}}}", inf_core::codec::quoted(realm::title(&m.law.program.source).0), m.time, m.machine.broken.is_some())), self.w.mind().and_then(|m| m.show.over.as_ref()).map_or("null", |o| if o.0 { "true" } else { "false" }), self.w.seal.and_then(|s| s.holds).map_or("null".into(), |b| b.to_string()))
    }
    fn writing(&self) -> bool { self.desk.is_some() }
    fn hide(&mut self, cx: &mut Cx) { if self.desk.is_some() { self.shelve(cx) } self.keep(cx) }
    fn back(&mut self, _: &mut Cx, _: &Reply) { self.heard = false; self.art.lost() }
    fn done(&mut self, cx: &mut Cx, id: u64, d: &mut Done) -> bool { self.art.done(cx.r, id, d) }
    fn event(&mut self, cx: &mut Cx, e: &Event2) {
        if self.wings.is_some() { return }
        match e {
            Event2::File { data, .. } => {
                let tier = cx.gov.tier;
                match World::load(data, tier).ok().or_else(|| Save::decode(data, &[]).ok().and_then(|s| World::from_save(&s, tier))) { Some((w, e)) => { self.swap(Sandbox::of(w, e)); self.say("它回来了，连同它所有的时间线。") } None => self.say("这个文件里没有宇宙。") }
            }
            Event2::Text(t) => if let Some(d) = &mut self.desk { d.typed(t.clone()) },
            _ => {}
        }
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.wings.is_some() { return self.flutter_frame(cx) }
        // ---- the window ----
        // While one writes, the universe goes on above the desk or beside it.
        let to = if self.desk.is_some() { 1.0 } else { 0.0 };
        self.open += (to - self.open).clamp(-cx.dt / 0.32, cx.dt / 0.32);
        let k = smooth(self.open);
        let (tall, [dx, dy, _, _]) = { let p = cx.pen(); (p.portrait(), Sandbox::desk_at(&p)) };
        let edge = 14.0 * cx.u;
        self.win = if tall { [0.0, 0.0, cx.w, cx.h + (dy + edge - cx.h) * k] } else { [0.0, 0.0, cx.w + (dx + edge - cx.w) * k, cx.h] };
        cx.r.window([0.0, 0.0, self.win[2] / cx.w, self.win[3] / cx.h]);
        let old = fit(self.tan, self.part);
        self.part = (1.0 - 112.0 * cx.u as f64 / self.win[3] as f64).max(0.5);
        let long = (self.win[3] / self.win[2]) as f64;
        let ty = 0.42 + 0.20 * ((long - 1.0) / 0.5).clamp(0.0, 1.0);
        self.tan = [ty / long, ty];
        self.w.tier = cx.gov.tier.min(3);
        // Scenes are made for a round window; a narrow one has to stand back. When the window
        // changes its shape, what was in it stays in it.
        if self.fit { self.fit = false; self.eye.lg += m::log10(0.40 / self.tan[0].min(self.tan[1])).clamp(-0.1, 0.35) }
        else if self.placed { let by = m::log10(fit(self.tan, self.part) / old); self.eye.lg += by; if let Some(t) = &mut self.eye.to { *t += by } }
        self.placed = true;
        if !self.heard { self.heard = true; cx.sound.push(Sound::Pad { root: if self.w.unit == WIDE { 41.2 } else { 55.0 }, scale: 2, bright: 0.42, gain: 0.42 }); cx.sound.push(Sound::Space(1.0)) }
        let dt = cx.dt as f64;
        self.t += cx.dt;
        // ---- time ----
        let before = self.eye.middle(self.w.now());
        let open = self.w.seal.is_some_and(|s| s.holds.is_none());
        self.advance_clock(dt);
        if self.hunt && self.spark.is_none() && let Some(hit)=crate::courier::Spark::best(&self.w.happened,self.w.unit) {
            self.spark=Some(hit);
            cx.play(Kind::Bell,0.95,1.1);
        }
        if open && let Some(ok) = self.w.seal.and_then(|s| s.holds) {
            self.say(if ok { "这段历史在你的设备上重演完了，每一位都和寄出时一样。" } else { "重演完了，结果却和寄出时不同。这不该发生，请告诉作者。" });
            cx.play(if ok { Kind::Bell } else { Kind::Deny }, 0.7, 1.0);
        }
        if let Some(d) = &mut self.desk { d.follow(&mut self.w, cx.dt); }
        self.look(dt);
        self.eye.settle(self.w.now(), before, dt);
        let c = self.w.now();
        if let Some(i) = self.pick && c.get(i).is_none() { self.pick = None }
        let (years, dim) = (c.years, c.laws.dim);
        // ---- hands ----
        if self.sheet == Sheet::None { self.hands(cx) } else { self.needle = needle::Needle::default(); }
        if self.drag.is_some() || self.pick.is_none() || self.w.tick() % 6 == 0 || self.plan.path.is_empty() { self.foresee() }
        // ---- the table ----
        let mut go = Go::Stay;
        let mut collect=None;
        let mut optical = None;
        let mut order = Order::None;
        let writing = self.desk.is_some() || self.open > 0.0;
        // Whoever listens to fingers does not want to be handed stars.
        let free = !self.listens() && !writing;
        {
            let mut p = cx.pen();
            let (w, h, u) = (p.w, p.h, p.u);
            let room = self.room(&p);
            let [l, t, r, b] = room;
            let mid = 0.5 * (l + r);
            self.marks(&mut p);
            self.board(&mut p, room);
            let y = b - if tall && writing { 15.0 } else { 20.0 } * u;
            let lanes = self.histories(&mut p, y);
            let ty = y - lanes - 62.0 * u;
            if free { self.matter(&mut p, ty) }
            let above = if free { ty - 34.0 * u } else { y - lanes - 22.0 * u };
            let (y0, y1) = if !tall { (t + 58.0 * u, above - 4.0 * u) } else if writing { (t + 58.0 * u + (0.24 * h - 58.0 * u) * (1.0 - k), above) } else { (t + 0.24 * h, (h * 0.66).min(above - 110.0 * u).max(t + 0.24 * h + 150.0 * u)) };
            self.lever(&mut p, y0, y1);
            if !free {} else if self.pick.is_some() { self.card(&mut p, above) } else if self.tool.is_some() { self.measure(&mut p, above - 14.0 * u) }
            // ---- names ----
            let s = &SCENES[self.w.recipe.scene as usize];
            let ruled = self.w.mind().map(|m| (realm::title(&m.law.program.source).0.to_string(), m.show.title.clone()));
            let name = ruled.as_ref().map_or(self.visit.map_or(s.name, Visit::name), |n| if n.0.is_empty() { "律文" } else { &n.0 });
            p.spaced(mid, t + 26.0 * u, 14.0 * u, 0.3, name, Align::Center, of(IVORY, 0.92));
            let mut line = t + 44.0 * u;
            if let Some(s) = ruled.as_ref().and_then(|n| n.1.as_ref()) {
                let px = (14.5 * u).min((r - l - 104.0 * u) / p.width(s, 1.0 * u).max(1.0) * u);
                p.text(mid, line + 3.0 * u, px.max(9.0 * u), s, Align::Center, of(BRASS, 1.0));
                line += 4.0 * u;
            } else { p.text(mid, line, 11.0 * u, &format!("第 {}", span((years * self.w.unit.year).max(0.0))), Align::Center, of(BRASS, 0.85)); }
            if self.w.many.lines.len() > 1 {
                let label = if let Some(diff) = self.art.detector_gap(&self.w) {
                    let mode=if self.w.tick()<=crate::dark_star::PULSE_DAY as u64+1{"施力前"}
                        else if self.w.many.active==0{"已施力"}else{"未施力"};
                    format!("{mode}   ·   两线相差 {diff} px")
                } else {
                    format!("时间线 {} / {}", self.w.many.active+1, self.w.many.lines.len())
                };
                p.text(mid, line + 16.0 * u, 11.7 * u, &label, Align::Center, of([0.61, 0.82, 1.0], 0.98));
            }
            if free && self.sheet==Sheet::None && !self.hunt && !self.lean && ruled.is_none()
                && !self.needle.active() && dim==3 && let Some(clock) = super::bezel::Source::at(&self.w, &self.eye)
            {
                let x = if tall { l+12.*u } else { l+58.*u };
                let y = if !tall { 16. } else if self.w.many.lines.len()>1 { 100. } else { 59. };
                if p.pill(id("photon-clock"),x,t+y*u,76.*u,32.*u,"归光钟",false) { optical=Some(clock); }
            }
            if self.hunt && free && self.sheet==Sheet::None {
                let top=line+if self.w.many.lines.len()>1 {26.0*u}else{9.0*u};
                if let Some(hit)=self.spark {
                    let label=format!("收下星火  {}",super::letter::energy(hit.joules));
                    if p.pill(id("collect"),mid-92.*u,top,184.*u,35.*u,&label,true) { collect=Some(hit) }
                } else {
                    p.text(mid,top+15.*u,11.5*u,"等两颗行星相撞，再收下星火",Align::Center,of(BRASS,0.95));
                }
            }
            if self.verdict(&mut p, room) { self.said.clear() }
            let leave = self.sheet == Sheet::None && (p.touch.struck(Key::Escape) || p.touch.back);
            if p.orb(id("back"), l + 30.0 * u, t + 32.0 * u, 17.0 * u, Icon::Back, 0.0).clicked || leave { p.touch.back = false; if self.desk.is_some() { order = Order::Close } else { go = Go::Pop(Reply::Left) } }
            // Upright the instruments hang down the side, lying they stand in a row beside the lever.
            let side = |i: usize| if tall { (r - 30.0 * u, t + (32.0 + 43.0 * i as f32) * u) } else { (r - (30.0 + 40.0 * i as f32) * u, t + 32.0 * u) };
            let (x, y) = side(0);
            if p.orb(id("menu"), x, y, 17.0 * u, Icon::List, 0.0).clicked { self.sheet = Sheet::Laws }
            if !writing {
                let (x, y) = side(1);
                if p.orb(id("write"), x, y, 15.0 * u, Icon::Code, if ruled.is_some() { 0.5 } else { 0.0 }).clicked { self.write() }
                let (x, y) = side(2);
                if ruled.is_some() { if p.orb(id("rerun"), x, y, 15.0 * u, Icon::Reset, 0.0).clicked { self.restart() } }
                else if p.orb(id("trails"), x, y, 15.0 * u, Icon::Rings, if self.art.show_trails { 0.5 } else { 0.0 }).clicked { self.art.show_trails = !self.art.show_trails }
                if self.w.many.lines.len() > 1 { let (x, y) = if tall { (l + 30.0 * u, t + 75.0 * u) } else { side(3) }; if p.orb(id("ghost"), x, y, 15.0 * u, Icon::Fork, if self.art.show_ghost { 0.5 } else { 0.0 }).clicked { self.art.show_ghost = !self.art.show_ghost } }
            }
            // The fourth coordinate, where there is one.
            if dim == 4 {
                let (x, y0, y1) = (l + 24.0 * u, if tall && !writing { t + 0.30 * h } else { t + 84.0 * u }, if tall && !writing { 0.60 * h } else { above - 10.0 * u });
                let mid = 0.5 * (y0 + y1);
                let q = p.press(id("w"), x - 22.0 * u, y0, 46.0 * u, y1 - y0);
                let range = self.eye.d() * 0.5;
                if q.down { let v = ((mid - q.at[1]) / (0.5 * (y1 - y0))).clamp(-1.0, 1.0) as f64; self.eye.w = if v.abs() < 0.06 { 0.0 } else { v * range } }
                p.ui.line2(x, y0, x, y1, 1.2, of([1.0, 0.55, 0.30], 0.7), of([0.35, 0.60, 1.0], 0.7));
                p.ui.line(x - 5.0 * u, mid, x + 5.0 * u, mid, 1.2, of(IVORY, 0.7));
                let yy = mid - (self.eye.w / range).clamp(-1.0, 1.0) as f32 * 0.5 * (y1 - y0);
                p.ui.disc(x, yy, 7.0 * u, of(IVORY, 0.95));
                p.ui.ring(x, yy, 11.0 * u, 1.2, of(BRASS, 0.8));
                p.text(x + 15.0 * u, yy + 4.0 * u, 10.5 * u, "第四方向", Align::Left, of(IVORY, 0.7));
            }
            // ---- words ----
            if !self.needle.active() && let Some(q) = self.said.first_mut() {
                q.1 += p.dt;
                let long = 2.6 + q.0.chars().count() as f32 * 0.09;
                let a = swell(q.1, 0.6, long, 0.9);
                let s = q.0.clone();
                // Beside or below the field of a game, for a program is played in the middle.
                let (x, y) = if ruled.is_none() || writing { (mid, if tall && !writing { t + 0.155 * h } else { t + 84.0 * u }) } else if tall { (mid, b - 92.0 * u) } else { (l + 0.17 * w, t + 0.36 * h) };
                if a > 0.0 { p.caption(x, y, 14.0 * u, (r - l - 120.0 * u).min(if tall { 420.0 } else if x < mid { 170.0 } else { 250.0 } * u), &s, a); }
                if q.1 > 0.6 + long + 0.9 { self.said.remove(0); }
            }
            // ---- the desk ----
            if writing {
                let [x, y, bw, bh] = Sandbox::desk_at(&p);
                let at = if tall { [x, y + (h - y) * (1.0 - k), bw, bh] } else { [x + (w - x) * (1.0 - k), y, bw, bh] };
                if let Some(d) = &mut self.desk { let o = d.draw(&mut p, &self.w, at); if !matches!(o, Order::None) { order = o } }
            }
        }
        let room = if writing { [0.0, 0.0, 0.0, -400.0] } else { let p = cx.pen(); self.room(&p) };
        self.lean_pad(cx, room);
        if free { self.draw_compass(cx, room); }
        if free && self.sheet == Sheet::None { self.needle.draw(&mut cx.pen(), room); }
        if let Some(source)=optical {
            go=Go::Push(Box::new(super::bezel::Watch::open(cx.host,source)));
        }
        match order {
            Order::None => {}
            Order::Close => { self.shelve(cx); self.desk = None }
            Order::Run => if let Some(d) = &mut self.desk { match self.w.start(&d.page.text) { Ok(Acted::Full) => self.say("时间线已经太多。先在「存取」里放下一条。"), Ok(_) => { d.begun(); self.afresh(); cx.play(Kind::Arrive, 0.8, 1.2) } Err(_) => cx.play(Kind::Deny, 0.8, 1.0) } },
            Order::Ask(title, text, long) => cx.host.ask(title, &text, long),
            Order::Share => {
                self.shelve(cx);
                let (code, _) = self.w.game(&self.eye, 7000);
                let l = cx.host.link(&code);
                let name = realm::title(self.w.text()).0.to_string();
                let ok = cx.host.share(&format!("掌中无限 · {}", if name.is_empty() { "律文" } else { &name }), &l);
                self.say(if ok { "你写的宇宙装进了一条链接。谁打开它，谁就能玩，也能接着改。" } else { "这台设备不让我把地址交出去。" });
            }
        }
        if let Some(hit)=collect {
            super::letter::collect(cx.host,hit);
            cx.play(Kind::Goal,0.75,0.82);
            go=Go::Pop(Reply::Left)
        }
        // ---- a few words for those who are here for the first time ----
        if self.sheet == Sheet::None && self.said.is_empty() && self.taught < 9.0 && free {
            self.taught += cx.dt;
            if self.taught > 1.5 { self.taught = 9.0; if cx.profile.once(TOLD) { cx.keep(); self.say("右边的杆是时间：推上去，它飞逝；拉下来，它倒流。"); self.said.push(("从下面取一样东西，放进空间里。按住再甩，就把它抛出去。".into(), 0.0)) } }
        }
        if self.sheet != Sheet::None { let g = self.sheets(cx); if !matches!(g, Go::Stay) { go = g } }
        self.kept += cx.dt;
        if self.kept > 45.0 || matches!(go, Go::Pop(_)) { self.keep(cx) }
        if matches!(go, Go::Pop(_)) { cx.sound.push(Sound::Back(0.0)); cx.sound.push(Sound::Choir(vec![])) } else { self.sounds(cx); self.chimes(cx) }
        if self.buzz > 0 { cx.host.buzz(self.buzz); self.buzz = 0 }
        // ---- the picture ----
        self.art.grid = self.tool.is_some_and(|i| !matches!(TOOLS[i], Tool::Stretch)) || self.drag.is_some();
        self.art.watch(&self.w, cx.dt);
        let home = cx.profile.seed;
        let mut jobs = vec![];
        {
            let (r, host, next) = (&mut *cx.r, &mut *cx.host, &mut *cx.next_task);
            self.art.tend(&self.w, &self.eye, r, self.tan, home, &mut |t| { *next += 1; jobs.push(*next); host.submit(*next, t); *next });
        }
        let time = cx.time;
        // The painter lends its lists to the layers for as long as the picture is drawn.
        let mut art = std::mem::take(&mut self.art);
        { let (layers, look) = art.layers(&self.w, &self.eye, cx.r, self.tan, time, self.pick, &self.plan); cx.show(&layers, look, false) }
        self.art = art;
        go
    }
}
type Event2 = super::touch::Event;

#[cfg(test)]
mod observation_tests {
    use super::Sandbox;
    use crate::dark_star::{Guess, Instrument, Stage, sandbox};
    use inf_spacetime::World as _;

    #[test]
    fn the_lever_stops_at_the_first_exposed_day_on_either_line() {
        let k = Guess { x: -2, z: 4, mass: 2, side: -1 };
        let universe = sandbox(Stage::Fourth, k, Instrument::PushW(2), 0).unwrap();
        for (index, first) in [(0, 1), (1, 17)] {
            for delta in [1. / 120., 1. / 30., 0.1] {
                let mut s = Sandbox::dark(&universe, 0).unwrap();
                if index == 1 {
                    s.w.enter(1)
                }
                let last = s.w.now().hash();
                s.w.lever = -1.;
                for _ in 0..36 {
                    s.advance_clock(delta);
                    s.art.watch(&s.w, delta as f32);
                    assert!(s.art.registered());
                    assert!(s.w.tick() >= first);
                }
                assert_eq!(s.w.tick(), first);
                assert_eq!(s.w.lever, 0.);
                assert_eq!(s.w.now().bodies.len(), 4);
                assert_eq!(s.art.detector_gap(&s.w), Some(0));
                s.w.look_at(61);
                assert_eq!(s.w.now().hash(), last);
                assert_eq!(s.art.detector_gap(&s.w), Some(19));
            }
        }
    }
}
