//! A rectified finder before the shot and a rotatable reconstruction
//! afterwards. Projection and hit testing share the same photo plates.
use super::draw::{Field, INKS};
use crate::{
    app::pen::*,
    meridian::{
        Sighting, Survey,
        sky::{Plate, au, camera},
    },
};
use std::f32::consts::TAU;
type Paint = [f32; 3];
fn light(p: &mut Pen, x: f32, y: f32, r: f32, c: Paint, k: f32) {
    p.ui.glow(x, y, r * 5., of(c, k * 0.4));
    p.ui.disc(x, y, r, of(c, k));
    if r >= 1.5 {
        p.ui.disc(x, y, 0.43 * r, of(IVORY, k));
    }
}
pub(super) fn sky(p: &mut Pen, f: Field, t: f32, u: f32) {
    let [x, y, r] = f.lens();
    p.ui.glow(x, y, r * 1.4, [0.05, 0.19, 0.32, 0.49]);
    for i in 1..=99 {
        let a = (i as f32 * 0.754_877_7).fract();
        let b = (i as f32 * 0.569_840_3).fract();
        let k = 0.11 + 0.28 * ((i % 5) as f32 / 4.) + 0.06 * (i as f32 + t).sin();
        p.ui.disc(
            f.x + a * f.w,
            f.y + b * f.h,
            if i % 9 == 0 { u } else { 0.6 * u },
            of(BLUE, k),
        );
    }
    for (q, k) in [(0.33, 0.10), (0.66, 0.13), (0.97, 0.3), (1., 0.2)] {
        p.ui.ring(x, y, q * r, 0.83 * u, of(BLUE, k));
    }
    for i in 0..96 {
        let (s, c) = (i as f32 * TAU / 96.).sin_cos();
        let (n, w, a) = if i % 8 == 0 {
            (8., 1.4, 0.69)
        } else {
            (2.8, 0.85, 0.35)
        };
        p.ui.line(
            x + c * (r - n * u),
            y + s * (r - n * u),
            x + c * r,
            y + s * r,
            w * u,
            of(BRASS, a),
        );
    }
}
pub(super) fn glass(p: &mut Pen, f: Field, c: Paint, plate: &Plate, focus: u8, u: f32) {
    let [x, y, r] = f.lens();
    let [a, b] = plate.b.map(|q| q as f32);
    let d = (r - 7. * u) * 0.97;
    let hit = plate.candidate(focus);
    p.ui.line(
        x - a * d,
        y + b * d,
        x + a * d,
        y - b * d,
        u,
        of(c, if hit { 0.41 } else { 0.22 }),
    );
    light(p, x + a * d, y - b * d, 2.6 * u, c, 0.92);
    for &dot in &plate.dots {
        let [along, across] = plate.residual(focus, dot).map(|q| q as f32);
        let w = r / 48.;
        let [dx, dy] = [(along * a - across * b) * w, (along * b + across * a) * w];
        let m = (dx * dx + dy * dy).sqrt() / r;
        if m > 0.95 {
            continue;
        }
        let t = 1. - smooth((m - 0.7) / 0.26);
        if across.abs() < 0.18 {
            light(p, x + dx, y - dy, (2.1 + 0.54 * (1. - m)) * u, c, t);
        } else {
            p.ui.disc(x + dx, y - dy, u, of(c, t * 0.36));
        }
    }
}
pub(super) fn finder(p: &mut Pen, f: Field, scope: &Survey, k: u8, u: f32, flash: f32) {
    let [x, y, _] = f.lens();
    glass(p, f, BRASS, &scope.origin, k, u);
    for (j, &ink) in INKS.iter().enumerate() {
        if let Some(q) = scope.plate(j) {
            glass(p, f, ink, q, k, u);
        }
    }
    let n = scope.matches(k);
    let radius = 10. * u;
    for i in 0..4 {
        let a = i as f32 * TAU / 4.;
        let (s, c) = a.sin_cos();
        p.ui.line(
            x + c * radius * 0.62,
            y + s * radius * 0.62,
            x + c * radius * 1.76,
            y + s * radius * 1.76,
            u,
            of(IVORY, 0.69),
        );
    }
    p.ui.ring(x, y, radius, u, of(IVORY, 0.74));
    if n > 0 {
        p.ui.glow(
            x,
            y,
            (23. + flash * 28.) * u,
            of(IVORY, (0.23 * n as f32).min(0.88)),
        );
        light(p, x, y, 3.2 * u, IVORY, 1.);
    }
}
pub(super) fn side(
    p: &mut Pen,
    f: Field,
    scope: &Survey,
    print: &Sighting,
    yaw: f32,
    u: f32,
    flash: f32,
) {
    let [cx, cy, r] = f.lens();
    let (s, c) = yaw.sin_cos();
    let d = au(print.focus) as f32;
    // This is a transverse section with an explicit magnification,
    // just like a height profile on a map. All depths stay to scale.
    let depth = r * 1.41 / d;
    let width = r * 0.61;
    let tilt = (1.58 * depth / width).min(0.2);
    let project = |v: [f64; 3]| {
        let [x, y, z] = v.map(|v| v as f32);
        [
            cx + (x * c - y * s) * width,
            cy + (d * 0.5 - z) * depth + (x * s + y * c) * tilt * width,
        ]
    };
    let [ox, oy] = project([0.; 3]);
    let [tx, ty] = project([0., 0., f64::from(d)]);
    let front = project([0., 0., 4.]);
    p.ui.line(ox, oy, tx, ty, u, of(IVORY, 0.21));
    for (y, colour) in [(oy, BRASS), (front[1], BLUE)] {
        p.ui.arc_tilt(ox, y, width, u, 0., TAU - 0.001, tilt, 0., of(colour, 0.5));
        for i in 1..4 {
            let q = i as f32 * 0.25;
            p.ui.arc_tilt(
                ox,
                y,
                width * q,
                u * 0.75,
                0.,
                TAU - 0.001,
                tilt,
                0.,
                of(colour, 0.15),
            );
        }
        for i in 0..8 {
            let (dy, dx) = (TAU * i as f32 / 8.).sin_cos();
            p.ui.line(
                ox,
                y,
                ox + dx * width,
                y + dy * tilt * width,
                0.7 * u,
                of(colour, 0.24),
            );
        }
    }
    let [a, b] = print.eyes();
    // Mark the six foreground peaks whose sightlines initially appear
    // to lead to a solution. Identify them by reprojection, not index.
    let [bx, by] = camera(0);
    let [sx, sy] = project([bx, by, 0.]);
    for &source in &scope.sky.sources {
        if source[2] != 4. {
            continue;
        }
        let [x, y] = project(source);
        let [dx, dy] = [
            (source[0] - bx) * 1024. / source[2],
            (source[1] - by) * 1024. / source[2],
        ];
        let ship = (dx * by - dy * bx).abs() < 0.18;
        if ship {
            p.ui.line(sx, sy, x, y, 0.7 * u, of(BRASS, 0.49));
            let k = (oy - ty) * 0.41 / (sy - y).max(1.);
            let ex = x + (x - sx) * k;
            let ey = y + (y - sy) * k;
            p.ui.line2(x, y, ex, ey, 0.7 * u, of(BRASS, 0.59), of(BRASS, 0.));
        }
        light(
            p,
            x,
            y,
            if ship { 1.96 * u } else { 1.22 * u },
            if ship { BRASS } else { BLUE },
            if ship { 1. } else { 0.64 },
        );
    }
    for i in [0, a, b] {
        let [x, y] = camera(i);
        let [x, y] = project([x, y, 0.]);
        let color = if i == 0 {
            BRASS
        } else {
            INKS[(i - 1) / crate::meridian::sky::TIMES]
        };
        p.ui.line(x, y, tx, ty, 1.33 * u, of(color, 0.86));
        light(p, x, y, 2.8 * u, color, 1.);
        p.ui.ring(x, y, 5.8 * u, 0.9 * u, of(color, 0.8));
    }
    let k = (flash / 1.1).min(1.);
    p.ui.glow(tx, ty, (23. + 28. * k) * u, of(BRASS, 0.86));
    light(p, tx, ty, 4.2 * u, IVORY, 1.);
    p.ui.ring(tx, ty, 8. * u, u, of(BRASS, 0.95));
    p.ui.ring(tx, ty, (8. + 22. * (1. - k)) * u, u, of(IVORY, k));
    let left = cx - r * 0.73;
    let right = cx + r * 0.73;
    let font = (11.8 * u).min(0.103 * r);
    p.ui.line(left, ty, left, oy, 0.76 * u, of(IVORY, 0.31));
    for (y, name, ink) in [
        (ty, format!("{d:.2}"), BRASS),
        (front[1], "4".into(), BLUE),
        (oy, "0".into(), IVORY),
    ] {
        p.ui.line(left - 4. * u, y, left + 4. * u, y, u, of(ink, 0.86));
        p.text(
            left - 6. * u,
            y + font * 0.33,
            font,
            &name,
            inf_renderer::Align::Right,
            of(ink, 1.),
        );
    }
    if r > 70. * u {
        for (y, name, ink) in [
            (ty, "远星", BRASS),
            (front[1], "前景", BLUE),
            (oy, "镜位", IVORY),
        ] {
            p.text(
                right,
                y + font * 0.33,
                font,
                name,
                inf_renderer::Align::Left,
                of(ink, 0.93),
            );
        }
        p.text(
            cx,
            cy + r * 0.91,
            font,
            &format!("横向 ×{:.1}", width / depth),
            inf_renderer::Align::Center,
            of(IVORY, 0.86),
        );
    }
}
