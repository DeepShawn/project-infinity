//! A puzzle that travels as three dimensions and one distance.
//! The private draft, incoming card and active attempt never share a slot.
use super::{
    Cx, Go, Host, Reply, Screen,
    play::{Origin, Play},
};
use crate::levels::loom::{
    Card, Catalog, Lengths, MAX, MIN,
    paper::{Drawing, SLOT},
};
use inf_audio::Cmd;
use inf_core::save::Save;
use inf_renderer::Look;
use std::collections::VecDeque;
mod draw;
#[cfg(test)]
mod tests;

pub(super) const INCOMING: &str = "weft";
const UNDO: usize = 36;

struct Work {
    page: Drawing,
    catalog: Catalog,
    undo: VecDeque<Drawing>,
    selected: Option<u16>,
}
impl Work {
    fn restore(bytes: Option<Vec<u8>>) -> Self {
        let (page, catalog) = bytes
            .as_deref()
            .and_then(Drawing::from_bytes)
            .unwrap_or_else(|| {
                let p = Drawing::default();
                (p, Catalog::new(p.lengths).expect("reference pavilion"))
            });
        Self {
            page,
            catalog,
            undo: VecDeque::new(),
            selected: None,
        }
    }
    fn change(&mut self, action: Action) -> bool {
        let mut next = self.page;
        match action {
            Action::Port(i) if i < 6 => {
                let Some(a) = self.selected.take() else {
                    self.selected = Some(i);
                    return false;
                };
                if !next.pair(usize::from(a), usize::from(i)) {
                    return false;
                }
            }
            Action::Length(i, n) if i < 3 && (MIN..=MAX).contains(&n) => {
                if next.lengths[i] == n {
                    return false;
                }
                next.lengths[i] = n;
                next.tested = None;
            }
            Action::Next => {
                let all = self.catalog.routes();
                let start = all
                    .iter()
                    .position(|r| r.wire == self.page.wire)
                    .unwrap_or_default();
                let Some(other) = all
                    .iter()
                    .cycle()
                    .skip(start + 1)
                    .take(all.len())
                    .find(|r| self.catalog.card(r.wire).is_some())
                else {
                    return false;
                };
                next.wire = other.wire;
                next.tested = None;
            }
            Action::Undo => {
                let Some(&previous) = self.undo.back() else {
                    return false;
                };
                next = previous;
            }
            Action::Reset => next = Drawing::default(),
            _ => return false,
        }
        self.selected = None;
        if next == self.page || (next.lengths == self.page.lengths && next.wire == self.page.wire) {
            return false;
        }
        if next.lengths != self.page.lengths {
            let Some(set) = Catalog::new(next.lengths) else {
                return false;
            };
            self.catalog = set;
        }
        if matches!(action, Action::Undo) {
            self.undo.pop_back();
        } else {
            if self.undo.len() >= UNDO {
                self.undo.pop_front();
            }
            self.undo.push_back(self.page);
        }
        self.page = next;
        true
    }
}
#[derive(Clone, Copy)]
enum Action {
    None,
    Back,
    Length(usize, u8),
    Port(u16),
    Next,
    Undo,
    Reset,
    Play,
    Send,
    File,
    Copy,
    Share,
    Help,
    Close,
}
enum Paper {
    Author(Work),
    Guest { card: Card, solved: bool },
}
#[derive(Clone, Copy, PartialEq)]
enum Sheet {
    Desk,
    Help,
    Send,
}
pub(super) struct Desk {
    paper: Paper,
    preview: Option<Play>,
    focus: [f64; 2],
    attempt: Option<Card>,
    sheet: Sheet,
    note: (&'static str, f32),
    heard: bool,
}
impl Desk {
    fn new(paper: Paper) -> Self {
        Self {
            paper,
            preview: None,
            focus: [0.; 2],
            attempt: None,
            sheet: Sheet::Desk,
            note: ("", 0.),
            heard: false,
        }
    }
    pub(super) fn author(host: &dyn Host) -> Self {
        Self::new(Paper::Author(Work::restore(host.load(SLOT))))
    }
    pub(super) fn guest(card: Card) -> Self {
        Self::new(Paper::Guest {
            card,
            solved: false,
        })
    }
    pub(super) fn resume(host: &dyn Host) -> Option<Self> {
        let b = host.load(INCOMING)?;
        if b.len() > 64 {
            return None;
        }
        Some(Self::guest(Card::read(&Save::bounded(&b, &[], 64).ok()?)?))
    }
    fn card(&self) -> Option<Card> {
        match &self.paper {
            Paper::Author(w) => w.catalog.card(w.page.wire),
            Paper::Guest { card, .. } => Some(*card),
        }
    }
    fn tested(&self) -> Option<Card> {
        let card = self.card()?;
        let tested = match &self.paper {
            Paper::Author(w) => w.page.tested == Some(card),
            Paper::Guest { solved, .. } => *solved,
        };
        tested.then_some(card)
    }
    fn lengths(&self) -> Lengths {
        match &self.paper {
            Paper::Author(w) => w.page.lengths,
            Paper::Guest { card, .. } => card.lengths(),
        }
    }
    fn keep(&self, h: &mut dyn Host) {
        match &self.paper {
            Paper::Author(w) => h.save(SLOT, Some(&w.page.encode())),
            Paper::Guest { card, .. } => h.save(INCOMING, Some(&card.save().encode())),
        }
    }
    fn act(&mut self, h: &mut dyn Host, act: Action) -> Go {
        match act {
            Action::None => {}
            Action::Help => self.sheet = Sheet::Help,
            Action::Close => {
                self.sheet = Sheet::Desk;
                self.note = ("", 0.)
            }
            Action::Back => return Go::Pop(Reply::Left),
            Action::Send => {
                if self.tested().is_some() {
                    self.sheet = Sheet::Send
                } else {
                    self.note = ("先亲手解开题目，再寄出", 2.8)
                }
            }
            Action::Share | Action::File | Action::Copy => {
                let Some(card) = self.tested() else {
                    return Go::Stay;
                };
                let s = card.save();
                let (sent, t) = match act {
                    Action::Copy => (h.copy(&s.to_code()), "已请求复制题码"),
                    Action::Share => (h.share("三重廊", &h.link(&s.to_code())), "已请求分享题笺"),
                    _ => (
                        h.export("three-halls.infinity", &s.encode()),
                        "已请求导出题笺文件",
                    ),
                };
                self.note = (
                    if sent {
                        t
                    } else {
                        "设备未响应，可直接抄下题码"
                    },
                    2.6,
                )
            }
            Action::Play => {
                let Some(card) = self.card() else {
                    self.note = ("请先换成没有捷径的三门闭路", 2.8);
                    return Go::Stay;
                };
                let guest = matches!(self.paper, Paper::Guest { .. });
                self.keep(h);
                self.preview = None;
                self.attempt = Some(card);
                self.note = ("", 0.);
                // New session from the public card, never the preview.
                return Go::Push(Box::new(Play::new(
                    card.room(),
                    Origin::Weft { card, guest },
                )));
            }
            edit => {
                if let Paper::Author(w) = &mut self.paper {
                    self.note = ("", 0.);
                    if w.change(edit) {
                        self.preview = None;
                        self.keep(h);
                    }
                }
            }
        }
        Go::Stay
    }
    fn returned(&mut self, h: &mut dyn Host, r: &Reply) {
        self.heard = false;
        let Some(expected) = self.attempt.take() else {
            return;
        };
        if !matches!(r,Reply::Weft(c) if *c==expected) || self.card() != Some(expected) {
            return;
        }
        match &mut self.paper {
            Paper::Author(w) => w.page.tested = Some(expected),
            Paper::Guest { solved, .. } => *solved = true,
        }
        self.keep(h);
        self.note = ("三座长廊已经连通 · 可以寄出了", 3.3);
    }
}
impl Screen for Desk {
    fn name(&self) -> &'static str {
        "loom"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(match self.paper {
            Paper::Author(_) => SLOT,
            Paper::Guest { .. } => INCOMING,
        })
    }
    fn hide(&mut self, cx: &mut Cx) {
        self.keep(cx.host)
    }
    fn back(&mut self, cx: &mut Cx, r: &Reply) {
        self.returned(cx.host, r)
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if !self.heard {
            cx.sound.push(Cmd::Pad {
                root: 49.,
                scale: 4,
                bright: 0.50,
                gain: 0.34,
            });
            cx.sound.push(Cmd::Space(0.67));
            self.heard = true;
            if matches!(self.paper, Paper::Guest { .. }) {
                self.keep(cx.host)
            }
        }
        self.note.1 -= cx.dt;
        let act = self.draw(&mut cx.pen());
        let go = self.act(cx.host, act);
        if !matches!(go, Go::Stay) {
            return go;
        }
        if self.preview.is_none() {
            let l = match &self.paper {
                Paper::Author(w) => w.catalog.preview(w.page.wire),
                Paper::Guest { card, .. } => Some(card.room()),
            };
            if let Some(l) = l {
                self.preview = Some(Play::new(l, Origin::Draft))
            }
        }
        if let Some(r) = &mut self.preview {
            r.preview_at(
                cx,
                self.focus,
                Look {
                    exposure: 0.82,
                    vignette: 0.52,
                    ..Look::default()
                },
            );
        }
        Go::Stay
    }
    fn peek(&self) -> String {
        let goal = self
            .card()
            .map_or("null".to_owned(), |c| format!("{:.5}", c.target()));
        let detail = match &self.paper {
            Paper::Guest { .. } => String::new(),
            Paper::Author(w) => {
                let r = w.catalog.get(w.page.wire).unwrap();
                format!(
                    r#","wire":{:?},"selected":{},"period":{},"ratio":{},"solutions":{},"undo":{}"#,
                    w.page.wire,
                    w.selected.map_or(-1, i32::from),
                    r.period,
                    r.ratio,
                    self.card().map_or(0, |c| w.catalog.solutions(c)),
                    w.undo.len()
                )
            }
        };
        format!(
            r#"{{"guest":{},"lengths":{:?},"goal":{},"tested":{},"post":{},"help":{}{}}}"#,
            matches!(self.paper, Paper::Guest { .. }),
            self.lengths(),
            goal,
            self.tested().is_some(),
            self.sheet == Sheet::Send,
            self.sheet == Sheet::Help,
            detail
        )
    }
}
