use super::*;
use std::f32::consts::{FRAC_PI_2, TAU};

pub(super) fn wheel(p: &mut Pen, r: &Readout, x: f32, y: f32, size: f32) {
    let q = r.score;
    let c = r.c;
    let n = q.measure as u64;
    let f = size / 126.;
    let angle = |b: f32| TAU * b / n as f32 - FRAC_PI_2;
    let point = |a: f32, r: f32| (x + a.cos() * r, y + a.sin() * r);
    let hand =
        angle((r.beat() % n) as f32 + (c.elapsed() % q.ticks as u64) as f32 / q.ticks as f32);
    let alignment = angle(q.target as f32);
    let (sx, sy) = point(alignment, size);
    let (ex, ey) = point(alignment, size * 0.29);
    p.ui.glow(x, y, size * 1.23, of(BLUE, 0.085));
    p.ui.disc(x, y, size * 0.96, of(INK, 0.78));
    p.ui.ring(x, y, size * 0.945, 0.8, of(BRASS, 0.28));
    p.ui.line(sx, sy, ex, ey, 8. * f, of(BRASS, 0.12));
    p.ui.line(sx, sy, ex, ey, 1.2 * f, of(BRASS, 0.83));
    p.ui.glow(sx, sy, 14. * f, of(BRASS, 0.85));
    p.icon(Icon::Star, sx, sy, 8. * f, of(BRASS, 1.));
    for b in 0..n {
        if b == u64::from(q.target) {
            continue;
        }
        let a = angle(b as f32);
        let (a1, b1) = point(a, size * 0.946);
        let (a2, b2) = point(a, size * (if b % 3 == 0 { 1.004 } else { 0.984 }));
        p.ui.line(
            a1,
            b1,
            a2,
            b2,
            1.1 * f,
            of(IVORY, if b % 3 == 0 { 0.69 } else { 0.38 }),
        );
    }
    // Dots show the future returns over one revolution. The hand and
    // aperture use the same integer coordinate as the chamber signals.
    for (i, _) in q.periods.iter().enumerate() {
        let color = PALETTE[i];
        let radius = size * (0.80 - i as f32 * (0.47 / q.periods.len() as f32));
        p.ui.ring(x, y, radius, f.max(0.7), of(color, 0.39));
        let live = r.signals & (1 << i) != 0;
        let (a, b) = point(hand, radius);
        p.ui.arc(
            x,
            y,
            radius,
            2.2 * f,
            hand - 0.36,
            hand,
            of(color, if live { 1. } else { 0.36 }),
        );
        for t in r.beat()..r.beat() + n {
            let at = angle((t % n) as f32);
            let (a, b) = point(at, radius);
            if c.rings(q, i, t) {
                p.ui.glow(a, b, 10. * f, of(color, 0.57));
                p.ui.disc(a, b, 3.2 * f, of(color, 1.));
                if t % n == q.target as u64 {
                    p.ui.ring(a, b, 5.35 * f, 1.3 * f, of(BRASS, 1.))
                }
            } else if n <= 24 {
                p.ui.disc(a, b, 1.14 * f, of(color, 0.42));
            }
        }
        p.ui.ring(a, b, 5. * f, 1.2 * f, of(color, 0.95));
        if live {
            p.ui.glow(a, b, 13. * f, of(color, 0.94))
        }
    }
    let (a, b) = point(hand, size * 0.29);
    let (cx, cy) = point(hand, size * 0.95);
    p.ui.line(a, b, cx, cy, 1. * f, of(IVORY, 0.76));
    p.ui.disc(cx, cy, 3.1 * f, of(IVORY, 1.));
    p.ui.ring(x, y, size * 0.28, 0.8, of(IVORY, 0.26));
    label(
        p,
        x,
        y - 6. * f,
        size * 0.5,
        25. * f,
        &format!("{:02}", r.beat() % n),
        IVORY,
    );
    label(
        p,
        x,
        y + 15. * f,
        size * 0.48,
        11. * f,
        &format!("共 {} 拍", q.measure),
        BRASS,
    );
}
