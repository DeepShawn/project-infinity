use super::{
    Act, Desk, LESSONS, Mode, Panel,
    draw::{Band, GREEN, label},
};
use crate::app::{
    pen::*,
    touch::{id, nth},
};
use crate::axiom::rule::Clause;
use inf_renderer::Align::Left;

impl Desk {
    pub(super) fn sheet(&self, p: &mut Pen, pad: Band, u: f32) -> Act {
        let u = u.min((pad.h - 12.) / 338.).min((pad.w - 12.) / 292.);
        let w = (pad.w - 16. * u).min(444. * u);
        let h = (pad.h - 16. * u).min(430. * u);
        let y = pad.y + (pad.h - h) * 0.5;
        let mx = pad.x + pad.w * 0.5;
        p.panel(mx - w * 0.5, y, w, h);
        let x = mx - w * 0.5 + 14. * u;
        let span = w - 28. * u;
        let gap = 8. * u;
        let half = (span - gap) * 0.5;
        let right = mx + 0.5 * gap;
        let button = 40. * u;
        let baseline = y + h - 53. * u;
        let mut act = Act::None;
        let title = match self.panel {
            Panel::Help => "读一张世界校样",
            Panel::Edit => "写下一个猜想",
            Panel::Mail => {
                if self.sending.is_some_and(|n| n.witness.is_some()) {
                    "寄出反例"
                } else {
                    "寄出猜想"
                }
            }
            Panel::Result => {
                if self.board.live() == Some(false) {
                    "反例成立"
                } else {
                    "49 格全部符合"
                }
            }
            Panel::Desk => return act,
        };
        label(p, mx, y + 29. * u, span, 20. * u, title, IVORY);
        match self.panel {
            Panel::Edit => {
                let lines = if self.editing.b.is_some() { 2. } else { 1. };
                let height = baseline - y - 61. * u;
                let cy = y + 54. * u;
                let mut candidate = self.editing;
                clause(
                    p,
                    Band {
                        x,
                        y: cy,
                        w: span,
                        h: 0.29 * height,
                    },
                    u,
                    0,
                    &mut candidate.a,
                );
                let sy = cy + height * 0.305;
                let text = match candidate.b {
                    None => "增加条件",
                    Some((true, _)) => "且 · 两项都要符合",
                    Some((false, _)) => "或 · 至少一项符合",
                };
                if p.pill(id("proof-join"), x, sy, span, button, text, lines > 1.) {
                    candidate.cycle();
                }
                if let Some((_, c)) = &mut candidate.b {
                    clause(
                        p,
                        Band {
                            x,
                            y: sy + button + gap,
                            w: span,
                            h: height * 0.29,
                        },
                        u,
                        1,
                        c,
                    );
                } else {
                    label(
                        p,
                        mx,
                        cy + height * 0.61,
                        span,
                        13. * u,
                        "单句 · 也可用「且」「或」连接两句",
                        IVORY,
                    );
                }
                label(
                    p,
                    mx,
                    baseline - 36. * u,
                    span,
                    12. * u,
                    "律文以千分之一 AU 及颗数为单位",
                    GREEN,
                );
                let law = candidate.law();
                let expression = law
                    .split_once("返回 ")
                    .map_or(&law[..], |q| q.1.trim_end_matches(" }"));
                label(
                    p,
                    mx,
                    baseline - 15. * u,
                    span,
                    13. * u,
                    &format!("返回 {expression}"),
                    BRASS,
                );
                if candidate != self.editing {
                    act = Act::Change(candidate);
                }
                if p.pill(
                    id("proof-apply"),
                    right,
                    baseline,
                    half,
                    button,
                    "采用猜想",
                    true,
                ) {
                    act = Act::Apply
                }
            }
            Panel::Help => {
                let first = match self.board.mode {
                    Mode::Lesson(i) => LESSONS[i].story,
                    Mode::Guest(_) => {
                        "来信只写了条件。轨道和判词由你手中的引擎重算。点核对可以把反例寄回。"
                    }
                    Mode::Author => {
                        "改写一条关于所有格子的猜想。可以先测全表，再改条件，用原来的读数试验新猜想。"
                    }
                };
                let notes = [
                    first,
                    "一年分成 240 步。拖动星图回看。虚线是界限，实线是轨道。最远量一年内，末径只量年末。",
                    "最近指两颗星间的最小采样距离，余星是最后的星数。距离按千分之一 AU 取整。",
                    "在全表中点选。圈表示符合，叉是反例，点是未测。结论只适用于这 49 格的采样。",
                ];
                for (i, text) in notes.iter().enumerate() {
                    let yy = y + 61. * u + i as f32 * ((baseline - y - 52. * u) / 4.);
                    p.text(
                        x,
                        yy,
                        13. * u,
                        &format!("0{}", i + 1),
                        Left,
                        of(BRASS, 0.92),
                    );
                    p.para(
                        x + 23. * u,
                        yy,
                        span - 23. * u,
                        12.5 * u,
                        1.29,
                        text,
                        Left,
                        of(IVORY, 0.93),
                    );
                }
            }
            Panel::Result => {
                let proof = self.board.live() == Some(false);
                let q = self.board.point();
                let c = self.board.claim();
                let width = span - 4. * u;
                let area = baseline - y - 56. * u;
                label(
                    p,
                    mx,
                    y + area * 0.23 + 31. * u,
                    width,
                    14.5 * u,
                    &format!("引力 {}%    ·    初速 {}%", q.gravity(), q.speed()),
                    GREEN,
                );
                if let Some(f) = self.board.flight.facts() {
                    for (i, part) in [Some(c.a), c.b.map(|(_, v)| v)]
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        let measured = part.measure.show(part.measure.read(f));
                        let yy = y + area * (0.4 + i as f32 * 0.15) + 30. * u;
                        label(
                            p,
                            mx,
                            yy,
                            width,
                            14. * u,
                            &format!("{}    实测 {}", part.label(), measured),
                            IVORY,
                        );
                    }
                }
                let note = if proof {
                    "回信只带条件，收信人会独立复算。"
                } else {
                    "不能据此推断其他初值或采样间的状态。"
                };
                label(
                    p,
                    mx,
                    y + area * 0.72 + 31. * u,
                    width,
                    12.5 * u,
                    note,
                    BRASS,
                );
                let lesson = matches!(self.board.mode, Mode::Lesson(_));
                if p.pill(
                    id("proof-reply"),
                    x,
                    baseline - button - gap,
                    if lesson { half } else { span },
                    button,
                    if proof {
                        "寄这条反例"
                    } else {
                        "邀请别人复测"
                    },
                    true,
                ) {
                    act = Act::Mail(proof)
                }
                if lesson
                    && p.pill(
                        id("proof-next"),
                        right,
                        baseline,
                        half,
                        button,
                        if self.station && self.board.mode == Mode::Lesson(0) {
                            "回到星路"
                        } else {
                            "下一题"
                        },
                        true,
                    )
                {
                    act = Act::Next
                }
                if p.pill(
                    id("proof-open"),
                    right,
                    if lesson { baseline - button - gap } else { baseline },
                    half,
                    button,
                    "放入沙盒",
                    false,
                ) {
                    act = Act::Open
                }
            }
            Panel::Mail => {
                let Some(n) = self.sending else {
                    return Act::Back;
                };
                let info = if let Some(k) = n.witness {
                    format!("引力 {}%  ·  初速 {}%", k.gravity(), k.speed())
                } else {
                    "收信人从中心格开始试验".into()
                };
                label(p, mx, y + 66. * u, span, 15. * u, &info, GREEN);
                label(
                    p,
                    mx,
                    y + 94. * u,
                    span,
                    13. * u,
                    &format!("{} 字节 · 不含轨道或结论", n.save().encode().len()),
                    IVORY,
                );
                label(
                    p,
                    mx,
                    y + 124. * u,
                    span,
                    12. * u,
                    &n.save().to_code(),
                    BRASS,
                );
                if self.message.1 > 0. {
                    label(
                        p,
                        mx,
                        baseline - button * 2. - gap * 3. - 16. * u,
                        span,
                        13. * u,
                        &self.message.0,
                        GREEN,
                    )
                }
                if p.pill(
                    id("proof-file"),
                    x,
                    baseline - 2. * (button + gap),
                    span,
                    button,
                    "存为文件",
                    true,
                ) {
                    act = Act::File
                }
                if p.pill(
                    id("proof-copy"),
                    x,
                    baseline - button - gap,
                    half,
                    button,
                    "复制题码",
                    false,
                ) {
                    act = Act::Copy
                }
                if p.pill(
                    id("proof-link"),
                    right,
                    baseline - button - gap,
                    half,
                    button,
                    "分享链接",
                    false,
                ) {
                    act = Act::Link
                }
            }
            Panel::Desk => (),
        }
        let wide = matches!(self.panel, Panel::Help | Panel::Mail);
        if p.pill(
            id("proof-close"),
            x,
            baseline,
            if wide { span } else { half },
            button,
            if self.panel == Panel::Edit {
                "取消"
            } else {
                "返回"
            },
            false,
        ) {
            act = Act::Back
        }
        act
    }
}

fn clause(p: &mut Pen, pad: Band, u: f32, index: usize, c: &mut Clause) {
    let Band { x, y, w, h } = pad;
    let cell = (w * 0.226).min(75. * u);
    let size = 40. * u;
    let cy = y + 20. * u;
    let v = |s| nth(id(s), index);
    if p.pill(v("proof-metric"), x, y, cell, size, c.measure.name(), false) {
        c.next()
    }
    if p.pill(
        v("proof-compare"),
        x + cell + 5. * u,
        y,
        size,
        size,
        c.symbol(),
        false,
    ) {
        c.lower = !c.lower
    }
    let a = x + cell + size + 12. * u;
    let b = x + w;
    if p.orb(
        v("proof-less"),
        a + size * 0.5,
        cy,
        size * 0.43,
        Icon::Minus,
        0.,
    )
    .clicked
    {
        c.add(-1)
    }
    if p.orb(
        v("proof-more"),
        b - size * 0.5,
        cy,
        size * 0.43,
        Icon::Plus,
        0.,
    )
    .clicked
    {
        c.add(1)
    }
    label(
        p,
        (a + b) * 0.5,
        cy,
        b - a - 2. * size,
        14. * u,
        &c.measure.show(c.value()),
        BRASS,
    );
    label(
        p,
        x + w * 0.5,
        y + 0.5 * (size + h),
        w,
        12. * u,
        &format!("{} · {}", c.measure.explain(), c.measure.unit()),
        IVORY,
    );
}
