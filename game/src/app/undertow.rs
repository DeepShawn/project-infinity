//! The same two recordings feed the oscilloscopes, the reverse field
//! and the solution check. Any change to the virtual ocean loses the
//! old focus before the next draw.
use super::{Cx, Go, Host, Reply, Screen, touch::Key};
use crate::undertow::{Book, GRID, Receiver, SLOT, Tuning, duet, message, site};
use inf_audio::{Cmd, Kind};
use inf_physics::membrane::mirror::{SAMPLES, Sounding};
use inf_renderer::Look;
mod draw;

#[derive(Default, Copy, Clone)]
enum Act {
    #[default]
    None,
    Back,
    Help,
    Room(usize),
    Seek(usize),
    Play,
    Audition,
    Listen(bool),
    Align(i8),
    Port(u8),
    Point(usize),
    Stamp,
    Both,
    ResetCut,
}
#[derive(Default, Clone, Copy)]
struct Rescue {
    round: usize,
    cuts: u16,
    landed: bool,
}

impl Harbour {
    fn restart(&mut self) {
        self.target = None;
        self.cursor = 1;
        self.playing = true;
        self.clock = 0.;
        self.lost = 0.;
    }

    fn answer(&mut self, cx: &mut Cx) {
        let (stage, tune) = (self.scope.stage(), self.scope.tuning());
        if let Some(current) = self.rescue {
            if self.scope.after().is_none() {
                if self.target.is_some_and(|i| self.scope.suppress(i)) {
                    self.rescue = Some(Rescue {
                        cuts: current.cuts.saturating_add(1),
                        ..current
                    });
                    self.restart();
                    cx.play(Kind::Sew, 0.44, 1.12);
                    return;
                }
            } else if !current.landed
                && self
                    .target
                    .is_some_and(|i| self.book.log_call(current.round, &self.scope, i))
            {
                cx.host.save(SLOT, Some(&self.book.write()));
                self.rescue = Some(Rescue {
                    landed: true,
                    ..current
                });
                self.playing = false;
                self.cursor = SAMPLES;
                self.lost = 0.;
                cx.play(Kind::Bell, 0.62, 1.36);
                return;
            }
        } else if self.fit() && self.target.is_some_and(|i| self.book.mark(stage, tune, i)) {
            cx.host.save(SLOT, Some(&self.book.write()));
            cx.play(Kind::Bell, 0.62, 0.96 + stage as f32 * 0.08);
            self.lost = 0.;
            self.cursor = SAMPLES;
            self.playing = false;
            return;
        }
        self.lost = 1.6;
        cx.play(Kind::Deny, 0.31, 0.85);
    }

    fn challenge(&mut self, cx: &mut Cx) {
        let stage = self.scope.stage();
        let Some((tune, _)) = self.book.record(stage) else {
            return;
        };
        let n = match self.rescue {
            None if self.saved() => self.book.next_call(stage),
            Some(r) if r.landed => (r.round + 1) % duet::CALLS,
            _ => return,
        };
        let Some(sound) = duet::distress(stage, cx.profile.seed, n) else {
            return;
        };
        let Some(scope) = Receiver::listen_both(stage, tune, &sound) else {
            return;
        };
        self.scope = scope;
        self.sound = sound;
        self.rescue = Some(Rescue {
            round: n,
            ..Rescue::default()
        });
        self.restart();
        cx.play(Kind::Choose, 0.44, 0.91);
    }

    fn reset_cut(&mut self) {
        if self.scope.after().is_some()
            && self.rescue.is_some_and(|r| !r.landed)
            && let Some(scope) =
                Receiver::listen_both(self.scope.stage(), self.scope.tuning(), &self.sound)
        {
            self.scope = scope;
            self.restart();
        }
    }

    fn panel_state(&self) -> String {
        let Some(r) = self.rescue else {
            return "null".to_owned();
        };
        let a = self.scope.after();
        let anchor = a.map_or(-1, |s| s.anchor as i32);
        let energy = a.map_or(1., |s| s.remaining());
        let original = self.target.and_then(|i| a.and_then(|s| s.original(i)));
        let ratio = self
            .target
            .and_then(|i| a.and_then(|s| s.fit(i)))
            .filter(|f| r.landed && f.positive())
            .map(|f| f.second / f.first);
        let num = |v: Option<f64>| v.map_or_else(|| "null".into(), |x| x.to_string());
        let bars: Vec<_> = (0..GRID).map(|i| num(self.scope.confidence(i))).collect();
        format!(
            r#"{{"round":{},"cuts":{},"landed":{},"anchor":{anchor},"energy":{energy},"before":{},"ratio":{},"bars":[{}]}}"#,
            r.round + 1,
            r.cuts,
            r.landed,
            num(original),
            num(ratio),
            bars.join(",")
        )
    }
}

pub(super) struct Harbour {
    sound: Sounding,
    scope: Receiver,
    book: Book,
    cursor: usize,
    playing: bool,
    lost: f32,
    clock: f32,
    help: bool,
    target: Option<usize>,
    rescue: Option<Rescue>,
}
impl Harbour {
    pub(super) fn open(h: &dyn Host, seed: u64) -> Self {
        let book = h
            .load(SLOT)
            .and_then(|x| Book::read(&x, seed))
            .unwrap_or_default();
        Self::new(book.next(), book)
    }
    fn new(j: usize, book: Book) -> Self {
        let sound = message(j).expect("known chamber");
        let mark = book.record(j);
        let tune = mark.map_or_else(|| Tuning::initial(j), |q| q.0);
        let scope = Receiver::listen(j, tune, &sound).expect("valid receiver geometry");
        Self {
            sound,
            scope,
            book,
            cursor: if mark.is_some() { SAMPLES } else { 1 },
            playing: mark.is_none(),
            lost: 0.,
            clock: 0.,
            help: false,
            target: mark.map(|q| q.1),
            rescue: None,
        }
    }
    fn ready(&self) -> bool {
        self.scope.sea().ready()
    }
    fn fit(&self) -> bool {
        self.target.is_some_and(|j| self.scope.identified(j))
    }
    fn saved(&self) -> bool {
        self.rescue.is_none()
            && self.target.is_some_and(|j| {
                self.book.record(self.scope.stage()) == Some((self.scope.tuning(), j))
            })
    }
    fn frame_index(&self) -> usize {
        self.cursor.min(self.scope.sea().tick())
    }
    fn input(&mut self, cx: &mut Cx, a: Act) -> Go {
        let mut tune = self.scope.tuning();
        if matches!(
            a,
            Act::Back
                | Act::Room(_)
                | Act::Listen(_)
                | Act::Align(_)
                | Act::Port(_)
                | Act::Stamp
                | Act::Both
                | Act::ResetCut
                | Act::Audition
        ) {
            cx.sound.push(Cmd::CancelPending);
        }
        match a {
            Act::None => {}
            Act::Back if !self.help && self.rescue.is_some() => {
                *self = Self::new(self.scope.stage(), self.book.clone());
            }
            Act::Back if !self.help => return Go::Pop(Reply::Left),
            Act::Back | Act::Help => self.help = !self.help,
            Act::Room(j) if j < 3 => *self = Self::new(j, self.book.clone()),
            Act::Room(_) => {}
            Act::Seek(k) => {
                self.playing = false;
                self.cursor = k.clamp(1, SAMPLES);
                self.clock = 0.;
            }
            Act::Audition => cx
                .sound
                .push(Cmd::Monitor(Box::new(self.scope.audition(&self.sound)))),
            Act::Play => {
                if self.cursor >= SAMPLES {
                    self.cursor = 1;
                    self.playing = true;
                } else {
                    self.playing = !self.playing
                }
                self.clock = 0.;
            }
            Act::Listen(stereo) => tune.stereo = stereo,
            Act::Align(s) => tune.shift = s,
            Act::Port(p) => tune.port = p,
            Act::Point(i) if i < GRID && !self.rescue.is_some_and(|r| r.landed) => {
                if self.target != Some(i) {
                    cx.play(Kind::Tick, 0.26, 0.76 + i as f32 * 0.014)
                }
                self.target = Some(i);
                self.lost = 0.;
            }
            Act::Point(_) => {}
            Act::Stamp => self.answer(cx),
            Act::Both => self.challenge(cx),
            Act::ResetCut => self.reset_cut(),
        }
        if self.rescue.is_none()
            && tune != self.scope.tuning()
            && !matches!(a, Act::Room(_))
            && let Some(scope) = Receiver::listen(self.scope.stage(), tune, &self.sound)
        {
            self.scope = scope;
            self.playing = false;
            self.cursor = SAMPLES;
            self.clock = 0.;
            self.lost = 0.;
            cx.play(Kind::Sew, 0.37, 1. + tune.shift as f32 * 0.022);
        }
        Go::Stay
    }
}
impl Screen for Harbour {
    fn name(&self) -> &'static str {
        "undertow"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(SLOT)
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if !self.help {
            self.lost = (self.lost - cx.dt).max(0.);
            if !self.ready() {
                self.scope.advance(12);
            }
            if self.playing {
                self.clock += cx.dt.min(0.15) * 48.;
                let n = self.clock.floor() as usize;
                self.clock -= n as f32;
                self.cursor = (self.cursor + n).min(self.scope.sea().tick()).max(1);
                self.playing = self.cursor < SAMPLES;
            }
        }
        let mut a = self.draw(&mut cx.pen());
        if cx.touch.back || cx.touch.struck(Key::Escape) {
            a = Act::Back
        }
        let go = self.input(cx, a);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let s = &self.scope;
        let t = s.tuning();
        let max = if self.ready() {
            s.sea()
                .frame(SAMPLES)
                .and_then(|a| (0..a.len()).max_by(|&i, &j| a[i].total_cmp(&a[j])))
                .map_or(-1, |i| i as i32)
        } else {
            -1
        };
        let q = self
            .target
            .and_then(|i| s.confidence(i))
            .map_or_else(|| "null".into(), |v| v.to_string());
        let goal = self.target.map_or(-1, |i| site(i) as i32);
        format!(
            r#"{{"room":{},"port":{},"stereo":{},"shift":{},"ready":{},"tick":{},"cursor":{},"playing":{},"found":{},"choice":{},"cell":{goal},"score":{q},"high":{max},"solved":{},"saved":{},"stamps":{},"help":{},"duet":{}}}"#,
            s.stage(),
            t.port,
            t.stereo,
            t.shift,
            self.ready(),
            s.sea().tick(),
            self.frame_index(),
            self.playing,
            s.candidates(),
            self.target.map_or(-1, |i| i as i32),
            self.fit(),
            self.saved(),
            self.book.count(),
            self.help,
            self.panel_state()
        )
    }
}
