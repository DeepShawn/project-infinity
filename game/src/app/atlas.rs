//! The chart of chambers. The chosen one is seen live behind the chart.

use super::{Cx, Go, Reply, Screen, pen::*, play::Play, touch::*};
use crate::levels::STAGES;
use inf_audio::Cmd;
use inf_renderer::{Align, Look};

pub struct Atlas { at: usize, room: Option<Play>, want: usize, dark: f32, enter: f32 }
const NUM: [&str; STAGES.len()] = ["一", "二", "三", "四", "五", "六", "七", "八", "九", "十", "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十"];
impl Atlas {
    pub fn new(p: &super::Profile) -> Atlas { let at = STAGES.iter().position(|s| p.has(s.id).is_none()).unwrap_or(0); Atlas { at, room: None, want: at, dark: 1.0, enter: 0.0 } }
}
impl Screen for Atlas {
    fn name(&self) -> &'static str { "atlas" }
    fn back(&mut self, cx: &mut Cx, r: &Reply) { self.room = None; self.enter = 0.0; if matches!(r, Reply::Solved) { self.want = STAGES.iter().position(|s| cx.profile.has(s.id).is_none()).unwrap_or(self.want); self.at = self.want } }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.enter == 0.0 { cx.sound.push(Cmd::Pad { root: 55.0, scale: 4, bright: 0.4, gain: 0.45 }); cx.sound.push(Cmd::Space(0.8)); cx.sound.push(Cmd::Dive { at: 0.0, gain: 0.0 }) }
        self.enter += cx.dt.max(1e-4);
        // The view goes dark for a moment while another room is opened.
        if self.want != self.at { self.dark += cx.dt * 6.0; if self.dark >= 1.0 { self.at = self.want; self.room = None; self.dark = 1.0 } } else if self.room.is_some() { self.dark = (self.dark - cx.dt * 2.6).max(0.0) }
        if self.room.is_none() { self.room = Some(Play::stage(self.at)) }
        let done: Vec<Option<u64>> = STAGES.iter().map(|s| cx.profile.has(s.id).map(|x| x.ticks)).collect();
        let first = done.iter().position(|d| d.is_none());
        let mazes = cx.profile.mazes;
        let dark = self.dark;
        let mut go = Go::Stay;
        let (open_loom, open_coast, open_sky, open_cast, open_return, open_glass, open_fix);
        {
            let mut p = cx.pen();
            let (w, h, u) = (p.w, p.h, p.u);
            let [sl, st, sr, sb] = p.safe;
            let (aw, ah) = (w - sl - sr, h - st - sb);
            let tall = ah >= aw;
            // Split-screen and square windows need a short heading above the
            // chart. Keep the first row below Back even while rotating.
            let short = ah < 528. * u && aw < 556. * u;
            let (cw, ch) = if short { (aw - 24. * u, ah - 163. * u) }
                else if tall { ((aw - 36.0 * u).min(430.0 * u), (330.0 * u).min(ah - 222. * u)) }
                else { (0.53 * aw, ah - 119.0 * u) };
            let (x0, y0) = if short { (sl + 12. * u, st + 64. * u) }
                else if tall { (sl + 0.5 * (aw - cw), h - sb - ch - 105.0 * u) }
                else { (w - sr - cw - 16.0 * u, st + 16.0 * u) };
            if short { p.ui.rect(0., 0., w, h, 0., of(INK, 0.81)) }
            else if tall {
                p.ui.grad(0., y0 - 162.*u, w, 130.*u, 0., of(INK, 0.), of(INK, 0.76));
                p.ui.grad(0., y0 - 32.*u, w, h - y0 + 32.*u, 0., of(INK, 0.76), of(INK, 0.97));
                p.ui.grad(0., 0., w, 120.*u, 0., of(INK, 0.7), of(INK, 0.));
            }
            else { p.ui.shade(x0 - 60.0 * u, -60.0, w, h + 120.0, 0.0, 60.0 * u, of(INK, 0.9)); p.ui.grad(0.0, h - 170.0 * u, x0, 170.0 * u, 0.0, of(INK, 0.0), of(INK, 0.85)) }
            p.ui.rect(0.0, 0.0, w, h, 0.0, of(INK, dark * 0.92));
            let s = &STAGES[self.want];
            let button = (aw * 0.31).min(100. * u);
            let edge = if tall || short { w - sr } else { x0 };
            open_fix = p.pill(id("fix"), edge - button - 11. * u, st + 10. * u, button, 36. * u, "一信两城", false);
            let (tx, ty) = if short { (sl + 0.5 * (aw + 46.*u - button), st + 28. * u) } else if tall { (sl + 0.5 * aw, y0 - 62.0 * u) } else { (0.5 * (sl + x0 - 60.0 * u) + 10.0 * u, h - sb - 104.0 * u) };
            p.spaced(tx, ty, if short { 20.*u } else { 25.*u }, 0.35, s.name, Align::Center, of(IVORY, 1.0));
            let sub = match done[self.want] { Some(t) => format!("{} · 最快 {:.1} 秒", s.about, t as f64 * crate::chamber::DT), None => s.about.to_string() };
            let available = if short { aw - 80.*u - button } else if tall { aw - 24.*u } else { (tx - sl) * 1.92 };
            let size = 13.5 * u * (available / p.width(&sub, 13.5*u).max(1.)).clamp(0.5, 1.);
            p.text(tx, ty + if short { 20.*u } else { 27.*u }, size, &sub, Align::Center, of(BRASS, 1.0));
            // Threads between the rooms, in the order they lead to each other.
            let cols: usize = if tall && !short { 4 } else { 5 };
            let rows = STAGES.len().div_ceil(cols);
            let step_x = cw / cols as f32;
            let step_y = ch / rows as f32;
            let wobble = (step_y - 53.0*u).clamp(0., 9.*u);
            let hit_w = (step_x - 2.*u).min(76.*u);
            let hit_h = (step_y - wobble - 2.*u).min(59.*u);
            let at = |i: usize| { let (r, c) = (i / cols, i % cols); let c = if r & 1 == 0 { c } else { cols - 1 - c }; let wob = ((i * 37 % 11) as f32 / 11.0 - 0.5) * wobble; (x0 + (c as f32 + 0.5) * cw / cols as f32, y0 + (r as f32 + 0.5) * ch / rows as f32 + wob - 8.0 * u) };
            for i in 1..STAGES.len() { let (a, b) = (at(i - 1), at(i)); let lit = done[i - 1].is_some(); p.ui.line(a.0, a.1, b.0, b.1, 0.9, of(if lit { BRASS } else { IVORY }, if lit { 0.55 } else { 0.14 })) }
            for i in 0..STAGES.len() {
                let (x, y) = at(i);
                let r = 15.0 * u;
                let q = p.press(nth(id("room"), i), x - hit_w * 0.5, y + 8. * u - hit_h * 0.5, hit_w, hit_h);
                let on = i == self.want;
                let dt = p.dt;
                let k = p.touch.ease(nth(id("roomk"), i), if on { 1.0 } else if q.hover { 0.4 } else { 0.0 }, 11.0, dt);
                p.ui.disc(x, y, r * 0.95, of(INK, 0.95));
                if done[i].is_some() { p.ui.disc(x, y, r * 0.62, of(BRASS, 0.92)) }
                p.ui.ring(x, y, r, 1.1, of(if done[i].is_some() || on { BRASS } else { IVORY }, 0.45 + 0.5 * k));
                if k > 0.02 { let t = p.time as f32; p.ui.arc(x, y, r + 5.0 * u * k, 1.3, t, t + 4.4, of(BRASS, 0.9 * k)) }
                if Some(i) == first { let t = (p.time as f32 * 0.9).fract(); p.ui.ring(x, y, r + 16.0 * u * t, 1.0, of(BRASS, 0.5 * (1.0 - t))) }
                p.text(x, y + 4.0 * u, if i > 9 { 9.0 } else { 11.5 } * u, NUM[i], Align::Center, if done[i].is_some() { of(INK, 1.0) } else { of(IVORY, 0.85) });
                let name = STAGES[i].name;
                let label = (11.5*u).min((step_x-4.*u)/(name.chars().count() as f32));
                let field = i >= crate::levels::LAW_ROOMS;
                if field { p.ui.ring(x,y,r+3.*u,0.8,of(BRASS,0.55)) }
                p.text(x, y + r + 15.0 * u, label, name, Align::Center, of(if field { BRASS } else { IVORY }, if field {0.84 + 0.16*k} else {0.79 + 0.21 * k}));
                if q.clicked { if on { go = Go::Push(Box::new(Play::stage(i))); p.play(inf_audio::Kind::Choose, 1.0, 1.0) } else { self.want = i; p.play(inf_audio::Kind::Tick, 1.0, 0.8 + 0.05 * i as f32) } }
            }
            // The field studies have permanent places, even when
            // all twenty cells of the atlas contain a chamber.
            let (origin, span) = if tall || short { (sl + 12.*u, aw - 24.*u) } else { (x0, cw) };
            let wide = span.min(450. * u);
            let x = origin + 0.5 * (span - wide);
            let gap = 6.*u;
            let height = (40.*u).max(32.);
            let y = h - sb - 10.*u - 2.*height - gap;
            let y2 = y + height + gap;
            let fourth = (wide - 3.*gap)/4.;
            let step = fourth + gap;
            open_loom = p.pill(id("loom"), x, y, fourth, height, "折光工坊", false);
            open_coast = p.pill(id("beacon"), x+step, y, fourth, height, "潮汐信标", false);
            open_sky = p.pill(id("umbra"), x+2.*step, y, fourth, height, "三城同刻", false);
            open_return = p.pill(id("returning"), x+3.*step, y, fourth, height, "先到的我", false);
            open_glass = p.pill(id("parallax"), x+step, y2, fourth, height, "失传星仪", false);
            open_cast = p.pill(id("imprint"), x, y2, fourth, height, "四维拓印", false);
            let label = if mazes > 0 && fourth >= 94.*u { format!("迷宫 · {mazes}") } else { "无尽迷宫".into() };
            if p.pill(id("maze"), x+2.*step, y2, fourth, height, &label, false) {
                let seed = (p.time * 1000.0) as u64 ^ 0x4d;
                go = Go::Push(Box::new(Play::maze(seed, 0)))
            }
            if p.pill(id("enter"), x+3.*step, y2, fourth, height, "进入", true) || p.touch.struck(Key::Enter) {
                go = Go::Push(Box::new(Play::stage(self.want)))
            }
            if p.orb(id("back"), sl + 30.0 * u, st + 30.0 * u, 18.0 * u, Icon::Back, 0.0).clicked || p.touch.struck(Key::Escape) || p.touch.back { go = Go::Pop(Reply::Left) }
        }
        if open_fix && matches!(&go, Go::Stay) { go = Go::Push(Box::new(super::fix::Receiver::new())); }
        if open_glass && matches!(&go, Go::Stay) {
            if let Some(e) = super::explore::Explore::glass(crate::parallax::roll::Card::visit(0)) {
                go = Go::Push(Box::new(e));
            } else { cx.play(inf_audio::Kind::Deny,0.8,1.) }
        }
        if open_return && matches!(&go, Go::Stay) {
            go = Go::Push(Box::new(super::returning::Port::open(cx.host)))
        }
        if open_cast && matches!(&go, Go::Stay) {
            go=Go::Push(Box::new(super::imprint::Desk::open(cx.host)))
        }
        if open_loom && matches!(&go, Go::Stay) {
            go = Go::Push(Box::new(super::loom::Desk::author(cx.host)));
        }
        if open_sky && matches!(&go, Go::Stay) {
            go=Go::Push(Box::new(super::observatory::Desk::open(cx.host)))
        }
        if open_coast && matches!(&go, Go::Stay) {
            if let Some(screen)=super::beacon::Beacon::open(cx.host) {
                go=Go::Push(Box::new(screen))
            } else { cx.play(inf_audio::Kind::Deny,0.8,1.) }
        }
        let warm = smooth(self.enter);
        if let Some(r) = &mut self.room { r.preview(cx, Look { exposure: 0.85 * warm, vignette: 0.5, ..Look::default() }) }
        go
    }
}
