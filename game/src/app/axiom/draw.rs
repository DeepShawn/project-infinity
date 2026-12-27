//! Orbital field and enquiry panel. In landscape the controls occupy
//! the right side so a thumb on the plot never covers a reading.
use super::{Act, Desk, LESSONS, Measure, Mode, Panel};
use crate::app::{
    pen::*,
    touch::{id, nth},
};
use inf_renderer::Align::Center;

pub(super) const GREEN: [f32; 3] = [0.35, 0.86, 0.75];
#[derive(Copy, Clone)]
pub(super) struct Band {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub(super) fn label(p: &mut Pen, x: f32, y: f32, w: f32, size: f32, text: &str, col: [f32; 3]) {
    let px = size * (w / p.width(text, size).max(1.)).min(1.);
    p.text(x, y + px * 0.34, px, text, Center, of(col, 1.));
}
impl Desk {
    pub(super) fn draw(&self, p: &mut Pen) -> Act {
        let [left, t, right, b] = p.safe;
        let w = p.w - left - right;
        let h = p.h - t - b;
        let u = p.u.min(h / 318.).min(w / 300.);
        let mx = left + w * 0.5;
        let mut action = Act::None;
        p.ui.rect(0., 0., p.w, p.h, 0., [0.015, 0.029, 0.057, 1.]);
        if self.panel != Panel::Desk {
            return self.sheet(
                p,
                Band {
                    x: left,
                    y: t,
                    w,
                    h,
                },
                u,
            );
        }
        let title = match self.board.mode {
            Mode::Lesson(i) => format!("0{}   {}", i + 1, LESSONS[i].title),
            Mode::Author => "我的猜想".into(),
            Mode::Guest(n) => if n.witness.is_some() {
                "反例回信"
            } else {
                "收到猜想"
            }
            .into(),
        };
        label(p, mx, t + 19. * u, w - 152. * u, 18. * u, &title, IVORY);
        let source = match self.board.mode {
            Mode::Lesson(_) => format!("世界校样   ·   已解 {} / 3", self.book.completed()),
            _ => format!("世界校样   ·   已测 {} / 49", self.board.tested()),
        };
        label(p, mx, t + 39. * u, w - 144. * u, 11. * u, &source, GREEN);
        if p.orb(
            id("proof-back"),
            left + 30. * u,
            t + 26. * u,
            18. * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            action = Act::Back
        }
        if p.pill(
            id("proof-help"),
            left + w - 75. * u,
            t + 7. * u,
            64. * u,
            38. * u,
            "读图",
            false,
        ) {
            action = Act::Help
        }
        let top = t + 54. * u;
        let band = h - 64. * u;
        let tall = h >= 518. * u && h > w * 0.89;
        let (field, controls) = if tall {
            let width = (w - 28. * u).min(446. * u);
            let x = mx - width * 0.5;
            let rows = (band * 0.47).clamp(262. * u, 336. * u);
            let image = (band - rows - 8. * u).min(470. * u);
            let y = top + (band - image - rows - 8. * u) * 0.5;
            (
                Band {
                    x,
                    y,
                    w: width,
                    h: image,
                },
                Band {
                    x,
                    y: y + image + 8. * u,
                    w: width,
                    h: rows,
                },
            )
        } else {
            let total = (w - 24. * u).min(916. * u);
            let controls = (total * 0.514).max(218. * u).min(432. * u);
            let margin = mx - total * 0.5;
            let image = (total - controls - 12. * u).max(24. * u);
            let rows = band.min(345. * u);
            (
                Band {
                    x: margin,
                    y: top,
                    w: image,
                    h: band,
                },
                Band {
                    x: margin + image + 12. * u,
                    y: top + 0.5 * (band - rows),
                    w: controls,
                    h: rows,
                },
            )
        };
        self.field(p, field, u, &mut action);
        self.controls(p, controls, u, &mut action);
        action
    }
    fn controls(&self, p: &mut Pen, pad: Band, u: f32, action: &mut Act) {
        let Band { x, y, w, h } = pad;
        let gap = 7. * u;
        let k = (h / (290. * u)).clamp(0.85, 1.12);
        let button = (40. * u * k).max(33.);
        let row = button + gap;
        let mid = x + w * 0.5;
        let half = (w - gap) * 0.5;
        let third = (w - 2. * gap) / 3.;
        let b = &self.board;
        let author = b.mode == Mode::Author;
        let guest = matches!(b.mode, Mode::Guest(_));
        let edit_y = y + h - 2. * row + gap;
        let line_y = edit_y - 2. * row;
        let claim = b.claim();
        let ch = (line_y - y) * 0.48;
        let unit = if claim.b.is_some() { 0.92 } else { 1. };
        let text = if let Some((_, c)) = claim.b {
            format!("{} {} {}", claim.a.label(), claim.join(), c.label())
        } else {
            claim.a.label()
        };
        label(p, mid, y + ch * 0.30, w, 16. * u * unit, &text, BRASS);
        let readings = if let Some(f) = b.flight.facts() {
            let val = |m: Measure| format!("{} {}", m.name(), m.show(m.read(f)));
            if let Some((_, c)) = claim.b {
                format!("{}   ·   {}", val(claim.a.measure), val(c.measure))
            } else {
                format!(
                    "实际{} {}   ·   余星 {} 颗",
                    val(claim.a.measure),
                    claim.a.measure.unit(),
                    f.stars
                )
            }
        } else {
            format!("{} / 240 步", b.flight.tick())
        };
        let color = match b.live() {
            None => IVORY,
            Some(true) => GREEN,
            Some(false) => RED,
        };
        label(p, mid, y + ch * 0.82, w, 13. * u, &readings, color);
        let tip = self.status();
        label(p, mid, y + (line_y - y) * 0.774, w, 12.8 * u, &tip, IVORY);
        for i in 0..2 {
            let yy = line_y + row * i as f32;
            let v = b.point();
            let step = if i == 0 { v.index() % 7 } else { v.index() / 7 };
            let name = if i == 0 { "引力" } else { "初速" };
            let value = if i == 0 { v.gravity() } else { v.speed() };
            let end = yy + button * 0.5;
            let space = (button + 5. * u).max(39. * u);
            let range = (w - 2. * space - 78. * u).max(21. * u);
            let start = x + w - space - range;
            if p.orb(
                nth(id("proof-minus"), i),
                x + button * 0.5,
                end,
                button * 0.43,
                Icon::Minus,
                0.,
            )
            .clicked
            {
                *action = Act::Pick(v.shift(i, -1));
            }
            if p.orb(
                nth(id("proof-plus"), i),
                x + w - button * 0.5,
                end,
                button * 0.43,
                Icon::Plus,
                0.,
            )
            .clicked
            {
                *action = Act::Pick(v.shift(i, 1));
            }
            let col = if i == 0 { BLUE } else { GREEN };
            label(
                p,
                (x + space + start) * 0.5,
                end,
                start - x - space - 5. * u,
                13. * u,
                &format!("{name} {value}%"),
                col,
            );
            let q = p.press(
                nth(id("proof-value"), i),
                x + space,
                yy,
                w - 2. * space,
                button,
            );
            p.ui.line(start, end, start + range, end, 1.2, of(col, 0.54));
            for slot in 0..7 {
                let cx = start + range * slot as f32 / 6.;
                let active = slot == step;
                p.ui.disc(
                    cx,
                    end,
                    if active { 4.7 * u } else { 1.55 * u },
                    of(col, if active { 1. } else { 0.7 }),
                );
                if active {
                    p.ui.ring(cx, end, 7. * u, 1., of(col, 0.55));
                }
            }
            if (q.down || q.clicked) && q.at[0] >= start - 6. * u {
                let k = (((q.at[0] - start) / range).clamp(0., 1.) * 6.).round() as i32;
                *action = Act::Pick(v.shift(i, k - step as i32));
            }
        }
        let first = if self.map { "看轨道" } else { "看全表" };
        if p.pill(id("proof-map"), x, edit_y, third, button, first, self.map) {
            *action = Act::Map
        }
        if author || guest {
            let scan = if b.surveying() {
                "中止"
            } else if b.tested() < 49 {
                "测全表"
            } else if b.rejected() > 0 {
                "看反例"
            } else {
                "看结论"
            };
            if p.pill(
                id("proof-scan"),
                x + third + gap,
                edit_y,
                third,
                button,
                scan,
                b.surveying(),
            ) {
                *action = Act::Scan
            }
        } else if p.pill(
            id("proof-hint"),
            x + third + gap,
            edit_y,
            third,
            button,
            "线索",
            self.hint,
        ) {
            *action = Act::Hint
        }
        if self.cursor.is_some() && !self.map {
            if p.pill(
                id("proof-run"),
                x + w - third,
                edit_y,
                third,
                button,
                "继续回看",
                true,
            ) {
                *action = Act::Run
            }
        } else if p.pill(
            id("proof-open"),
            x + w - third,
            edit_y,
            third,
            button,
            "放入沙盒",
            false,
        ) {
            *action = Act::Open
        }
        let bottom = edit_y + row;
        if author {
            if p.pill(
                id("proof-mode"),
                x,
                bottom,
                third,
                button,
                "回到题集",
                false,
            ) {
                *action = Act::Switch
            }
            if p.pill(
                id("proof-edit"),
                x + third + gap,
                bottom,
                third,
                button,
                "改猜想",
                false,
            ) {
                *action = Act::Edit
            }
            if p.pill(
                id("proof-mail"),
                x + w - third,
                bottom,
                third,
                button,
                "寄出题",
                true,
            ) {
                *action = Act::Mail(false)
            }
        } else {
            if guest {
                if p.pill(id("proof-mail"), x, bottom, half, button, "转寄猜想", false) {
                    *action = Act::Mail(false)
                }
            } else if p.pill(id("proof-mode"), x, bottom, half, button, "我来出题", false) {
                *action = Act::Switch
            }
            if p.pill(
                id("proof-verify"),
                x + w - half,
                bottom,
                half,
                button,
                if guest {
                    "核对并回信"
                } else {
                    "提交反例"
                },
                true,
            ) {
                *action = Act::Verify
            }
        }
    }
}
