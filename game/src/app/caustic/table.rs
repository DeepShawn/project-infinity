//! Arrival matrix. One column per emitted flash, one row per optical path.
//! The buttons seek the actual timestamp, even when the displayed seconds
//! round to the same value. Shutter membership comes from Plate::closed.
use super::{Act, Camera, draw::*};
use crate::app::{
    panel::Area,
    pen::*,
    touch::{id, nth},
};
use crate::caustic::SECONDS;

impl Camera {
    pub(super) fn timetable(&self, p: &mut Pen, b: Area, u: f32, a: &mut Act) {
        let plate = self.d.plate();
        let rays = plate.sky.images();
        let clock = self.d.time();
        let visible = plate.closed(self.d.task(), clock);
        let pulses = plate.signal.pulses();
        let n = pulses.len();
        let count = rays.len();
        let title = 46. * u;
        let h = ((b.h - title) / count as f32).min(68. * u);
        let used = title + h * count as f32;
        let table = b.row((b.h - used) * 0.5, used);
        let names = (78. * u).min(b.w - 40. * n as f32 * u);
        let lag = if n == 1 {
            (0.27 * b.w).min(118. * u)
        } else {
            0.
        };
        let col0 = names + lag;
        let column = |row: Area, i| row.slice(col0, row.w - col0).cell(i, n);
        let head = table.row(0., title);
        p.ui.rect(
            table.x,
            table.y,
            table.w,
            used,
            11. * u,
            of([0.029, 0.072, 0.132], 0.94),
        );
        p.ui.stroke(table.x, table.y, table.w, used, 11. * u, u, of(SKY, 0.19));
        head.slice(0., names)
            .row(0., 23. * u)
            .say(p, "光路", 14.5 * u, PEARL);
        head.slice(0., names)
            .row(22. * u, 22. * u)
            .say(p, "倍率", 12.5 * u, SILVER);
        if n == 1 {
            head.slice(names, lag).say(p, "延迟 / 秒", 14. * u, SILVER);
        }
        for (i, flash) in pulses.iter().enumerate() {
            let col = column(head, i);
            col.row(0., 23. * u).say(p, flash.name(), 14.6 * u, PEARL);
            col.row(22. * u, 22. * u)
                .say(p, &format!("{:.4} 发", flash.time), 12.5 * u, SILVER);
        }
        for (i, image) in rays.iter().enumerate() {
            let row = table.row(title + i as f32 * h, h);
            let mid = row.slice(0., names);
            let tone = colour(image.gain);
            let focus = self.focus == i;
            p.ui.line(
                row.x + 4. * u,
                row.y,
                row.x + row.w - 4. * u,
                row.y,
                u,
                of(SKY, 0.17),
            );
            if focus {
                p.ui.rect(row.x, row.y + 5. * u, 2.5 * u, h - 10. * u, u, of(tone, 1.));
            }
            let kind = if image.gain > 0. { "正" } else { "反" };
            mid.row(0., h * 0.51)
                .say(p, &format!("{}  ·  {kind}", i + 1), 14.2 * u, tone);
            mid.row(h * 0.48, h * 0.47).say(
                p,
                &format!("{:.2} 倍", image.gain.abs()),
                12.2 * u,
                SILVER,
            );
            if n == 1 {
                row.slice(names, lag).say(
                    p,
                    &format!("+{:.4}", SECONDS * image.delay),
                    13.7 * u,
                    SILVER,
                );
            }
            for (index, e) in plate
                .echoes()
                .iter()
                .enumerate()
                .filter(|(_, e)| e.path == i)
            {
                let id = nth(id("lens-echo"), e.path * 6 + e.pulse);
                let active = visible.contains(e);
                let selected = focus && e.arrival == clock;
                let col = column(row, e.pulse);
                let ink = if active { JADE } else { tone };
                let label = if n > 3 {
                    format!("{:.3}", e.arrival)
                } else {
                    format!("{:.4}", e.arrival)
                };
                if col.button(p, id, &label, ink, active, u) {
                    *a = Act::Catch(index);
                }
                if selected {
                    p.ui.stroke(
                        col.x + 2.5 * u,
                        col.y + 3. * u,
                        col.w - 5. * u,
                        col.h - 6. * u,
                        8. * u,
                        1.2 * u,
                        of(PEARL, 0.94),
                    );
                }
            }
        }
        if b.h - used >= 55. * u {
            b.row(0., (b.h - used) * 0.5)
                .say(p, "点抵达时刻 · 亮格在快门内", 14. * u, SILVER);
        }
    }
}
