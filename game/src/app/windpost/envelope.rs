//! Sharing only encodes the two nib masks and a known address.
use super::{Act, Letter};
use super::{Cx, panel::Area, paper};
use crate::app::{
    pen::*,
    touch::{Key, id},
};

impl Letter {
    pub(super) fn deliver(&mut self, cx: &mut Cx, op: Act) {
        let Some(card) = self.wind.postcard() else {
            return;
        };
        let save = card.save();
        let ok = match op {
            Act::File => cx.host.export("ink.infinity", &save.encode()),
            Act::Share => cx
                .host
                .share("掌中无限 · 寄画接笔", &cx.host.link(&save.to_code())),
            _ => cx.host.copy(&save.to_code()),
        };
        self.note = if !ok {
            "没能送出，请换一种方式"
        } else if op == Act::File {
            "已请求导出画信"
        } else if op == Act::Share {
            "已请求分享链接"
        } else {
            "已请求复制画信码"
        };
    }
    pub(super) fn envelope(&self, p: &mut Pen) -> Act {
        paper::night(p);
        let [x, y, r, b] = p.safe;
        let (w, h) = (p.w - x - r, p.h - y - b);
        let u = p.u.min(w / 296.).min(h / 302.);
        let span = (w - 20. * u).min(432. * u);
        let a = Area {
            x: x + (w - span) * 0.5,
            y: y + (h - 286. * u) * 0.5,
            w: span,
            h: 286. * u,
            u,
        };
        let v = &self.wind;
        let reply = v.blue() > 0;
        let mut op = Act::Stay;
        a.line(p, 26., 21., "寄画接笔", IVORY);
        a.line(
            p,
            58.,
            15.,
            &format!(
                "{} 年  ·  {}  ·  金 {}  青 {}",
                v.street().year,
                v.street().name,
                v.mass() - v.blue(),
                v.blue()
            ),
            BRASS,
        );
        a.line(
            p,
            87.,
            15.,
            if reply {
                "对方复原之后，点「分色」看两个人的画"
            } else {
                "寄给朋友，请对方找回这幅画，添一笔再寄回"
            },
            IVORY,
        );
        a.line(
            p,
            113.,
            13.,
            "画信包含原图和城址，拿到的人都可以转发",
            IVORY,
        );
        a.line(p, 138., 13., "打开链接，或点首页左上角的来信读入", IVORY);
        for (i, (k, label, t)) in [
            ("ink-copy", "复制画码", Act::Copy),
            ("ink-file", "导出文件", Act::File),
            ("ink-share", "分享链接", Act::Share),
        ]
        .into_iter()
        .enumerate()
        {
            let step = (a.w + 8. * u) / 3.;
            if p.pill(
                id(k),
                a.x + i as f32 * step,
                a.y + 160. * u,
                step - 8. * u,
                44. * u,
                label,
                i == 2,
            ) {
                op = t
            }
        }
        a.line(p, 226., 14., self.note, BRASS);
        if p.pill(
            id("back"),
            a.x,
            a.y + 242. * u,
            a.w,
            44. * u,
            "回到画信",
            false,
        ) || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            op = Act::Close
        }
        op
    }
}
