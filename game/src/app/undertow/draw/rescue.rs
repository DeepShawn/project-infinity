//! Signed correlations share a horizontal scale. The translucent ticks
//! retain the original readings after subtraction, even for negative peaks.
use super::*;
use crate::undertow::duet::CALLS;

impl Harbour {
    fn bars(&self, p: &mut Pen, f: Box2, u: f32, a: &mut Act) {
        let (x, w) = (f.x, f.w);
        let mid = f.y + f.h * 0.5;
        let amp = f.h * 0.45;
        let dx = w / GRID as f32;
        let width = dx * 0.65;
        p.ui.rect(x, f.y, w, f.h, 6. * u, of(INK, 0.71));
        let after = self.scope.after();
        for i in 0..GRID {
            let cx = x + (i as f32 + 0.5) * dx;
            if i % 5 == 0 && i != 0 {
                let sx = cx - dx * 0.5;
                p.ui.line(sx, mid - amp, sx, mid + amp, 0.6 * u, of(SKY, 0.21));
            }
            let chosen = self.target == Some(i);
            let cut = after.is_some_and(|s| s.anchor == i);
            if chosen {
                p.ui.rect(cx - dx * 0.5, mid - amp, dx, amp * 2., u, of(SAND, 0.18));
            }
            if let Some(q) = self.scope.confidence(i) {
                let h = q as f32 * amp;
                let c = if self.scope.matches(i) {
                    WIN
                } else if chosen {
                    SAND
                } else if q < 0. {
                    [0.86, 0.52, 0.5]
                } else {
                    SKY
                };
                p.ui.rect(
                    cx - width * 0.5,
                    mid - h.max(0.),
                    width,
                    h.abs().max(0.65 * u),
                    u,
                    of(
                        c,
                        if chosen || self.scope.matches(i) {
                            1.
                        } else {
                            0.75
                        },
                    ),
                );
            }
            if let Some(old) = after.and_then(|s| s.original(i)) {
                let y = mid - old as f32 * amp;
                p.ui.line(
                    cx - dx * 0.43,
                    y,
                    cx + dx * 0.43,
                    y,
                    1.35 * u,
                    of(if cut { SAND } else { IVORY }, 0.84),
                );
                if cut {
                    p.ui.line(cx, y, cx, mid, 1.3 * u, of(SAND, 0.77));
                    p.ui.ring(cx, mid, dx * 0.35, 1.2 * u, of(SAND, 1.));
                }
            }
            if chosen {
                p.ui.disc(cx, mid + amp, 2. * u, of(SAND, 1.));
            }
        }
        p.ui.line(x, mid, x + w, mid, 0.68 * u, of(IVORY, 0.53));
        let drag = p.press(id("duet-bars"), x, f.y, w, f.h);
        if drag.down || drag.clicked {
            *a = Act::Point((((drag.at[0] - x) / dx) as usize).min(GRID - 1));
        }
    }
    pub(super) fn duo_panel(&self, p: &mut Pen, f: Box2, u: f32, r: Rescue, a: &mut Act) {
        let step = f.h / 6.;
        let (x, w) = (f.x, f.w);
        let row = |i: f32| f.y + (i + 0.5) * step;
        let bh = (step - 5. * u).min(42. * u);
        let top = |i: f32| row(i) - 0.5 * bh;
        let half = (w - 6. * u) * 0.5;
        let right = x + w - half;
        self.bars(
            p,
            Box2 {
                x,
                y: f.y + step + 2. * u,
                w,
                h: 2. * step - 4. * u,
            },
            u,
            a,
        );
        let after = self.scope.after();
        if r.landed {
            if let (Some(t), Some(i)) = (after, self.target)
                && let Some(fit) = t.fit(i)
            {
                f.label(
                    p,
                    row(3.),
                    15. * u,
                    &format!(
                        "{} 号与 {} 号获救  ·  振幅比 1 : {:.3}",
                        t.anchor + 1,
                        i + 1,
                        fit.second / fit.first
                    ),
                    WIN,
                );
            }
            f.label(
                p,
                row(4.),
                13. * u,
                &format!("{} 次消去     ·     本岸 {}/{}", r.cuts, r.round + 1, CALLS),
                IVORY,
            );
        } else {
            for (dir, key, mark) in [(-1, "duet-left", "−"), (1, "duet-right", "+")] {
                let left = if dir < 0 { x } else { x + w - 41. * u };
                if p.pill(id(key), left, top(3.), 41. * u, bh, mark, false) {
                    let j = self.target.map_or(if dir < 0 { GRID - 1 } else { 0 }, |i| {
                        (i as i32 + dir).rem_euclid(GRID as i32) as usize
                    });
                    *a = Act::Point(j);
                }
            }
            let msg = if !self.ready() {
                "正在倒放…".to_owned()
            } else if self.lost > 0. {
                "两声不吻合 · 换一座".to_owned()
            } else if let Some(t) = after {
                if self.scope.candidates() == 0 {
                    "无绿环 · 恢复原声再试".to_owned()
                } else if let Some(i) = self.target
                    && let (Some(old), Some(new)) = (t.original(i), self.scope.confidence(i))
                {
                    format!("{} 号  {old:+.3} → {new:+.3}", i + 1)
                } else {
                    "找到那座绿环灯塔".to_owned()
                }
            } else if let Some(i) = self.target {
                format!("已选 {} 号 · 消去它的回声", i + 1)
            } else {
                "滑动选塔 · 试试最高柱".to_owned()
            };
            Box2 {
                x: x + 46. * u,
                w: w - 92. * u,
                ..f
            }
            .label(
                p,
                row(3.),
                13. * u,
                &msg,
                if self.fit() { WIN } else { IVORY },
            );
            if let Some(t) = after {
                if p.pill(
                    id("duet-reset"),
                    x,
                    top(4.),
                    half,
                    bh,
                    "恢复原声",
                    self.ready() && self.scope.candidates() == 0,
                ) {
                    *a = Act::ResetCut;
                }
                if p.pill(
                    id("duet-confirm"),
                    right,
                    top(4.),
                    half,
                    bh,
                    "确认双灯",
                    self.fit(),
                ) {
                    *a = Act::Stamp
                }
                Box2 {
                    x: right,
                    w: half,
                    ..f
                }
                .label(
                    p,
                    row(5.),
                    12. * u,
                    &format!("消去 {} 号 · 余 {:.2}%", t.anchor + 1, t.remaining() * 100.),
                    SAND,
                );
            } else {
                if p.pill(
                    id("duet-cut"),
                    x,
                    top(4.),
                    w,
                    bh,
                    "消去所选灯塔",
                    self.target.is_some() && self.ready(),
                ) {
                    *a = Act::Stamp
                }
                Box2 {
                    x: right,
                    w: half,
                    ..f
                }
                .label(
                    p,
                    row(5.),
                    13. * u,
                    &format!("{} · {}/{}", NAMES[self.scope.stage()], r.round + 1, CALLS),
                    SKY,
                );
            }
        }
        if p.pill(id("duet-exit"), x, top(5.), half, bh, "回到单灯", false) {
            *a = Act::Back
        }
        if r.landed
            && p.pill(
                id("duet-next"),
                right,
                top(5.),
                half,
                bh,
                if r.round + 1 < CALLS {
                    "下一声"
                } else {
                    "再来一轮"
                },
                true,
            )
        {
            *a = Act::Both
        }
    }
}
