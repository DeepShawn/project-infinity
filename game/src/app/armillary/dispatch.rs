//! Routes from the author's desk, a guest's own work, and a received
//! answer have separate owners. Every output goes through the same
//! replaying reader on the receiving side.
use super::{
    Act, Chart, Cx, Desk, Flight, Go, Host, Mode, Route, Spin, Test,
    detour::{self, Card, closures},
    dial::{MINT, SUN},
    draw::Layout,
    interferometer::path,
};
use crate::{
    app::{pen::*, touch::id},
    armillary::{Guide, spin::exits},
};
use inf_audio::Kind;
use inf_renderer::Align::Center;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Post {
    Example,
    Import,
    Show,
    Test,
    Edit,
    Close,
    Link,
    Copy,
    File,
    Original,
}

const EXAMPLE: [u8; 6] = [1, 3, 4, 16, 21, 0];
impl Chart {
    fn for_desk(desk: Desk) -> Self {
        Self {
            desk,
            mode: Mode::Mail,
            entry: true,
            ..Self::default()
        }
    }
    pub(in crate::app) fn letter(c: Card) -> Self {
        Self::for_desk(Desk::open(c))
    }
    pub(in crate::app) fn restore_post(h: &dyn Host) -> Option<Self> {
        Some(Self::for_desk(Desk::read(&h.load(detour::VISIT)?, true)?))
    }
    pub(super) fn store_post(&self, h: &mut dyn Host) {
        if self.desk.received().is_some() {
            h.save(detour::VISIT, Some(&self.desk.write()))
        } else if self.desk == Desk::default() {
            h.save(detour::SLOT, None)
        } else {
            h.save(detour::SLOT, Some(&self.desk.write()))
        }
    }
    pub(super) fn reference_arm(&self) -> Route {
        if self.mail() {
            self.desk
                .seal()
                .filter(|_| self.desk.testing())
                .map(|s| s.original())
                .unwrap_or_default()
        } else {
            self.plate.arm()
        }
    }
    pub(super) fn cut_mask(&self) -> u32 {
        closures(self.desk.source())
            .into_iter()
            .enumerate()
            .fold(0, |m, (i, v)| m | (u32::from(v > 0) << i))
    }
    fn post_power(&self, r: Route) -> [f64; 2] {
        exits(
            Spin::lift(self.reference_arm()).rotor(),
            Spin::lift(r).rotor(),
            0.,
        )
    }
    pub(super) fn letter_heading(&self) -> &'static str {
        match self.desk.received() {
            Some(c) if c.reply().is_some() => "断星回信   ·   可复走",
            Some(_) => "断星来信   ·   寻找替代航线",
            None if self.desk.testing() => "断星   ·   试走自己的题",
            None if self.desk.selecting() => "断星   ·   选择熄灭的星",
            None => "断星   ·   写一封星际信",
        }
    }
    fn post_send(&mut self, cx: &mut Cx, how: Post) {
        if !self.outbox {
            return;
        }
        let Some(c) = self.desk.outgoing() else {
            return;
        };
        let file = c.save();
        let reply = c.reply().is_some();
        let (ok, label) = match how {
            Post::Copy => (cx.host.copy(&file.to_code()), "已请求复制分享码"),
            Post::Link => (
                cx.host.share(
                    if reply {
                        "掌中无限 · 断星回信"
                    } else {
                        "掌中无限 · 断星来信"
                    },
                    &cx.host.link(&file.to_code()),
                ),
                "已请求分享链接",
            ),
            Post::File => (
                cx.host.export(
                    if reply {
                        "detour-reply.infinity"
                    } else {
                        "detour.infinity"
                    },
                    &file.encode(),
                ),
                "已请求导出文件",
            ),
            _ => return,
        };
        self.notice = Some(if ok {
            label
        } else {
            "系统未接受请求，可换一种方式。"
        });
    }
    pub(super) fn dispatch(&mut self, cx: &mut Cx, a: Act) -> Go {
        let was = self.desk;
        match a {
            Act::Port(i) if was.selecting() => {
                if !self.desk.fail_at(i) {
                    self.warn(
                        cx,
                        if was.source().hops().contains(&(i as u8)) && i != 0 {
                            "熄灭这颗星后无解。请选另一站。"
                        } else {
                            "请从原航线的中途站里选一颗。"
                        },
                    )
                }
            }
            Act::Port(i) => {
                if self.desk.tap(i) {
                    if !cx.profile.calm {
                        self.flight = Some(Flight {
                            start: was.route(),
                            end: i,
                            t: 0.,
                        });
                    }
                    let end = self.desk.solved() || self.desk.selecting();
                    cx.play(if end { Kind::Goal } else { Kind::Glass }, 0.78, 1.);
                } else if self.desk.seal().is_some_and(|s| s.lost() == i) {
                    self.warn(cx, "这颗星已熄灭。请从亮星中绕行。")
                } else {
                    self.warn(cx, "只能走亮星，途中不能重复到站。")
                }
            }
            Act::Pick(i) if was.selecting() && i < 5 => {
                if !self.desk.fail_at(usize::from(was.source().hops()[i])) {
                    self.warn(cx, "熄灭这颗星后无解。请选另一站。")
                }
            }
            Act::Hint if was.testing() => self.hint = !self.hint,
            Act::Undo => {
                self.desk.undo();
            }
            Act::Reset | Act::Retry => {
                self.desk.reset();
                self.hint = a == Act::Retry;
            }
            Act::Recall => {
                self.desk.recall();
            }
            Act::Post(p) => match p {
                Post::Example | Post::Import if !was.testing() && was.source().count() == 0 => {
                    let route = if p == Post::Example {
                        Route::read(Test::Free, &EXAMPLE).unwrap()
                    } else {
                        self.plate.book.route()
                    };
                    if let Some(my) = Desk::draft(route) {
                        self.desk = my;
                        if p == Post::Example {
                            self.desk.fail_at(3);
                        }
                    } else {
                        self.warn(cx, "请先在干涉中走完不重访的六步闭环。")
                    }
                }
                Post::Test => {
                    self.desk.test();
                    self.hint = false;
                }
                Post::Edit => {
                    self.desk.edit();
                    self.hint = false;
                }
                Post::Original => {
                    if let Some(c) = was.received().filter(|c| c.reply().is_some()) {
                        self.desk = Desk::open(c);
                        self.hint = false;
                    }
                }
                Post::Show => {
                    self.outbox = was.outgoing().is_some();
                    self.notice = None;
                }
                Post::Close => self.outbox = false,
                Post::Copy | Post::Link | Post::File => self.post_send(cx, p),
                _ => {}
            },
            _ => {}
        }
        if self.desk != was {
            self.store_post(cx.host)
        }
        Go::Stay
    }
    pub(super) fn post_state(&self) -> String {
        let d = self.desk;
        let r = d.route();
        let g = self.guidance().unwrap_or_default();
        format!(
            r#"{{"mail":true,"guest":{},"received":{},"test":{},"select":{},"sealed":{},"lost":{},"source":{:?},"steps":{:?},"port":{},"count":{},"spin":{:?},"raw":{:?},"power":{:?},"solved":{},"kept":{},"hint":{},"routes":{},"next":{},"cuts":{},"warning":{},"trial":{},"trialPower":{:?},"outbox":{},"help":{}}}"#,
            d.received().is_some(),
            d.received().and_then(Card::reply).is_some(),
            d.testing(),
            d.selecting(),
            d.seal().is_some(),
            d.seal().map_or(-1, |p| p.lost() as i32),
            d.source().hops(),
            r.hops(),
            r.here().port(),
            r.count(),
            Spin::lift(r).raw(),
            r.here().raw(),
            self.post_power(r),
            d.solved(),
            d.marked().is_some(),
            self.hint,
            g.count,
            g.next,
            if d.selecting() { self.cut_mask() } else { 0 },
            self.warning.is_some(),
            self.preview.map_or(-1, |p| p.here().port() as i32),
            self.preview.map_or([-1., -1.], |p| self.post_power(p)),
            self.outbox,
            self.help
        )
    }
}
impl Chart {
    pub(super) fn letter_controls(
        &self,
        p: &mut Pen,
        l: Layout,
        guide: Option<Guide>,
        act: &mut Act,
    ) {
        let d = self.desk;
        let r = d.route();
        let seen = self.preview.unwrap_or(r);
        let seal = d.seal();
        let Layout { x, y, w, u, .. } = l;
        let dispatch = |action| Act::Post(action);
        let mut buttons = |p: &mut Pen, dy: f32, fields: &[(&str, &str, bool, Act)]| {
            let gap = 7. * u;
            let n = fields.len() as f32;
            let width = (w - (n - 1.) * gap) / n;
            for (i, &(key, caption, on, action)) in fields.iter().enumerate() {
                if p.pill(
                    id(key),
                    x + (width + gap) * i as f32,
                    y + dy * u,
                    width,
                    43. * u,
                    caption,
                    on,
                ) {
                    *act = action;
                }
            }
        };
        let mut header = String::new();
        let mut sub = String::new();
        let mut status = String::new();
        let mut hint = String::new();
        let mut tint = BLUE;
        if let Some(s) = seal.filter(|_| d.testing()) {
            let lost = s.lost() + 1;
            let [gold, blue] = self.post_power(seen);
            let mut row = Vec::new();
            if d.received().is_none() {
                row.push(("post-edit", "改题", false, dispatch(Post::Edit)));
            } else if d.received().is_some_and(|c| c.reply().is_some()) {
                row.push(("post-original", "看原回信", false, dispatch(Post::Original)));
            }
            if d.marked().is_some() && !d.solved() {
                row.push(("orbit-recall", "调回", false, Act::Recall));
            }
            if d.solved() {
                row.push(("post-send", "寄出回信", true, dispatch(Post::Show)));
            } else if r.count() == 6 {
                row.push(("orbit-retry", "引航重试", true, Act::Retry));
            } else {
                row.push((
                    "orbit-hint",
                    if self.hint { "关引航" } else { "引航" },
                    self.hint,
                    Act::Hint,
                ));
            }
            buttons(p, 1., &row);
            header.push_str(&format!("{lost:02} 已熄灭。绕路六步，让金灯全亮。"));
            sub.push_str(&format!("原  {}", path(d.source())));
            status.push_str(&format!("新  {}", path(seen)));
            if self.preview.is_some() {
                hint.push_str(&format!(
                    "试航 {:02}  ·  金 {:.1}%  ·  松手取消",
                    seen.here().port() + 1,
                    100. * gold
                ));
                tint = MINT;
            } else if d.solved() {
                hint.push_str("绕行成功。三根轴与旋量都已复原。");
                tint = MINT;
            } else if r.count() == 6 {
                if blue > 0.99999 {
                    hint.push_str("三轴已经重合，旋量却相反。")
                } else {
                    hint.push_str(&format!(
                        "金 {:.1}%  ·  未复原，试试另一条路。",
                        100. * gold
                    ))
                }
                tint = RED;
            } else if let Some(g) = guide {
                if g.count == 0 {
                    hint.push_str("这条路无法复原。撤回几步试试。");
                    tint = RED
                } else {
                    hint.push_str(&format!("青色星可以继续  ·  还剩 {} 条解", g.count));
                    tint = MINT;
                }
            } else {
                hint.push_str(&format!(
                    "{} / 6 步  ·  金 {:.1}%  ·  可按住试航",
                    r.count(),
                    100. * gold
                ));
            }
            buttons(
                p,
                198.,
                &[
                    ("orbit-undo", "撤回", false, Act::Undo),
                    ("orbit-reset", "重走", false, Act::Reset),
                ],
            );
        } else if let Some(s) = seal {
            let steps = d.source();
            let labels: Vec<_> = steps.hops()[..5]
                .iter()
                .map(|i| format!("{:02}", i + 1))
                .collect();
            let selected = steps
                .hops()
                .iter()
                .position(|&p| usize::from(p) == s.lost())
                .unwrap();
            let names: Vec<_> = labels.iter().map(String::as_str).collect();
            if let Some(i) = p.choice(id("post-cut"), x, y + 1. * u, w, 43. * u, &names, selected) {
                // Selectors and bottom commands have disjoint bounds.
                let lost = usize::from(steps.hops()[i]);
                return self.select_cut(act, lost);
            }
            let ways = closures(steps);
            header.push_str("选一站熄灭。收信人必须绕开它。");
            sub.push_str(&path(steps));
            status.push_str(&format!(
                "熄灭 {:02}   ·   {} 条可行绕路",
                s.lost() + 1,
                ways[s.lost()]
            ));
            hint.push_str("只寄原路和断站，收信人自己寻找解法。");
            buttons(
                p,
                198.,
                &[
                    ("orbit-undo", "撤回", false, Act::Undo),
                    ("orbit-reset", "重写", false, Act::Reset),
                    ("post-test", "试走", false, dispatch(Post::Test)),
                    ("post-send", "寄出", true, dispatch(Post::Show)),
                ],
            );
        } else {
            if r.count() == 0 {
                buttons(
                    p,
                    1.,
                    &[
                        ("post-example", "示例", false, dispatch(Post::Example)),
                        ("post-import", "取干涉航线", false, dispatch(Post::Import)),
                    ],
                );
            } else {
                l.line(p, 29., 16., "写信   ·   绘制闭环", IVORY);
            }
            header.push_str("从 01 出发，六步回家。途中别重访。");
            sub.push_str(&path(seen));
            let options = detour::moves(seen, None, false);
            status.push_str(&format!(
                "{} / 6 步  ·  还可画 {} 种闭环",
                seen.count(),
                options.count
            ));
            hint.push_str(if self.preview.is_some() {
                "试航中。松开取消。"
            } else {
                "轻点亮着的星。到达后选一站熄灭。"
            });
            buttons(
                p,
                198.,
                &[
                    ("orbit-undo", "撤回", false, Act::Undo),
                    ("orbit-reset", "重写", false, Act::Reset),
                ],
            );
        }
        l.line(p, 70., 15.8, &header, IVORY);
        l.line(p, 100., 16., &sub, if d.testing() { BLUE } else { SUN });
        l.line(p, 131., 16., &status, SUN);
        p.ui.line(x, y + 148. * u, x + w, y + 148. * u, u, of(BLUE, 0.21));
        let (line, color) = self
            .warning
            .map_or((hint.as_str(), tint), |(t, _)| (t, RED));
        l.line(p, 177., 14.7, line, color);
    }
    fn select_cut(&self, act: &mut Act, lost: usize) {
        *act = Act::Port(lost)
    }
    pub(super) fn envelope(&self, p: &mut Pen) -> Act {
        p.dim(id("post-dim"), 0.83);
        let [left, top, right, bottom] = p.safe;
        let (w, h) = (p.w - left - right, p.h - top - bottom);
        let u = p.u.min(h / 330.).min(w / 325.);
        let width = (w - 21. * u).min(426. * u);
        let (x, y) = (left + w * 0.5, top + h * 0.5);
        p.panel(x - width * 0.5, y - 151. * u, width, 302. * u);
        let answer = self.desk.testing();
        for (line, at, size, c) in [
            (
                if answer {
                    "寄出断星回信"
                } else {
                    "寄出断星题"
                },
                -106.,
                20.,
                SUN,
            ),
            (
                if answer {
                    "收件人可以复走原路和你的解法。"
                } else {
                    "只含原航线与断站，不含答案。"
                },
                -68.,
                15.,
                IVORY,
            ),
            ("在首页「来信」粘贴分享码或选文件。", -40., 14.4, IVORY),
            (self.notice.unwrap_or(""), 54., 13.8, MINT),
        ] {
            p.text(x, y + at * u, size * u, line, Center, of(c, 1.));
        }
        let span = (width - 32. * u) / 3.;
        for (i, (k, s, a)) in [
            ("post-link", "链接", Post::Link),
            ("post-copy", "复制码", Post::Copy),
            ("post-file", "文件", Post::File),
        ]
        .into_iter()
        .enumerate()
        {
            if p.pill(
                id(k),
                x - 1.5 * span + span * i as f32 + 3. * u,
                y - 19. * u,
                span - 6. * u,
                44. * u,
                s,
                false,
            ) {
                return Act::Post(a);
            }
        }
        if p.pill(
            id("post-close"),
            x - 85. * u,
            y + 76. * u,
            170. * u,
            46. * u,
            "回到星盘",
            true,
        ) {
            Act::Post(Post::Close)
        } else {
            Act::None
        }
    }
}
