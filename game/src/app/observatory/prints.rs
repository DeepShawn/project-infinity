//! The three ground cameras. The observatory itself samples the rooftop
//! instruments. They share a clock but not a viewpoint.
use super::{Act, Desk};
use crate::{
    app::{pen::*, touch::*},
    umbra::Network,
};
use inf_renderer::Align;

const GOLD: [f32; 3] = [1., 0.73, 0.41];
const IDS: [&str; 3] = ["sun-east", "sun-mid", "sun-west"];
const RETURN: [&str; 3] = ["day-east", "day-mid", "day-west"];
const BLUE: [f32; 3] = [0.45, 0.83, 0.91];

impl Desk {
    pub(super) fn day_book(&self, p: &mut Pen, net: &Network) -> Act {
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let u = p.u.min(w / 318.).min(h / 304.);
        p.u = u;
        let c = l + w / 2.;
        let step = (w / 3.).min(168. * u);
        let height = h.min(494. * u);
        let y = t + (h - height) / 2.;
        let extra = height / u - 304.;
        let ypos = |s: f32, k: f32| y + (s + extra * k) * u;
        let mut act = Act::Stay;
        let n = self.album.count();
        let mut line = |x, y, size, s: &str, color, alpha| {
            p.text(x, y, size * u, s, Align::Center, of(color, alpha));
        };
        line(c, ypos(29., 0.0), 20., "月影入城", IVORY, 1.);
        line(c, ypos(52., 0.07), 12.5, "站在街上，收齐三次半食", GOLD, 1.);
        let caption = if n == 3 {
            "三城的同一半，在不同的时刻。"
        } else {
            "月影遮住 48.5% 至 51.5% 时留影"
        };
        line(c, ypos(71., 0.10), 12., caption, IVORY, 0.8);
        if p.orb(
            id("day-back"),
            c - 1.5 * step + 27. * u,
            ypos(27., 0.),
            19. * u,
            Icon::Back,
            0.,
        )
        .clicked
        {
            act = Act::Album;
        }
        let radius = (step * 0.38).min((28. + extra * 0.22) * u);
        for (i, site) in net.sites.iter().enumerate() {
            let x = c + step * (i as f32 - 1.);
            let cy = ypos(134., 0.45);
            let shot = self.album.shot(i);
            let reticle = shot.and_then(|a| net.ground_view(a));
            let color = if reticle.is_some() { GOLD } else { BLUE };
            p.spaced(
                x,
                cy - radius - 9. * u,
                15. * u,
                0.08,
                &site.name,
                Align::Center,
                of(color, 0.95),
            );
            p.ui.ring(x, cy, radius + 3. * u, 1.2 * u, of(color, 0.7));
            if let Some(a) = reticle {
                p.ui.eclipse(x, cy, radius, a, 1.);
            } else {
                p.ui.disc(x, cy, radius, of(INK, 0.94));
                p.ui.line(x - radius, cy, x + radius, cy, 0.8 * u, of(BLUE, 0.29));
                p.ui.ring(x, cy, radius * 0.32, 1. * u, of(BLUE, 0.48));
            }
            let title = reticle.map_or("还未留影".to_string(), |a| {
                format!("{:.2}%", 100. * a.covered)
            });
            p.text(
                x,
                cy + radius + 20. * u,
                13.5 * u,
                &title,
                Align::Center,
                of(IVORY, 0.9),
            );
            let width = step - 12. * u;
            let left = x - width / 2.;
            if p.pill(
                id(IDS[i]),
                left,
                ypos(193., 0.84),
                width,
                42. * u,
                if shot.is_some() {
                    "再去街上"
                } else {
                    "上街追日"
                },
                shot.is_none(),
            ) {
                act = Act::Visit(i)
            }
            if let Some(a) = shot {
                let seconds = format!("+{} 秒", a.second);
                if p.pill(
                    id(RETURN[i]),
                    left,
                    ypos(241., 0.9),
                    width,
                    38. * u,
                    &seconds,
                    false,
                ) {
                    act = Act::Compare(i)
                }
            }
        }
        let note = if self.album_bad {
            "照片复算未通过，重新留影可替换"
        } else if n == 0 {
            "三个地点都能去，不需要星仪"
        } else {
            "点秒数，回到三城看同一刻"
        };
        p.text(
            c,
            ypos(297., 1.),
            12.5 * u,
            note,
            Align::Center,
            of(GOLD, 0.94),
        );
        act
    }
}
