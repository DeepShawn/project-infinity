use super::{Act, NAMES, PLACES, Workshop, paint};
use crate::app::{
    pen::*,
    touch::{Key, id, nth},
};
use inf_renderer::Align;

#[derive(Clone, Copy)]
pub(super) struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub u: f32,
}
impl Rect {
    fn line(self, p: &mut Pen, y: f32, px: f32, colour: [f32; 3], s: &str) {
        let size = px * self.u;
        let size = size * (self.w / p.width(s, size).max(1.)).min(1.);
        p.text(
            self.x + 0.5 * self.w,
            self.y + y * self.u,
            size,
            s,
            Align::Center,
            of(colour, 0.96),
        );
    }
    fn key(
        self,
        p: &mut Pen,
        row: usize,
        i: usize,
        n: usize,
        key: u64,
        s: &str,
        gold: bool,
    ) -> bool {
        let gap = 7. * self.u;
        let dx = (self.w + gap) / n as f32;
        let y = self.y + self.h - (43. + (2 - row) as f32 * 50.) * self.u;
        p.pill(
            key,
            self.x + i as f32 * dx,
            y,
            dx - gap,
            43. * self.u,
            s,
            gold,
        )
    }
}
impl Workshop {
    pub(super) fn panel(&mut self, p: &mut Pen) -> Act {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let wide = w >= 1.18 * h && w > 460. * p.u;
        let u = p.u.min(w / 274.).min(h / if wide { 293. } else { 447. });
        let edit = self.edit.is_some();
        let s = self.puzzle();
        let mut act = Act::Stay;
        paint::ground(p);
        let head = Rect {
            x: l,
            y: t,
            w,
            h,
            u,
        };
        let title = if edit {
            "制作印模".into()
        } else {
            format!("四维翻印 · {}", PLACES[s.site()])
        };
        head.line(p, 35., 19., IVORY, &title);
        if p.orb(
            id("back"),
            l + 28. * u,
            t + 28. * u,
            18. * u,
            Icon::Back,
            0.,
        )
        .clicked
            || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            act = Act::Back;
        }
        let action = if edit { "返回" } else { "出题" };
        if p.pill(
            id("hand-edit"),
            l + w - 66. * u,
            t + 10. * u,
            56. * u,
            35. * u,
            action,
            edit,
        ) {
            act = if edit { Act::Back } else { Act::Edit }
        }
        let top = t + 56. * u;
        let end = t + h - 13. * u;
        let gap = 14. * u;
        let pad = 220. * u;
        let ww = if wide {
            (0.45 * w).clamp(240. * u, 392. * u)
        } else {
            (w - 2. * gap).min(454. * u)
        };
        let tools = Rect {
            x: if wide {
                l + w - gap - ww
            } else {
                l + 0.5 * (w - ww)
            },
            y: if wide {
                (top + end - pad) * 0.5
            } else {
                end - pad
            },
            w: ww,
            h: pad,
            u,
        };
        let scene = Rect {
            x: l,
            y: top,
            w: if wide { w - ww - 2. * gap } else { w },
            h: if wide { end - top } else { tools.y - top },
            u,
        };
        self.stage(p, scene);
        if act != Act::Stay {
            return act;
        }
        if edit {
            return self.editing(p, tools);
        }
        let solved = self.desk.solved() && self.flight.is_none();
        let status = if let Some(f) = self.flight {
            format!("{}    {:.0}°", NAMES[f.a], 90. * f.fraction())
        } else if solved {
            format!("三珠归位    ·    {} 步合印", self.desk.steps())
        } else {
            let hand = match self.desk.frame().hand() {
                1 => "正面",
                -1 => "镜面",
                _ => "侧入 W",
            };
            format!(
                "{hand}    ·    合 {} / 3    ·    已转 {} 步",
                self.desk.matched(),
                self.desk.steps()
            )
        };
        tools.line(p, 22., 17., if solved { BRASS } else { IVORY }, &status);
        let hint = if solved {
            "镜面已合，再试试别的印台"
        } else if !self.note.is_empty() {
            &self.note
        } else if self.desk.frame().hand() == 0 {
            "右边的刻度是 W，让三珠回到中线"
        } else if s.site() == 0 {
            "把三颗实珠转进同色空环，试试 XW"
        } else {
            "转动实珠去合空环，途中避开白楔"
        };
        tools.line(
            p,
            52.,
            14.5,
            if self.collision.is_some() { RED } else { BRASS },
            hint,
        );
        if solved {
            let label = format!("下一台 · {}", PLACES[(s.site() + 1) % 3]);
            if tools.key(p, 0, 0, 1, id("hand-next"), &label, true) {
                return Act::Next;
            }
            if tools.key(p, 1, 0, 2, id("hand-undo"), "撤销", false) {
                return Act::Undo;
            }
            if tools.key(p, 1, 1, 2, id("hand-reset"), "重试", false) {
                return Act::Reset;
            }
            if tools.key(p, 2, 0, 1, id("hand-exit"), "收起印台", false) {
                return Act::Back;
            }
            return Act::Stay;
        }
        for (a, name) in NAMES.iter().enumerate() {
            let lit = self.tip == Some(a)
                || self.queue == Some(a)
                || self.flight.is_some_and(|f| f.a == a);
            if tools.key(p, a % 2, a / 2, 3, nth(id("hand-turn"), a), name, lit) {
                return Act::Move(a);
            }
        }
        for (i, (key, s, a)) in [
            ("hand-undo", "撤销", Act::Undo),
            ("hand-hint", "提示", Act::Hint),
            ("hand-reset", "重试", Act::Reset),
        ]
        .into_iter()
        .enumerate()
        {
            if tools.key(p, 2, i, 3, id(key), s, false) {
                return a;
            }
        }
        Act::Stay
    }
    fn editing(&self, p: &mut Pen, r: Rect) -> Act {
        let s = self.puzzle();
        let k = Self::mould(s);
        r.line(
            p,
            22.,
            17.,
            IVORY,
            &format!("{}    ·    印模 {:02} / 24", PLACES[s.site()], k + 1),
        );
        r.line(
            p,
            52.,
            14.,
            BRASS,
            if self.note.is_empty() {
                "预览镜面。朋友会拿到未转动的印。"
            } else {
                &self.note
            },
        );
        for (i, title) in PLACES.into_iter().enumerate() {
            if r.key(p, 0, i, 3, nth(id("hand-place"), i), title, i == s.site()) {
                return Act::Place(i);
            }
        }
        if r.key(p, 1, 0, 3, id("hand-prev"), "上一模", false) {
            return Act::Mould(false);
        }
        if r.key(p, 1, 1, 3, id("hand-next-mould"), "下一模", false) {
            return Act::Mould(true);
        }
        if r.key(p, 1, 2, 3, id("hand-try"), "试做", true) {
            return Act::Try;
        }
        if r.key(p, 2, 0, 3, id("hand-copy"), "复制码", false) {
            return Act::Copy;
        }
        if r.key(p, 2, 1, 3, id("hand-file"), "导出", false) {
            return Act::File;
        }
        if r.key(p, 2, 2, 3, id("hand-share"), "分享", false) {
            return Act::Share;
        }
        Act::Stay
    }
}
