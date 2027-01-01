//! Two ink sheets on a single clock. The player can run the clock back,
//! but only their new moves are editable. All tile choices are made here
//! through the same Chase as the independent walk and lab trials.
mod board;
mod mail;
use mail::Mail;
pub(in crate::app) use mail::receive;
mod panel;
use crate::{
    app::{
        Cx, Go, Reply, Screen,
        pen::*,
        touch::{Key, id},
    },
    windpost::walk::{
        Map,
        shadow::{Chase, Trail},
    },
};
use inf_audio::Kind;
use inf_renderer::{Align, Look};

const IRIS: [f32; 3] = [0.71, 0.43, 1.];
const CORAL: [f32; 3] = [1., 0.52, 0.42];
const AQUA: [f32; 3] = [0.44, 0.84, 0.88];
const GOLD: [f32; 3] = [0.98, 0.76, 0.39];
const NIGHT: [f32; 3] = [0.025, 0.052, 0.09];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Act {
    Idle,
    Back,
    Reset,
    Hint,
    Rewind,
    Step(u8),
    Seek(usize),
    Post,
    Take,
}
#[derive(Clone, Copy)]
struct Layout {
    plates: [[f32; 2]; 2],
    side: f32,
    row: bool,
    compact: bool,
    u: f32,
    centre: f32,
    top: f32,
    bottom: f32,
    rail: [f32; 3],
    controls: [f32; 3],
}

pub(super) struct Pursuit {
    guest: bool,
    game: Chase,
    mail: Mail,
    // Solid horizontal spans of each original nib, cached at entry.
    strokes: [Vec<[u8; 3]>; 2],
    marked: bool,
    deny: f32,
    pulse: f32,
    last: [u8; 2],
}
impl Pursuit {
    pub(super) fn open(
        map: &Map,
        trail: &Trail,
        print: &super::mural::Print,
        guest: bool,
    ) -> Option<Self> {
        Some(Self {
            guest,
            game: Chase::new(map, trail)?,
            mail: Mail::new(map.picture.clone()),
            strokes: print.rows.clone(),
            marked: false,
            deny: 0.,
            pulse: 0.,
            last: [0; 2],
        })
    }
    fn positions(&self) -> [u8; 2] {
        [self.game.here(), self.game.shadow()]
    }
    fn perform(&mut self, cx: &mut Cx, action: Act) -> Go {
        let prev = self.positions();
        let time = self.game.beat();
        let caught = self.game.caught();
        let c = &mut self.game;
        self.deny = 0.;
        match action {
            Act::Idle => return Go::Stay,
            Act::Back => return Go::Pop(Reply::Left),
            Act::Post => {
                self.mail.open(c);
                return Go::Stay;
            }
            Act::Take => {
                c.take_over();
                self.mail.reading = false;
            }
            Act::Reset => {
                self.mail.reading = self
                    .mail
                    .answer
                    .as_ref()
                    .is_some_and(|steps| c.read_answer(steps));
                if !self.mail.reading {
                    c.reset();
                }
            }
            Act::Rewind => {
                c.seek(time.saturating_sub(1));
            }
            Act::Seek(t) => {
                c.seek(t);
            }
            Act::Hint if !c.possible() => c.rescue(),
            Act::Hint => {
                self.marked = !self.marked;
                return Go::Stay;
            }
            Act::Step(to) => {
                if !c.step(to) {
                    self.deny = 1.2;
                    cx.play(Kind::Deny, 0.34, 0.95);
                    return Go::Stay;
                }
                if c.caught() > caught {
                    cx.play(
                        if c.caught() == 2 {
                            Kind::Goal
                        } else {
                            Kind::Bell
                        },
                        0.65,
                        1.,
                    );
                    if cx.profile.buzz {
                        cx.host.buzz(16)
                    }
                } else if !c.possible() {
                    cx.play(Kind::Deny, 0.28, 0.83);
                } else if to != prev[0] {
                    let well = to ^ prev[0] == 16;
                    cx.play(
                        if well { Kind::Cross } else { Kind::Step },
                        0.45,
                        if to < 16 { 0.93 } else { 1.15 },
                    );
                }
            }
        }
        self.marked = false;
        self.last = prev;
        self.pulse = if cx.profile.calm || c.beat().abs_diff(time) != 1 {
            0.
        } else {
            1.
        };
        Go::Stay
    }
}

impl Screen for Pursuit {
    fn name(&self) -> &'static str {
        if self.mail.opened() {
            "shadowpost"
        } else {
            "inkshadow"
        }
    }
    fn guest_attempt(&self) -> bool {
        self.guest
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.mail.opened() {
            self.mail.frame(cx, &self.game);
            cx.show(&[], Look::default(), false);
            return Go::Stay;
        }
        self.deny = (self.deny - cx.dt).max(0.);
        self.pulse = if cx.profile.calm {
            0.
        } else {
            (self.pulse - 4.5 * cx.dt).max(0.)
        };
        let act = self.paint(&mut cx.pen());
        let result = if act == Act::Idle {
            Go::Stay
        } else {
            self.perform(cx, act)
        };
        cx.show(&[], Look::default(), false);
        result
    }
    fn peek(&self) -> String {
        let g = &self.game;
        let hint = if self.marked {
            g.hint().map_or(-1, i32::from)
        } else {
            -1
        };
        if let Some(info) = self.mail.summary() {
            return info;
        }
        let star = g.stars().map(|s| [s.beat, s.tile as usize]);
        let source = self.mail.origin();
        let branch = if let Some(friend) = self.mail.friend(g.beat()) {
            format!(r#","friend":{friend},"apart":{}"#, self.mail.apart(g))
        } else {
            String::new()
        };
        format!(
            r#"{{"beat":{},"here":{},"shadow":{},"old":{:?},"live":{:?},"omitted":{},"stars":{star:?},"caught":{},"possible":{},"open":{},"hint":{hint},"denied":{},"solved":{}{source}{branch}}}"#,
            g.beat(),
            g.here(),
            g.shadow(),
            g.echo().feet(),
            g.live(),
            g.echo().omitted(),
            g.caught(),
            g.possible(),
            g.links(g.here()),
            self.deny > 0.,
            g.next().is_none()
        )
    }
}
