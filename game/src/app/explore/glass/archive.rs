//! The observatory's own survey, using the explorer's real two histories.
use super::{Cx, Explore, Go, Kind, STEP};
use crate::parallax::{
    dispatch::Dispatch,
    library::{Report, Shelf, year},
    roll::Card,
};
use inf_life::{
    folk::{History, Sign},
    town::House,
};

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum Mode {
    Plan,
    Waiting,
    Inspect,
    Failed,
}
#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum Choose {
    Idle,
    Close,
    Toggle,
    Beam(usize),
    Turn(u8),
    Scrub(usize),
    Post,
    Other,
    Again,
    Copy,
}

pub(super) struct Library {
    pub shelf: Shelf,
    pub card: Card,
    pub turns: [u8; 2],
    pub cursor: usize,
    pub mode: Mode,
    pub selected: usize,
    pub report: Option<Report>,
    pub actual: u32,
    pub plain: u32,
    pub sent: bool,
    pub ready: bool,
    pub overview: bool,
    pub touched: bool,
    pub copied: Option<bool>,
    pub angle: f64,
    pub now: f64,
    pub replay: bool,
    auto: bool,
}

impl Library {
    pub fn open(
        shelf: Shelf,
        card: Card,
        turns: [u8; 2],
        h: &History,
        x: &mut crate::explore::Explorer,
    ) -> Self {
        let replay = turns != [0, 0];
        let valid = !replay || shelf.signals(turns).is_some();
        let plain = shelf.detect(h);
        let turns = if replay && valid {
            turns
        } else {
            [1, if shelf.beams == 1 { 0 } else { 2 }]
        };
        let mut q = Self {
            cursor: shelf.target(),
            mode: if valid { Mode::Plan } else { Mode::Failed },
            turns,
            selected: 0,
            report: None,
            sent: false,
            ready: false,
            plain,
            actual: plain,
            overview: true,
            touched: false,
            copied: None,
            angle: 0.,
            now: 0.,
            replay,
            auto: replay && valid,
            card,
            shelf,
        };
        q.move_to(q.cursor, x);
        q
    }
    fn move_to(&mut self, t: usize, x: &mut crate::explore::Explorer) {
        let k = t.clamp(self.shelf.first, self.shelf.last);
        self.cursor = k;
        // View the same morning in either history. At polar latitudes
        // the first sunlit day must not jump into the next decade.
        x.years = year(k) + STEP * 0.5;
        let dawn = x.morning(x.feet.map_or(inf_core::V3::Y, |p| p.dir));
        self.now = if History::step(dawn) == k {
            dawn
        } else {
            x.years
        };
        // A delivery can finish on the current decade and become ready in this frame.
        x.years = self.now;
        self.ready = false;
    }
    pub fn time(&self) -> (f64, f64) {
        (self.now, year(self.cursor))
    }
    pub fn peek(&self, landmark: &str) -> String {
        let stage = match self.mode {
            Mode::Plan => "plan",
            Mode::Waiting => "moving",
            Mode::Inspect => "inspect",
            Mode::Failed => "invalid",
        };
        let arrival = self
            .shelf
            .signals(self.turns)
            .unwrap_or_default()
            .iter()
            .map(|s| s.year)
            .collect::<Vec<_>>();
        let score = self.report.as_ref().map_or(0, |p| p.mask);
        let won = self.report.as_ref().is_some_and(|p| p.won);
        format!(
            r#","library":{{"phase":"{stage}","site":{},"landmark":"{landmark}","ready":{},"cursor":{},"turns":{:?},"selected":{},"max":{},"arrivals":{arrival:?},"goal":{},"plain":{},"actual":{},"score":{score},"won":{won},"sent":{},"chart":{},"replay":{}}}"#,
            self.card.site,
            self.ready,
            self.cursor,
            self.turns,
            self.selected,
            self.shelf.light.len(),
            self.shelf.goal,
            self.plain,
            self.actual,
            self.sent,
            self.overview,
            self.replay
        )
    }
    pub fn aim(&self) -> usize {
        self.shelf.light[usize::from(self.turns[self.selected] - 1)]
            .arrival
            .div_euclid(STEP) as usize
    }
    fn set_turn(&mut self, n: u8) {
        let limit = self.shelf.light.len() as u8;
        if self.shelf.beams == 1 {
            self.turns[0] = n.clamp(1, limit);
        } else if self.selected == 0 {
            self.turns[0] = n.clamp(1, limit - 1);
            self.turns[1] = self.turns[1].max(self.turns[0] + 1);
        } else {
            self.turns[1] = n.clamp(2, limit);
            self.turns[0] = self.turns[0].min(self.turns[1] - 1);
        }
        self.touched = true;
        self.replay = false;
        self.copied = None;
    }
    fn post(&mut self, e: &mut Explore, signs: Vec<Sign>) -> bool {
        let folk = &mut e.c.folk;
        if folk.waits() || !folk.signs().is_empty() || folk.tale.is_none() {
            return false;
        }
        let cached = folk.can_switch() && folk.before.as_ref().is_some_and(|h| h.signs == signs);
        if cached {
            if !folk.switch() {
                return false;
            }
        } else if !signs.into_iter().all(|sign| folk.sign(sign)) {
            return false;
        }
        self.mode = Mode::Waiting;
        self.overview = true;
        self.ready = false;
        self.copied = None;
        true
    }
    pub fn update(
        &mut self,
        e: &mut Explore,
        landmark: Option<House>,
        ok: bool,
        dt: f32,
        calm: bool,
    ) {
        if !calm {
            self.angle = (self.angle + f64::from(dt) * 0.12).fract();
        }
        let f = &e.c.folk;
        if self.mode == Mode::Waiting && !f.waits() {
            let result = f
                .tale
                .as_ref()
                .and_then(|h| self.shelf.receive(h, self.turns));
            if let Some(report) = result
                && f.can_switch()
                && f.before.as_ref().is_some_and(|p| p.signs.is_empty())
            {
                let missing = self.shelf.goal & !report.mask;
                let k = if missing == 0 {
                    self.shelf.target()
                } else {
                    self.shelf.first + missing.trailing_zeros() as usize
                };
                self.mode = Mode::Inspect;
                self.report = Some(report);
                self.overview = false;
                self.move_to(k, &mut e.x);
            } else {
                self.mode = Mode::Failed;
            }
        }
        self.sent = !f.signs().is_empty();
        self.actual = if self.sent {
            self.report.as_ref().map_or(0, |p| p.mask)
        } else {
            self.plain
        };
        let raised = self.actual >> (self.cursor - self.shelf.first) & 1 != 0;
        self.ready = ok
            && !f.waits()
            && self.mode != Mode::Waiting
            && History::step(f.year()) == self.cursor
            && landmark.is_some()
            && raised == (landmark == Some(House::Orrery));
    }

    pub fn control(&mut self, mut act: Choose, e: &mut Explore, cx: &mut Cx) -> Option<Go> {
        if self.auto && self.ready {
            self.auto = false;
            act = Choose::Post;
        }
        match act {
            Choose::Close => {
                return Explore::glass(self.card).map(|view| Go::Swap(Box::new(view)));
            }
            Choose::Toggle => self.overview = !self.overview,
            Choose::Beam(index) if self.mode == Mode::Plan && index < self.shelf.beams => {
                self.selected = index;
                self.touched = true;
            }
            Choose::Turn(n) if self.mode == Mode::Plan => self.set_turn(n),
            Choose::Scrub(i) if self.mode == Mode::Inspect => {
                self.move_to(i, &mut e.x);
            }
            Choose::Post if self.mode == Mode::Plan && self.ready => {
                if self
                    .shelf
                    .signals(self.turns)
                    .is_some_and(|s| self.post(e, s))
                {
                    cx.play(Kind::Bell, 0.64, 1.);
                } else {
                    self.mode = Mode::Failed;
                }
            }
            Choose::Other if self.mode == Mode::Inspect && self.ready => {
                if e.c.folk.switch() {
                    self.ready = false;
                    self.copied = None;
                    cx.play(Kind::Tick, 0.72, 0.85);
                }
            }
            Choose::Again if self.mode == Mode::Inspect && self.ready => {
                if !self.sent || e.c.folk.switch() {
                    self.mode = Mode::Plan;
                    self.report = None;
                    self.overview = true;
                    self.replay = false;
                    self.copied = None;
                    self.move_to(self.shelf.target(), &mut e.x);
                }
            }
            Choose::Copy
                if self.mode == Mode::Inspect
                    && self.ready
                    && self.report.as_ref().is_some_and(|r| r.won) =>
            {
                let msg = Dispatch {
                    plates: self.card,
                    turns: self.turns,
                };
                self.copied = Some(msg.save().is_some_and(|f| cx.host.copy(&f.to_code())));
            }
            _ => {}
        }
        Some(Go::Stay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parallax::VISITS;

    #[test]
    fn moving_the_archive_cursor_updates_the_world_in_the_same_frame() {
        for (site, record) in [[0, 6, 35], [9, 8, 11], [1, 11, 24]]
            .into_iter()
            .enumerate()
        {
            let (mut x, history, plates) = VISITS[site].reconstruct().unwrap();
            let card = Card {
                site,
                record: Some(record),
            };
            let roll = card.replay(&plates).unwrap();
            let shelf = Shelf::focus(site, &x, &history, &plates, roll).unwrap();
            let mut library = Library::open(shelf, card, [0, 0], &history, &mut x);
            let start = library.time().0;
            if site == 0 {
                assert!((start - 11485.001901).abs() < 0.000001);
            }
            // A miss can leave the observer at the same decade. The next
            // sync pass must never be required to see the matching morning.
            x.years = start;
            library.ready = true;
            library.move_to(library.cursor, &mut x);
            assert_eq!(x.years, start);
            assert!(!library.ready);
            for k in library.shelf.first..=library.shelf.last {
                let mid = year(k) + STEP * 0.5;
                x.years = mid;
                let dawn = x.morning(x.feet.unwrap().dir);
                let expected = if History::step(dawn) == k { dawn } else { mid };
                library.move_to(k, &mut x);
                assert_eq!(x.years, expected);
                assert_eq!(library.time(), (expected, year(k)));
                assert_eq!(History::step(x.years), k);
            }
        }
    }
}
