//! A wavefront is a three-sphere in the four-dimensional medium. Each ring
//! is its intersection with the two-plane containing the receiving station.
//! The dot on the direct ray travels in all four coordinates, independently
//! of whether a circular section exists yet.
use super::*;
use crate::postlight::Post;
use inf_core::v4;

fn arc(
    lines: &mut Vec<Line>,
    samples: &[V3],
    center: V3,
    radius: f64,
    width: f32,
    color: [f32; 4],
) {
    for pair in samples.windows(2) {
        lines.push(Line {
            a: center + pair[0] * radius,
            b: center + pair[1] * radius,
            width,
            color,
            fade: 1.,
        });
    }
}
impl Scene {
    pub(in crate::app::harbor) fn post(post: &Post, lens: Lens, cx: &Cx, l: &Layout) -> Self {
        let coords = post.path.iter().map(|s| s.x).chain([post.site]);
        let p = Projection::fit(lens, cx, l, coords);
        let (size, dust) = Self::background(cx, l, p, post.flight.sky.seed);
        let tier = cx.gov.tier.min(3);
        let n = [64, 88, 132, 168][tier];
        let disc: Vec<_> = (0..=n)
            .map(|k| {
                let (s, c) = m::sincos(f64::from(k) * 2. * m::PI / f64::from(n));
                v3(c, 0., s)
            })
            .collect();
        let mut lines = Vec::with_capacity(320 + n as usize * 11);
        let base = p.lift(v4(0., post.site.y, 0., post.site.w));
        arc(&mut lines, &disc, base, 1.25, 0.64, of(BRASS, 0.25));
        for (k, &v) in disc.iter().take(n as usize).enumerate() {
            let length = if k % (n as usize / 4) == 0 {
                0.069
            } else {
                0.017
            };
            lines.push(Line {
                a: base + v * 1.25,
                b: base + v * (1.25 + length),
                width: 0.65,
                fade: 1.,
                color: of(BRASS, 0.48),
            });
        }
        let site = p.lift(post.site);
        let lift = site.y;
        if lift.abs() > 0.04 {
            lines.push(Line {
                a: site,
                b: site - V3::Y * lift,
                width: 0.62,
                fade: 1.,
                color: of(VIOLET, 0.65),
            });
        }
        // A reference trace on the grid distinguishes projected W from an
        // apparent change in orbital radius when rotating the receiver.
        for (i, e) in post.path.windows(2).enumerate() {
            let a = p.lift(e[0].x);
            let b = p.lift(e[1].x);
            let past = e[0].t <= post.focus;
            if past || i % 5 < 2 {
                lines.push(Line {
                    a,
                    b,
                    width: if past { 1.15 } else { 0.64 },
                    color: of(ICE, if past { 0.71 } else { 0.45 }),
                    fade: 1.,
                });
            }
            if (a.y - lift).abs() > 0.045 && i % 11 == 1 {
                lines.push(Line {
                    a,
                    b: v3(a.x, lift, a.z),
                    width: 0.48,
                    color: of(ICE, 0.21),
                    fade: 1.,
                });
            }
        }
        let scale = p.cam.tan[0] * 60. / p.size[0] * f64::from(l.u);
        for (&letter, &color) in post.letters.iter().zip(&SIGNALS) {
            let a = p.lift(letter.send.x);
            let delta = site - a;
            for k in 0..20 {
                let t = f64::from(k) * 0.05;
                lines.push(Line {
                    a: a + delta * t,
                    b: a + delta * (t + 0.022),
                    width: 0.7,
                    color: of(color, 0.47),
                    fade: 1.,
                });
            }
            if let Some((at, r)) = letter.section(post.focus, post.dials.speed()) {
                let center = p.lift(at);
                let alpha = if post.focus > letter.receive.t {
                    0.45
                } else {
                    0.85
                };
                if r > 1e-6 {
                    arc(&mut lines, &disc, center, r, 0.97, of(color, alpha));
                    arc(&mut lines, &disc, center, r, 3.4, of(color, alpha * 0.105));
                    if tier > 0 {
                        arc(&mut lines, &disc, center, r, 7.2, of(color, alpha * 0.043));
                    }
                }
            }
        }
        let mut balls = Vec::with_capacity(post.images.len());
        let source = post.flight.sky.seed;
        for (k, contact) in post.images.iter().enumerate() {
            let e = contact.first;
            let pos = p.lift(e.x);
            let color = ICE;
            // One surface and spin law across all retarded images.
            balls.push(Ball {
                pos,
                kind: Kind::Bare,
                radius: 0.061_f64.max(5.7 * scale),
                chart: 0,
                spin: Quat::axis_angle(V3::Y, e.t * 0.006),
                seed: (source % 997) as f32 / 997.,
                tint: [0.53, 0.85, 0.92],
                temp: 172.,
                power: 0.38,
                air: [0.43, 0.79, 0.98],
                scale: 0.14,
                cloud: 0.,
                cloud_tint: [1.; 3],
                ring: [0.; 4],
            });
            lines.push(Line {
                a: pos,
                b: site,
                width: 0.8,
                color: of(color, if post.selected == k { 0.53 } else { 0.21 }),
                fade: 1.,
            });
        }
        // The chart uses a key light, not a second luminous body.
        let light = Sun {
            pos: p.cam.axes[1] * 1.8 - p.cam.axes[0] * 1.2 + p.cam.axes[2] * 1.2,
            color: [0.79, 0.9, 1.],
            bright: 1.38,
        };
        Self {
            p,
            balls,
            suns: [Some(light), None],
            lines,
            dust,
            size,
            escape: 0.,
        }
    }
    pub(in crate::app::harbor) fn signals(&self, post: &Post, cx: &mut Cx, l: &Layout) {
        let [x, y, w, h] = l.field;
        let p = self.p;
        let u = l.u;
        let ui = &mut cx.r.ui;
        let old = ui.clip;
        ui.clip = [x, y, x + w, y + h];
        for v in post.path.iter().step_by(10) {
            let [a, b] = p.px(v.x);
            ui.disc(a, b, 1.25 * u, of(ICE, 0.84));
        }
        let [a, b] = p.px(post.site);
        let mut light = 0_f32;
        for (&letter, &color) in post.letters.iter().zip(&SIGNALS) {
            let [x, y] = p.px(letter.send.x);
            let progress = (post.focus - letter.send.t) / (letter.receive.t - letter.send.t);
            let alpha = if progress < 0. { 0.48 } else { 1. };
            ui.glow(x, y, 17. * u, of(color, 0.34 * alpha));
            ui.ring(x, y, 5.3 * u, 1.26 * u, of(color, alpha));
            ui.disc(x, y, 2. * u, of(color, alpha));
            if (0.0..=1.0).contains(&progress) {
                let [a, b] = p.px(letter.send.x.lerp(post.site, progress));
                ui.glow(a, b, 22. * u, of(color, 0.73));
                ui.disc(a, b, 3.5 * u, of(color, 0.99));
                ui.disc(a, b, 1.8 * u, of(IVORY, 1.));
            }
            light = light.max((1. - (post.focus - letter.receive.t).abs() as f32 / 5.).max(0.));
        }
        if let Some(at) = post.source(post.focus) {
            let [x, y] = p.px(at);
            ui.glow(x, y, 22. * u, of(IVORY, 0.47));
            ui.ring(x, y, 6. * u, 1.3 * u, of(IVORY, 1.));
            ui.disc(x, y, 2.5 * u, of(IVORY, 0.9));
        }
        for (i, q) in post.images.iter().enumerate() {
            let [x, y] = p.px(q.first.x);
            let selected = i == post.selected;
            ui.glow(x, y, 23. * u, of(ICE, if selected { 0.53 } else { 0.3 }));
            ui.ring(
                x,
                y,
                9. * u,
                1.1 * u,
                of(ICE, if selected { 1. } else { 0.6 }),
            );
            if selected {
                for k in 0..4 {
                    let (s, c) = (k as f32 * TAU * 0.25).sin_cos();
                    ui.line(
                        x + c * 11. * u,
                        y + s * 11. * u,
                        x + c * 15. * u,
                        y + s * 15. * u,
                        1.4 * u,
                        of(IVORY, 0.98),
                    );
                }
            }
        }
        ui.glow(a, b, (28. + light * 16.) * u, of(GOLD, 0.44 + light * 0.39));
        ui.ring(a, b, 11. * u, 1. * u, of(GOLD, 0.62));
        for k in 0..4 {
            let z = k as f32 * TAU * 0.25;
            let (s, c) = z.sin_cos();
            let (t, d) = (z + TAU * 0.25).sin_cos();
            ui.line(
                a + c * 7. * u,
                b + s * 7. * u,
                a + d * 7. * u,
                b + t * 7. * u,
                1.6 * u,
                of(GOLD, 1.),
            );
        }
        ui.disc(a, b, 2.2 * u, of(IVORY, 1.));
        ui.clip = old;
    }
}

impl Scene {
    /// On a small screen two retarded positions can almost coincide. Reserve
    /// an unobstructed hit box where possible. The numbered list always
    /// contains every image, including ones outside the zoomed view.
    pub(in crate::app::harbor) fn targets(
        &self,
        post: &Post,
        pen: &mut Pen,
        l: &Layout,
    ) -> Option<usize> {
        use crate::app::{
            harbor::draw::label,
            touch::{id, nth},
        };
        if post.playing {
            return None;
        }
        let [x, y, w, h] = l.field;
        let u = l.u;
        pen.u = u;
        let site = self.p.px(post.site);
        let mut taken = Vec::<[f32; 2]>::new();
        let mut labels = vec![site];
        let images: Vec<_> = post.images.iter().map(|v| self.p.px(v.first.x)).collect();
        labels.extend(images.iter().copied());
        let inside =
            |a: f32, b: f32, r: f32| a >= x + r && a <= x + w - r && b >= y + r && b <= y + h - r;
        let mut picked = None;
        let old = pen.ui.clip;
        pen.ui.clip = [x, y, x + w, y + h];
        for (i, &[a, b]) in images.iter().enumerate() {
            if inside(a, b, 20. * u)
                && !taken
                    .iter()
                    .any(|t| (a - t[0]).abs() < 40. * u && (b - t[1]).abs() < 40. * u)
            {
                taken.push([a, b]);
                if pen
                    .press(
                        nth(id("post-ghost"), i),
                        a - 20. * u,
                        b - 20. * u,
                        40. * u,
                        40. * u,
                    )
                    .clicked
                {
                    picked = Some(i);
                }
            }
            if !inside(a, b, 8. * u) {
                continue;
            }
            let offsets = [[1., -1.], [-1., -1.], [1., 1.], [-1., 1.]];
            for [dx, dy] in offsets {
                let t = a + dx * 18. * u;
                let v = b + dy * 16. * u;
                if !inside(t, v, 9. * u)
                    || labels.iter().any(|q| (t - q[0]).hypot(v - q[1]) < 20. * u)
                {
                    continue;
                }
                let col = if post.selected == i { BRASS } else { ICE };
                pen.ui.line(
                    a + 8. * dx * u,
                    b + 7. * dy * u,
                    t,
                    v,
                    1.1 * u,
                    of(col, 0.9),
                );
                pen.ui.disc(t, v, 8.3 * u, of(INK, 0.92));
                pen.ui.ring(t, v, 8.1 * u, 0.85 * u, of(col, 0.76));
                label(
                    pen,
                    [t, v],
                    13. * u,
                    12. * u,
                    &(i + 1).to_string(),
                    of(col, 1.),
                );
                labels.push([t, v]);
                break;
            }
        }
        pen.ui.clip = old;
        picked
    }
}
