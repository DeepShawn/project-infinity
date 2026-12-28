//! A time ruler shared by the two instrument records. Each spike comes
//! from a measured channel. Coincident taps form one taller stack.
use super::*;
use crate::sonar::{SOCKETS, Stamp};
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, Default)]
struct Spike {
    tick: u16,
    count: u8,
}
fn merge(mut row: Stamp) -> [Spike; SOCKETS] {
    row.sort_unstable();
    let mut spikes = [Spike::default(); SOCKETS];
    let mut cursor = 0;
    for tick in row.into_iter().filter(|v| *v > 0) {
        if spikes[cursor].count != 0 && spikes[cursor].tick != tick {
            cursor += 1;
        }
        spikes[cursor].tick = tick;
        spikes[cursor].count += 1;
    }
    spikes
}

impl Bank {
    pub(super) fn scope(&self, p: &mut Pen, v: &mut Area, a: &mut Act) {
        let u = p.u;
        // Short screens keep every measurement and both audition controls
        // in the table. Avoid shrinking the lattice until the points touch.
        // Leave the 151 units available to a 320 × 548 portrait layout.
        // This also keeps both rows on a 390 × 664 phone with browser bars.
        if v.h < (151. + 103.) * u || self.array.selected == 0 {
            return;
        }
        let s = 103. * u;
        v.h -= s;
        let top = v.y + v.h;
        let width = v.w.min(490. * u);
        let left = v.mid() - width * 0.5 + 9. * u;
        let start = left + 46. * u;
        let right = v.mid() + width * 0.5 - 17. * u;
        let rows = [self.row(0), self.row(1)];
        let high = rows.iter().flatten().copied().max().unwrap_or(0);
        let marks = (high / 20 + 1).max(2);
        let step = (right - start) / marks as f32;
        p.text(
            left + 4. * u,
            top + 15. * u,
            10.8 * u,
            "毫秒",
            Left,
            of(LIGHT, 0.86),
        );
        for j in 0..=marks {
            let x = start + step * j as f32;
            let show = step >= 25. * u || j % 2 == 0;
            if show {
                p.text(
                    x,
                    top + 15. * u,
                    10.8 * u,
                    &(j * 5).to_string(),
                    Center,
                    of(LIGHT, 0.77),
                );
            }
            p.ui.line(
                x,
                top + 21. * u,
                x,
                top + 95. * u,
                0.8 * u,
                of(LIGHT, if show { 0.17 } else { 0.07 }),
            );
            if j < marks {
                for sub in 1..5 {
                    let at = x + step * (sub as f32 * 0.2);
                    p.ui.line(
                        at,
                        top + 20. * u,
                        at,
                        top + 23. * u,
                        0.8 * u,
                        of(LIGHT, 0.28),
                    );
                }
            }
        }
        for (j, row) in rows.into_iter().enumerate() {
            let y = top + (40. + j as f32 * 41.) * u;
            let c = PAIR[j];
            let label = if self.hunt.is_some() {
                ["来信", "试声"][j]
            } else {
                ["听甲", "听乙"][j]
            };
            let hit = p.press(
                nth(id("ear-rail"), j),
                left,
                y - 20. * u,
                width - 18. * u,
                40. * u,
            );
            if hit.clicked {
                *a = Act::Ping(j)
            }
            let elapsed = self
                .fired
                .filter(|(i, _)| *i == j)
                .map(|(_, t)| ((p.time - t) * 200.) as f32);
            let active = elapsed.is_some_and(|t| t <= 20. * marks as f32);
            if hit.down || active {
                p.ui.rect(
                    left,
                    y - 18. * u,
                    width - 18. * u,
                    36. * u,
                    7. * u,
                    of(c, 0.08),
                );
            }
            p.text(left + 4. * u, y + 4. * u, 12.4 * u, label, Left, of(c, 1.));
            p.ui.line(start, y, right, y, 0.85 * u, of(c, 0.52));
            for peak in merge(row).into_iter().take_while(|q| q.count > 0) {
                let x = start + step * peak.tick as f32 / 20.;
                let lag = elapsed.unwrap_or(-1.) - peak.tick as f32;
                let power = if lag >= 0. {
                    (1. - lag / 53.).max(0.)
                } else {
                    0.
                };
                let height = (7.0 + 2.25 * peak.count as f32) * u;
                p.ui.glow(x, y, 17. * u, of(c, 0.28 + 0.60 * power));
                p.ui.line(x - 3.3 * u, y, x, y - height, 1.22 * u, of(c, 1.));
                p.ui.line(
                    x,
                    y - height,
                    x + 1.25 * u,
                    y + height * 0.62,
                    1.23 * u,
                    of(c, 1.),
                );
                p.ui.line(
                    x + 1.25 * u,
                    y + height * 0.62,
                    x + 4.4 * u,
                    y,
                    1.23 * u,
                    of(c, 0.82),
                );
                if power > 0. {
                    p.ui.ring(x, y, (5. + (1. - power) * 13.) * u, u, of(c, power));
                }
            }
            if let Some(t) = elapsed.filter(|_| active) {
                let x = start + step * t / 20.;
                p.ui.line2(
                    x,
                    y - 17. * u,
                    x,
                    y + 17. * u,
                    1.3 * u,
                    of(c, 0.85),
                    of(c, 0.15),
                );
                p.ui.disc(x, y, 2. * u, of(IVORY, 1.));
            }
        }
    }
}

/// A dial behind each slice. The bright tick moves by the same angle as
/// the projected axes. The ring changes colour with the selected position.
pub(super) fn dial(p: &mut Pen, center: [f32; 2], span: f32, angle: f32, c: Color) {
    let u = p.u;
    let [x, y] = center;
    let radius = span * 0.49;
    p.ui.glow(x, y, span * 0.75, of(c, 0.112));
    p.ui.glow(x, y, span * 0.39, of([0.17, 0.48, 0.96], 0.13));
    p.ui.ring(x, y, radius, u * 0.8, of(c, 0.19));
    p.ui.ring(x, y, radius * 0.93, u * 0.75, of(c, 0.08));
    for j in 0..4 {
        let a = angle + FRAC_PI_2 * j as f32;
        let (s, t) = a.sin_cos();
        p.ui.arc(
            x,
            y,
            radius,
            u * 1.35,
            a - 0.17,
            a + 0.17,
            of(c, if j == 0 { 0.87 } else { 0.39 }),
        );
        p.ui.disc(
            x + t * radius,
            y + s * radius,
            if j == 0 { 2.25 * u } else { 1.23 * u },
            of(c, 0.94),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn time_plot_merges_overlaps_without_losing_a_receiver() {
        let p = merge([0, 64, 62, 0, 64, 0, 63, 64]);
        assert_eq!(p.map(|s| s.tick), [62, 63, 64, 0, 0, 0, 0, 0]);
        assert_eq!(p.map(|s| s.count), [1, 1, 3, 0, 0, 0, 0, 0]);
        assert_eq!(merge([0; 8]).iter().map(|q| q.count).sum::<u8>(), 0);
        assert_eq!(merge([4, 5, 6, 7, 8, 9, 10, 11])[7].tick, 11);
    }
}
