//! Shared basin for the brush, guest and printable preview.
use super::{Area, Artist, OCHRE, Panel, SALT, SEA};
use crate::{
    app::{pen::*, ripple::surface},
    reef::{ACROSS, DOWN},
    ripple::{BRIGHT, DARK, N, SOURCE, W},
};
use inf_physics::membrane::{Phase, WINDOW};
use inf_renderer::Align::Center;

impl Artist {
    pub(super) fn basin(&self, p: &mut Pen, frame: Area, u: f32) {
        let Area { x, y, w, h } = frame;
        let unit = w / (W - 1) as f32;
        let d = &self.desk;
        let owner = d.incoming().is_none() && self.panel == Panel::Ocean;
        let chart = d.chart();
        let point = |i: usize| (x + (i % W) as f32 * unit, y + (i / W) as f32 * unit);
        p.ui.rect(x, y, w, h, 0., of([0.024, 0.092, 0.145], 1.));
        if let Some(sea) = d.water()
            && let Some(slice) = sea.slice(sea.tick())
        {
            // A challenge never displays the author's dial setting, even
            // after they solve it. Only a reply reveals a solution.
            let phi = Phase::new(match self.panel {
                Panel::Mail(note) => note.reply.unwrap_or_default(),
                _ => d.phase(),
            });
            let values = std::array::from_fn::<_, N, _>(|i| phi.value(slice[i]));
            surface(p, x, y, unit, &values);
        }
        let edge_x = |i: usize| {
            if i == 0 {
                x
            } else {
                x + (0.5 + (3 * i) as f32).min(48.) * unit
            }
        };
        let edge_y = |i: usize| {
            if i == 0 {
                y
            } else {
                y + (1.5 + (3 * i) as f32).min(32.) * unit
            }
        };
        for j in 0..DOWN {
            for i in 0..ACROSS {
                let n = i + j * ACROSS;
                let (l, t) = (edge_x(i), edge_y(j));
                let (r, b) = (edge_x(i + 1), edge_y(j + 1));
                if chart.has(n) {
                    let top = of([0.86, 0.69, 0.47], 1.);
                    let face = of([0.23, 0.27, 0.31], 1.);
                    let ridge = of([0.59, 0.50, 0.39], 1.);
                    let dx = 0.28 + ((n * 37 + j) % 13) as f32 * 0.032;
                    let dy = 0.25 + ((n * 19 + i) % 11) as f32 * 0.036;
                    let z = [l + dx * (r - l), t + dy * (b - t)];
                    p.ui.rect(l, t, r - l, b - t, 0., face);
                    p.ui.facet([l, t], [r, t], z, ridge, top);
                    p.ui.facet([l, b], [l, t], z, ridge, top);
                    p.ui.facet([l, b], [r, b], z, face, ridge);
                    p.ui.facet([r, b], [r, t], z, of([0.13, 0.17, 0.20], 1.), face);
                    if j == 0 || !chart.has(n - ACROSS) {
                        p.ui.line(l, t, r, t, u, of(IVORY, 0.7));
                    }
                    if i == 0 || !chart.has(n - 1) {
                        p.ui.line(l, t, l, b, u, of(OCHRE, 0.5));
                    }
                }
            }
        }
        if owner {
            let ink = of(SEA, if d.painting() { 0.32 } else { 0.115 });
            for j in 1..DOWN {
                let b = edge_y(j);
                p.ui.line(x, b, x + w, b, 1., ink);
            }
            for i in 1..ACROSS {
                let l = edge_x(i);
                p.ui.line(l, y, l, y + h, 1., ink);
            }
            p.touch.area(super::super::MAP, x, y, w, h);
        }
        p.ui.stroke(x, y, w, h, 0., 1., of(SEA, 0.51));
        for (i, s) in SOURCE.into_iter().enumerate() {
            let (px, py) = point(s);
            let c = if i == 0 { IVORY } else { OCHRE };
            p.ui.glow(px, py, 16. * u, of(c, 0.75));
            p.ui.disc(px, py, 7.4 * u, of(INK, 0.86));
            p.text(
                px,
                py + 3.2 * u,
                10. * u,
                if i == 0 { "A" } else { "B" },
                Center,
                of(c, 1.),
            );
        }
        if let Some(sites) = d.sites() {
            let [low, high] = d.lights();
            let lit = [
                low.is_some_and(|v| v <= DARK),
                high.is_some_and(|v| v >= BRIGHT),
            ];
            for (n, site) in sites.into_iter().enumerate() {
                let (px, py) = point(site);
                let c = if n == 0 { SEA } else { OCHRE };
                let z = 9. * u.min(unit * 0.28);
                if lit[n] && self.panel == Panel::Ocean {
                    p.ui.glow(px, py, 2.2 * z, of(c, 0.7));
                    p.ui.ring(px, py, z * 1.34, u, of(SALT, 0.94));
                }
                p.ui.disc(px, py, z, of(INK, 0.90));
                p.ui.ring(px, py, z, 1.3 * u, of(c, 1.));
                p.icon(
                    if n == 0 { Icon::Hole } else { Icon::Star },
                    px,
                    py,
                    z * 0.62,
                    of(c, 1.),
                );
            }
        }
    }
}

impl Artist {
    /// A common scale, two independent gauges. The wave shapes come from
    /// the last two measured periods at the current phase.
    pub(super) fn oscilloscope(&self, p: &mut Pen, f: Area, u: f32) {
        let middle = f.middle();
        let y = f.y + f.h * 0.53;
        let Some(traces) = self.desk.traces() else {
            return;
        };
        let peak = traces.iter().flatten().map(|n| n.abs()).fold(2.4, f32::max);
        let height = 0.40 * f.h / peak;
        let gap = 36. * u;
        let width = f.w * 0.5 - gap - 5. * u;
        if width < 45. * u {
            return;
        }
        f.line(p, y, 11.5 * u, "近两周期", mix(SEA, IVORY, 0.55));
        for (i, samples) in traces.into_iter().enumerate() {
            let color = [SEA, OCHRE][i];
            let left = if i == 0 {
                middle - gap - width
            } else {
                middle + gap
            };
            p.ui.line(left, y, left + width, y, 1., of(color, 0.29));
            for j in 0..=4 {
                let x = left + j as f32 * width / 4.;
                let tick = if j % 2 == 0 { 0.32 } else { 0.14 } * f.h;
                p.ui.line(x, y - tick, x, y + tick, 1., of(color, 0.16));
            }
            let mut prev = [left, y - height * samples[0]];
            for (k, sample) in samples.iter().enumerate().skip(1) {
                let x = left + width * k as f32 / (WINDOW - 1) as f32;
                let v = y - height * sample;
                p.ui.line(prev[0], prev[1], x, v, 1.55 * u, of(color, 0.96));
                prev = [x, v];
            }
            p.ui.disc(prev[0], prev[1], 2.4 * u, of(color, 1.));
        }
    }
}

impl Artist {
    /// Leave enough space for every line of the address. On a short
    /// landscape screen the chart and address sit side by side.
    pub(super) fn postcard(&self, p: &mut Pen, f: Area, u: f32, text_h: f32) -> Area {
        let wide = f.w > 1.4 * f.h && f.w > 520. * u;
        let width = f.w.min(if wide { 770. * u } else { 444. * u });
        let free = if wide { f.h } else { f.h - text_h - 24. * u };
        let ratio = (W - 1) as f32 / (crate::ripple::H - 1) as f32;
        let w = (if wide { width * 0.44 } else { width - 24. * u })
            .min((free - 20. * u) * ratio)
            .max(0.);
        let h = w / ratio;
        let y = f.y + 0.5 * (f.h - if wide { h } else { h + text_h + 24. * u });
        let x = f.middle() - if wide { width * 0.5 - 6. * u } else { w * 0.5 };
        if h > 0. {
            self.basin(p, Area { x, y, w, h }, u.min(w / 216.));
            let ink = of(OCHRE, 0.86);
            for (l, dx) in [(x - 4. * u, 1.), (x + w + 4. * u, -1.)] {
                for (t, dy) in [(y - 4. * u, 1.), (y + h + 4. * u, -1.)] {
                    p.ui.line(l, t, l + dx * 13. * u, t, 1.4 * u, ink);
                    p.ui.line(l, t, l, t + dy * 13. * u, 1.4 * u, ink);
                }
            }
        }
        if wide {
            let start = x + w + 24. * u;
            Area {
                x: start,
                y: f.y + 0.5 * (f.h - text_h),
                w: f.middle() + 0.5 * width - start,
                h: text_h,
            }
        } else {
            Area {
                x: f.middle() - 0.5 * width,
                y: y + h + 24. * u,
                w: width,
                h: text_h,
            }
        }
    }
}
