//! Intersect the four actual past light cones with one movable plane
//! through the two towns. The towns' chord is the axis, never a billboard.
use super::{Station, panel::Box2};
use crate::{
    app::{pen::*, touch::id},
    fix::Stage,
};
use inf_core::{V3, m};
use inf_renderer::Align;

pub(super) const ICE: [f32; 3] = [0.40, 0.89, 0.92];
pub(super) const CORAL: [f32; 3] = [1., 0.56, 0.38];
pub(super) const INKS: [[f32; 3]; 4] = [ICE, BRASS, [0.74, 0.69, 1.], CORAL];
const DAWN: [f32; 3] = [0.12, 0.40, 0.52];

/// Basis tied to the measured cities, in units of the host planet.
pub(super) struct Cut {
    mid: V3,
    x: V3,
    y: V3,
    z: V3,
}
impl Cut {
    pub(super) fn new([a, b]: [V3; 2], angle: f64) -> Self {
        let mid = (a + b) * 0.5;
        let x = (b - a).norm();
        let (s, c) = m::sincos(angle);
        let y = mid.norm() * c + mid.norm().cross(x) * s;
        Self {
            mid,
            x,
            y,
            z: x.cross(y),
        }
    }
    pub(super) fn project(&self, point: V3) -> [f64; 3] {
        let v = point - self.mid;
        [v.dot(self.x), v.dot(self.y), v.dot(self.z)]
    }
    /// The centre of the physical sphere need not lie in the plane.
    pub(super) fn ring(&self, point: V3, r: f64) -> Option<[f64; 3]> {
        let [x, y, z] = self.project(point);
        (r >= z.abs()).then(|| [x, y, ((r - z) * (r + z)).sqrt()])
    }
}
pub(super) fn ground(p: &mut Pen) {
    let (w, h) = (p.w, p.h);
    p.ui.grad(0., 0., w, h, 0., of([0.037, 0.085, 0.129], 1.), of(INK, 1.));
    p.ui.glow(w * 0.22, h * 0.32, w.min(h) * 0.75, of(DAWN, 0.19));
    for i in 0..120_u32 {
        let hash = i.wrapping_mul(0x9e37_79b9);
        let x = (hash & 65535) as f32 * w / 65536.;
        let y = (hash >> 16) as f32 * h / 65536.;
        p.ui.disc(
            x,
            y,
            if i % 13 == 0 { 1.1 } else { 0.56 },
            of(
                if i % 5 == 0 { BRASS } else { IVORY },
                0.17 + (i % 6) as f32 * 0.05,
            ),
        );
    }
}

impl Station {
    pub(super) fn view(&mut self, p: &mut Pen, r: Box2, active: bool) {
        let Box2 { x, y, w, h, u } = r;
        if h < 24. * u {
            return;
        }
        if active {
            let rotate = p.press(id("call-plane"), x, y, w, h);
            if rotate.down || rotate.fresh && rotate.clicked {
                self.angle = (-0.96 + 1.92 * f64::from((rotate.at[0] - x) / w)).clamp(-0.96, 0.96);
            }
        }
        let clip = p.ui.clip;
        let stage = self.dial.stage();
        let trace = stage == Stage::Trace;
        let quote = h >= 270. * u && trace;
        let clocks = h >= 187. * u && trace;
        let top = y + if quote {
            65. * u
        } else if clocks {
            42. * u
        } else {
            25. * u
        };
        // Separate the readouts from large off-axis clock intersections.
        p.ui.clip = [x, top, x + w, y + h];
        let available = (y + h - top - 8. * u).max(1.);
        let unit = (available / 4.20)
            .min(w / if trace { 3.72 } else { 4.5 })
            .max(1.);
        let mid = x + w * 0.5;
        let level = top + 0.51 * available + 0.91 * unit;
        let screen = |a: f64, b: f64| (mid + unit * a as f32, level - unit * b as f32);
        let cut = Cut::new(self.pair.directions, self.angle);
        let wave = &self.dial.wave;
        let t = self.dial.time();
        let chosen = self.dial.post();
        let src = wave.line.at(t);
        let [px, py, _] = cut.project(src.at);
        let (mx, my) = screen(px, py);
        let align = self.dial.near().is_some();
        let at = if align { IVORY } else { CORAL };
        let signal = if trace { at } else { ICE };
        let dot = unit.min(76. * u).max(20. * u);
        // A grid of true same-scale distances. The slice through the planet
        // changes its radius when the player rotates around the chord.
        for i in -3..=3 {
            let (a, _) = screen(0.5 * f64::from(i), 0.);
            p.ui.line2(a, top, a, y + h, 0.8, of(ICE, 0.025), of(ICE, 0.12));
        }
        if let Some([a, b, c]) = cut.ring(V3::ZERO, 1.) {
            let (ox, oy) = screen(a, b);
            let radius = c as f32 * unit;
            p.ui.glow(ox, oy, radius * 1.75, of(DAWN, 0.62));
            for i in 1..=5 {
                let q = i as f32;
                p.ui.ring(
                    ox,
                    oy,
                    radius * (1. + q * 0.027),
                    0.6 + 0.5 * q,
                    of(ICE, 0.19 / q),
                );
            }
            p.ui.grad(
                ox - radius,
                oy - radius,
                radius * 2.,
                radius * 2.,
                radius,
                of([0.12, 0.38, 0.45], 1.),
                of(INK, 1.),
            );
            for i in 1..=10 {
                p.ui.ring(
                    ox,
                    oy,
                    radius * (1. - 0.076 * i as f32),
                    0.8,
                    of(ICE, if i % 3 == 1 { 0.14 } else { 0.055 }),
                );
            }
            for i in 0..80 {
                let a = i as f32 * 0.07853982;
                let (s, c) = a.sin_cos();
                let length = if i % 5 == 0 { 0.12 } else { 0.048 };
                p.ui.line(
                    ox + c * radius,
                    oy + s * radius,
                    ox + c * radius * (1. - length),
                    oy + s * radius * (1. - length),
                    0.88,
                    of(IVORY, 0.28),
                );
            }
            p.ui.ring(ox, oy, radius, 1.3 * u, of(ICE, 0.88));
        }
        let (beg, end) = (
            cut.project(wave.line.at(0.).at),
            cut.project(wave.line.at(super::SPAN).at),
        );
        let (x0, _) = screen(beg[0], 0.);
        let (x1, _) = screen(end[0], 0.);
        p.ui.line(x0, level, x1, level, 1.25 * u, of(BRASS, 0.68));
        if trace {
            for (i, r) in wave.four.iter().enumerate() {
                let color = INKS[i];
                let [a, b, _] = cut.project(r.at);
                let (ex, ey) = screen(a, b);
                if let Some([_, _, radius]) = cut.ring(r.at, r.time - t) {
                    let radius = unit * radius as f32;
                    p.ui.ring(
                        ex,
                        ey,
                        radius,
                        1.25 * u,
                        of(color, if align { 0.90 } else { 0.58 }),
                    );
                    p.ui.line2(ex, ey, mx, my, 1. * u, of(color, 0.44), of(color, 0.18));
                }
                p.ui.glow(ex, ey, 0.34 * dot, of(color, 0.26));
                p.ui.ring(ex, ey, 0.064 * dot + 2.1 * u, 1. * u, of(color, 0.84));
                p.ui.disc(ex, ey, 2.1 * u, of(color, 1.));
            }
            let a = mx.clamp(x + 8. * u, x + w - 8. * u);
            p.ui.glow(a, my, dot * 0.55, of(signal, 0.74));
            p.ui.ring(a, my, 9. * u, 1.3 * u, of(signal, 0.98));
            if (a - mx).abs() > 1. {
                let sign = (mx - a).signum();
                for q in [-1., 1.] {
                    p.ui.line(
                        a + 5. * sign * u,
                        my,
                        a - 4. * sign * u,
                        my + q * 4. * u,
                        1.8 * u,
                        of(signal, 1.),
                    );
                }
            } else {
                p.ui.disc(mx, my, 3.0 * u, of(signal, 1.))
            }
        } else {
            // A spare receiver can be ambiguous. Show both proposed paths
            // even when only one is consistent with the opened record.
            for (i, post) in wave.posts.iter().enumerate() {
                let [a, b, _] = cut.project(post.at);
                let (ex, ey) = screen(a, b);
                let hot = i == chosen;
                if hot {
                    for (j, e) in wave.roots.iter().enumerate() {
                        let [qx, qy, _] = cut.project(e.at);
                        let (ax, ay) = screen(qx, qy);
                        let color = [BRASS, ICE][j];
                        let found = self.dial.stage() == Stage::Found(j);
                        p.ui.line(
                            ex,
                            ey,
                            ax,
                            ay,
                            if found { 2.25 * u } else { 1.15 * u },
                            of(color, 0.84),
                        );
                        for n in 1..9 {
                            let t = n as f32 / 9.;
                            let (x, y) = (ex * (1. - t) + ax * t, ey * (1. - t) + ay * t);
                            p.ui.disc(x, y, 1.85 * u, of(color, 0.9));
                        }
                    }
                    p.ui.glow(ex, ey, dot * 0.54, of(IVORY, 0.68));
                }
                p.ui.ring(
                    ex,
                    ey,
                    if hot { 8. * u } else { 4. * u },
                    1.2 * u,
                    of(IVORY, if hot { 1. } else { 0.61 }),
                );
                if hot {
                    p.ui.disc(ex, ey, 3. * u, of(IVORY, 0.96))
                }
            }
        }
        for (i, e) in wave.roots.iter().enumerate() {
            if self.dial.marked() & (1 << i) == 0 {
                continue;
            }
            let [ax, ay, _] = cut.project(e.at);
            let (a, b) = screen(ax, ay);
            let color = [BRASS, ICE][i];
            p.ui.glow(a, b, 0.42 * dot, of(color, 0.77));
            p.ui.ring(a, b, 7. * u, 1.6 * u, of(color, 1.));
            p.ui.disc(a, b, 3.25 * u, of(IVORY, 1.));
            let side = if i == 0 { -1. } else { 1. };
            let label = a + side * (0.34 * unit).max(19. * u);
            let ly = (b + 27. * u).min(y + h - 6. * u);
            p.ui.line(a, b + 8. * u, label, ly - 14. * u, 1., of(color, 0.62));
            p.ui.shade(
                label - 22. * u,
                ly - 13. * u,
                44. * u,
                16. * u,
                6. * u,
                8. * u,
                of(INK, 0.85),
            );
            p.text(
                label,
                ly,
                13.5 * u,
                &self.pair.names[i],
                Align::Center,
                of(IVORY, 1.),
            );
        }
        p.ui.clip = [x, y, x + w, y + h];
        if quote {
            p.text(
                mid,
                y + 13. * u,
                13. * u,
                "「请来广场」    四站收信 · 毫秒",
                Align::Center,
                of(IVORY, 0.89),
            );
        }
        if trace {
            for (i, q) in wave.four.iter().enumerate() {
                let a = x + w * (i as f32 + 0.5) / 4.;
                let size = (13. * u).min(w / 25.);
                let tag = if clocks {
                    format!("钟 {}", i + 1)
                } else {
                    String::new()
                };
                if !tag.is_empty() {
                    p.text(
                        a,
                        top - 29. * u,
                        10.5 * u,
                        &tag,
                        Align::Center,
                        of(INKS[i], 0.89),
                    );
                }
                p.text(
                    a,
                    top - 8. * u,
                    size,
                    &format!("{:.2}", q.time * wave.ms),
                    Align::Center,
                    of(INKS[i], 1.),
                );
            }
        } else {
            p.text(
                mid,
                top - 7. * u,
                14. * u,
                &format!("第五座钟  ·  听站 {}", chosen + 1),
                Align::Center,
                of(IVORY, 0.94),
            );
        }
        if h > 276. * u {
            let txt = format!("截面 {:+.0}°", self.angle.to_degrees());
            p.text(
                x + 5. * u,
                y + h - 10. * u,
                11. * u,
                &txt,
                Align::Left,
                of(ICE, 0.72),
            );
            p.text(
                x + w - 5. * u,
                y + h - 10. * u,
                11. * u,
                "横滑旋转",
                Align::Right,
                of(IVORY, 0.72),
            );
        }
        p.ui.clip = clip;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::explore::Explore,
        fix::{Call, Pair, VARIANTS},
        parallax::VISITS,
    };
    use inf_life::folk::STEP;

    fn atlas(site: usize) -> Pair {
        let (x, h, _) = VISITS[site].reconstruct().unwrap();
        let land = x.here.land.as_ref().unwrap();
        Pair::find(site, land.seed, land.radius, &h).unwrap()
    }

    #[test]
    fn all_six_addresses_open_on_the_recorded_civil_year() {
        for (site, _) in VISITS.iter().enumerate() {
            let pair = atlas(site);
            for (i, visit) in pair.cities.into_iter().enumerate() {
                let e = Explore::rescue(visit, &pair.names[i]).unwrap();
                let at = visit.decade as f64 * STEP;
                assert_eq!(e.x.years.floor(), at);
                assert_eq!(e.x.pace, 0.);
                assert_eq!(e.c.folk.eras.len(), 1);
                let era = &e.c.folk.eras[0];
                assert_eq!(era.year, at);
                assert!(era.signs.is_empty());
                assert_eq!(era.world, e.x.here.land.as_ref().unwrap().seed);
                // Same 13-metre approach as when walking to this square.
                let d = (e.x.feet.unwrap().dir - pair.directions[i]).len() * pair.radius;
                assert!((d - 13.).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn each_rotating_section_contains_both_solutions_on_all_four_clock_rings() {
        let mut count = 0;
        for (site, _) in VISITS.iter().enumerate() {
            let p = atlas(site);
            for step in -8..=8 {
                let cut = Cut::new(p.directions, f64::from(step) * 0.12);
                let check = |point, centre, r| {
                    let [x, y, z] = cut.project(point);
                    let [a, b, radius] = cut.ring(centre, r).unwrap();
                    assert!(z.abs() < 1e-8);
                    assert!(((x - a) * (x - a) + (y - b) * (y - b) - radius * radius).abs() < 1e-8);
                };
                for city in p.directions {
                    check(city, V3::ZERO, 1.);
                }
                for array in 0..VARIANTS {
                    let s = p
                        .record(Call {
                            site,
                            array,
                            from: array % 2,
                        })
                        .unwrap();
                    for e in s.roots {
                        for clock in s.four {
                            check(e.at, clock.at, clock.time - e.time);
                            count += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(count, 2448);
    }

    #[test]
    fn no_ring_is_painted_outside_the_wavefront() {
        let c = Cut::new([V3::X, V3::Y], 0.3);
        let centre = c.mid + c.z * 2.;
        let z = c.project(centre)[2].abs();
        assert!(c.ring(centre, z - 1e-9).is_none());
        assert!(c.ring(centre, -z).is_none());
        assert_eq!(c.ring(centre, z).unwrap()[2], 0.);
        assert!(c.ring(centre, z + 1e-9).unwrap()[2] > 0.);
    }
}
