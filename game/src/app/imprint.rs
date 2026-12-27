//! Fit a four-dimensional crystal into three three-dimensional impressions.
use super::{Cx, Go, Host, Reply, Screen, touch::Key};
use crate::facets::{
    FLAT, Pose, TURN,
    card::{Card, KEY},
    workshop::{Album, Board, COUNT, SLOT},
};
use inf_audio::Kind;
use inf_core::{Codec, codec_struct, save::Save};
use inf_renderer::Look;

mod crystal;
mod draw;

pub(super) const INCOMING: &str = "pressed";

#[derive(Copy, Clone, Debug, PartialEq)]
enum Mode {
    Exercise,
    Design,
    Guest(Card),
}
#[derive(Copy, Clone, Debug, PartialEq)]
enum Panel {
    Desk,
    Help,
    Export,
    Success,
}

#[derive(Clone, Copy, Default)]
enum Act {
    #[default]
    None,
    Back,
    Help,
    Layer(usize),
    Turn(usize, i8),
    Next,
    Reset,
    Tip,
    Design,
    Check,
    Forward,
    Share,
    File,
    Copy,
}

/// Restore a reader's own work if the GPU goes away. This private data
/// is separate from both the sent card and the campaign album.
struct Reading {
    edition: u8,
    card: Card,
    pose: Pose,
}
codec_struct!(Reading {
    edition,
    card,
    pose
});

pub(super) struct Desk {
    station: bool,
    mode: Mode,
    album: Album,
    board: Board,
    dirty: bool,
    focus: usize,
    yaw: f32,
    pitch: f32,
    panel: Panel,
    notice: (String, f32),
    flare: f32,
    sending: Option<Card>,
}
impl Desk {
    fn setup(mode: Mode, album: Album, board: Board) -> Self {
        Self {
            station: false,
            mode,
            album,
            board,
            dirty: matches!(mode, Mode::Guest(_)),
            focus: 1,
            yaw: 0.53,
            pitch: 0.31,
            panel: Panel::Desk,
            notice: Default::default(),
            flare: 0.,
            sending: None,
        }
    }
    pub(super) fn open(h: &dyn Host) -> Self {
        let mut album = h
            .load(SLOT)
            .and_then(|v| Album::read(&v))
            .unwrap_or_default();
        let board = album.resume();
        Self::setup(Mode::Exercise, album, board)
    }
    pub(super) fn mirror(h: &dyn Host) -> Self {
        let mut album = h
            .load(SLOT)
            .and_then(|v| Album::read(&v))
            .unwrap_or_default();
        let board = album.exercise(0).expect("first imprint");
        Self {
            station: true,
            ..Self::setup(Mode::Exercise, album, board)
        }
    }
    pub(super) fn guest(s: &Save) -> Option<Self> {
        let (body, mould) = Card::read(s)?;
        let card = s.get::<Card>(KEY).ok()??;
        Some(Self::setup(
            Mode::Guest(card),
            Album::default(),
            Board::guest(body, mould),
        ))
    }
    pub(super) fn resume(h: &dyn Host) -> Option<Self> {
        let b = h.load(INCOMING)?;
        if b.len() > 96 {
            return None;
        }
        let saved = Reading::from_bytes(&b).ok()?;
        if saved.edition != 1 || saved.to_bytes() != b {
            return None;
        }
        let mut d = Self::guest(&saved.card.save())?;
        for (i, &v) in saved.pose.iter().enumerate() {
            if v != 0 && !d.board.change(i, v) {
                return None;
            }
        }
        Some(d)
    }
    fn persist(&mut self, h: &mut dyn Host) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        if let Mode::Guest(card) = self.mode {
            let reading = Reading {
                edition: 1,
                card,
                pose: self.board.pose,
            };
            h.save(INCOMING, Some(&reading.to_bytes()));
        } else {
            self.album.keep(&self.board);
            h.save(SLOT, Some(&self.album.to_bytes()));
        }
    }
    fn say(&mut self, s: &str) {
        self.notice = (s.into(), 3.4)
    }
    fn change(&mut self, board: Board) {
        self.board = board;
        self.panel = Panel::Desk;
        self.focus = 1;
        self.notice = Default::default();
        self.sending = None;
        self.dirty = true;
    }
    fn back(&mut self) -> Go {
        if self.panel != Panel::Desk {
            self.panel = if self.panel == Panel::Export && matches!(self.mode, Mode::Guest(_)) {
                Panel::Success
            } else {
                Panel::Desk
            };
            self.notice = Default::default();
            self.sending = None;
        } else if self.mode == Mode::Design {
            self.mode = Mode::Exercise;
            let b = self.album.resume();
            self.change(b)
        } else {
            return Go::Pop(Reply::Left);
        }
        Go::Stay
    }
    fn act(&mut self, cx: &mut Cx, action: Act) -> Go {
        match action {
            Act::None => {}
            Act::Back => return self.back(),
            Act::Help => self.panel = Panel::Help,
            Act::Layer(i) => self.focus = i.min(2),
            Act::Design => {
                self.mode = Mode::Design;
                self.change(self.album.design());
            }
            Act::Reset => {
                if self.mode == Mode::Exercise {
                    let b = self.album.reset();
                    self.change(b);
                } else {
                    for (i, &v) in FLAT.iter().enumerate() {
                        self.board.change(i, v);
                    }
                    self.notice = Default::default();
                    self.dirty = true;
                }
            }
            Act::Next
                if self.station && self.panel == Panel::Success && self.album.stage() == 0 =>
            {
                return Go::Pop(Reply::Solved);
            }
            Act::Next => {
                let board = match self.mode {
                    Mode::Exercise => self
                        .album
                        .exercise((self.album.stage() + 1) % COUNT)
                        .unwrap(),
                    Mode::Design => self.album.turn_stone(),
                    Mode::Guest(_) => return Go::Pop(Reply::Left),
                };
                self.change(board)
            }
            Act::Turn(i, v) => {
                if self.board.change(i, v) {
                    cx.play(Kind::Tick, 0.48, 0.98 + v as f32 * 0.08);
                    self.notice = Default::default();
                    self.dirty = true;
                    if self.board.exact() {
                        self.flare = 1.;
                        cx.host.buzz(12);
                    }
                }
            }
            Act::Check if self.mode == Mode::Design => {
                self.sending = self.board.card();
                if self.sending.is_some() {
                    self.panel = Panel::Export
                } else {
                    self.say("拓印复算失败，请重试")
                }
            }
            Act::Check => {
                let ok = self.board.exact()
                    && (self.mode != Mode::Exercise || self.album.stamp(&self.board));
                if ok {
                    self.panel = Panel::Success;
                    self.flare = 1.;
                    self.dirty = true;
                    self.notice = Default::default();
                    cx.play(Kind::Arrive, 0.88, 1.16);
                    cx.host.buzz(26);
                } else {
                    self.focus = self.board.worst().unwrap_or(1);
                    self.say("还有缝隙，已转到误差最大的一层");
                    cx.play(Kind::Deny, 0.52, 0.85);
                }
            }
            Act::Tip => {
                if let Some((i, dir)) = self.board.hint() {
                    let name = ["XW", "YW", "ZW"][i];
                    self.say(&format!(
                        "试把 {name} 向{}拨一格",
                        if dir > 0 { "右" } else { "左" }
                    ))
                } else if self.board.exact() {
                    self.say("三层已经吻合，可以收印")
                }
            }
            Act::Forward => {
                if let Mode::Guest(card) = self.mode
                    && self.panel == Panel::Success
                    && self.board.exact()
                {
                    // Equivalent poses can share an outline. Hand on exactly
                    // what arrived, never the player's solution or album.
                    self.sending = Some(card);
                    self.notice = Default::default();
                    self.panel = Panel::Export;
                }
            }
            Act::File | Act::Copy | Act::Share => {
                let Some(card) = self.sending else {
                    return Go::Stay;
                };
                let s = card.save();
                let (ok, note) = match action {
                    Act::Share => (
                        cx.host.share("四维拓印", &cx.host.link(&s.to_code())),
                        "已请求分享印模",
                    ),
                    Act::Copy => (cx.host.copy(&s.to_code()), "已请求复制题码"),
                    _ => (
                        cx.host.export("impressions.infinity", &s.encode()),
                        "已请求导出印模",
                    ),
                };
                self.say(if ok {
                    note
                } else {
                    "当前无法发送，请尝试另一种方式"
                });
            }
        }
        Go::Stay
    }
}
impl Screen for Desk {
    fn name(&self) -> &'static str {
        "imprint"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(if matches!(self.mode, Mode::Guest(_)) {
            INCOMING
        } else {
            "imprint"
        })
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.notice.1 = (self.notice.1 - cx.dt).max(0.);
        self.flare = (self.flare - cx.dt * 0.65).max(0.);
        let mut act = self.draw(&mut cx.pen());
        if cx.touch.struck(Key::Escape) || cx.touch.back {
            act = Act::Back
        }
        let next = self.act(cx, act);
        self.persist(cx.host);
        cx.show(&[], Look::default(), false);
        next
    }
    fn peek(&self) -> String {
        let b = &self.board;
        let gaps = b.gaps.map_or([-1.; 3], |g| g.map(|q| q.distance));
        let mode = match self.mode {
            Mode::Exercise => "puzzle",
            Mode::Design => "design",
            Mode::Guest(_) => "guest",
        };
        let note = if self.notice.1 > 0. {
            &self.notice.0[..]
        } else {
            ""
        };
        format!(
            r#"{{"mode":"{mode}","view":"{:?}","index":{},"count":{},"focus":{},"degrees":{:?},"dials":{},"stone":"{}","angles":[{},{}],"gaps":{:?},"exact":{},"faces":{:?},"notice":"{note}"}}"#,
            self.panel,
            self.album.stage(),
            self.album.count(),
            self.focus,
            b.pose.map(|v| v as i32 * TURN),
            b.dials,
            b.body.kind.name(),
            self.yaw,
            self.pitch,
            gaps,
            b.exact(),
            b.piece.0.each_ref().map(|s| s.faces.len())
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Quiet;
    #[test]
    fn a_half_turned_guest_never_replaces_the_original_album() {
        let mut host = Quiet::default();
        let s = Album::default().design().card().unwrap().save();
        let mut g = Desk::guest(&s).unwrap();
        assert!(g.board.change(0, -2));
        g.persist(&mut host);
        let other = Desk::resume(&host).unwrap();
        assert_eq!(g.peek(), other.peek());
        assert!(host.load(SLOT).is_none());
        let mut local = Desk::open(&host);
        local.board.change(0, 1);
        local.dirty = true;
        local.persist(&mut host);
        assert_ne!(local.peek(), other.peek());
        assert_eq!(Desk::open(&host).peek(), local.peek());
        assert_eq!(Desk::resume(&host).unwrap().peek(), g.peek());
    }
}
