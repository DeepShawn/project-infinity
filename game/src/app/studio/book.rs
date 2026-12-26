//! Notebook and interchange. A received sheet can be tested and exported
//! without ever replacing the local notebook.
use super::super::touch::nth;
use super::*;
use crate::draft::TITLES;
use inf_renderer::Align;

impl Studio {
    pub(super) fn sheet(&mut self, p: &mut Pen, action: &mut Action) {
        let [sl, st, sr, sb] = p.safe;
        let (aw, ah) = (p.w - sl - sr, p.h - st - sb);
        let u = p.u.min(aw / 326.0).min(ah / 316.0).max(0.1);
        let guest = self.slot.is_none();
        let (title, height) = match self.menu {
            Menu::Book => (if guest { "存入哪一册" } else { "我的图册" }, 298.0),
            Menu::Send => ("传递图纸", 276.0),
            Menu::Confirm(_) => ("存入本机", 195.0),
            Menu::Leave => ("离开这张图纸", 192.0),
            Menu::Shut => return,
        };
        let (x, y) = (sl + aw * 0.5, st + (ah - u * height) * 0.5);
        let w = (aw - 22.0 * u).min(376.0 * u);
        let cy = |dy: f32| y + dy * u;
        let l = x - w * 0.5 + 20.0 * u;
        let span = w - 40.0 * u;
        let half = span * 0.5;
        p.dim(id("curtain"), 0.8);
        p.panel(x - w * 0.5, y, w, height * u);
        p.spaced(x, cy(39.0), 18.0 * u, 0.14, title, Align::Center, of(BRASS, 1.0));
        if p.orb(id("close-book"), x + w * 0.5 - 29.0 * u, cy(31.0), 12.0 * u, Icon::Close, 0.0).clicked {
            self.menu = Menu::Shut;
            return;
        }
        match self.menu {
            Menu::Book => {
                let hint = if guest {
                    "选择图册，确认后才会替换原作"
                } else {
                    "当前图纸随改随存 · 轻点切换图册"
                };
                p.text(x, cy(65.0), 12.0 * u, hint, Align::Center, of(IVORY, 0.82));
                let each = span / 3.0;
                for i in 0..3 {
                    let selected = self.slot == Some(i);
                    let name = if selected { self.plan.name.as_str() } else { self.slots[i].as_deref().unwrap_or("空册") };
                    let short = name.chars().take(5).collect::<String>();
                    let xx = l + each * (i as f32 + 0.5);
                    let col = if selected { BRASS } else { IVORY };
                    let q = p.press(nth(id("slot"), i), xx - 0.5 * each, cy(79.0), each, 61.0 * u);
                    p.ui.rect(
                        xx - 0.46 * each,
                        cy(79.0),
                        each * 0.92,
                        61.0 * u,
                        7.0 * u,
                        of(col, if selected || q.down { 0.16 } else { 0.04 }),
                    );
                    p.ui.stroke(
                        xx - 0.46 * each,
                        cy(79.0),
                        each * 0.92,
                        61.0 * u,
                        7.0 * u,
                        1.0,
                        of(col, if selected { 0.8 } else { 0.25 }),
                    );
                    p.text(xx, cy(103.0), 14.0 * u, ["一", "二", "三"][i], Align::Center, of(BRASS, 0.91));
                    p.text(xx, cy(126.0), 12.0 * u, &short, Align::Center, of(col, 0.9));
                    if q.clicked {
                        *action = Action::Slot(i)
                    }
                }
                p.text(x, cy(171.0), 12.0 * u, "用样图重新起笔 · 可撤销", Align::Center, of(IVORY, 0.82));
                for (i, t) in TITLES.iter().enumerate() {
                    let a = l + (i % 2) as f32 * half;
                    if p.pill(
                        nth(id("template"), i),
                        a + 4.0 * u,
                        cy(186.0 + 45.0 * (i / 2) as f32),
                        half - 8.0 * u,
                        35.0 * u,
                        t,
                        false,
                    ) {
                        *action = Action::New(i)
                    }
                }
            }
            Menu::Send => {
                let s = if self.plan.issue().is_some() {
                    "未完工的图纸仍能传给别人续画"
                } else if self.won() {
                    "你解开了它，邀请朋友来试试"
                } else {
                    "尚未解开 · 收到图纸的人也可以改画"
                };
                p.text(x, cy(67.0), 12.0 * u, s, Align::Center, of(IVORY, 0.81));
                if p.pill(id("share"), l, cy(87.0), span, 38.0 * u, "分享链接", true) {
                    *action = Action::Share
                }
                for (i, (key, name, a)) in [
                    ("copy", "复制图码", Action::Copy),
                    ("export", "导出文件", Action::Export),
                    ("paste", "粘贴打开", Action::AskCode),
                    ("import", "导入文件", Action::OpenFile),
                ]
                .into_iter()
                .enumerate()
                {
                    if p.pill(
                        id(key),
                        l + 4.0 * u + half * (i % 2) as f32,
                        cy(if i < 2 { 136.0 } else { 212.0 }),
                        half - 8.0 * u,
                        36.0 * u,
                        name,
                        false,
                    ) {
                        *action = a
                    }
                }
                p.text(
                    x,
                    cy(199.0),
                    11.5 * u,
                    if guest {
                        "打开其他图纸会替换这份临时稿"
                    } else {
                        "收到的图纸单独打开，可选择存入本机"
                    },
                    Align::Center,
                    of(BRASS, 0.9),
                );
            }
            Menu::Confirm(i) => {
                let s = if let Some(old) = &self.slots[i] {
                    format!("将替换第 {} 册的「{old}」。", i + 1)
                } else {
                    format!("将「{}」存入第 {} 册。", self.plan.name, i + 1)
                };
                p.text(x, cy(79.0), 13.0 * u, &s, Align::Center, of(IVORY, 1.0));
                p.text(x, cy(106.0), 12.0 * u, "往后的修改也会写进这一册。", Align::Center, of(IVORY, 0.76));
                if p.pill(id("cancel"), l, cy(134.0), half - 6.0 * u, 36.0 * u, "取消", false) {
                    self.menu = Menu::Book
                }
                if p.pill(id("store"), x + 6.0 * u, cy(134.0), half - 6.0 * u, 36.0 * u, "确认存入", true) {
                    *action = Action::Store(i)
                }
            }
            Menu::Leave => {
                p.text(x, cy(82.0), 13.0 * u, "临时图纸还没有存入本机图册。", Align::Center, of(IVORY, 0.94));
                p.text(x, cy(106.0), 12.0 * u, "离开后将丢失在这里所做的修改。", Align::Center, of(IVORY, 0.76));
                if p.pill(id("leave"), l, cy(135.0), half - 6.0 * u, 36.0 * u, "放弃并离开", false) {
                    *action = Action::Back
                }
                if p.pill(id("save-as"), x + 6.0 * u, cy(135.0), half - 6.0 * u, 36.0 * u, "存入图册", true) {
                    self.menu = Menu::Book
                }
            }
            _ => {}
        }
    }
}
