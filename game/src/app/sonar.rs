//! Find receivers that separate every point of a hidden lattice, including
//! the two which occupy the very same position in a 3D projection.
use super::{Cx, Go, Host, Reply, Screen, touch::Key};
use crate::sonar::{Array, Book, Field, ResultSet, SLOT, SOCKETS, hunt::Hunt};
use inf_audio::{Cmd, Kind, PATHS, Strike, Tap};
use inf_renderer::Look;

mod draw;

#[derive(Default, Copy, Clone)]
enum Act {
    #[default]
    None,
    Back,
    Help,
    Stage(usize),
    Socket(usize),
    Turn,
    Reset,
    Compare,
    Ping(usize),
    Start,
    Guess(usize),
    Shift(usize, i8),
    Light(usize),
    Check,
    Rotate(f32),
    Stamp,
}
pub(super) struct Bank {
    field: Field,
    array: Array,
    result: ResultSet,
    book: Book,
    pair: usize,
    // Remember the actual sites across a wiring change. An index in
    // the old equivalence classes has no meaning after a portal turns.
    pinned: Option<[usize; 2]>,
    hunt: Option<Hunt>,
    help: bool,
    angle: f32,
    full_until: f64,
    fired: Option<(usize, f64)>,
}
impl Bank {
    pub(super) fn open(h: &dyn Host) -> Self {
        let book = h
            .load(SLOT)
            .and_then(|b| Book::read(&b))
            .unwrap_or_default();
        Self::from_stage(book.next(), book)
    }
    fn from_stage(stage: usize, book: Book) -> Self {
        let array = book.record(stage).unwrap_or_default();
        let field = Field::new(stage, array.turn).expect("known listening array");
        let result = field.classify(array.selected);
        // Reconstruct the first before/after example on a restored folded
        // array. Only the winning arrangement travels, not the display cursor.
        let pinned = if array.turn && result.unique() {
            Field::new(stage, false)
                .and_then(|flat| flat.classify(array.selected).twins.first().copied())
        } else {
            None
        };
        Self {
            field,
            array,
            result,
            book,
            pair: 0,
            pinned,
            hunt: None,
            help: false,
            angle: 0.54,
            full_until: 0.,
            fired: None,
        }
    }
    fn marked(&self) -> bool {
        self.book.record(self.field.stage) == Some(self.array)
    }
    fn compare(&self) -> [usize; 2] {
        if let Some(pair) = self.pinned {
            return pair;
        }
        if !self.result.twins.is_empty() {
            return self.result.twins[self.pair % self.result.twins.len()];
        }
        // In a winning layout let the player audition a pair separated
        // only along the last axis, then move along it by hand.
        let n = self.field.traces.len();
        let i = self.pair % n;
        [i, (i + if self.field.stage == 0 { 5 } else { 27 }) % n]
    }
    fn row(&self, which: usize) -> [u16; SOCKETS] {
        let at = if let Some(h) = &self.hunt {
            if which == 0 {
                return h.signal();
            }
            h.cursor()
        } else {
            self.compare()[which]
        };
        self.field.traces[at].heard(self.array.selected)
    }
    fn clear(&mut self, cx: &mut Cx) {
        self.full_until = 0.;
        self.fired = None;
        cx.sound.push(Cmd::CancelPending);
    }
    fn listen(&mut self, cx: &mut Cx, which: usize) {
        self.clear(cx);
        let n = self.array.size();
        if n == 0 {
            return;
        }
        let mut taps = [Tap::default(); PATHS];
        // The comparison sonifies the *instrument record*. Both locations
        // with the same record must use exactly the same panning, gain,
        // and duration. No direction or distance from the hidden site leaks.
        for (j, t) in self.row(which).into_iter().filter(|v| *v != 0).enumerate() {
            taps[j] = Tap {
                seconds: t as f32 * 0.005,
                pan: if n == 1 {
                    0.
                } else {
                    1.6 * j as f32 / (n - 1) as f32 - 0.8
                },
                gain: 0.85 / n as f32,
            }
        }
        self.fired = Some((which, cx.time));
        cx.sound.push(Cmd::Strike(Strike {
            kind: Kind::Metal,
            pitch: 0.88,
            taps,
        }));
    }
    fn update(&mut self, cx: &mut Cx) {
        self.clear(cx);
        self.reclassify();
    }
    fn reclassify(&mut self) {
        let old = self.compare();
        let returning = self.pinned.is_some();
        self.pair = 0;
        self.result = self.field.classify(self.array.selected);
        // On a win, keep the exact pair whose readings have just split.
        // When going back, prefer the old pair if it is ambiguous again.
        self.pinned = self.result.unique().then_some(old);
        if returning && let Some(i) = self.result.twins.iter().position(|&p| p == old) {
            self.result.twins.swap(0, i)
        }
    }
    fn input(&mut self, cx: &mut Cx, a: Act) -> Go {
        match a {
            Act::Back if self.help => self.help = false,
            Act::Back if self.hunt.is_some() => {
                self.clear(cx);
                self.hunt = None;
            }
            Act::Back => {
                self.clear(cx);
                return Go::Pop(Reply::Left);
            }
            Act::Help => {
                self.clear(cx);
                self.help = true;
            }
            Act::Start if self.hunt.is_none() => {
                if let Some(h) = Hunt::start(&self.field, self.array, cx.profile.seed) {
                    self.hunt = Some(h);
                    self.listen(cx, 0);
                }
            }
            Act::Guess(i) => {
                if self.hunt.as_mut().is_some_and(|h| h.choose(i)) {
                    self.clear(cx);
                }
            }
            Act::Shift(axis, by) => {
                if self
                    .hunt
                    .as_mut()
                    .is_some_and(|h| h.step(&self.field, axis, by))
                {
                    self.clear(cx);
                }
            }
            Act::Light(i) => {
                if let Some(h) = &mut self.hunt {
                    h.focus(i)
                }
            }
            Act::Check => {
                self.clear(cx);
                if let Some(h) = &mut self.hunt {
                    if h.verdict() == Some(true) {
                        if h.advance() {
                            self.listen(cx, 0)
                        } else {
                            self.hunt = None
                        }
                    } else if h.check(&self.field) {
                        cx.pen().play(Kind::Choose, 1., 1.);
                    }
                }
            }
            Act::Rotate(delta) => {
                self.angle = (self.angle + delta).rem_euclid(std::f32::consts::TAU)
            }
            Act::Ping(i) => self.listen(cx, i),
            _ if self.hunt.is_some() => {}
            Act::Stage(i) => {
                self.clear(cx);
                *self = Self::from_stage(i, std::mem::take(&mut self.book))
            }
            Act::Socket(i) => {
                if self.field.toggle(&mut self.array, i) {
                    self.update(cx)
                } else {
                    self.full_until = cx.time + 1.65
                }
            }
            Act::Reset => {
                self.array = Array::default();
                self.field = Field::new(self.field.stage, false).unwrap();
                self.update(cx)
            }
            Act::Turn if self.field.stage == 2 => {
                self.array.turn = !self.array.turn;
                self.field = Field::new(2, self.array.turn).unwrap();
                self.update(cx)
            }
            Act::Compare => {
                self.clear(cx);
                self.pinned = None;
                self.pair = (self.pair + 1)
                    % if self.result.twins.is_empty() {
                        self.field.traces.len()
                    } else {
                        self.result.twins.len()
                    };
            }
            Act::Stamp if self.marked() => {
                if self.book.count() < 3 {
                    self.clear(cx);
                    *self = Self::from_stage(self.book.next(), std::mem::take(&mut self.book))
                } else {
                    self.clear(cx);
                    return Go::Pop(Reply::Left);
                }
            }
            Act::Stamp if self.book.mark(&self.field, self.array) => {
                self.clear(cx);
                cx.host.save(SLOT, Some(&self.book.write()));
                cx.pen().play(Kind::Choose, 1., 1.);
            }
            _ => {}
        }
        Go::Stay
    }
}
impl Screen for Bank {
    fn name(&self) -> &'static str {
        SLOT
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        let mut a = self.draw(&mut cx.pen());
        if cx.touch.back || cx.touch.struck(Key::Escape) {
            a = Act::Back
        }
        cx.show(&[], Look::default(), false);
        self.input(cx, a)
    }
    fn hide(&mut self, cx: &mut Cx) {
        self.clear(cx)
    }
    fn peek(&self) -> String {
        let (sites, trial) = if let Some(h) = &self.hunt {
            let lit = self.field.traces.iter().filter(|t| h.lit(t)).count();
            let state = format!(
                r#"{{"round":{},"attempts":{},"verdict":{},"filter":{},"lit":{lit}}}"#,
                h.number(),
                h.attempts(),
                h.verdict().map_or(-1, i32::from),
                h.filter().map_or(-1, |i| i as i32),
            );
            (format!("[{:?}]", self.field.traces[h.cursor()].site), state)
        } else {
            (
                format!("{:?}", self.compare().map(|i| self.field.traces[i].site)),
                "null".into(),
            )
        };
        format!(
            r#"{{"stage":{},"turn":{},"mask":{},"count":{},"groups":{},"points":{},"clear":{},"twins":{},"pair":{},"sites":{sites},"hunt":{trial},"time":[{:?},{:?}],"playing":{},"unique":{},"marked":{},"book":{},"angle":{},"help":{}}}"#,
            self.field.stage,
            self.array.turn,
            self.array.selected,
            self.array.size(),
            self.result.groups,
            self.field.traces.len(),
            self.result.clear.iter().filter(|&&v| v).count(),
            self.result.twins.len(),
            self.pair,
            self.row(0),
            self.row(1),
            self.fired.map_or(-1, |(i, _)| i as i32),
            self.result.unique(),
            self.marked(),
            self.book.count(),
            self.angle,
            self.help
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turning_the_exit_is_an_experiment_on_the_same_two_points() {
        let mut b = Bank::from_stage(2, Book::default());
        for i in [6, 7] {
            assert!(b.field.toggle(&mut b.array, i));
            b.reclassify();
        }
        let first = b.compare().map(|i| b.field.traces[i].site);
        assert_eq!(first[0][..3], first[1][..3]);
        assert_eq!([first[0][3], first[1][3]], [-1, 1]);
        let count = b.result.twins.len();
        let mut reverse = Bank::from_stage(2, Book::default());
        for i in [7, 6] {
            assert!(reverse.field.toggle(&mut reverse.array, i));
            reverse.reclassify();
        }
        assert_eq!(reverse.compare(), b.compare());
        let mut visited = std::collections::BTreeSet::new();
        for k in 0..count {
            b.pair = k;
            let before = b.compare().map(|i| b.field.traces[i].site);
            assert!(visited.insert(before));
            assert_eq!(b.row(0), b.row(1));
            b.array.turn = true;
            b.field = Field::new(2, true).unwrap();
            b.reclassify();
            assert_ne!(b.row(0), b.row(1));
            if k == 0 {
                assert!(b.book.mark(&b.field, b.array));
                let restored = Bank::from_stage(2, Book::read(&b.book.write()).unwrap());
                assert_eq!(restored.compare(), b.compare());
                assert_eq!([restored.row(0), restored.row(1)], [b.row(0), b.row(1)]);
            }
            assert_eq!(b.compare().map(|i| b.field.traces[i].site), before);
            b.array.turn = false;
            b.field = Field::new(2, false).unwrap();
            b.reclassify();
            assert_eq!(b.row(0), b.row(1));
            assert_eq!(b.compare().map(|i| b.field.traces[i].site), before);
        }
        assert_eq!(count, 45);
    }
}
