//! A letter drafted on a reversible triangular lattice. Only the player's
//! original ink and two rows of flux counters survive the outgoing leg.
mod envelope;
mod panel;
mod paper;
mod walk;
pub(super) use walk::receive;
use super::{Cx, Go, Reply, Screen};
use crate::windpost::{Phase, Street, TURN, Wind};
use inf_audio::Kind;
use inf_physics::ink::{MARKS, PAGE};
use inf_renderer::Look;

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Stay,
    Back,
    Other,
    Wipe,
    Sign,
    Send,
    Reset,
    Shift(usize),
    Invert,
    Pause,
    Step,
    Retry,
    Answer,
    Layers,
    Walk,
    Post,
    Copy,
    File,
    Share,
    Close,
}

pub(super) struct Letter {
    wind: Wind,
    guest: bool,
    paused: bool,
    budget: f32,
    received: bool,
    cover: bool,
    view: u8,
    note: &'static str,
}
impl Letter {
    pub(super) fn open(streets: [Street; 2], guest: bool) -> Self {
        Self::start(Wind::new(streets), guest, false)
    }
    pub(super) fn inbound(wind: Wind) -> Self {
        Self::start(wind, true, true)
    }
    fn start(wind: Wind, guest: bool, received: bool) -> Self {
        Self {
            wind,
            received,
            cover: false,
            view: 0,
            note: "",
            guest,
            paused: false,
            budget: 0.,
        }
    }

    fn sealed(&self) -> bool {
        self.received && !self.wind.solved()
    }
    fn moving(&self) -> bool {
        matches!(
            self.wind.phase(),
            Phase::Outward | Phase::Retry | Phase::Return
        )
    }
    fn one(&mut self, cx: &mut Cx) {
        if !self.wind.tick() || self.moving() {
            return;
        }
        self.budget = 0.;
        self.paused = false;
        if self.wind.phase() == Phase::Lock {
            cx.play(Kind::Glass, 0.56, 1.05);
        } else if self.wind.solved() {
            cx.play(Kind::Goal, 0.6, 1.);
            cx.host.buzz(22);
        } else {
            cx.play(Kind::Glass, 0.52, 0.57);
        }
    }
    fn act(&mut self, cx: &mut Cx, a: Act) -> Go {
        match a {
            Act::Back => return Go::Pop(Reply::Left),
            Act::Stay => {
                if self.moving() && !self.paused {
                    self.budget += cx.dt.min(0.15) * 36.;
                    while self.budget >= 1. && self.moving() {
                        self.budget -= 1.;
                        self.one(cx);
                    }
                }
            }
            Act::Answer => {
                if self.wind.reply() {
                    self.received = false;
                    self.view = 0;
                    cx.play(Kind::Glass, 0.55, 1.25)
                }
            }
            Act::Layers => self.view = (self.view + 1) % 3,
            Act::Post => {
                if self.wind.postcard().is_some() {
                    self.cover = true;
                    self.note = "";
                } else {
                    cx.play(Kind::Deny, 0.36, 1.);
                }
            }
            Act::Copy | Act::File | Act::Share => self.deliver(cx, a),
            Act::Close => self.cover = false,
            Act::Pause => self.paused = !self.paused,
            Act::Step => {
                self.paused = true;
                self.one(cx);
            }
            Act::Walk => {
                if self.wind.solved()
                    && let Some(card) = self.wind.postcard()
                    && let Some(walk) = walk::Gallery::open(&card, self.guest)
                {
                    return Go::Push(Box::new(walk));
                }
            }
            Act::Wipe => self.wind.clear(),
            Act::Other => {
                self.wind.other();
            }
            Act::Sign => self.wind.signature(),
            Act::Reset => {
                self.paused = false;
                self.budget = 0.;
                self.view = 0;
                if !self.sealed() {
                    self.wind.reset();
                    if self.received && self.wind.blue() != 0 {
                        self.wind.clear();
                    }
                    self.received = false;
                }
            }
            Act::Send => {
                if !self.wind.send() {
                    cx.play(Kind::Deny, 0.36, 1.);
                }
            }
            Act::Retry => {
                self.wind.retry();
            }
            Act::Invert => {
                self.wind.invert();
            }
            Act::Shift(n) => {
                if self.wind.set((self.wind.gate() + n) % MARKS) {
                    let hit = self.matches() == MARKS;
                    cx.play(Kind::Glass, 0.45, if hit { 1.25 } else { 0.8 });
                    if hit {
                        cx.host.buzz(12);
                    }
                }
            }
        }
        Go::Stay
    }
    fn matches(&self) -> usize {
        self.wind
            .read()
            .paper
            .into_iter()
            .zip(self.wind.aligned())
            .filter(|(x, y)| x == y)
            .count()
    }
    fn in_town(&self) -> u32 {
        self.wind.slots()[PAGE..]
            .iter()
            .map(|b| b.count_ones())
            .sum()
    }
}

impl Screen for Letter {
    fn name(&self) -> &'static str {
        "windpost"
    }
    fn chapter(&self) -> String {
        if self.cover || self.received || self.wind.adding() || self.wind.blue() > 0 {
            "airmail".into()
        } else {
            "windpost".into()
        }
    }
    fn guest_attempt(&self) -> bool {
        self.guest
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        let op = if self.cover {
            self.envelope(&mut cx.pen())
        } else {
            self.panel(&mut cx.pen())
        };
        let go = self.act(cx, op);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let w = &self.wind;
        let s = w.street();
        let mass = w.mass();
        let in_town = self.in_town();
        let counters = w.read();
        // Draw holds only the sheet. The simulation also includes the city.
        // Include its empty cells even before launch so the two complete
        // states can be compared without discarding stranded particles.
        fn fingerprint(data: &[u8]) -> u64 {
            debug_assert!(data.len() == PAGE || data.len() == 2 * PAGE);
            data.iter()
                .copied()
                .chain(std::iter::repeat_n(0, 2 * PAGE - data.len()))
                .fold(0u64, |sum, b| {
                    sum.rotate_left(5)
                        .wrapping_add(b as u64)
                        .wrapping_mul(65537)
                })
        }
        let state = fingerprint(w.slots());
        let blue = w.blue();
        let dye = w.dye().map_or(0, fingerprint);
        let (received, cover, view, adding, ready) =
            (self.received, self.cover, self.view, w.adding(), w.ready());
        format!(
            r#"{{"blue":{blue},"received":{received},"view":{view},"cover":{cover},"adding":{adding},"ready":{ready},"dye":"{dye:016x}","phase":"{:?}","time":{},"paused":{},"duration":{TURN},"side":{},"city":{:?},"year":{},"homes":{},"walls":{},"ink":{mass},"town":{in_town},"hit":{},"north":{:?},"south":{:?},"aligned":{:?},"shift":{},"matches":{},"trials":{},"solved":{},"state":"{state:016x}"}}"#,
            w.phase(),
            w.time(),
            self.paused,
            w.side(),
            s.name,
            s.year,
            s.homes,
            s.solid.iter().filter(|v| **v).count(),
            w.recovered(),
            counters.paper,
            counters.street,
            w.aligned(),
            w.gate(),
            self.matches(),
            w.trials(),
            w.solved()
        )
    }
}
