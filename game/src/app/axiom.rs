//! A desk for conjectures, experiment logs and reproducible counterexamples.
use super::{Cx, Go, Host, Reply, Screen, touch::Key};
use crate::axiom::{
    Point, TICKS,
    board::{Board, Inquiry, LESSONS, Mode},
    book::{Book, INCOMING, SLOT},
    rule::{Claim, Measure, Note},
};
use inf_audio::Kind;
use inf_core::{Codec, codec::quoted, codec_struct};
use inf_renderer::Look;

mod draw;
mod sheets;
mod trace;

#[derive(Copy, Clone, Debug, PartialEq)]
enum Panel {
    Desk,
    Help,
    Edit,
    Result,
    Mail,
}
#[derive(Clone, Copy, Default)]
enum Act {
    #[default]
    None,
    Back,
    Help,
    Map,
    Pick(Point),
    Scrub(usize),
    Run,
    Hint,
    Switch,
    Next,
    Verify,
    Open,
    Scan,
    Edit,
    Change(Claim),
    Apply,
    Mail(bool),
    Copy,
    File,
    Link,
}

struct Incoming {
    note: Note,
    at: u8,
}
codec_struct!(Incoming { note, at });

pub(super) struct Desk {
    station: bool,
    book: Book,
    board: Board,
    dirty: bool,
    panel: Panel,
    returning: Panel,
    editing: Claim,
    sending: Option<Note>,
    map: bool,
    hint: bool,
    cursor: Option<usize>,
    replay: f32,
    message: (String, f32),
}
impl Desk {
    fn setup(book: Book, board: Board) -> Self {
        Self {
            station: false,
            book,
            dirty: matches!(board.mode, Mode::Guest(_)),
            editing: board.claim(),
            board,
            panel: Panel::Desk,
            returning: Panel::Desk,
            sending: None,
            map: false,
            hint: false,
            cursor: None,
            replay: 0.,
            message: Default::default(),
        }
    }
    pub(super) fn open(h: &dyn Host) -> Self {
        let book = h
            .load(SLOT)
            .and_then(|d| Book::read(&d))
            .unwrap_or_default();
        let board = book.desk();
        Self::setup(book, board)
    }
    pub(super) fn boundary(h: &dyn Host) -> Self {
        let mut book = h
            .load(SLOT)
            .and_then(|v| Book::read(&v))
            .unwrap_or_default();
        book.goto_boundary();
        let board = book.desk();
        Self {
            station: true,
            ..Self::setup(book, board)
        }
    }
    pub(super) fn guest(note: Note) -> Option<Self> {
        let board = Board::new(Mode::Guest(note), note.claim)?;
        Some(Self::setup(Book::default(), board))
    }
    pub(super) fn resume(h: &dyn Host) -> Option<Self> {
        let raw = h.load(INCOMING)?;
        if raw.len() > 16 {
            return None;
        }
        let saved = Incoming::from_bytes(&raw).ok()?;
        if saved.to_bytes() != raw {
            return None;
        }
        let mut r = Self::guest(saved.note)?;
        r.board.select(Point::new(saved.at as usize)?);
        Some(r)
    }
    fn persist(&mut self, h: &mut dyn Host) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        if let Mode::Guest(note) = self.board.mode {
            let incoming = Incoming {
                note,
                at: self.board.point().index() as u8,
            };
            h.save(INCOMING, Some(&incoming.to_bytes()))
        } else {
            self.book.update(&self.board);
            h.save(SLOT, Some(&self.book.to_bytes()));
        }
    }
    fn say(&mut self, t: &str) {
        self.message = (t.into(), 2.8)
    }
    fn reset_trace(&mut self) {
        self.message = Default::default();
        self.replay = 0.;
        self.cursor = None;
    }
    fn change_board(&mut self, next: bool) {
        if matches!(self.board.mode, Mode::Guest(_)) {
            return;
        }
        self.book.update(&self.board);
        if next {
            self.book.next()
        } else {
            self.book.toggle()
        }
        self.board = self.book.desk();
        self.panel = Panel::Desk;
        self.map = false;
        self.hint = false;
        self.dirty = true;
        self.reset_trace();
    }
    fn act(&mut self, cx: &mut Cx, a: Act) -> Go {
        match a {
            Act::None => (),
            Act::Back => {
                self.message = Default::default();
                self.panel = match self.panel {
                    Panel::Desk => return Go::Pop(Reply::Left),
                    Panel::Mail => self.returning,
                    _ => Panel::Desk,
                }
            }
            Act::Help => self.panel = Panel::Help,
            Act::Map => self.map = !self.map,
            Act::Pick(p) => {
                if p != self.board.point() || self.board.surveying() {
                    self.board.select(p);
                    self.reset_trace();
                    self.dirty = true;
                }
            }
            Act::Run => {
                self.cursor = None;
                self.replay = 0.;
            }
            Act::Scrub(k) => self.cursor = Some(k.min(self.board.flight.tick())),
            Act::Hint => self.hint = !self.hint,
            Act::Switch => self.change_board(false),
            Act::Next if self.station && self.board.mode == Mode::Lesson(0) => {
                return Go::Pop(Reply::Solved);
            }
            Act::Next => self.change_board(true),
            Act::Verify => {
                if self.board.live() == Some(false) {
                    if self.book.record(&self.board) {
                        self.dirty = true;
                    }
                    self.panel = Panel::Result;
                    cx.play(Kind::Goal, 0.62, 1.);
                } else if matches!(self.board.inquiry(), Inquiry::CheckedGrid) {
                    self.panel = Panel::Result;
                    cx.play(Kind::Bell, 0.55, 1.);
                } else {
                    self.say(if self.board.live().is_some() {
                        "本格符合猜想 · 试试别的初值"
                    } else {
                        "尚未走完一年"
                    });
                    cx.play(Kind::Deny, 0.55, 0.96);
                }
            }
            Act::Open => {
                let w = self.board.point().initial(cx.gov.tier);
                return Go::Push(Box::new(super::sandbox::Sandbox::experiment(w)));
            }
            Act::Scan => {
                if self.board.tested() == crate::axiom::WORLDS {
                    if let Inquiry::Counterexample(p) = self.board.inquiry() {
                        self.board.select(p);
                        self.reset_trace();
                        self.dirty = true;
                    } else {
                        self.panel = Panel::Result;
                    }
                } else {
                    self.board.toggle_survey();
                    self.reset_trace();
                    if self.board.surveying() {
                        self.map = true;
                    }
                }
            }
            Act::Edit => {
                self.editing = self.board.claim();
                self.panel = Panel::Edit;
            }
            Act::Change(claim) => self.editing = claim,
            Act::Apply => {
                if self.board.edit(self.editing) {
                    self.panel = Panel::Desk;
                    self.dirty = true;
                    self.say("律文已更新 · 旧读数重新核对");
                }
            }
            Act::Mail(reply) => {
                let sent = if reply {
                    self.board.response()
                } else {
                    Some(self.board.question())
                };
                if let Some(note) = sent {
                    self.returning = self.panel;
                    self.panel = Panel::Mail;
                    self.sending = Some(note);
                    self.message = Default::default();
                }
            }
            Act::Copy | Act::File | Act::Link => {
                let Some(note) = self.sending else {
                    return Go::Stay;
                };
                let file = note.save();
                let (ok, notice) = match a {
                    Act::Link => (
                        cx.host
                            .share("掌中无限 · 世界校样", &cx.host.link(&file.to_code())),
                        "已请求分享校样",
                    ),
                    Act::Copy => (cx.host.copy(&file.to_code()), "已请求复制题码"),
                    _ => {
                        let name = if note.witness.is_some() {
                            "counterexample.infinity"
                        } else {
                            "conjecture.infinity"
                        };
                        (cx.host.export(name, &file.encode()), "已请求导出文件")
                    }
                };
                self.say(if ok {
                    notice
                } else {
                    "暂时无法发送 · 试试其他方式"
                });
            }
        }
        Go::Stay
    }

    fn at(&self) -> usize {
        let len = self.board.flight.tick();
        if let Some(c) = self.cursor {
            return c.min(len);
        }
        if len < TICKS {
            return len;
        }
        ((self.replay * 60.) as usize).min(TICKS)
    }
    fn status(&self) -> String {
        if self.board.fault() {
            return "律文未通过 · 没有写入结论".into();
        }
        if self.message.1 > 0. {
            return self.message.0.clone();
        }
        if self.hint
            && let Mode::Lesson(i) = self.board.mode
        {
            return LESSONS[i].clue.into();
        }
        if self.board.surveying() {
            return format!("扫描中 · 已测 {} / 49  · 点格子可中断", self.board.tested());
        }
        let Some(ok) = self.board.live() else {
            return "正在推演一年的轨道…".into();
        };
        if let Mode::Guest(note) = self.board.mode
            && note.witness == Some(self.board.point())
        {
            return if ok {
                "回信复算 · 这组条件没有推翻猜想"
            } else {
                "回信复算 · 反例成立"
            }
            .into();
        }
        if self.board.inquiry() == Inquiry::CheckedGrid {
            return "仅在这 49 格内 · 全部符合".into();
        }
        if !ok {
            return "这一格违背猜想 · 可以留下反例".into();
        }
        if matches!(self.board.mode, Mode::Lesson(_)) {
            "这一格符合 · 改变引力或初速找反例".into()
        } else {
            format!(
                "已测 {} 格 · 找到 {} 个反例",
                self.board.tested(),
                self.board.rejected()
            )
        }
    }
}
impl Screen for Desk {
    fn name(&self) -> &'static str {
        "axiom"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(if matches!(self.board.mode, Mode::Guest(_)) {
            INCOMING
        } else {
            SLOT
        })
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.message.1 = (self.message.1 - cx.dt).max(0.);
        if self.panel == Panel::Desk && cx.dt > 0. {
            let before = self.board.point();
            let scan = self.board.surveying();
            let budget = if scan {
                if cx.gov.tier == 0 { 40 } else { 80 }
            } else {
                16
            };
            self.board.step(budget);
            if before != self.board.point() {
                self.reset_trace()
            }
            if scan && !self.board.surveying() {
                self.dirty = true
            }
            if self.board.flight.tick() == TICKS && self.cursor.is_none() {
                self.replay = (self.replay + cx.dt) % 5.;
            }
        }
        let mut action = self.draw(&mut cx.pen());
        if cx.touch.back || cx.touch.struck(Key::Escape) {
            action = Act::Back;
        }
        let go = self.act(cx, action);
        self.persist(cx.host);
        cx.show(&[], Look::default(), false);
        go
    }
    fn handoff_measure(&self) -> Option<String> {
        let Mode::Guest(note) = self.board.mode else { return None };
        let point = self.board.point().index();
        let witness = note.witness?.index();
        Some(format!(r#"{{"point":{point},"witness":{witness}}}"#))
    }
    fn peek(&self) -> String {
        let b = &self.board;
        let (mode, i) = match b.mode {
            Mode::Lesson(i) => ("lesson", i as i32),
            Mode::Author => ("author", -1),
            Mode::Guest(_) => ("guest", -1),
        };
        let p = b.point();
        let values = b.flight.facts().map_or("null".into(), |f| {
            format!("{:?}", Measure::ALL.map(|m| m.read(f)))
        });
        let live = b.live().map_or("null".into(), |ok| ok.to_string());
        let displayed = if self.panel == Panel::Edit {
            self.editing
        } else {
            b.claim()
        };
        let proposed = if let Mode::Guest(n) = b.mode {
            n.witness.map_or(-1, |p| p.index() as i32)
        } else {
            -1
        };
        format!(
            r#"{{"mode":"{mode}","lesson":{i},"view":"{:?}","point":{},"g":{},"speed":{},"tick":{},"at":{},"facts":{values},"holds":{live},"map":{},"tested":{},"false":{},"scanning":{},"done":{},"witness":{proposed},"law":{},"notice":{}}}"#,
            self.panel,
            p.index(),
            p.gravity(),
            p.speed(),
            b.flight.tick(),
            self.at(),
            self.map,
            b.tested(),
            b.rejected(),
            b.surveying(),
            self.book.completed(),
            quoted(&displayed.law()),
            quoted(&self.status())
        )
    }
}
