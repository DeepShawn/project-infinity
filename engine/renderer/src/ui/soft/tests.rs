use super::*;

fn raster(ui: &Ui) -> Buffer {
    let mut image = Buffer::default();
    image.size(64, 64);
    image.clear([0; 3]);
    draw(
        &mut image,
        ui,
        Mask {
            data: &[255; 16],
            side: 4,
        },
        &Buffer::default(),
    );
    image
}
fn stamp_count(img: &Buffer) -> usize {
    img.ink.iter().filter(|p| p[0] > 120).count()
}
#[test]
fn signed_distance_and_rotated_strokes_hit_the_same_pixels() {
    let mut ui = Ui::new();
    let c = [1.; 4];
    ui.disc(32., 32., 16., c);
    let answer = stamp_count(&raster(&ui));
    assert!((790..=820).contains(&answer), "{answer}");
    ui.clear();
    ui.ring(32., 32., 16., 2., c);
    assert!((165..=205).contains(&stamp_count(&raster(&ui))));
    for a in 0..32 {
        ui.clear();
        let (s, t) = (a as f32 * TAU / 32.).sin_cos();
        ui.line(
            32. - 22. * s,
            32. - 22. * t,
            32. + 22. * s,
            32. + 22. * t,
            3.,
            c,
        );
        let pixels = raster(&ui);
        let area: f32 = pixels.ink.iter().map(|p| p[0] as f32 / 255.).sum();
        assert!((area - 139.).abs() < 3., "angle {a}, area {area}");
    }
}

#[test]
fn facets_and_fractional_scissors_respect_pixel_centres() {
    let mut ui = Ui::new();
    let c = [1.; 4];
    ui.clip = [1.5, 0., 25.5, 40.];
    ui.facet([0., 0.], [40., 0.], [0., 40.], c, c);
    let img = raster(&ui);
    assert_eq!(img.ink[0][0], 0);
    assert_eq!(img.ink[1][0], 128);
    assert_eq!(img.ink[2][0], 255);
    assert_eq!(img.ink[25][0], 128);
    assert_eq!(img.ink[20 + 25 * 64][0], 0);
    assert_eq!(img.ink[19 + 19 * 64][0], 255);
}
#[test]
fn ink_preserves_order_dpr_and_transparency() {
    let mut ui = Ui::new();
    ui.begin(32., 32., 2.);
    ui.rect(0., 0., 20., 20., 0., [1., 0., 0., 1.]);
    ui.rect(8., 8., 22., 22., 0., [0., 0., 1., 0.5]);
    let p = raster(&ui);
    assert_eq!(p.ink[15 + 15 * 64], [255, 0, 0, 255]);
    assert_eq!(p.ink[16 + 16 * 64], [127, 0, 128, 255]);
    assert_eq!(p.ink[43 + 43 * 64], [0, 0, 128, 255]);
}
#[test]
fn ring_field_and_wave_are_sampled_from_data() {
    let mut ui = Ui::new();
    ui.ripple(4., 4., 56., 56., [-1., 1., -1., 1.]);
    let wave = raster(&ui);
    let [r, _, b, _] = wave.ink[16 + 32 * 64];
    assert!(b > r);
    let [r, _, b, _] = wave.ink[48 + 32 * 64];
    assert!(b < r);
    ui.clear();
    ui.arc(32., 32., 20., 3., 0., TAU / 4., [1.; 4]);
    let arc = raster(&ui);
    assert!(arc.ink[46 + 46 * 64][0] > 200 && arc.ink[18 + 18 * 64][0] == 0);
    ui.clear();
    ui.lens([32., 32.], 31., 2., [0., 0.], [-0.25, 0.75], 0.25);
    let centred = raster(&ui);
    ui.clear();
    ui.lens([32., 32.], 31., 2., [0.45, -0.33], [-0.25, 0.75], 0.25);
    let other = raster(&ui);
    let moved = other
        .ink
        .iter()
        .zip(&centred.ink)
        .filter(|(a, b)| a[0].abs_diff(b[0]) > 8)
        .count();
    assert!(moved > 100, "{moved}");
}
