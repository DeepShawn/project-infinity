//! Compare optical area to actual pixels. This calibration scene isolates
//! the shader from terrain, weather and the separate orbital tests.
use super::LandView;
use crate::{Frame, Layer, Look, deep::Camera};
use inf_core::{Quat, V3, m, v3};
use inf_universe::{
    eclipse::{Discs, Sunlight, View, overlap},
    system::Where,
};

pub(crate) fn compare(size: (u32, u32), mut paint: impl FnMut(&Frame<'_>) -> Vec<u8>) {
    let short = f64::from(size.0.min(size.1));
    let r = 0.003;
    let scale = m::tan(r) * 2.;
    let tan = [
        scale * f64::from(size.0) / short,
        scale * f64::from(size.1) / short,
    ];
    let radius_px = short / 4.;
    let area = m::PI * radius_px * radius_px;
    let mut base = 0.;
    for offset in [2.3, 1.5, 1., 0.5, 0., -0.5, -1., -1.5, -2.3] {
        let angle = offset * r;
        let covered = overlap(offset.abs(), 1.);
        let sun = -V3::Z;
        let solar = Sunlight {
            sun,
            radius: r,
            shade: Some((
                Where::Moon(1, 0),
                Discs {
                    sun,
                    moon: v3(m::sin(angle), 0., -m::cos(angle)),
                    view: View {
                        sun_radius: r,
                        centre: [offset, 0.],
                        altitude: 1.,
                        covered,
                        radius: 1.,
                    },
                },
            )),
        };
        let view = LandView {
            planet: 1,
            cam: Camera {
                eye: sun * 6_000_020.,
                axes: [V3::X, V3::Y, V3::Z],
                tan,
                time: 0.,
            },
            radius: 6_000_000.,
            tiles: &[],
            tide: Default::default(),
            fade: 1.,
            sun,
            sun_color: [1., 0.9, 0.7],
            bright: solar.remaining() as f32,
            solar: Some(solar),
            filtered: true,
            air: [0.; 3],
            scale: 8000.,
            cloud: 0.,
            cloud_tint: [1.; 3],
            cloud_height: 4500.,
            seed: 0.,
            sea: 0,
            plant: [0.; 3],
            living: false,
            realm: 0.,
            sky: 0.,
            sky_turn: Quat::ID,
            wild: None,
        };
        let image = paint(&Frame {
            layers: &[Layer::Land(view)],
            mirror: false,
            look: Look::solar_filter(tan),
        });
        assert_eq!(image.len(), (size.0 * size.1 * 4) as usize);
        let width = size.0 as usize;
        let mut count = 0;
        let mut centre = 0.;
        for (i, p) in image.chunks_exact(4).enumerate() {
            if p[0] > 125 {
                count += 1;
                centre += (i % width) as f64 + 0.5 - f64::from(size.0) / 2.;
            }
        }
        let n = f64::from(count);
        if offset == 2.3 {
            base = n
        }
        println!(
            "solar {offset:.1}, lit {n}, remaining {:.6}, expected {:.6}, centre {:.2}",
            n / base,
            solar.remaining(),
            centre / n.max(1.)
        );
        // Allow a band one pixel wide on each circumference for filtering.
        let slack = 4. / radius_px;
        assert!((base / area - 1.).abs() < slack);
        assert!((n / base - solar.remaining()).abs() < slack);
        if offset == 0. {
            assert!(n / base < 0.002);
            let peak = image.chunks_exact(4).map(|p| p[0]).max().unwrap();
            println!("totality peak {peak}");
            assert!(peak < 48, "residual light on coincident limbs");
        }
        if offset.abs() == 1. {
            assert!(centre * offset < -n);
        }
    }
}
