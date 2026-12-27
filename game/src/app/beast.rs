//! The card of an animal: who it is, why it is as it is, and a line one can drag to see how it
//! came to be. The line shows a series of generation leaders. Pedigree tracks actual sources.

use super::{Cx, Go, kin::Kin, explore::Explore, pen::*, touch::id};
use crate::explore::view::Canvas;
use inf_audio::{Call, Kind};
use inf_core::{V3, m};
use inf_life::{fauna::{AGES, Loss, Role, Worth}, herd::{Cry, Mood, Voice}};
use inf_renderer::Align;

pub struct Pet { pub id: u32, pub kind: usize, /** How much of its history has passed; 1 is today. */ pub age: f64, shown: f64, tell: String, since: f32, wait: f32, gone: f32 }
impl Pet {
    pub fn new(c: &Canvas, i: usize) -> Option<Pet> {
        let (h, f) = (c.beasts.herd.as_ref()?, c.beasts.fauna.as_ref()?);
        let b = h.beasts.get(i)?;
        let kind = b.kind as usize;
        let tell = f.reasons(kind).first().map_or_else(|| "它和首代代表几乎没有两样。".into(), |r| r.tell());
        Some(Pet { id: b.id, kind, age: 1.0, shown: 1.0, tell, since: 0.0, wait: 0.0, gone: 0.0 })
    }
}
fn weight(kg: f64) -> String { if kg >= 1000.0 { format!("{:.1} 吨", kg / 1000.0) } else if kg >= 10.0 { format!("{kg:.0} 千克") } else if kg >= 1.0 { format!("{kg:.1} 千克") } else { format!("{:.0} 克", kg * 1000.0) } }
fn long(q: f64) -> String { if q >= 1.0 { format!("{q:.1} 米") } else { format!("{:.0} 厘米", q * 100.0) } }

impl Explore {
    /// Lets the herd follow the line, a few times a second: every step is a new skin.
    pub(super) fn grow(&mut self, cx: &mut Cx) {
        let Some(p) = &mut self.pet else { if let Some((k, _)) = self.c.beasts.old && !self.riding() { self.c.beasts.back(cx.r, k, 1.0) } return };
        p.wait -= cx.dt;
        if p.wait > 0.0 || p.age == p.shown { return }
        p.shown = p.age;
        p.wait = 0.05;
        self.c.beasts.back(cx.r, p.kind, p.age);
    }
    /// Returns who one wants to become.
    pub(super) fn card(&mut self, p: &mut Pen, go: &mut Go) -> Option<u32> {
        let pet = self.pet.as_mut()?;
        let (Some(f), Some(h)) = (&self.c.beasts.fauna, &self.c.beasts.herd) else { self.pet = None; return None };
        pet.since += p.dt;
        let b = h.beasts.iter().position(|b| b.id == pet.id);
        if b.is_none() { pet.gone += p.dt } else { pet.gone = 0.0 }
        if pet.gone > 1.0 || pet.kind >= f.kinds.len() { self.pet = None; return None }
        let (w, _, u) = (p.w, p.h, p.u);
        let [sl, st, sr, _] = p.safe;
        // ---- a mark around it ----
        if let Some((_, c, r)) = b.and_then(|b| self.c.beasts.seen.iter().find(|s| s.0 == b)) {
            let a = self.x.land_axes();
            let z = -c.dot(a[2]);
            if z > 0.1 {
                let (x, y) = (0.5 * w * (1.0 + (c.dot(a[0]) / z / self.tan[0]) as f32), 0.5 * p.h * (1.0 - (c.dot(a[1]) / z / self.tan[1]) as f32));
                let r = ((r / z / self.tan[1]) as f32 * 0.5 * p.h * 1.1).clamp(14.0 * u, 0.6 * p.h);
                let k = 0.30 + 0.6 * (1.0 - smooth((pet.since - 1.2) / 1.5));
                let t = p.time as f32 * 0.35;
                for i in 0..4 { let s = t + i as f32 * std::f32::consts::FRAC_PI_2; p.ui.arc(x, y, r + 30.0 * u * (1.0 - smooth(pet.since / 0.35)), 1.4, s, s + 0.62, of(BRASS, k)) }
            }
        }
        // ---- the card ----
        let k = &f.kinds[pet.kind];
        let (form, worth) = f.back(pet.kind, pet.shown);
        let old = pet.shown < 1.0;
        let wide = (w - sl - sr - 82.0 * u).min(372.0 * u);
        let (x, y) = (sl + 14.0 * u, st + 86.0 * u);
        let open = smooth(pet.since / 0.3);
        let said = if old { format!("这样的身体若活在今天，它{}。", Loss::of(&k.worth, &worth, k.role).tell()) } else { pet.tell.clone() };
        let rows = p.lines(&said, 12.5 * u, wide - 32.0 * u).max(2) as f32;
        let tall = (162.0 + 19.0 * rows) * u;
        let was = p.ui.alpha;
        p.ui.alpha = was * open;
        p.touch.area(id("beast"), x, y, wide, tall);
        p.ui.shade(x - 4.0 * u, y - 2.0 * u, wide + 8.0 * u, tall + 8.0 * u, 14.0 * u, 14.0 * u, of([0.0; 3], 0.35));
        p.ui.grad(x, y, wide, tall, 12.0 * u, of([0.052, 0.060, 0.092], 0.80), of([0.030, 0.034, 0.055], 0.86));
        p.ui.stroke(x, y, wide, tall, 12.0 * u, 1.0, of(BRASS, 0.28));
        let (l, r) = (x + 16.0 * u, x + wide - 16.0 * u);
        p.text(l, y + 27.0 * u, 17.0 * u, &k.title(), Align::Left, of(IVORY, 0.98));
        let age = 1 + (pet.age * (AGES - 1) as f64).round() as usize;
        let mood = b.map_or("", |i| h.beasts[i].mood.name());
        p.text(r - 26.0 * u, y + 26.0 * u, 11.5 * u, &if old { format!("第 {age} 世 · 共 {AGES} 世") } else { format!("正在{mood}") }, Align::Right, of(BRASS, 0.9));
        let speed = Worth { ..worth }.speed;
        p.text(l, y + 47.0 * u, 11.0 * u, &format!("{} · {} · {} {} · 每秒 {speed:.0} 米", k.role.name(), weight(form.mass), if k.role == Role::Flyer { "翼展" } else { "肩高" }, long(if k.role == Role::Flyer { 2.0 * form.wing + 2.0 * form.girth } else { form.shoulder() })), Align::Left, of(IVORY, 0.72));
        p.para(l, y + 70.0 * u, wide - 32.0 * u, 12.5 * u, 1.52, &said, Align::Left, of(IVORY, 0.92));
        // ---- its history: how well the fittest of every generation fared ----
        let (top, bottom) = (y + tall - 92.0 * u, y + tall - 66.0 * u);
        let fit = &k.line.fit;
        let (lo, hi) = fit.iter().fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v.max(-3.0)), a.1.max(*v)));
        let at = |t: f64| l + (r - l) * t as f32;
        let up = |v: f64| bottom + (top - bottom) * ((v.max(-3.0) - lo) / (hi - lo).max(1e-6)) as f32;
        let q = p.press(id("line"), l - 6.0 * u, top - 10.0 * u, r - l + 12.0 * u, bottom - top + 22.0 * u);
        if q.fresh { p.play(Kind::Grab, 0.5, 1.2) }
        if q.down { let t = (((q.at[0] - l) / (r - l)).clamp(0.0, 1.0)) as f64; pet.age = if t > 0.985 { 1.0 } else { t } }
        p.ui.line(l, bottom, r, bottom, 0.8, of(IVORY, 0.22));
        let n = fit.len().max(2) - 1;
        for i in 0..fit.len().saturating_sub(1) {
            let (a, b) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
            let c = if b <= pet.age + 1e-6 { of(BRASS, 0.95) } else { of(IVORY, 0.30) };
            p.ui.line(at(a), up(fit[i]), at(b), up(fit[i + 1]), 1.6, c);
        }
        let hx = at(pet.age);
        p.ui.line(hx, top - 4.0 * u, hx, bottom + 3.0 * u, 1.0, of(BRASS, 0.8));
        let i = (pet.age * n as f64) as usize;
        let v = fit.get(i).copied().unwrap_or(0.0);
        p.ui.disc(hx, up(v), if q.down { 6.0 } else { 4.6 } * u, of(IVORY, 1.0));
        p.text(l, y + tall - 51.0 * u, 9.5 * u, "首代代表", Align::Left, of(IVORY, 0.5));
        p.text(0.5 * (l + r), y + tall - 51.0 * u, 9.5 * u, "每一世的优胜者", Align::Center, of(BRASS, 0.75 * (1.0 - smooth((pet.since - 9.0) / 2.0))));
        p.text(r, y + tall - 51.0 * u, 9.5 * u, "今天", Align::Right, of(IVORY, 0.5));
        let shut = p.orb(id("beast-shut"), x + wide - 18.0 * u, y + 20.0 * u, 11.0 * u, Icon::Close, 0.0).clicked;
        let half = (r - l - 8.0 * u) * 0.5;
        let foot = y + tall - 44.0 * u;
        if p.pill(id("family"), l, foot, half, 36.0 * u, "追溯家谱", false)
            && let Some(land) = &self.x.here.land
            && let Some(kin) = Kin::open(land.seed, f, pet.kind, pet.id) {
            *go = Go::Push(Box::new(kin));
        }
        let be = p.pill(id("become"), r - half, foot, half, 36.0 * u, if old { "成为旧形" } else { "成为它" }, true);
        p.ui.alpha = was;
        let who = (be && b.is_some_and(|i| h.beasts[i].mood != Mood::Dead)).then_some(pet.id);
        if shut { self.pet = None }
        who
    }
    /// For tests: how many live around and are seen, where the largest in the picture is, who is
    /// looked at, and what it weighs at the shown time.
    pub(super) fn about_beasts(&self) -> String {
        let b = &self.c.beasts;
        let a = self.x.land_axes();
        let at = b.seen.iter().filter_map(|(_, c, r)| { let z = -c.dot(a[2]); let q = [c.dot(a[0]) / z / self.tan[0], c.dot(a[1]) / z / self.tan[1]]; (z > 0.5 && q[0].abs() < 0.8 && q[1].abs() < 0.7).then_some((r / z, q)) }).max_by(|a, b| a.0.total_cmp(&b.0)).map_or("null".into(), |v| format!("[{:.4},{:.4}]", 0.5 + 0.5 * v.1[0], 0.5 - 0.5 * v.1[1]));
        let pet = self.pet.as_ref().and_then(|p| Some((p, b.fauna.as_ref()?))).map_or("null".into(), |(p, f)| format!("{{\"name\":\"{}\",\"age\":{:.3},\"mass\":{:.4}}}", f.kinds[p.kind].title(), p.shown, f.back(p.kind, p.shown).0.mass));
        let me = b.ride.as_ref().map_or("null".into(), |r| format!("{{\"role\":{},\"mass\":{:.7},\"leg\":{:.7},\"ancestral\":{},\"source\":{:?},\"mood\":\"{}\",\"speed\":{:.3},\"high\":{:.3},\"fresh\":{:.3},\"belly\":{:.3},\"dead\":{},\"after\":{},\"time\":{:.2},\"at\":[{:.2},{:.2}]}}", r.role as u8, r.habit.form.mass, r.habit.form.leg, b.ancestor().is_some(), b.ancestor().unwrap_or_default(), r.last.mood.name(), r.last.speed, r.last.high, r.last.fresh, r.last.belly, r.dead(), b.after_me(&self.x).len(), b.herd.as_ref().map_or(0.0, |h| h.time), r.last.at[0], r.last.at[1]));
        format!("\"beasts\":[{},{}],\"beast\":{at},\"pet\":{pet},\"me\":{me},\"oldShape\":{}", b.count()[0], b.seen.len(), b.old.is_some())
    }
    /// How a cry reaches the ears: from its side, weaker and duller with every metre.
    pub(super) fn hear(&self, c: &Cry) -> Option<Call> {
        let (f, l) = (self.c.beasts.fauna.as_ref()?, self.x.here.land.as_ref()?);
        let k = f.kinds.get(c.kind as usize)?;
        let q: V3 = c.dir * (l.radius + c.high) - self.x.land_eye();
        let far = q.len().max(0.5);
        let s = k.song(&f.world);
        let small = c.grown.clamp(0.3, 1.2);
        // No air, no sound.
        let loud = (0.30 * m::pow(k.form.mass.max(0.02), 0.10) / (1.0 + far / 14.0)) * f.world.air.min(1.0);
        let mut v = Call {
            pitch: (s.pitch * m::pow(small, -1.1)) as f32, peak: s.peak as f32, end: s.end as f32, tube: (s.tube / small) as f32, parts: s.parts, long: (s.long * small) as f32, gap: s.gap as f32,
            rough: s.rough as f32, breath: s.breath as f32, waver: s.waver as f32, gain: loud as f32, pan: (q.dot(self.x.land_axes()[0]) / far) as f32, far: far as f32,
        };
        match c.voice {
            Voice::Call => {}
            Voice::Alarm => { v.pitch *= 1.5; v.long *= 0.45; v.gap *= 0.5; v.parts = (v.parts + 2).min(6); v.gain *= 1.3 }
            Voice::Roar => { v.pitch *= 0.8; v.long *= 2.2; v.parts = 1; v.rough = 0.9; v.gain *= 1.8 }
            Voice::Wings => { let q = h_flap(f, c.kind as usize); v = Call { parts: 9, long: (0.45 / q) as f32, gap: (0.55 / q) as f32, breath: 1.0, tube: 150.0, rough: 0.0, waver: 0.0, gain: v.gain * 0.35, ..v } }
        }
        (v.gain > 0.004).then_some(v)
    }
}
/// Wing beats per second.
fn h_flap(f: &inf_life::fauna::Fauna, k: usize) -> f64 { (3.9 * m::pow(f.kinds[k].form.mass, -0.33) * m::sqrt(f.world.g)).clamp(0.7, 9.0) }
