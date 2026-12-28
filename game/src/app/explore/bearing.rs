//! A target in the world and its hit area need not be at the same place.
//! Keep a leader to the projection and prefer an arrow at the true bearing.
#[derive(Clone, Copy, Debug)]
pub(super) struct Marker {
    pub(super) at: [f32; 2],
    pub(super) aim: [f32; 2],
    pub(super) label_left: bool,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Lane {
    pub(super) low: [f32; 2],
    pub(super) high: [f32; 2],
    origin: [f32; 2],
}
impl Lane {
    pub(super) fn new(size: [f32; 2], safe: [f32; 4], u: f32, town: bool) -> Self {
        let [w, h] = size;
        let [sl, st, sr, sb] = safe;
        // A 44-unit target, the 44-unit ruler and six units of daylight.
        // The town's 28-unit pill can have a 40-unit hit area.
        let mut low = [sl + 26. * u, st + if town { 143. } else { 100. } * u];
        let mut high = [w - sr - 72. * u, h - sb - 85. * u];
        let mut origin = [w * 0.5, h * 0.5];
        let fallback = [(w + sl - sr) * 0.5, (h + st - sb) * 0.5];
        for j in 0..2 {
            if low[j] >= high[j] {
                low[j] = fallback[j];
                high[j] = low[j];
            }
            let inset = ((high[j] - low[j]) * 0.1).min(9. * u);
            origin[j] = origin[j].clamp(low[j] + inset, high[j] - inset);
        }
        Self { low, high, origin }
    }
    /// Normalize before converting cosmic distances to screen floats.
    /// The only bearing with no preferred turn points straight behind us.
    fn direction([x, y]: [f64; 2]) -> [f32; 2] {
        let k = x.abs().max(y.abs());
        if !x.is_finite() || !y.is_finite() || k == 0. {
            return [0., -1.];
        }
        let v = [(x / k) as f32, (y / k) as f32];
        let norm = v[0].hypot(v[1]);
        [v[0] / norm, v[1] / norm]
    }
    /// The scale's number extends farther into the scene than the slider.
    /// Only shorten the lane when the marker would cover that number.
    pub(super) fn clear_scale(
        mut self,
        projected: Option<[f32; 2]>,
        toward: [f64; 2],
        readout: [f32; 4],
        u: f32,
    ) -> Marker {
        let hit = self.place(projected, toward);
        let [x, top, _, bottom] = readout;
        let edge = x - 26. * u;
        if hit.at[0] > edge
            && edge > self.origin[0]
            && hit.at[1] >= top - 22. * u
            && hit.at[1] <= bottom + 22. * u
        {
            self.high[0] = edge;
            return self.place(projected, toward);
        }
        hit
    }
    fn place(self, projected: Option<[f32; 2]>, toward: [f64; 2]) -> Marker {
        let clamp = |p: [f32; 2]| std::array::from_fn(|i| p[i].clamp(self.low[i], self.high[i]));
        let (at, aim) = if let Some(goal) = projected.filter(|g| g.iter().all(|v| v.is_finite())) {
            let at: [f32; 2] = clamp(goal);
            let d = [goal[0] - at[0], goal[1] - at[1]];
            let aim = if d[0].hypot(d[1]) > 2. {
                Self::direction(d.map(f64::from))
            } else {
                [0., 0.]
            };
            (at, aim)
        } else {
            let aim = Self::direction(toward);
            let mut t = f32::INFINITY;
            for (i, &v) in aim.iter().enumerate() {
                if v != 0. {
                    let edge = if v > 0. { self.high[i] } else { self.low[i] };
                    t = t.min((edge - self.origin[i]) / v);
                }
            }
            let at = clamp(std::array::from_fn(|i| self.origin[i] + aim[i] * t));
            (at, aim)
        };
        let across = (self.high[0] - self.low[0]) * 0.5;
        let label_left = at[0] > self.low[0] + across;
        Marker {
            at,
            aim,
            label_left,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portrait_bug_has_a_visible_target_and_a_distinct_hit_area() {
        let u = 0.82;
        let lane = Lane::new([320., 568.], [0.; 4], u, true);
        let old = [152., 86.];
        let pill_bottom = 115. * u;
        assert!(old[1] - 22. * u < pill_bottom);
        let marker = lane.place(Some(old), [0., 0.]);
        assert!(marker.at[1] - 22. * u > pill_bottom);
        assert_eq!(marker.aim, [0., -1.]);
        assert_eq!(marker.at[0], old[0]);
        assert_eq!(lane.place(Some([132., 250.]), [1., 1.]).at, [132., 250.]);
    }
    #[test]
    fn avoid_the_readout_without_moving_targets_above_or_below_it() {
        let lane = Lane::new([390., 844.], [0.; 4], 1., true);
        let scale = [276., 409., 390., 435.];
        let goal = [300., 428.];
        let direction = [1., 0.];
        for p in [None, Some(goal)] {
            let m = lane.clear_scale(p, direction, scale, 1.);
            assert!(m.at[0] + 22. < scale[0]);
            assert_eq!(m.aim, [1., 0.]);
            assert!(m.label_left);
        }
        for y in [350., 494.] {
            let m = lane.clear_scale(Some([goal[0], y]), direction, scale, 1.);
            assert_eq!(m.at, [goal[0], y]);
            assert_eq!(m.aim, [0., 0.]);
        }
    }
    #[test]
    fn directions_hit_the_correct_edge_and_avoid_the_ruler() {
        for (size, padding) in [
            ([320., 568.], [0.; 4]),
            ([390., 844.], [0., 47., 0., 34.]),
            ([568., 320.], [30., 0., 30., 14.]),
            ([844., 390.], [49., 0., 47., 21.]),
            ([470., 470.], [11., 27., 18., 13.]),
            ([1024., 768.], [0., 22., 0., 18.]),
            ([1600., 900.], [0.; 4]),
        ] {
            let [w, h]: [f32; 2] = size;
            let u = (w.min(h) / 390.).clamp(0.82, 1.45);
            for town in [true, false] {
                let lane = Lane::new(size, padding, u, town);
                for a in -40..=40 {
                    for b in -40..=40 {
                        let toward = [f64::from(a), f64::from(b)];
                        let m = lane.place(None, toward);
                        assert!(m.at[0] >= padding[0] + 22. * u);
                        assert!(m.at[0] + 22. * u < w - padding[2] - 44. * u);
                        assert!(m.at[1] - 22. * u > padding[1] + if town { 115. } else { 67. } * u);
                        assert!(m.at[1] + 22. * u < h - padding[3] - 54. * u);
                        assert!(
                            m.at.iter()
                                .enumerate()
                                .any(|(i, &v)| (v - lane.low[i]).abs() < 0.001
                                    || (v - lane.high[i]).abs() < 0.001)
                        );
                        let [x, y] = [m.at[0] - lane.origin[0], m.at[1] - lane.origin[1]];
                        assert!(x * m.aim[0] + y * m.aim[1] > 0.);
                        assert!((x * m.aim[1] - y * m.aim[0]).abs() < 0.001);
                        let free = lane.place(Some(m.at), toward);
                        assert_eq!(free.at, m.at);
                        assert_eq!(free.aim, [0., 0.]);
                        assert_eq!(free.label_left, m.label_left);
                    }
                }
            }
        }
    }

    #[test]
    fn no_infinities_on_a_collapsed_window_or_at_an_extreme_scale() {
        for size in [[0., 0.], [70., 180.], [300., 188.], [320., 568.]] {
            let l = Lane::new(size, [22., 36., 22., 18.], 0.82, true);
            for v in [
                [f64::MAX, 1e-298],
                [0., 0.],
                [-1e-300, 1e-300],
                [f64::INFINITY, f64::NAN],
                [f64::NAN, 1.],
                [1., f64::NAN],
            ] {
                let m = l.place(None, v);
                assert!(m.at.into_iter().chain(m.aim).all(f32::is_finite));
            }
        }
    }
}
