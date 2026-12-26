//! The same six gate handles in a live reading and in the workshop.
//! Distinct heights and colours make even three crossed pairs legible.
use super::{pen::*, touch::nth};
use inf_renderer::Align;
pub const MARKS: [&str; 8] = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛"];
pub const MINT: [f32; 3] = [0.52, 0.91, 0.78];
pub const CORAL: [f32; 3] = [1., 0.57, 0.44];
pub const BANDS: [[f32; 3]; 4] = [BRASS, BLUE, MINT, CORAL];

/// Centreline of handles, not the top of the bands. The uppermost
/// connection rises 33 points and the bottom hit region ends at +20.
pub fn handles(
    p: &mut Pen,
    key: u64,
    [x, y, w]: [f32; 3],
    links: &[Option<u16>],
    widths: &[f64],
    selected: Option<u16>,
) -> Option<u16> {
    let count = links.len();
    debug_assert!(count <= 6 && widths.len() == count);
    let u = p.u;
    let step = w / count as f32;
    let center = |i: usize| x + step * (i as f32 + 0.5);
    let mut click = None;
    // Draw full spans first. Dark seams lift the vertical part over a crossed span.
    for (lane, (i, k)) in links
        .iter()
        .enumerate()
        .filter_map(|(i, &j)| {
            let k = usize::from(j?);
            (k > i && k < count).then_some((i, k))
        })
        .enumerate()
    {
        let (a, b) = (center(i), center(k));
        let bend = y - (33. - 5. * lane as f32) * u;
        let color = of(BANDS[lane % 4], 0.93);
        for q in [a, b] {
            p.ui.line(q, y - 14. * u, q, bend, 3.8 * u, of(INK, 0.96));
            p.ui.line(q, y - 14. * u, q, bend, 1.4 * u, color);
        }
        p.ui.line(a, bend, b, bend, 1.4 * u, color);
    }
    for (i, &j) in links.iter().enumerate() {
        let first = j.map_or(i, |k| i.min(usize::from(k)));
        let rank = links[..first]
            .iter()
            .enumerate()
            .filter(|(a, b)| b.is_some_and(|v| usize::from(v) > *a))
            .count();
        let picked = selected == Some(i as u16);
        let color = if picked {
            IVORY
        } else if j.is_some() {
            BANDS[rank % 4]
        } else {
            BLUE
        };
        let m = center(i);
        let k = m - step * 0.5;
        let q = p.press(nth(key, i), k + 0.5, y - 20. * u, step - 1., 40. * u);
        let pad = if count > 4 { 1.8 * u } else { 3. * u };
        p.ui.rect(
            k + pad,
            y - 15. * u,
            step - 2. * pad,
            31. * u,
            7. * u,
            of(color, if picked || q.down { 0.28 } else { 0.083 }),
        );
        p.ui.stroke(
            k + pad,
            y - 15. * u,
            step - 2. * pad,
            31. * u,
            7. * u,
            1.,
            of(color, if picked { 1. } else { 0.5 }),
        );
        if count > 4 || step < 56. * u {
            p.text(
                m,
                y - 1. * u,
                12.3 * u,
                MARKS[i],
                Align::Center,
                of(color, 1.),
            );
            let s = format!("{:.2}", widths[i]);
            let size = (10.8 * u).min((step - 6. * u) * 10.8 * u / p.width(&s, 10.8 * u).max(1.));
            p.text(m, y + 11. * u, size, &s, Align::Center, of(color, 0.94));
        } else {
            let s = format!("{} {:.2}", MARKS[i], widths[i]);
            let size = (13. * u).min((step - 9. * u) * 13. * u / p.width(&s, 13. * u).max(1.));
            p.text(m, y + size * 0.33, size, &s, Align::Center, of(color, 1.));
        }
        if q.clicked && click.is_none() {
            click = Some(i as u16)
        }
    }
    click
}
