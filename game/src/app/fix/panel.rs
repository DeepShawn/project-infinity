use super::{
    Act, Page, Receiver, SPAN, Stage, Station,
    sky::{self, ICE, INKS},
};
use crate::app::{
    pen::*,
    touch::{Key, id, nth},
};
use inf_audio::Kind;
use inf_renderer::Align;

#[derive(Clone, Copy)]
pub(super) struct Box2 {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub u: f32,
}
impl Box2 {
    fn mid(self) -> f32 {
        self.x + 0.5 * self.w
    }
    fn line(self, p: &mut Pen, y: f32, size: f32, s: &str, c: [f32; 3]) {
        let px = size * self.u;
        let k = (self.w / p.width(s, px).max(1.)).min(1.);
        p.text(self.mid(), y, px * k, s, Align::Center, of(c, 0.99));
    }
    fn control(
        self,
        p: &mut Pen,
        y: f32,
        slot: usize,
        count: usize,
        key: u64,
        s: &str,
        on: bool,
    ) -> bool {
        let gap = 7. * self.u;
        let step = (self.w + gap) / count as f32;
        p.pill(
            key,
            self.x + step * slot as f32,
            y - 43. * self.u,
            step - gap,
            43. * self.u,
            s,
            on,
        )
    }
}
fn banner(p: &mut Pen, r: Box2, title: &str, active: bool) -> Act {
    let Box2 { x, y, w, u, .. } = r;
    let mut act = Act::Stay;
    let cy = y + 28. * u;
    if p.orb(id("back"), x + 27. * u, cy, 17. * u, Icon::Back, 0.)
        .clicked
        || p.touch.struck(Key::Escape)
        || p.touch.back
    {
        act = Act::Back
    }
    let tx = if active { x + 0.45 * w } else { r.mid() };
    let px = (19. * u).min((tx - x - 56. * u).max(20.) * 2. / (title.chars().count() as f32 + 1.));
    p.spaced(
        tx,
        cy + 6. * u,
        px,
        0.11,
        title,
        Align::Center,
        of(IVORY, 1.),
    );
    if active
        && p.pill(
            id("call-mail"),
            x + w - 80. * u,
            cy - 17. * u,
            68. * u,
            34. * u,
            "换信",
            false,
        )
    {
        act = Act::Mail
    }
    act
}
impl Receiver {
    pub(super) fn panel(&mut self, p: &mut Pen) -> Act {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let u = p.u.min(w / 276.).min(h / 274.);
        let all = Box2 {
            x: l,
            y: t,
            w,
            h,
            u,
        };
        let site = self.call.site;
        sky::ground(p);
        let ready = self.stations[site].is_some();
        let menu = self.page != Page::Desk;
        let title = match self.page {
            Page::Mail => "换一封求救信".to_string(),
            Page::Compose => "寄出一道题".to_string(),
            Page::Desk if self.post.is_some() => "寄画接笔 · 来信".to_string(),
            Page::Desk if self.guest => "一信两城 · 来信".to_string(),
            Page::Desk => format!("一信两城 · {}", site + 1),
        };
        let mut act = banner(p, all, &title, ready && !menu);
        let top = t + 58. * u;
        let bottom = t + h - 10. * u;
        let gap = 14. * u;
        let tall = bottom - top;
        let wide = w >= 1.15 * h && w >= 480. * u;
        if !ready {
            all.line(
                p,
                t + 0.49 * h,
                16.,
                if self.failed {
                    "这封信没能复原"
                } else {
                    "正在重建当年的两座城…"
                },
                IVORY,
            );
            if self.failed
                && p.pill(
                    id("call-retry"),
                    all.mid() - 54. * u,
                    t + 0.56 * h,
                    108. * u,
                    41. * u,
                    "再试一次",
                    true,
                )
            {
                return Act::Retry;
            }
            return act;
        }
        if menu {
            let w = (w - 2. * gap).min(405. * u);
            let h = tall.min(380. * u);
            let k = (h / 271.).min(u);
            let menu = Box2 {
                x: all.mid() - 0.5 * w,
                y: top + 0.5 * (tall - h),
                w,
                h,
                u: k,
            };
            return if act == Act::Back {
                act
            } else {
                self.menu(p, menu)
            };
        }
        let panel_width = if wide {
            (0.48 * w).min(420. * u)
        } else {
            (w - 2. * gap).min(445. * u)
        };
        let panel_h = if wide {
            tall.min(322. * u)
        } else {
            (tall * 0.45).clamp(221. * u, 312. * u).min(tall * 0.68)
        };
        let x = if wide {
            l + w - gap - panel_width
        } else {
            all.mid() - 0.5 * panel_width
        };
        let y = if wide {
            top + 0.5 * (tall - panel_h)
        } else {
            bottom - panel_h
        };
        let a = Box2 {
            x,
            y,
            w: panel_width,
            h: panel_h,
            u: u.min(panel_h / 210.).min(panel_width / 252.),
        };
        let map = if wide {
            Box2 {
                x: l + 8. * u,
                y: top,
                w: x - l - 2. * gap,
                h: tall,
                u,
            }
        } else {
            Box2 {
                x: l + 8. * u,
                y: top,
                w: w - 16. * u,
                h: (y - top - 8. * u).max(0.),
                u,
            }
        };
        let s = self.stations[site].as_mut().unwrap();
        s.view(p, map, true);
        let note = self.message.as_ref().map(|x| x.0.as_str());
        if act == Act::Stay {
            act = match s.dial.stage() {
                Stage::Trace => s.trace(p, a, note),
                Stage::Listen => s.listen(p, a, note),
                Stage::Found(i) => s.arrived(p, a, i),
            }
        }
        act
    }
    fn menu(&self, p: &mut Pen, r: Box2) -> Act {
        let Box2 { x, y, w, h, u } = r;
        let line = |p: &mut Pen, a: f32, title: &str| r.line(p, y + h * a, 14.5, title, IVORY);
        p.ui.shade(
            x - 12. * u,
            y - 9. * u,
            w + 24. * u,
            h + 18. * u,
            16. * u,
            22. * u,
            of(INK, 0.79),
        );
        if self.page == Page::Mail {
            line(p, 0.065, "切换后，已记下的时刻仍留在这里。");
            for (i, tag) in ["一   奇恒与希比港", "二   索娅与洁恩", "三   凯娅兰与赫娅"]
                .iter()
                .enumerate()
            {
                let k = self.stations[i].as_ref().map(|s| s.dial.stage());
                let note = match k {
                    Some(Stage::Found(_)) => "  ·  已找到",
                    Some(Stage::Listen) => "  ·  已记下",
                    _ => "",
                };
                if r.control(
                    p,
                    y + h * (0.29 + 0.196 * i as f32),
                    0,
                    1,
                    nth(id("call-site"), i),
                    &format!("{tag}{note}"),
                    i == self.call.site,
                ) {
                    return Act::Story(i);
                }
            }
            line(p, 0.792, "重听会清空本题。回信保留原来的读数。");
            if r.control(p, y + h, 0, 3, id("call-replay"), "重听本题", false) {
                return Act::Replay;
            }
            if r.control(p, y + h, 1, 3, id("call-wind"), "风写回信", false) {
                return Act::Wind;
            }
            if r.control(p, y + h, 2, 3, id("call-write"), "我要出题", true) {
                return Act::Compose;
            }
        } else {
            let pair = &self.stations[self.call.site].as_ref().unwrap().pair;
            let [a, b] = &pair.names;
            line(p, 0.055, "选一座发信城");
            if let Some(i) = p.choice(
                id("call-from"),
                x,
                y + h * 0.092,
                w,
                39. * u,
                &[a, b],
                self.draft.from,
            ) {
                return Act::From(i);
            }
            line(p, 0.314, "换一组钟位和发信时刻");
            if let Some(i) = p.choice(
                id("call-array"),
                x,
                y + h * 0.355,
                w,
                39. * u,
                &["1", "2", "3", "4", "5", "6"],
                self.draft.array,
            ) {
                return Act::Array(i);
            }
            line(
                p,
                0.593,
                self.message
                    .as_ref()
                    .map_or("只寄题目。对方要自己读钟和定位。", |n| {
                        n.0.as_str()
                    }),
            );
            if r.control(p, y + h * 0.79, 0, 3, id("call-copy"), "求救码", false) {
                return Act::Copy;
            }
            if r.control(p, y + h * 0.79, 1, 3, id("call-share"), "链接", false) {
                return Act::Share;
            }
            if r.control(p, y + h * 0.79, 2, 3, id("call-file"), "导出文件", false) {
                return Act::File;
            }
            if r.control(p, y + h, 0, 1, id("call-test"), "换成本题，重新开始", true) {
                return Act::Test;
            }
        }
        Act::Stay
    }
}

fn stamp(tick: u32) -> String {
    format!("{}.{:01}", tick / 10, tick % 10)
}

impl Station {
    fn trace(&mut self, p: &mut Pen, r: Box2, note: Option<&str>) -> Act {
        let Box2 { x, y, w, h, u } = r;
        let end = y + h;
        let mid = r.mid();
        let from = x + 10. * u;
        let width = w - 20. * u;
        let mut a = Act::Stay;
        let top = y + 44. * u;
        let bottom = end - 93. * u;
        let center = (top + bottom) * 0.5;
        let step = SPAN / 200.;
        let left = p.pill(
            id("call-minus"),
            x,
            end - 43. * u,
            48. * u,
            43. * u,
            "−",
            false,
        ) || p.touch.struck(Key::Left);
        let right = p.pill(
            id("call-plus"),
            x + w - 48. * u,
            end - 43. * u,
            48. * u,
            43. * u,
            "＋",
            false,
        ) || p.touch.struck(Key::Right);
        let old = self.dial.near();
        let q = p.press(id("call-curve"), x, top - 6. * u, w, bottom - top + 26. * u);
        if q.down || q.fresh && q.clicked {
            self.dial.tune(f64::from((q.at[0] - from) / width) * SPAN);
        }
        if left || right {
            self.dial
                .tune(self.dial.time() + if left { -step } else { step })
        }
        let d = &self.dial;
        let t = d.time();
        if old != d.near() && d.near().is_some() {
            p.play(Kind::Glass, 0.40, 1.25)
        }
        let hot = d.near().is_some();
        let ink = if hot { ICE } else { IVORY };
        let message = if hot {
            "已靠近交点，点「记下」精确对时。"
        } else if d.marked() != 0 {
            "再找另一处四条线一起过零的时刻。"
        } else {
            "拖动下方曲线，找四条线一起过零的时刻。"
        };
        if p.pill(
            id("call-hint"),
            x + w - 58. * u,
            y,
            58. * u,
            34. * u,
            "提示",
            false,
        ) {
            a = Act::Hint
        }
        let time = format!("发射  {:.2} 毫秒", t * d.wave.ms);
        p.text(x, y + 22. * u, 15.7 * u, &time, Align::Left, of(ink, 1.));
        let diff = format!("差 {:.2}", d.wave.worst(t));
        let px = 12. * u;
        let space = w - 72. * u - p.width(&time, 15.7 * u);
        if p.width(&diff, px) < space {
            p.text(
                x + w - 70. * u,
                y + 22. * u,
                px,
                &diff,
                Align::Right,
                of(BRASS, 1.),
            );
        }
        let scale = (bottom - top) * 0.47;
        let at = |t: f64| from + width * (t / SPAN) as f32;
        let v = |e: f64| center - scale * (e / (0.55 + e.abs())) as f32;
        p.ui.rect(
            x,
            top - 3. * u,
            w,
            bottom - top + 22. * u,
            10. * u,
            of(INK, 0.54),
        );
        for i in 0..=20 {
            let a = at(i as f64 * SPAN / 20.);
            let n = if i % 5 == 0 { 7. } else { 2. };
            p.ui.line(a, center - n * u, a, center + n * u, 1., of(IVORY, 0.36));
        }
        p.ui.line(from, center, from + width, center, 1. * u, of(IVORY, 0.63));
        let mut prev = d.wave.offsets(0.);
        let segments = (width / 3.).clamp(54., 148.) as usize;
        let mut last = from;
        for i in 1..=segments {
            let t = i as f64 * SPAN / segments as f64;
            let x = at(t);
            let e = d.wave.offsets(t);
            for j in 0..4 {
                p.ui.line(last, v(prev[j]), x, v(e[j]), 1.24 * u, of(INKS[j], 0.80))
            }
            prev = e;
            last = x;
        }
        for (i, ev) in d.wave.roots.iter().enumerate() {
            if d.marked() & (1 << i) != 0 {
                let a = at(ev.time);
                p.ui.ring(a, center, 6.5 * u, 1.5 * u, of(BRASS, 1.));
                p.ui.line(a, top, a, bottom, 1.2 * u, of(BRASS, 0.6));
            }
        }
        p.ui.line(at(t), top, at(t), bottom, 1.6 * u, of(ink, 0.95));
        for (i, e) in d.wave.offsets(t).iter().enumerate() {
            p.ui.disc(at(t), v(*e), 2.8 * u, of(INKS[i], 1.));
        }
        p.ui.disc(at(t), bottom, 4.5 * u, of(ink, 1.));
        for (j, txt) in [
            "0".into(),
            "发信刻度 · 毫秒".into(),
            format!("{:.1}", SPAN * d.wave.ms),
        ]
        .iter()
        .enumerate()
        {
            p.text(
                [from, mid, from + width][j],
                bottom + 14. * u,
                10.5 * u,
                txt,
                [Align::Left, Align::Center, Align::Right][j],
                of(IVORY, 0.73),
            );
        }
        r.line(
            p,
            end - 54. * u,
            13.5,
            note.unwrap_or(message),
            if note.is_some() { BRASS } else { ink },
        );
        let count = d.marked().count_ones();
        if p.pill(
            id("call-mark"),
            x + 57. * u,
            end - 43. * u,
            w - 114. * u,
            43. * u,
            &format!("记下  {count}/2"),
            hot,
        ) || p.touch.struck(Key::Enter)
        {
            a = Act::Mark
        }
        a
    }
    fn listen(&self, p: &mut Pen, r: Box2, note: Option<&str>) -> Act {
        let Box2 { x, y, w, h, u } = r;
        let d = &self.dial;
        let wave = d.wave;
        let i = d.post();
        let guess = wave.predictions(i).unwrap();
        let read = wave.posts[i].tick;
        let mut a = Act::Stay;
        if p.pill(
            id("call-hint"),
            x + w - 58. * u,
            y,
            58. * u,
            34. * u,
            "提示",
            false,
        ) {
            a = Act::Hint
        }
        p.text(
            x,
            y + 23. * u,
            16.7 * u,
            &format!("实录  {} 毫秒", stamp(read)),
            Align::Left,
            of(IVORY, 1.),
        );
        if let Some(k) = p.choice(
            id("call-post"),
            x,
            y + 43. * u,
            w,
            38. * u,
            &["1", "2", "3", "4", "5"],
            i,
        ) {
            a = Act::Post(k)
        }
        let color = if note.is_some() { BRASS } else { IVORY };
        let text = if guess[0] == guess[1] {
            "两城预报相同。请换一座听站。"
        } else {
            "谁的预报对得上这座听站的实录？"
        };
        let row = y + 81. * u + (h - 161. * u) * 0.42;
        for (j, g) in guess.iter().enumerate() {
            let mid = x + w * (0.25 + j as f32 * 0.50);
            p.text(
                mid,
                row,
                13. * u,
                &format!("{} 预报", self.pair.names[j]),
                Align::Center,
                of([BRASS, ICE][j], 0.91),
            );
            p.text(
                mid,
                row + 25. * u,
                21. * u,
                &stamp(*g),
                Align::Center,
                of(IVORY, 1.),
            );
            if r.control(
                p,
                y + h,
                j,
                2,
                nth(id("call-pick"), j),
                &format!("选{}", self.pair.names[j]),
                false,
            ) {
                a = Act::Pick(j)
            }
        }
        r.line(p, y + h - 55. * u, 13.8, note.unwrap_or(text), color);
        a
    }
    fn arrived(&self, p: &mut Pen, r: Box2, i: usize) -> Act {
        let Box2 { y, h, u, .. } = r;
        let g = self.dial.wave;
        let t = g.roots[i].time * g.ms;
        let s = stamp(g.posts[self.dial.post()].tick);
        r.line(
            p,
            y + h * 0.12,
            22.,
            &format!("{}  ·  已定位", self.pair.names[i]),
            ICE,
        );
        r.line(
            p,
            y + h * 0.27,
            14.5,
            &format!(
                "第 {} 年  ·  「请来广场」",
                self.pair.cities[i].decade * inf_life::folk::STEP as usize
            ),
            IVORY,
        );
        r.line(
            p,
            y + h * 0.39,
            13.4,
            &format!(
                "{t:.2} 毫秒发出，听站 {} 在 {s} 毫秒收到",
                self.dial.post() + 1
            ),
            BRASS,
        );
        let end = y + h;
        let n = if self.delivered { 3 } else { 2 };
        if r.control(
            p,
            end - 52. * u,
            0,
            n,
            id("call-land"),
            "前往广场",
            !self.delivered,
        ) {
            return Act::Go;
        }
        let label = if self.delivered {
            "再送一次"
        } else {
            "折返增重"
        };
        if r.control(
            p,
            end - 52. * u,
            1,
            n,
            id("call-bridge"),
            label,
            !self.delivered,
        ) {
            return Act::Bridge;
        }
        if self.delivered && r.control(p, end - 52. * u, 2, n, id("call-seal"), "四维翻印", true)
        {
            return Act::Seal;
        }
        if r.control(p, end, 0, 2, id("call-write"), "我要出题", false) {
            return Act::Compose;
        }
        if r.control(p, end, 1, 2, id("call-next"), "下一封", false) {
            return Act::Next;
        }
        Act::Stay
    }
}
