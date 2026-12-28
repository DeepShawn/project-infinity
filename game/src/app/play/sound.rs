use super::{Kind, Snd, V4};
use inf_audio::{PATHS, Strike, Tap};
use inf_physics::rigid::acoustics::{Arrival, Paths};

pub(super) fn pan(a: &Arrival, right: V4, size: f64) -> f32 {
    if a.apparent < 0.3 * size {
        0.
    } else {
        a.pan(right)
    }
}

// A single impulsive event is coherent along all of its paths. Limit
// summed gain when close copies of the same event coincide at the ear.
pub(super) fn strike(
    paths: &Paths,
    right: V4,
    size: f64,
    kind: Kind,
    gain: f32,
    pitch: f32,
    stretch: f64,
) -> Option<Snd> {
    let mut taps = [Tap::default(); PATHS];
    let mut total = 0.;
    for (tap, a) in taps.iter_mut().zip(paths.arrivals()) {
        tap.gain = a.level(size);
        tap.pan = pan(a, right, size);
        tap.seconds = (a.seconds() * stretch) as f32;
        total += tap.gain;
    }
    if total <= 0. {
        return None;
    }
    for tap in &mut taps {
        tap.gain *= gain / total.max(1.)
    }
    Some(Snd::Strike(Strike { kind, pitch, taps }))
}

/// Preserve the original gain of an isolated path by normalising the
/// complete strike first. Keep the microphone model identical to the lab.
pub(crate) fn knock(
    paths: &Paths,
    right: V4,
    size: f64,
    stretch: f64,
    solo: Option<usize>,
) -> Option<Snd> {
    let Snd::Strike(mut ring) = strike(paths, right, size, Kind::Metal, 1.2, 0.76, stretch)? else {
        return None;
    };
    if let Some(i) = solo {
        paths.arrivals().get(i)?;
        for (j, tap) in ring.taps.iter_mut().enumerate() {
            if j != i {
                tap.gain = 0.;
            }
        }
    }
    Some(Snd::Strike(ring))
}

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::{v3, v4};
    use inf_physics::rigid::{
        Arena,
        acoustics::{Point, listen},
    };
    use inf_spacetime::Gate;
    #[test]
    fn a_side_exit_changes_the_loud_ear_of_a_single_strike() {
        let mut arena = Arena::default();
        let side = v4(4., 0., 0., 0.);
        arena.net.gates.extend([
            Gate::upright(0, side, -V4::X, v3(1., 1., 1.)),
            Gate::upright(1, -side, V4::X, v3(1., 1., 1.)),
        ]);
        arena.net.connect(0, 1);
        let paths = listen(
            &arena,
            Point::default(),
            Point {
                space: 1,
                pos: V4::ZERO,
            },
        );
        for (k, right) in [(1., V4::X), (-1., -V4::X)] {
            let Some(Snd::Strike(s)) = strike(&paths, right, 1., Kind::Stone, 0.5, 1., 1.) else {
                panic!()
            };
            assert_eq!(s.taps[0].pan, k);
            assert!((s.taps[0].seconds - 8. / 343.).abs() < 1e-6);
            assert!(s.taps[0].gain < 0.5);
        }
        arena.net.disconnect(1);
        let paths = listen(
            &arena,
            Point::default(),
            Point {
                space: 1,
                pos: V4::ZERO,
            },
        );
        assert!(strike(&paths, V4::X, 1., Kind::Stone, 0.5, 1., 1.).is_none());
    }
}
