use super::{bearing::Marker, gem};
use crate::app::pen::*;
use inf_renderer::Align;

pub(super) fn paint(
    p: &mut Pen,
    m: Marker,
    projection: Option<[f32; 2]>,
    ground: bool,
    law: &str,
) -> [f32; 2] {
    let [x, y] = m.at;
    let u = p.u;
    let light = [1., 0.86, 0.56];
    if let Some([px, py]) = projection {
        // The column always marks the original point on the terrain.
        if ground {
            p.ui.line2(
                px,
                py,
                px,
                py - 210. * u,
                2.2,
                of(light, 0.75),
                of(light, 0.),
            );
        }
        if (px - x).hypot(py - y) > 5. * u {
            p.ui.line2(px, py, x, y, 1.1 * u, of(light, 0.48), of(light, 0.88));
            p.ui.ring(px, py, 3. * u, u, of(light, 0.88));
        }
    }
    let name = format!("{law}之核");
    let span = p.width(&name, 12. * u);
    let side = if m.label_left { -1. } else { 1. };
    let tip = if side * m.aim[0] > 0.65 {
        24. * u
    } else {
        13. * u
    };
    let cx = x + side * (tip + span * 0.5);
    p.ui.shade(
        cx - span * 0.5 - 4. * u,
        y - 10. * u,
        span + 8. * u,
        20. * u,
        8. * u,
        6. * u,
        of(INK, 0.64),
    );
    p.text(
        cx,
        y + 4. * u,
        12. * u,
        &name,
        Align::Center,
        of(light, 0.98),
    );
    p.ui.disc(x, y, 8.5 * u, of(INK, 0.73));
    gem(p, x, y, 5. * u, 1.);
    let [dx, dy] = m.aim;
    if [dx, dy] != [0., 0.] {
        for k in [-1., 1.] {
            p.ui.line(
                x + (10. * dx - 5. * dy * k) * u,
                y + (10. * dy + 5. * dx * k) * u,
                x + 16. * dx * u,
                y + 16. * dy * u,
                1.8 * u,
                of(light, 0.95),
            );
        }
    }
    let beat = (p.time as f32 * 0.5).fract();
    let r = (9. + 9. * beat) * u;
    p.ui.ring(x, y, r, 1., of(BRASS, 0.6 * (1. - beat)));
    // Names in the solar-system view avoid the centre of the label.
    [cx, y]
}
