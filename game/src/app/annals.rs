//! 「编年」: the whole history of a world under one thumb. Dragging the curve moves the years; on
//! the globe borders shift, towns light up and burn down. A place one touches can be given a sign,
//! and from that year on everything is lived again.

use super::{explore::{Explore, gem}, pen::*, touch::{Key, id, nth}};
use crate::explore::{Goal, Stage, facing, folk::{self, MOST, YEARS}, town::Subject};
use inf_audio::Kind;
use inf_core::{V3, m};
use inf_life::folk::{AGES, History, Kind as What, SIGNS, STEP, STEPS, Sign};
use inf_renderer::Align;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Something that has just happened somewhere.
struct Ping { place: usize, text: String, t: f32, big: f32 }
#[derive(Default)]
pub struct Dial {
    global: bool,
    pub open: bool, /** The years pass by themselves. */ pub run: bool, /** The region somebody has touched. */ pub pick: Option<usize>,
    /** The sign under the finger. */ seal: Option<usize>, /** A sign on the curve that has been touched. */ mark: Option<usize>,
    was: f64, pings: Vec<Ping>, /** The sign whose consequences are still being lived. */ given: Option<Sign>, /** Where it came down, and when. */ stamp: Option<(V3, f32)>,
    /** Points the panel takes from the bottom of the picture. */ pub room: f32, told: Option<usize>, since: f32,
}
impl Dial {
    pub(super) fn begin(&mut self) {
        self.close();
        self.open = true;
        self.global = false;
    }
    pub(super) fn close(&mut self) {
        self.open = false;
        self.run = false;
        self.pick = None;
        self.seal = None;
        self.mark = None;
    }
}
/// The ink of a nation, as the shader has it.
fn ink(h: f64) -> [f32; 3] { let a = m::TAU * h; [(0.50 + 0.36 * m::cos(a)) as f32, (0.40 + 0.25 * m::cos(a - 2.2)) as f32, (0.34 + 0.30 * m::cos(a + 2.3)) as f32] }
/// Height of the curve for so many thousand people, `top` being the most there ever were. A few
/// hundred count as much as they do in a village, and a lost city can still be seen.
fn high(k: f64, top: f64) -> f32 { let f = |k: f64| (m::log10(k * 1000.0 + 1.0) - 2.3).max(0.0); m::pow((f(k) / f(top).max(0.5)).min(1.0), 2.4) as f32 }

impl Explore {
    /// Whether there is somebody whose history can be opened.
    pub(super) fn peopled(&self) -> bool { matches!(self.stage, Stage::Planet | Stage::Ground) && !self.riding() && self.c.folk.tale.as_ref().is_some_and(|h| !h.places.is_empty()) && self.x.here.land.as_ref().is_some_and(|l| self.c.folk.world() == l.seed) }
    /// Where a place of the globe is in the picture, and how squarely one looks at it.
    fn on_globe(&self, view: &(V3, [V3; 3]), radius: f64, dir: V3, w: f32, h: f32) -> Option<([f32; 2], f32)> {
        let (eye, a) = view;
        let v = dir * radius - *eye;
        let face = -dir.dot(v.norm());
        let z = -v.dot(a[2]);
        if face < 0.05 || z <= 0.0 { return None }
        let at = [0.5 * w * (1.0 + (v.dot(a[0]) / z / self.tan[0]) as f32), 0.5 * h * (1.0 - (v.dot(a[1]) / z / self.tan[1]) as f32)];
        (at[0] > -40.0 && at[0] < w + 40.0 && at[1] > -40.0 && at[1] < h + 40.0).then_some((at, face as f32))
    }
    /// A finger on the globe while the history lies open.
    pub(super) fn choose_place(&mut self, at: [f64; 2]) -> bool {
        if !self.dial.open { return false }
        let hit = self.here_in_town().or_else(|| self.x.ground_at(at).and_then(|d| self.c.folk.near(d)));
        let hit = hit.filter(|&i| self.dial.pick != Some(i) || self.x.feet.is_none());
        self.dial.run = false;
        (self.dial.pick, self.dial.seal, self.dial.mark) = (hit, None, None);
        true
    }
    /// Turns the globe so that a place lies in the middle.
    fn face(&mut self, place: usize) {
        let Some(t) = &self.c.folk.tale else { return };
        if self.x.feet.is_some() { return }
        let up = self.x.axes()[1];
        self.x.goal = Some(Goal { lg: self.x.lg, rot: Some(facing(self.x.spin().rot(t.places[place].dir), up)) });
        self.x.route.clear();
    }

    pub(super) fn annals(&mut self, p: &mut Pen, busy: bool) {
        let dt = p.dt;
        if !self.peopled() { self.dial = Dial { was: self.dial.was, ..Dial::default() } }
        let there = self.peopled() && !busy;
        let k = p.touch.ease(id("annals-open"), if there && self.dial.open { 1.0 } else { 0.0 }, 9.0, dt);
        self.c.folk.lands = k;
        self.dial.room = 0.0;
        if !there { self.dial.pings.clear(); return }
        let (w, h, u) = (p.w, p.h, p.u);
        let [sl, st, sr, sb] = p.safe;
        let tall = p.portrait();
        let was_alpha = p.ui.alpha;
        // ---- the years that pass by themselves ----
        let now = self.c.folk.year();
        if self.dial.open && self.dial.run && !self.c.folk.waits() {
            let t = self.c.folk.tale.as_ref().unwrap();
            let s = History::step(now) as i32;
            // Where much happens, they pass more slowly.
            let near = t.events.iter().filter(|e| t.weight(e) >= 80.0 && (-6..9).contains(&(e.step as i32 - s))).count();
            let y = now + (150.0 / (1.0 + 1.1 * near.min(3) as f64)) * dt as f64;
            if y >= YEARS - STEP { self.dial.run = false }
            self.c.folk.go(y);
        }
        // ---- what has happened since the last picture ----
        let now = self.c.folk.year();
        if self.dial.open && now > self.dial.was && now - self.dial.was < 500.0 {
            let t = self.c.folk.tale.as_ref().unwrap();
            let (a, b) = (History::step(self.dial.was) as u16, History::step(now) as u16);
            let mut v: Vec<(f64, Ping)> = t.events.iter().filter(|e| e.step > a && e.step <= b).map(|e| (t.weight(e), e)).filter(|v| v.0 >= 34.0).map(|(g, e)| (g, Ping { place: e.place as usize, text: folk::brief(t, e), t: 0.0, big: (g / 100.0) as f32 })).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (g, q) in v.into_iter().take(4) { if g >= 80.0 { p.play(Kind::Bell, 0.35, 0.8 + 0.5 * (q.place % 5) as f32 / 5.0) } self.dial.pings.push(q) }
            if self.dial.pings.len() > 9 { let n = self.dial.pings.len() - 9; self.dial.pings.drain(..n); }
        }
        self.dial.was = now;
        for q in &mut self.dial.pings { q.t += dt }
        self.dial.pings.retain(|q| q.t < 2.2);
        // ---- a history that has been lived anew ----
        if let Some(s) = self.dial.given && !self.c.folk.waits() {
            self.dial.given = None;
            if let (Some(a), Some(b)) = (&self.c.folk.before, &self.c.folk.tale) { let s = folk::differs(a, b, &s); self.said.retain(|t| t.2.is_some()); self.say(&s); p.play(Kind::Bell, 0.8, 1.0) }
        }
        // ---- names on the globe ----
        let radius = self.x.here.land.as_ref().map_or(1.0, |l| l.radius);
        let view = self.x.over();
        let here = self.here_in_town();
        let local = here.filter(|_| !self.dial.global).and(self.c.wild.town.as_ref());
        let bar = self.dial.pick.is_none() && (here.is_some() || self.c.folk.can_switch());
        let floor = h - sb - ((if tall { 196.0 } else { 130.0 }) + if bar { 44.0 } else { 0.0 }) * u;
        if k > 0.02 && let Some(view) = &view {
            let labels = self.c.folk.labels().to_vec();
            // How large the globe is decides how many names it can carry.
            let disc = ((radius / view.0.len()).min(1.0) / self.tan[1]) as f32 * 0.5 * h;
            let mut taken: Vec<[f32; 4]> = vec![self.ruled];
            let mut put = |b: [f32; 4]| { let hit = taken.iter().any(|o| b[0] < o[2] && o[0] < b[2] && b[1] < o[3] && o[1] < b[3]); if !hit { taken.push(b) } !hit };
            let (mut lands, mut towns) = ((disc / (15.0 * u)) as i32, (disc / (17.0 * u)) as i32);
            for l in &labels {
                let Some((at, face)) = self.on_globe(view, radius, l.dir, w, h) else { continue };
                let clear = smooth((face - 0.10) / 0.35) * k;
                if at[1] > floor || at[1] < st + 84.0 * u || clear < 0.03 { continue }
                let c = mix(ink(l.hue).map(f32::sqrt), IVORY, 0.62);
                if l.size > 0 {
                    if lands <= 0 { continue }
                    let px = (9.0 + 8.0 * (l.size as f32 / 26.0).min(1.0).sqrt()) * u;
                    let track = if l.size > 8 { 0.55 } else { 0.22 };
                    let n = l.name.chars().count() as f32;
                    let half = 0.5 * (p.width(&l.name, px) + (n - 1.0) * track * px) + 4.0 * u;
                    // At the rim of the picture a name moves in a little.
                    let x = at[0].clamp(half + 4.0 * u, w - half - 34.0 * u);
                    if (x - at[0]).abs() > 46.0 * u || !put([x - half, at[1] - px, x + half, at[1] + 0.6 * px]) { continue }
                    let at = [x, at[1]];
                    lands -= 1;
                    p.ui.shade(at[0] - half, at[1] - 0.95 * px, 2.0 * half, 1.3 * px, 0.6 * px, 0.9 * px, of(INK, 0.42 * clear));
                    p.spaced(at[0], at[1] + 0.12 * px, px, track, &l.name, Align::Center, of(c, 0.96 * clear));
                } else {
                    let r = (0.9 + 0.75 * m::log10(l.folk.max(1.6) / 1.5) as f32) * u;
                    p.ui.disc(at[0], at[1], r + 1.2 * u, of(INK, 0.55 * clear));
                    p.ui.disc(at[0], at[1], r, of(mix(c, BRASS, 0.35), clear));
                    if towns <= 0 || at[1] > floor - 8.0 * u { continue }
                    let px = 9.5 * u;
                    let long = p.width(&l.name, px);
                    let left = at[0] + r + 5.0 * u + long > w - 74.0 * u;
                    let x0 = if left { at[0] - r - 5.0 * u - long } else { at[0] + r + 5.0 * u };
                    if !put([x0 - 2.0 * u, at[1] - 0.6 * px, x0 + long + 2.0 * u, at[1] + 0.8 * px]) { continue }
                    towns -= 1;
                    p.text(x0, at[1] + 0.35 * px, px, &l.name, Align::Left, of(IVORY, 0.72 * clear));
                }
            }
            // ---- what has just happened there ----
            let t = self.c.folk.tale.as_ref().unwrap();
            for q in &self.dial.pings {
                let Some((at, _)) = self.on_globe(view, radius, t.places[q.place].dir, w, h) else { continue };
                let e = smooth(q.t / 1.1);
                p.ui.ring(at[0], at[1], (5.0 + (16.0 + 30.0 * q.big) * e) * u, 1.3, of(BRASS, (1.0 - e) * k));
                let y = at[1] - (14.0 + 12.0 * smooth(q.t / 0.5)) * u;
                if y < floor { let a = swell(q.t, 0.2, 1.3, 0.6) * k; let px = (10.0 + 4.0 * q.big) * u; let long = p.width(&q.text, px); p.ui.shade(at[0] - 0.5 * long - 4.0 * u, y - px, long + 8.0 * u, 1.4 * px, 0.6 * px, 0.8 * px, of(INK, 0.6 * a)); p.text(at[0], y, px, &q.text, Align::Center, of(BRASS, a)) } else { 0.0 };
            }
            if let Some((d, s)) = &mut self.dial.stamp {
                *s += dt;
                let (d, s) = (*d, *s);
                if s > 1.6 { self.dial.stamp = None }
                if let Some((at, _)) = self.on_globe(view, radius, d, w, h) { let e = smooth(s / 1.4); p.ui.glow(at[0], at[1], (40.0 + 150.0 * e) * u, of([1.0, 0.92, 0.72], 0.9 * (1.0 - e))); for i in 0..3 { let e = smooth((s - 0.12 * i as f32) / 1.2); p.ui.ring(at[0], at[1], 130.0 * u * e, 1.6, of(BRASS, 0.8 * (1.0 - e))) } }
            }
            if let Some(i) = self.dial.pick && let Some((at, _)) = self.on_globe(view, radius, t.places[i].dir, w, h) {
                let t = p.time as f32 * 0.4;
                for q in 0..4 { let s = t + q as f32 * FRAC_PI_2; p.ui.arc(at[0], at[1], 15.0 * u, 1.5, s, s + 0.7, of(BRASS, 0.95 * k)) }
            }
        }
        if k < 0.01 { return }

        // ---- the panel ----
        let (x0, x1) = if tall { (sl + 12.0 * u, w - sr - 12.0 * u) } else { (sl + 60.0 * u, w - sr - 66.0 * u) };
        let deep = if tall { 184.0 } else { 118.0 } * u;
        let extra = if bar { 44.0 * u } else { 0.0 };
        self.dial.room = (deep + extra + 8.0 * u) * k;
        let y0 = h - sb - self.dial.room + extra;
        p.ui.alpha = was_alpha * smooth(k * 1.4);
        p.touch.area(id("annals"), x0, y0, x1 - x0, deep);
        p.ui.shade(x0 - 4.0 * u, y0 - 2.0 * u, x1 - x0 + 8.0 * u, deep + 8.0 * u, 14.0 * u, 14.0 * u, of([0.0; 3], 0.35));
        p.ui.grad(x0, y0, x1 - x0, deep, 12.0 * u, of([0.052, 0.060, 0.092], 0.80), of([0.030, 0.034, 0.055], 0.90));
        p.ui.stroke(x0, y0, x1 - x0, deep, 12.0 * u, 1.0, of(BRASS, 0.28));
        let (l, r) = (x0 + 16.0 * u, x1 - 16.0 * u);
        let folk = &self.c.folk;
        let t = folk.tale.as_ref().unwrap();
        let year = folk.year();
        let step = History::step(year);
        let (s0, waits) = (p.time as f32, folk.waits());
        let mut to = None;
        let mut switch = false;
        if bar {
            // The same street, in another year, or in the world that would
            // have been if one had never reached down to it.
            let columns = if local.is_some() { 4 } else if here.is_some() { 1 } else { 0 };
            let n = (columns + folk.can_switch() as usize) as f32;
            let dx = ((x1 - x0 + 6.0 * u) / n).min(127.0 * u);
            let mut x = 0.5 * (x0 + x1 - dx * n) + 3.0 * u;
            let mut button = |key: &str, word: &str, on: bool, enabled: bool| {
                let mut clicked = false;
                if enabled { clicked = p.pill(id(key), x, y0 - 36.0 * u, dx - 6.0 * u, 28.0 * u, word, on) }
                else { p.text(x + 0.5 * dx - 3.0 * u, y0 - 17.5 * u, 11.0 * u, word, Align::Center, of(IVORY, 0.45)); }
                x += dx;
                clicked
            };
            if let Some(v) = local {
                for (forward, key, label) in [(false, "city-prev", "前一事"), (true, "city-next", "后一事")] {
                    let dest = v.record.turn(step, forward);
                    if button(key, label, false, dest.is_some() && !waits) {
                        to = dest.map(|s| s as f64 * STEP);
                        self.dial.run = false;
                        self.dial.mark = None;
                    }
                }
                if button("city-seal", "留征兆", false, true) { self.dial.pick = here; self.dial.run = false; self.dial.mark = None }
            }
            if folk.can_switch() { switch = button("history-switch", "换历史", true, true) }
            if here.is_some() && button("city-global", if local.is_some() { "看全球" } else { "看此城" }, false, true) {
                self.dial.global = !self.dial.global;
                self.dial.mark = None;
            }
        }
        // The year, and what it is like.
        let word = format!("{:.0} 年", (year / STEP).floor() * STEP);
        p.text(l, y0 + 30.0 * u, 21.0 * u, &word, Align::Left, of(IVORY, 0.98));
        let e = l + p.width(&word, 21.0 * u) + 12.0 * u;
        let (curve, past) = match local {
            Some(v) => (&v.record.people, v.other.as_ref().map(|b| &b.people)),
            None => (&t.all, folk.before.as_ref().map(|b| &b.all)),
        };
        let (title, facts) = if let Some(v) = local {
            let c = t.city(v.place);
            let a = v.record.ages[step];
            let label = if a == 0 { "无人居住".into() } else { format!("{}时代",AGES[a]) };
            (format!("{c} · {label}"), format!("全境 {} · {} 处旧址",folk::people(curve[step] as f64),v.plan.ruins))
        } else {
            let lands = { let mut v: Vec<u16> = (0..t.places.len()).map(|i| t.ruler(i, year)).filter(|r| *r != 0).collect(); v.sort_unstable(); v.dedup(); v.len() };
            (format!("全球 · {}时代", AGES[t.era(year)]),format!("{}{}", folk::people(t.all[step] as f64), if lands > 0 { format!(" · {lands} 个国家") } else { String::new() }))
        };
        let fit = |p: &mut Pen, s: &str, size:f32| (size*u) * ((r-e-60.0*u)/p.width(s,size*u).max(1.0)).clamp(0.60,1.0);
        let (head, body) = (fit(p,&title,11.5),fit(p,&facts,10.5));
        p.text(e, y0 + 21.0 * u, head, &title, Align::Left, of(BRASS, 0.95));
        p.text(e, y0 + 35.0 * u, body, &facts, Align::Left, of(IVORY, 0.75));
        // The curve.
        let (c0, c1) = (y0 + if tall { 62.0 } else { 54.0 } * u, y0 + if tall { 112.0 } else { 88.0 } * u);
        let at = |y: f64| l + (r - l) * (y / YEARS) as f32;
        let top = curve.iter().chain(past.into_iter().flatten()).copied().fold(1.0f32, f32::max) as f64;
        let up = |v: f64| c1 - (c1 - c0) * high(v, top);
        const N: usize = 150;
        // The lowest of the steps in between, where it is far below the others: disasters are short.
        let level = |curve: &[f32], i: usize| {
            let (a, b) = (i * STEPS / N, (i + 1) * STEPS / N);
            let v = &curve[a..b];
            let mean = v.iter().sum::<f32>() / v.len() as f32;
            let low = v.iter().copied().fold(f32::MAX, f32::min);
            f64::from(if low < 0.6 * mean { low } else { mean })
        };
        let levels: [f64; N] = std::array::from_fn(|i| level(curve, i));
        let hue = |past: bool| if past { of(BRASS, 0.95) } else { of(IVORY, 0.34) };
        if let Some(b) = past {
            let mut v = level(b,0);
            for i in 1..N {
                let q = level(b,i);
                if (levels[i]-q).abs() > 0.02*q {
                    p.ui.line(at((i-1) as f64 / (N-1) as f64 * YEARS), up(v), at(i as f64 / (N-1) as f64 * YEARS), up(q), 1.3, of(BLUE, 0.74));
                }
                v = q;
            }
        }
        for i in 0..N - 1 {
            let (a, b) = (i as f64 / (N-1) as f64 * YEARS, (i + 1) as f64 / (N-1) as f64 * YEARS);
            let (v, q) = (levels[i], levels[i+1]);
            let past = b <= year;
            let c = hue(past);
            p.ui.grad(at(a), up(v), at(b) - at(a) + 0.3, c1 - up(v), 0.0, of([c[0], c[1], c[2]], if past { 0.26 } else { 0.08 }), of([c[0], c[1], c[2]], 0.01));
            p.ui.line(at(a), up(v), at(b), up(q), if past { 1.6 } else { 1.2 }, c);
        }
        p.ui.line(l, c1, r, c1, 0.8, of(IVORY, 0.25));
        // The ages they went through.
        let (mut age, mut free) = (0, l - 1.0);
        for s in 0..STEPS {
            let e = local.map_or_else(|| t.era(s as f64 * STEP), |v| v.record.ages[s]);
            if e == age { continue }
            let x = at(s as f64 * STEP);
            // Whoever loses an age falls back quietly.
            if e > age { let a = if s <= step { 0.9 } else { 0.42 }; p.ui.line(x, c0 - 3.0 * u, x, c1, 0.7, of(BRASS, 0.32 * a)); let long = p.width(AGES[e], 8.5 * u); if x > free && x + long < r { p.text(x + 2.0 * u, c0 - 6.0 * u, 8.5 * u, AGES[e], Align::Left, of(BRASS, 0.85 * a)); free = x + long + 6.0 * u } }
            age = e;
        }
        // What will not be forgotten.
        if let Some(v) = local {
            for &(s,_) in &v.record.changes {
                p.ui.disc(at(s as f64 * STEP),c1+5.0*u,1.4*u,of(IVORY,if s <= step { 0.90 } else { 0.40 }));
            }
        } else {
            for q in &t.events { let g = t.weight(q); if g >= 88.0 && q.kind != What::Sign { let a = if q.step as usize <= step { 0.95 } else { 0.38 }; let c = if q.kind == What::Fire { [1.0, 0.36, 0.14] } else { IVORY }; p.ui.disc(at(q.step as f64 * STEP), c1 + 5.0 * u, if q.kind == What::Fire { 2.6 } else { 1.4 } * u, of(c, a)) } }
        }
        let q = p.press(id("years"), l - 8.0 * u, c0 - 12.0 * u, r - l + 16.0 * u, c1 - c0 + 24.0 * u);
        let hx = at(year);
        p.ui.line(hx, c0 - 8.0 * u, hx, c1 + 8.0 * u, 1.1, of(IVORY, 0.9));
        p.ui.disc(hx, up(curve[step] as f64), if q.down { 6.0 } else { 4.4 } * u, of(IVORY, 1.0));
        // A finger that is raised above the curve moves the years more finely.
        let lift = ((c0 - 14.0 * u - q.at[1]) / (46.0 * u)).max(0.0) as f64;
        if q.fresh { to = Some(((q.at[0] - l) / (r - l)).clamp(0.0, 1.0) as f64 * YEARS); self.dial.run = false; self.dial.mark = None; p.play(Kind::Grab, 0.5, 1.2) }
        else if q.down && q.by[0] != 0.0 { to = Some(year + (q.by[0] / (r - l)) as f64 * YEARS / (1.0 + 2.2 * lift)) }
        if q.down && lift > 0.0 { p.text(hx.clamp(l + 40.0 * u, r - 40.0 * u), c0 - 22.0 * u, 9.5 * u, &format!("精细 {:.0} 倍", 1.0 + 2.2 * lift), Align::Center, of(BRASS, 0.9)); }
        // ---- signs that have been given ----
        let signs = folk.signs().to_vec();
        for (i, s) in signs.iter().enumerate() {
            let x = at(s.year);
            gem(p, x, c1 + 5.0 * u, 4.6 * u, if self.dial.mark == Some(i) { 1.0 } else { 0.85 });
            let hit = p.press(nth(id("sign-mark"), i), x - 8.0 * u, c1 - 3.0 * u, 16.0 * u, 18.0 * u);
            if hit.clicked {
                // Near-coincident marks share a touch target. Further taps cycle through them.
                let near = |j: usize| (at(signs[j].year) - x).abs() < 15.0 * u;
                let j = self.dial.mark.filter(|&j| j < signs.len() && near(j)).and_then(|j|
                    (1..=signs.len()).map(|k| (j+k)%signs.len()).find(|&k| near(k))).unwrap_or(i);
                self.dial.mark = Some(j);
                self.dial.pick = None;
                self.dial.run = false;
                to = Some(signs[j].year);
                p.play(Kind::Choose, 0.8, 1.2)
            }
        }
        // ---- the chronicle ----
        let line = if local.is_none() { folk.last(year) } else { None };
        if line != self.dial.told { (self.dial.told, self.dial.since) = (line, 0.0) }
        self.dial.since += dt;
        let ly = c1 + 27.0 * u;
        let rows = if tall { 2 } else { 1 };
        let mut show = None;
        if waits {
            p.ui.arc(l + 6.0 * u, ly - 4.0 * u, 5.0 * u, 1.4, s0 * 5.0, s0 * 5.0 + 4.0, of(BRASS, 0.9));
            p.text(l + 18.0 * u, ly, 12.0 * u, if signs.is_empty() { "历史回到了它原来的样子……" } else { "从那一年起，一切正在重新发生……" }, Align::Left, of(IVORY, 0.85));
        } else if let Some(i) = self.dial.mark.filter(|i| *i < signs.len()) {
            let s = signs[i];
            let city = if (s.place as usize) < t.places.len() { t.city(s.place as usize) } else { "未知之地".into() };
            let (x,y) = if tall { (l, ly+9.0*u) } else { (r-120.0*u,ly-16.0*u) };
            let text = format!("{:.0} 年，{}：{}。", s.year,city,SIGNS[s.kind as usize].1);
            let room = if tall { r-l } else { x-l-8.0*u };
            let px = 12.0*u*(room/p.width(&text,12.0*u).max(1.0)).min(1.0);
            p.text(l, ly, px, &text, Align::Left, of(IVORY, 0.92));
            if p.pill(id("recall"), x, y, 120.0*u,26.0*u, "收回这个征兆", false) { show = Some(i) }
        } else if let Some(v) = local {
            let text = v.record.at(step).map_or_else(|| "这里还没有人家。沿年表向后，看看谁先在这里生火。".into(),
                |(s,c)| format!("{:.0} 年　{}",s as f64*STEP,c.tell(t,v.place)));
            let mut px = 12.0*u;
            while p.lines(&text,px,r-l) > rows && px > 9.0*u { px -= 0.5*u }
            p.para(l,ly,r-l,px,1.45,&text,Align::Left,of(IVORY,0.92));
            if p.press(id("line-place"), l, ly-13.0*u, r-l, rows as f32*19.0*u).clicked {
                self.dial.run = false;
                self.dial.pick = Some(v.place);
            }
        } else if let Some(i) = line {
            let e = &t.events[i];
            let s = format!("{} 年　{}", e.step as f64 * STEP, t.tell(e));
            let px = 12.0 * u;
            let a = smooth(self.dial.since / 0.35);
            let mut px = px;
            while p.lines(&s, px, r - l) > rows && px > 9.0 * u { px -= 0.5 * u }
            p.para(l, ly, r - l, px, 1.5, &s, Align::Left, of(IVORY, 0.55 + 0.37 * a));
            if p.press(id("line-place"), l, ly - 13.0 * u, r - l, rows as f32 * 19.0 * u).clicked { self.dial.pick = Some(e.place as usize); self.dial.mark = None; p.play(Kind::Choose, 0.7, 1.1); let i = e.place as usize; self.face(i) }
        }
        // ---- buttons ----
        let y = y0 + 25.0 * u;
        let run = p.orb(id("run"), r - 40.0 * u, y, 14.0 * u, if self.dial.run { Icon::Pause } else { Icon::Play }, if self.dial.run { 1.0 } else { 0.0 }).clicked || p.touch.struck(Key::Space);
        if run { self.dial.run = !self.dial.run; self.dial.mark = None; if self.dial.run && self.c.folk.year() > YEARS - 30.0 { to = Some(0.0) } }
        let shut = p.orb(id("annals-shut"), r - 4.0 * u, y, 11.0 * u, Icon::Close, 0.0).clicked;
        if switch && self.c.folk.switch() {
            self.dial.run = false;
            self.dial.mark = None;
            self.dial.pings.clear();
            self.said.clear();
            let i = self.here_in_town();
            let count = |h: &History| i.map_or(h.all[step] as f64, |i| h.folk(i,step as f64 * STEP));
            if let (Some(a),Some(b)) = (&self.c.folk.before,&self.c.folk.tale) {
                let (a,b) = (count(a), count(b));
                let word = if a == b { "这一年，两段历史的人口相同。".into() }
                    else { format!("同一年，另一段历史。\n{} → {}",folk::people(a),folk::people(b)) };
                self.say(&word);
            }
            p.play(Kind::Bell,0.65,1.22);
        }
        if let Some(i) = show { self.c.folk.recall(i); self.dial.mark = None }
        if let Some(y) = to { self.c.folk.go(y) }
        let place = self.dial.pick;
        if let Some(i) = place { self.place_card(p, i, x0, x1, y0) }
        if shut { self.dial.close() }
        p.ui.alpha = was_alpha;
    }

    /// Who lives at a place that has been touched, and what one can do for them.
    fn place_card(&mut self, p: &mut Pen, i: usize, x0: f32, x1: f32, bottom: f32) {
        let folk = &self.c.folk;
        let Some(t) = folk.tale.as_ref().filter(|t| i < t.places.len()) else { return };
        let u = p.u;
        let year = folk.year();
        let tall = p.portrait();
        let (x0, x1) = (x0, x1.min(x0 + if tall { 420.0 } else { 262.0 } * u));
        let deep = 116.0 * u;
        let y0 = bottom - deep - 7.0 * u;
        p.touch.area(id("place"), x0, y0, x1 - x0, deep);
        p.ui.shade(x0 - 4.0 * u, y0 - 2.0 * u, x1 - x0 + 8.0 * u, deep + 6.0 * u, 14.0 * u, 12.0 * u, of([0.0; 3], 0.35));
        p.ui.grad(x0, y0, x1 - x0, deep, 12.0 * u, of([0.052, 0.060, 0.092], 0.84), of([0.030, 0.034, 0.055], 0.90));
        p.ui.stroke(x0, y0, x1 - x0, deep, 12.0 * u, 1.0, of(BRASS, 0.28));
        let (l, r) = (x0 + 16.0 * u, x1 - 16.0 * u);
        let n = t.folk(i, History::step(year) as f64 * STEP);
        let empty = n <= 0.0 && (0..History::step(year)).rev().any(|k|t.folk(i,k as f64*STEP)>0.0);
        p.text(l, y0 + 27.0 * u, 16.0 * u, &t.city(i), Align::Left, of(IVORY, 0.98));
        let e = l + p.width(&t.city(i), 16.0 * u) + 10.0 * u;
        let owner = t.ruler(i, year);
        let where_ = if empty { "曾有人定居".into() } else if n <= 0.0 { "尚无人定居".into() } else { t.nation(owner, year) };
        let width = (r - 68.0 * u - e).max(16.0*u);
        let px = 11.5 * u * (width / p.width(&where_,11.5*u).max(1.0)).min(1.0);
        p.text(e, y0 + 26.0 * u, px, &where_, Align::Left, of(mix(ink(t.hue(owner)).map(f32::sqrt), IVORY, 0.6), 0.95));
        let awe = t.awe(i, year);
        let mut facts = if n > 0.0 { format!("{} · {}时代", folk::people(n), AGES[t.age(i, year)]) } else if empty { "人们走后，留下了一些旧址".into() } else { "只有风，和别的动物".into() };
        if n > 0.0 && awe > 0.25 { facts += " · 相信有谁在看着" }
        if n > 0.0 && t.worn(i, year) > 0.45 { facts += " · 土地累了" }
        let px = 11.0 * u * ((r-l)/p.width(&facts,11.0*u).max(1.0)).min(1.0);
        p.text(l, y0 + 45.0 * u, px, &facts, Align::Left, of(IVORY, 0.68));
        let here = self.here_in_town() == Some(i);
        let go = p.pill(id("visit-place"), r - 62.0 * u, y0 + 13.0 * u, 62.0 * u, 26.0 * u, if here { "收起" } else { "去那里" }, true);
        // ---- five signs ----
        let full = folk.signs().len() >= MOST;
        let waits = folk.waits();
        let dir = t.places[i].dir;
        let mut give = None;
        for (j, s) in SIGNS[..inf_life::folk::COMMON_SIGNS].iter().enumerate() {
            let x = l + 18.0 * u + j as f32 * 44.0 * u;
            let y = y0 + 78.0 * u;
            let q = p.sign(nth(id("seal"), j), x, y, 17.0 * u, s.0, if self.dial.seal == Some(j) { 1.0 } else { 0.0 });
            if q.fresh && !waits { self.dial.seal = Some(j) }
            if q.down && self.dial.seal == Some(j) && !waits && !full {
                // By the clock: where a picture takes half a second, a short touch is still a short touch.
                let f = (q.age / 0.9).min(1.0);
                p.ui.arc(x, y, 21.0 * u, 2.4, -FRAC_PI_2, -FRAC_PI_2 + TAU * f, of(BRASS, 1.0));
                if f >= 1.0 { give = Some(j); self.dial.seal = None }
            }
        }
        let word = if full { "你已经伸手太多次了。".into() } else if waits { "他们正在重新活过这几千年。".into() } else if let Some(j) = self.dial.seal { if tall { format!("{}。按住，直到它落下。", SIGNS[j].1) } else { SIGNS[j].1.into() } } else if tall { "按住一枚印，给他们一个征兆。历史会从这一年起重新发生。".to_string() } else { "按住一枚印，历史从这一年起重新发生。".into() };
        p.text(l, y0 + 108.0 * u, 10.0 * u, &word, Align::Left, of(if self.dial.seal.is_some() { BRASS } else { IVORY }, 0.78));
        if let Some(j) = give {
            let s = Sign { year, place: i as u16, kind: j as u8 };
            if self.c.folk.sign(s) { (self.dial.given, self.dial.stamp, self.dial.run) = (Some(s), Some((dir, 0.0)), false); p.play(Kind::Goal, 1.0, 0.8) }
        }
        if go {
            self.dial.seal = None;
            if here { self.dial.pick = None } else { self.arrive_at(i) }
        }
    }
    /// For tests: the year, how many people live in it, how their history ends, and where a town is in the picture.
    pub(super) fn about_folk(&self) -> String {
        let f = &self.c.folk;
        let Some(t) = &f.tale else { return "\"folk\":null".into() };
        let r = self.x.here.land.as_ref().map_or(1.0, |l| l.radius);
        let town = self.x.over().and_then(|v| (0..t.places.len()).filter(|i| t.folk(*i, f.year()) > 0.0).filter_map(|i| self.on_globe(&v, r, t.places[i].dir, 1.0, 1.0).map(|q| (q.0, q.1, i))).filter(|q| q.0[0] > 0.2 && q.0[0] < 0.8 && q.0[1] > 0.2 && q.0[1] < 0.6).max_by(|a, b| a.1.total_cmp(&b.1)));
        let subject = match self.subject { None => "null",Some(Subject::Building(_)) => "\"building\"", Some(Subject::Person(_)) => "\"person\"" };
        let local = self.c.wild.town.as_ref().map_or("null".into(), |v| {
            let p = &v.plan;
            let me = v.local(self.x.land_eye());
            format!("{{\"i\":{},\"here\":{},\"age\":{},\"homes\":{},\"ruins\":{},\"walkers\":{},\"x\":{:.2},\"z\":{:.2},\"subject\":{subject}}}",
                v.place, self.here_in_town().is_some(), p.age, p.homes, p.ruins, v.walkers.len(), me.x, me.z)
        });
        format!("\"folk\":{{\"year\":{:.0},\"people\":{:.3},\"fate\":\"{:?}\",\"events\":{},\"signs\":{},\"waits\":{},\"shown\":{},\"open\":{},\"pick\":{},\"town\":{},\"local\":{local},\"other\":{},\"running\":{}}}", f.year(), f.count(), t.fate, t.events.len(), f.signs().len(), f.waits(), f.shows(t_world(self)), self.dial.open, self.dial.pick.map_or("null".into(), |i| i.to_string()), town.map_or("null".into(), |q| format!("[{:.4},{:.4}]", q.0[0], q.0[1])),f.can_switch(),self.dial.run)
    }
}
fn t_world(e: &Explore) -> u64 { e.x.here.land.as_ref().map_or(0, |l| l.seed) }
