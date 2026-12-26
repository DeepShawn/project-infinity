//! Choices about the device and the hand that holds it.

use super::{Cx, Go, Reply, Screen, TIER_NAMES, pen::*, touch::*};
use inf_renderer::{Align, Look};

pub struct Settings { t: f32, sure: f32 }
impl Settings { pub fn new() -> Settings { Settings { t: 0.0, sure: 0.0 } } }
impl Default for Settings { fn default() -> Self { Self::new() } }
impl Screen for Settings {
    fn name(&self) -> &'static str { "settings" }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.t += cx.dt;
        self.sure -= cx.dt;
        let mut q = cx.profile.clone();
        let old = q.clone();
        let mut card = cx.r.gpu.caps.name.clone();
        let info = |card: &str| format!("{} · {card} · {:.0} 毫秒 · {}×{}", cx.r.gpu.caps.backend, cx.gov.ms, cx.r.scene_size().0, cx.r.scene_size().1);
        let mut info = [info(&card), { if card.chars().count() > 24 { card = card.chars().take(23).chain(['…']).collect() } info(&card) }];
        let (tier, auto) = (cx.gov.tier, cx.gov.auto);
        let motion = cx.host.caps().motion;
        let (lab, mut leave) = (cx.host.caps().lab, false);
        let mut wants = false;
        let mut wipe = false;
        let mut go = Go::Stay;
        {
            let mut p = cx.pen();
            let (w, h, u) = (p.w, p.h, p.u);
            let [sl, st, _, sb] = p.safe;
            let bw = (w - 48.0 * u).min(460.0 * u);
            let x = 0.5 * (w - bw);
            let turn = p.time as f32 * 0.25;
            p.sphere(0.5 * w, 0.44 * h, w.max(h) * 0.46, 0.10, turn);
            p.spaced(0.5 * w, st + 38.0 * u, 20.0 * u, 0.5, "设置", Align::Center, of(IVORY, 1.0));
            let rows = 8.0;
            let row = ((h - st - sb - if lab { 150.0 } else { 120.0 } * u) / rows).clamp(40.0 * u, 66.0 * u);
            let mut y = st + 92.0 * u;
            let label = |p: &mut Pen, y: f32, s: &str| { p.text(x, y + 5.0 * u, 14.5 * u, s, Align::Left, of(IVORY, 0.88)); };
            label(&mut p, y, "画质");
            let names = [TIER_NAMES[0], TIER_NAMES[1], TIER_NAMES[2], TIER_NAMES[3], "自动"];
            if let Some(i) = p.choice(id("tier"), x + 58.0 * u, y - 16.0 * u, bw - 58.0 * u, 32.0 * u, &names, if q.quality > 3 { 4 } else { q.quality as usize }) { q.quality = i as u8 }
            if auto { p.text(x + bw, y + 30.0 * u, 11.0 * u, &format!("正以「{}」运行", TIER_NAMES[tier]), Align::Right, of(BRASS, 0.7)); }
            y += row * 1.12;
            for (k, name, v, hi) in [("snd", "音量", &mut q.sound, 1.0), ("mus", "音乐", &mut q.music, 1.0), ("sen", "灵敏度", &mut q.sense, 2.5)] {
                label(&mut p, y, name);
                let mut d = *v as f64;
                if p.slider(id(k), x + 84.0 * u, y, bw - 96.0 * u, &mut d, if hi > 2.0 { 0.3 } else { 0.0 }, hi, (hi > 2.0).then_some(1.0)) { *v = d as f32 }
                y += row;
            }
            for (k, name, v) in [("buz", "振动", &mut q.buzz), ("gyr", "转动手机来环视", &mut q.gyro), ("flp", "反向拖动视角", &mut q.flip), ("clm", "减弱闪动与晃动", &mut q.calm)] {
                if k == "gyr" && !motion { continue }
                label(&mut p, y, name);
                if p.pill(id(k), x + bw - 68.0 * u, y - 15.0 * u, 68.0 * u, 30.0 * u, if *v { "开" } else { "关" }, *v) { *v = !*v; if k == "gyr" && *v { wants = true } }
                y += row;
            }
            if p.width(&info[0], 10.5 * u) > w - 24.0 * u { info.swap(0, 1) }
            p.text(0.5 * w, h - sb - 42.0 * u, 10.5 * u, &info[0], Align::Center, of(IVORY, 0.35));
            let s = if self.sure > 0.0 { "再点一次，忘记走过的一切；沙盒和律文会留下" } else { "清除进度" };
            if lab && p.word(id("lab"), 0.5 * w, h - sb - 66.0 * u, 14.0 * u, 0.25, "技术实验室", of(BRASS, 0.9)) { leave = true }
            if p.word(id("wipe"), 0.5 * w, h - sb - 16.0 * u, 12.0 * u, 0.1, s, of(if self.sure > 0.0 { RED } else { IVORY }, 0.55)) { if self.sure > 0.0 { wipe = true } else { self.sure = 4.0 } }
            if p.orb(id("back"), sl + 30.0 * u, st + 30.0 * u, 18.0 * u, Icon::Back, 0.0).clicked || p.touch.struck(Key::Escape) || p.touch.back { go = Go::Pop(Reply::Left) }
        }
        if wants { cx.host.want_motion() }
        if leave { cx.host.lab() }
        if wipe { q = super::Profile { quality: q.quality, sound: q.sound, music: q.music, sense: q.sense, ..Default::default() }; for k in ["visit", "explore", "annals", crate::courier::KEY] { cx.host.save(k, None) } self.sure = 0.0 }
        if q != old {
            if q.quality != old.quality { cx.gov.choose(q.quality); let k = cx.gov.quality(); cx.r.set_quality(k) }
            if (q.sound, q.music) != (old.sound, old.music) { cx.sound.push(inf_audio::Cmd::Level(q.sound, q.music)) }
            *cx.profile = q;
            cx.keep();
        }
        cx.show(&[], Look { vignette: 0.0, ..Look::default() }, false);
        go
    }
}
