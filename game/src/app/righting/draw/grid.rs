use super::*;
use crate::app::touch::nth;
use inf_physics::righting::SIDE;

impl Layout {
    fn position(&self, p: Shape) -> [f32; 2] {
        [
            self.gx + self.step * (f32::from(p.x()) - 2.),
            self.gy + self.step * (2. - f32::from(p.y())),
        ]
    }
    fn closest(&self, [x, y]: [f32; 2]) -> Option<Shape> {
        let x = (x - self.gx) / self.step + 2.;
        let y = (self.gy - y) / self.step + 2.;
        if !(-0.4..=4.4).contains(&x)
            || !(-0.4..=4.4).contains(&y)
            || (x - x.round()).abs() > 0.42
            || (y - y.round()).abs() > 0.42
        {
            return None;
        }
        Shape::at(x.round() as u8 + SIDE * y.round() as u8)
    }
    pub(super) fn input(&self, p: &mut Pen, b: &mut Bridge) -> Act {
        let u = self.step;
        let key = |i: u8| nth(id("keel-p"), usize::from(i));
        for i in 0..POINTS {
            let [x, y] = self.position(Shape::at(i).unwrap());
            p.touch
                .area(key(i), x - u * 0.49, y - u * 0.49, u * 0.98, u * 0.98);
        }
        b.preview = None;
        let hull = b.flight.track().hull().shape();
        let mut live = false;
        for i in 0..POINTS {
            let Some(f) = p.touch.on(key(i)) else {
                continue;
            };
            if f.lost {
                continue;
            }
            let node = Shape::at(i).unwrap();
            if f.fresh && node == hull && b.dragging.is_none() && !b.damage {
                b.dragging = Some(f.id);
            }
            if let Some(finger) = b.dragging {
                if f.id != finger {
                    continue;
                }
                live = !f.up;
                if !live {
                    b.dragging = None;
                }
                if f.moved
                    && let Some(q) = self.closest(f.pos)
                    && q != hull
                {
                    return Act::Trace(q);
                }
            } else if f.tapped() && self.closest(f.pos) == Some(node) && (b.damage || f.age < 0.30)
            {
                return if b.damage {
                    Act::Select(node)
                } else {
                    Act::Move(node)
                };
            } else if !f.up && !b.damage && f.age >= 0.30 {
                b.preview = self.closest(f.pos).filter(|&n| b.flight.next(n).is_some());
            }
        }
        if !live {
            b.dragging = None;
        }
        Act::None
    }

    fn shade_cells(&self, p: &mut Pen, track: Track) {
        if !track.closed() {
            return;
        }
        // Count signed crossings of a ray from each cell centre. Two
        // opposite passes cancel, even for a self-intersecting drawing.
        let mut cells = [[0i32; 4]; 4];
        let mut a = Shape::HOME;
        for &b in track.path() {
            if a.y() != b.y() {
                let row = &mut cells[usize::from(a.y().min(b.y()))];
                for c in row.iter_mut().take(usize::from(a.x())) {
                    *c += i32::from(b.y()) - i32::from(a.y());
                }
            }
            a = b;
        }
        for (y, row) in cells.iter().enumerate() {
            for (x, &winding) in row.iter().enumerate() {
                if winding == 0 {
                    continue;
                }
                let [dx, dy] = self.position(Shape::at((x + 5 * y) as u8).unwrap());
                let h = self.step;
                let color = if winding > 0 { ICE } else { GOLD };
                p.ui.rect(
                    dx + 1.,
                    dy - h + 1.,
                    h - 2.,
                    h - 2.,
                    0.1 * h,
                    of(color, 0.16),
                );
                let label = if winding > 0 { "+" } else { "−" };
                p.text(
                    dx + 0.5 * h,
                    dy - 0.41 * h,
                    0.38 * h,
                    &if winding.abs() == 1 {
                        label.to_owned()
                    } else {
                        format!("{winding:+}")
                    },
                    Center,
                    of(color, 0.91),
                );
            }
        }
    }

    fn arrow(&self, p: &mut Pen, [a, b]: [f32; 2], [x, y]: [f32; 2], color: [f32; 3], k: f32) {
        let u = self.u;
        let (dx, dy) = ((x - a) / self.step, (y - b) / self.step);
        let (px, py) = (a + 0.6 * (x - a), b + 0.6 * (y - b));
        p.ui.line(a, b, x, y, 2.2 * u, of(color, k * 0.79));
        for s in [-1., 1.] {
            p.ui.line(
                px,
                py,
                px - u * (5.1 * dx - s * 3.6 * dy),
                py - u * (5.1 * dy + s * 3.6 * dx),
                1.8 * u,
                of(color, k),
            );
        }
    }

    pub(super) fn plot(&self, p: &mut Pen, b: &Bridge, track: Track, t: f64) {
        let u = self.u;
        let dock = b.flight.dock();
        let cur = b.flight.track().hull().shape();
        let clue = if b.hint && b.page == Page::Pilot {
            b.flight.suggestion()
        } else {
            None
        };
        let completed = track.at(t.floor() as usize).unwrap();
        let replay = b.page == Page::Replay;
        let point = if replay {
            completed.hull().shape()
        } else {
            cur
        };
        self.shade_cells(p, if replay { completed } else { track });
        let s = self.step * 2.;
        let (x, y) = (self.gx, self.gy);
        for i in 0..SIDE {
            let q = (f32::from(i) - 2.) * self.step;
            p.ui.line(x - s, y + q, x + s, y + q, u, of(ICE, 0.23));
            p.ui.line(x + q, y - s, x + q, y + s, u, of(ICE, 0.23));
        }
        for (i, label) in ["收", "伸"].iter().enumerate() {
            let side = if i == 0 { -1. } else { 1. };
            let dx = x + (s + 34. * u) * side;
            p.text(dx, y + 4. * u, 13. * u, label, Center, of(ICE, 0.85));
            let yy = y + side * (s - 10. * u);
            p.text(
                dx,
                yy + 4. * u,
                12. * u,
                if i == 0 { "扭开" } else { "扭回" },
                Center,
                of(IVORY, 0.64),
            );
        }
        let mut previous = Shape::HOME;
        for (i, &q) in track.path().iter().enumerate() {
            let shown = !replay || i < completed.count();
            let tint = if b.preview.is_some() && i + 1 == track.count() {
                IVORY
            } else if b.flight.solved() {
                OK
            } else {
                ICE
            };
            self.arrow(
                p,
                self.position(previous),
                self.position(q),
                tint,
                if shown { 1. } else { 0.21 },
            );
            previous = q;
        }
        if let Some(q) = clue {
            self.arrow(p, self.position(point), self.position(q), GOLD, 1.);
        }
        for i in 0..POINTS {
            let q = Shape::at(i).unwrap();
            let [ax, ay] = self.position(q);
            let origin = q == Shape::HOME;
            if !dock.active(q) {
                p.ui.disc(ax, ay, 8.2 * u, of(INK, 1.));
                for s in [-5.0, 5.0] {
                    p.ui.line(
                        ax - 5. * u,
                        ay - s * u,
                        ax + 5. * u,
                        ay + s * u,
                        1.95 * u,
                        of(RED, 0.9),
                    );
                }
                continue;
            }
            let option = !replay && !b.damage && b.flight.next(q).is_some();
            let here = q == point;
            let ink = if origin { GOLD } else { ICE };
            p.ui.disc(ax, ay, 4.5 * u, of(INK, 0.97));
            p.ui.disc(
                ax,
                ay,
                if origin { 4.4 * u } else { 2.6 * u },
                of(ink, if option || origin || here { 1. } else { 0.66 }),
            );
            if option || here || origin || b.preview == Some(q) {
                let color = if clue == Some(q) {
                    GOLD
                } else if here {
                    IVORY
                } else {
                    ink
                };
                p.ui.ring(
                    ax,
                    ay,
                    u * if here { 10. } else { 8. },
                    u * 1.6,
                    of(color, 0.95),
                );
                if here || clue == Some(q) || b.preview == Some(q) {
                    p.ui.glow(ax, ay, 20. * u, of(color, 0.65));
                    p.ui.ring(ax, ay, 13.2 * u, u, of(color, 0.73));
                }
            }
        }
        if let Some(&dest) = track.path().get(completed.count()) {
            let [a, b] = self.position(completed.hull().shape());
            let [x, y] = self.position(dest);
            let z = t.fract() as f32;
            let k = z * z * (3. - 2. * z);
            p.ui.disc(a + k * (x - a), b + k * (y - b), 4.2 * u, of(IVORY, 1.));
        }
    }
}
