//! Both input sources produce a direction on the visible camera plane.
//! Only the quantised change of law belongs to the world's history.
use super::{Cx, Sandbox, Sheet, V3};
use crate::app::motion::{State, TILT};
use crate::app::{pen::*, touch::id};
use inf_renderer::Align;

#[derive(Default)]
pub(super) struct Compass {
    hand: Option<[f32; 2]>,
    pub signal: State,
    pub shown: [f32; 2],
}
fn unit(x: f32, y: f32) -> [f32; 2] {
    let len = x.hypot(y);
    if !len.is_finite() || len < 0.09 {
        return [0.; 2];
    }
    let k = len.max(1.);
    // Some touch controllers round to a CSS pixel. At full deflection,
    // allow a small snap to each marked cardinal. Otherwise less than
    // one pixel can flip a world-axis quantisation step in a tilted view.
    if len >= 1. {
        if y.abs() < 0.05 * len { return [x.signum(), 0.]; }
        if x.abs() < 0.05 * len { return [0., y.signum()]; }
    }
    [x / k, y / k]
}
fn gravity([x, y, z]: [f32; 3]) -> [f32; 2] {
    let k = x.hypot(y).hypot(z).max(0.001);
    unit(x / k, y / k)
}
fn direction(v: [f32; 2], axes: [V3; 3]) -> V3 {
    axes[0] * f64::from(v[0]) + axes[1] * f64::from(v[1])
}

impl Sandbox {
    pub(super) fn start_compass(&mut self, cx: &mut Cx) {
        self.compass = Compass::default();
        self.pick = None;
        self.tool = None;
        self.sheet = Sheet::None;
        if cx.host.caps().motion {
            cx.touch.motion.request(TILT);
        } else {
            self.compass.hand = Some([0.; 2]);
        }
        self.say("拖动罗盘改变重力。点中心归零。");
    }

    pub(super) fn draw_compass(&mut self, cx: &mut Cx, [l, t, _, b]: [f32; 4]) {
        if !self.lean || self.desk.is_some() || self.sheet != Sheet::None {
            return;
        }
        let mobile = cx.host.caps().motion;
        let c = &mut self.compass;
        let tilt = cx.touch.motion.tilt;
        if c.hand.is_none() {
            c.signal = cx.touch.motion.watch(TILT);
            if c.signal.failed() {
                c.hand = Some([0.; 2]);
            }
        }
        let mut retry = false;
        let armed = c.hand.is_none();
        let w = self.w.now().laws.dim == 4;
        let paused = self.w.past();
        let axes = self.eye.axes();
        let mut v = c.hand.or_else(|| tilt.map(gravity)).unwrap_or([0.; 2]);
        if self.pick.is_none() && self.tool.is_none() {
            let mut p = cx.pen();
            let u = p.u;
            let side = if w { 115. } else { 61. };
            let (x, y, r) = (l + side * u, t + 0.42 * (b - t), 38. * u);
            let q = p.press(id("gravity"), x - r, y - r, 2. * r, 2. * r);
            if (q.down || q.clicked) && !paused {
                let travel = r * 0.83;
                v = unit((q.at[0] - x) / travel, (y - q.at[1]) / travel);
                c.hand = Some(v);
                c.signal = State::Off;
            }
            let accent = if armed { [0.43, 0.88, 0.86] } else { BRASS };
            p.ui.shade(x - r, y - r, 2. * r, 2. * r, r, 12. * u, of(INK, 0.65));
            p.ui.disc(x, y, r, of(INK, 0.77));
            p.ui.ring(x, y, r, 1.2 * u, of(accent, 0.68));
            p.ui.ring(x, y, 0.47 * r, 0.8 * u, of(IVORY, 0.28));
            for (dx, dy) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
                p.ui.line(
                    x + dx * r * 0.78,
                    y + dy * r * 0.78,
                    x + dx * r,
                    y + dy * r,
                    1.2 * u,
                    of(IVORY, 0.5),
                );
            }
            p.ui.disc(x, y, 2.2 * u, of(IVORY, 0.66));
            let (px, py) = (x + v[0] * r * 0.83, y - v[1] * r * 0.83);
            p.ui.line(x, y, px, py, 1.5 * u, of(accent, 0.86));
            p.ui.glow(px, py, 17. * u, of(accent, 0.55));
            p.ui.disc(px, py, 5. * u, of(IVORY, 1.));
            let label = if paused {
                "回看中"
            } else {
                match c.signal {
                    State::Denied => "未授权 · 手动",
                    State::Silent => "无信号 · 手动",
                    State::Asking => "等待授权",
                    State::Waiting => "等待读数",
                    State::Live => "倾斜重力",
                    State::Off => "手动重力",
                }
            };
            p.text(
                x,
                y - r - 11. * u,
                11. * u,
                label,
                Align::Center,
                of(IVORY, 0.99),
            );
            if mobile
                && !paused
                && p.pill(
                    id("compass-input"),
                    x - 40. * u,
                    y + r + 7. * u,
                    80. * u,
                    31. * u,
                    if armed { "改用手指" } else { "用倾斜" },
                    false,
                )
            {
                if armed {
                    c.hand = Some(v);
                    c.signal = State::Off
                } else {
                    retry = true;
                    c.hand = None;
                    c.signal = State::Asking;
                }
            }
        }
        if retry {
            cx.touch.motion.request(TILT);
        }
        if !paused {
            c.shown = v;
            self.w.lean(direction(v, axes));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pixel_rounding_at_the_rim_does_not_change_the_law() {
        let right = gravity([1., 0., 0.]);
        for px in -10..=10 {
            let dy = px as f32 / 10.;
            assert_eq!(unit(24. / 21., dy / 21.), right);
            assert_eq!(unit(-24. / 21., dy / 21.), [-1., 0.]);
            assert_eq!(unit(dy / 21., 24. / 21.), [0., 1.]);
            assert_eq!(unit(dy / 21., -24. / 21.), [0., -1.]);
        }
        assert!(unit(1., 0.06)[1] > 0.);
        assert_eq!(unit(0.5, 0.01), [0.5, 0.01]);
    }
    #[test]
    fn finger_and_tilt_are_the_same_vector_in_a_turned_world() {
        let axes = [V3::Z, V3::X, V3::Y];
        assert_eq!(direction(gravity([0., 1., 0.]), axes), V3::X);
        assert_eq!(direction(unit(-2., 0.), axes), -V3::Z);
        assert_eq!(gravity([-0.3, 0.4, 0.]), unit(-3., 4.));
        assert_eq!(unit(0.03, 0.02), [0.; 2]);
        assert_eq!(gravity([0., 0., -1.]), [0.; 2]);
        assert_eq!(unit(f32::NAN, 0.), [0.; 2]);
    }
}
