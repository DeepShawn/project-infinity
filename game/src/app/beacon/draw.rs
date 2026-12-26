//! Pilot chart and the watch. All controls use the same physical viewport
//! and safe area, including when rotating in the middle of a crossing.
use super::{Act, Beacon, Hazard, View, scene};
use crate::app::{
    pen::*,
    touch::{Key, id},
};
use crate::tide::{ARCH, BRIDGE, DRAUGHT, HEIGHT, LENS, PIER, STEPS, voyage::Leg};
use inf_renderer::Align;

mod dial;
mod marks;

const WATER: [f32; 3] = [0.47, 0.86, 0.85];
const PAPER: [f32; 3] = [0.045, 0.081, 0.115];
const MUTED: [f32; 3] = [0.67, 0.75, 0.78];

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub rect: [f32; 4],
    nav: [f32; 3],
    panel: [f32; 4],
    scale: f32,
}
impl Frame {
    pub fn new(w: f32, h: f32, [sl, st, sr, sb]: [f32; 4], u: f32) -> Self {
        let aw = (w - sl - sr).max(1.);
        let ah = (h - st - sb).max(1.);
        let wide = aw > 558. * u && aw > ah * 1.03;
        let heading = (54. * u).min(ah * 0.15);
        let pad = (12. * u).min(aw * 0.04);
        let (left, px, py, pw, ph, mh) = if wide {
            let pw = (aw * 0.45).clamp(305. * u, 436. * u);
            let ph = ah.min(434. * u);
            (
                aw - pw,
                sl + aw - pw,
                st + 0.5 * (ah - ph),
                pw,
                ph,
                ah - heading,
            )
        } else {
            let ph = (ah * 0.452).clamp(312. * u, 398. * u).min(ah * 0.589);
            let pw = aw.min(521. * u);
            (
                aw,
                sl + (aw - pw) * 0.5,
                st + ah - ph,
                pw,
                ph,
                ah - heading - ph,
            )
        };
        let mw = left.min(1.7 * mh.max(aw * 0.48)).max(1.);
        let mh0 = mh.min(0.966 * mw).max(1.);
        let rect = [
            sl + 0.5 * (left - mw),
            st + heading + 0.5 * (mh - mh0),
            mw,
            mh0,
        ];
        let nav = [sl, st + heading * 0.5, left];
        let panel = [px + pad, py + pad * 0.5, pw - 2. * pad, ph - pad];
        let scale = u.min(panel[3] / 300.).min(panel[2] / 276.);
        Self {
            rect,
            nav,
            panel,
            scale,
        }
    }
}
fn time(min: u16) -> String {
    format!("{:02}:{:02}", min / 60, min % 60)
}
fn clock(tick: u16) -> String {
    format!("{}:{:02}", time(tick / STEPS), tick % STEPS * 15)
}
fn angle(x: f64) -> f64 {
    inf_core::m::asin(x) * 180. / inf_core::m::PI
}
fn fit(
    p: &mut Pen,
    x: f32,
    y: f32,
    width: f32,
    size: f32,
    label: &str,
    align: Align,
    color: [f32; 3],
) {
    let px = size * (width / p.width(label, size).max(1.)).min(1.);
    p.text(x, y, px, label, align, of(color, 1.));
}

impl Beacon {
    pub(super) fn draw(&self, p: &mut Pen, f: Frame, view: View) -> Act {
        let [x, y, w, h] = f.rect;
        let [nx, ny, nw] = f.nav;
        let u = p.u;
        let back = p.touch.struck(Key::Escape) || p.touch.back;
        // The scene pass only touches the chart. Fill its four margins.
        p.ui.rect(0., 0., p.w, y + 0.5, 0., of(INK, 1.));
        p.ui.rect(0., y + h - 0.5, p.w, p.h - y - h + 1., 0., of(INK, 1.));
        p.ui.rect(0., y, x + 0.5, h, 0., of(INK, 1.));
        p.ui.rect(x + w - 0.5, y, p.w - x - w + 1., h, 0., of(INK, 1.));
        let tight = nw < 315. * u;
        let title = if tight {
            "潮汐信标"
        } else {
            "岫舟丙  ·  潮汐信标"
        };
        p.spaced(
            nx + nw * 0.5,
            ny + 5. * u,
            15. * u,
            0.12,
            title,
            Align::Center,
            of(IVORY, 1.),
        );
        self.mark(p, view);
        if self.guide {
            return self.guide_page(p, back);
        }
        let mut act = Act::Stay;
        if p.orb(id("back"), nx + 27. * u, ny, 17. * u, Icon::Back, 0.)
            .clicked
            || back
        {
            act = Act::Back
        }
        if p.pill(
            id("beacon-guide"),
            nx + nw - 61. * u,
            ny - 18. * u,
            54. * u,
            36. * u,
            "图例",
            false,
        ) || p.touch.struck(Key::H)
        {
            act = Act::Guide
        }
        if p.pill(
            id("beacon-zoom"),
            x + w - 75. * u,
            y + h - 47. * u,
            65. * u,
            37. * u,
            if self.zoom { "全景" } else { "跟随" },
            self.zoom,
        ) || p.touch.struck(Key::F)
        {
            act = Act::Focus
        }
        if self.watch.finished() {
            self.complete(p, f, &mut act)
        } else {
            self.controls(p, f, &mut act)
        }
        act
    }
    fn guide_page(&self, p: &mut Pen, back: bool) -> Act {
        let [l, t, r, b] = p.safe;
        let width = (p.w - l - r - 20. * p.u).min(440. * p.u);
        let ht = (p.h - t - b - 12. * p.u).min(396. * p.u);
        let u = p.u.min(width / 340.).min(ht / 358.);
        let x = l + 0.5 * (p.w - l - r - width);
        let y = t + 0.5 * (p.h - t - b - ht);
        p.ui.rect(0., 0., p.w, p.h, 0., of(INK, 0.81));
        p.ui.grad(x, y, width, ht, 13. * u, of(PAPER, 1.), of(INK, 1.));
        p.ui.stroke(x, y, width, ht, 13. * u, 1., of(BRASS, 0.58));
        let mid = x + width * 0.5;
        p.spaced(
            mid,
            y + 34. * u,
            18. * u,
            0.2,
            "收集落日",
            Align::Center,
            of(BRASS, 1.),
        );
        for (i, (a, b)) in [
            (
                "一   趁落潮走上镜滩，取回透镜。",
                "徒步 15 分钟，沿途地面都要露出水面。",
            ),
            (
                "二   顺涨潮划到东港，接上灯芯。",
                "水深至少 1.5 米。船舱高 1.8 米，桥底高 6.5 米。",
            ),
            (
                "三   绕开桥墩，赶在日落时回到灯塔。",
                "航行 30 分钟。抵达时太阳仰角须在 0° 至 4°。",
            ),
            (
                "拖动潮线选出发时刻，按左右微调一分钟。",
                "潮线按轨道计算。出发后每 15 秒测一次水深。",
            ),
            (
                "倒行可回到遇险前，撤段可重选上一段。",
                "时间从星历起点计。海面采用平衡潮近似。",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let top = y + (69. + 54. * i as f32) * u;
            fit(
                p,
                x + 17. * u,
                top,
                width - 34. * u,
                14. * u,
                a,
                Align::Left,
                IVORY,
            );
            fit(
                p,
                x + 17. * u,
                top + 20. * u,
                width - 34. * u,
                12. * u,
                b,
                Align::Left,
                MUTED,
            );
        }
        if p.pill(
            id("beacon-close"),
            mid - 76. * u,
            y + ht - 51. * u,
            152. * u,
            40. * u,
            "回到海图",
            true,
        ) || back
            || p.touch.struck(Key::H)
        {
            Act::Guide
        } else {
            Act::Stay
        }
    }
    fn complete(&self, p: &mut Pen, f: Frame, act: &mut Act) {
        let [x, y, w, h] = f.panel;
        let mid = x + w * 0.5;
        let u = f.scale;
        let top = y + h * 0.1;
        let pt = self.watch.position(&self.coast).point;
        p.spaced(
            mid,
            top + 12. * u,
            22. * u,
            0.25,
            "信标点亮",
            Align::Center,
            of(BRASS, 1.),
        );
        fit(
            p,
            mid,
            top + 45. * u,
            w,
            13.8 * u,
            &format!(
                "{} · 太阳仰角 {:.2}° · 潮位 {:+.2} 米",
                time(pt.tick / STEPS),
                angle(pt.light),
                pt.water
            ),
            Align::Center,
            IVORY,
        );
        for (i, label) in ["镜滩取镜", "穿桥入港", "绕行点灯"].iter().enumerate() {
            let t = self.watch.log().get(i).unwrap();
            let ty = top + h * (0.35 + 0.125 * i as f32);
            p.text(x + 14. * u, ty, 14. * u, label, Align::Left, of(WATER, 1.));
            p.text(
                x + w - 14. * u,
                ty,
                15. * u,
                &format!("{}    →    {}", time(t.depart), time(t.arrival())),
                Align::Right,
                of(IVORY, 1.),
            );
            p.ui.line(
                x + 14. * u,
                ty + 11. * u,
                x + w - 14. * u,
                ty + 11. * u,
                0.8,
                of(IVORY, 0.16),
            );
        }
        let by = y + h - 54. * u;
        if p.pill(
            id("beacon-undo"),
            x,
            by,
            w * 0.34,
            44. * u,
            "重选返航",
            false,
        ) || p.touch.struck(Key::Z)
        {
            *act = Act::Undo
        }
        if p.pill(
            id("beacon-land"),
            x + w * 0.37,
            by,
            w * 0.63,
            44. * u,
            "登陆原址 · 探索",
            true,
        ) || p.touch.struck(Key::Enter)
        {
            *act = Act::Land
        }
    }
}
