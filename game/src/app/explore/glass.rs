//! Local outing: chronology, sky, optical bench and a real scale flight
//! all run in the same explorer. Leaving cannot replace a private journey.
use super::{Cx, Explore, Explorer, Go, Reply};
use crate::parallax::{
    NIGHTS, Plates, SOUTH, VISITS,
    roll::{Block, Card, MAX, MIN, Phase, Roll},
};
use inf_audio::Kind;
use inf_core::m;
use inf_life::folk::{History, STEP};
use inf_life::town::House;

mod archive;
mod hud;
use crate::parallax::{dispatch::Dispatch, library::Shelf};
use archive::Library;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Trip {
    Town,
    Moving,
    Arrived,
    Lost,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Act {
    Idle,
    Back,
    Toggle,
    Library,
    Advance,
    Lower,
    Higher,
    Adjust(u8),
    Rewind,
    Site(usize),
    North,
    Copy,
    Explore,
    Retry,
}

pub(super) struct Scope {
    request: Card,
    delivery: Option<[u8; 2]>,
    library: Option<Library>,
    south: bool,
    loaded: Option<Plates>,
    heights: [f64; 2],
    place: String,
    landmark: &'static str,
    roll: Roll,
    invalid: bool,
    failed: bool,
    view: bool,
    stopped: bool,
    trip: Trip,
    noon: f64,
    message: Option<(&'static str, f32)>,
    flash: f32,
}

impl Explore {
    pub(in crate::app) fn glass(card: Card) -> Option<Self> {
        Self::station(card, card.site == 2 && card.record.is_none())
    }

    pub(in crate::app) fn library(letter: Dispatch) -> Option<Self> {
        let mut e = Self::glass(letter.plates)?;
        e.glass.as_mut()?.delivery = Some(letter.turns);
        Some(e)
    }

    fn station(card: Card, south: bool) -> Option<Self> {
        let visit = if south {
            SOUTH
        } else {
            *VISITS.get(card.site)?
        };
        let (mut x, era) = visit.square()?;
        x.pace = 0.;
        let noon = x.years;
        let mut e = Self::of(x);
        e.survey = true;
        e.read = true;
        e.c.folk.eras.push(era);
        e.glass = Some(Box::new(Scope {
            request: card,
            library: None,
            delivery: None,
            south,
            loaded: None,
            heights: [0.; 2],
            place: String::new(),
            landmark: "",
            roll: Roll::default(),
            invalid: false,
            failed: false,
            view: false,
            stopped: false,
            trip: Trip::Town,
            noon,
            message: None,
            flash: 0.,
        }));
        Some(e)
    }
}

impl Scope {
    pub(super) fn chapter(&self) -> &'static str {
        if self.library.is_some() { "library" } else { "parallax" }
    }

    fn position(&self) -> crate::parallax::Visit {
        if self.south {
            SOUTH
        } else {
            VISITS[self.request.site]
        }
    }

    fn develop(&mut self, x: &Explorer, h: &History) -> Option<()> {
        let place = self.position();
        place.interval(h)?;
        self.place = h.city(place.city);
        let target = VISITS[self.request.site];
        let p = Plates::find(target, x, h)?;
        let dec = m::asin(p.axis.dot(p.target.norm()));
        let high =
            |i: usize| Some(90. - (dec - m::asin(h.places.get(i)?.dir.y)).abs().to_degrees());
        self.heights = [high(place.city)?, high(target.city)?];
        if self.south && (self.heights[0] >= 0. || self.heights[1] <= 8.) {
            return None;
        }
        if let Some(r) = self.request.replay(&p) {
            self.roll = r;
        } else {
            self.invalid = true;
        }
        self.loaded = Some(p);
        Some(())
    }

    fn clear(&self) -> bool {
        self.loaded.is_some() && !self.invalid && !self.failed
    }

    fn message(&mut self, msg: &'static str) {
        self.message = Some((msg, 3.0));
    }

    fn start_library(&mut self, e: &mut Explore, turns: [u8; 2]) -> Option<()> {
        let site = self.request.site;
        let card = self.roll.card(site)?;
        let history = e.c.folk.tale.as_deref()?;
        let shelf = Shelf::focus(site, &e.x, history, self.loaded.as_ref()?, self.roll)?;
        self.library = Some(Library::open(shelf, card, turns, history, &mut e.x));
        self.view = false;
        self.message = None;
        self.stopped = false;
        Some(())
    }

    fn time(&self) -> (f64, f64) {
        if let Some(q) = &self.library {
            return q.time();
        }
        if let Some(p) = &self.loaded
            && self.roll.phase != Phase::Gap
        {
            let year = self.roll.night(p).years;
            return (year, year);
        }
        (self.noon, self.position().decade as f64 * STEP)
    }

    pub(super) fn sync(&mut self, e: &mut Explore, dt: f32) {
        if let Some((_, left)) = &mut self.message {
            *left -= dt;
            if *left <= 0. {
                self.message = None;
            }
        }
        self.flash = (self.flash - dt * 2.8).max(0.);
        if self.trip == Trip::Moving && e.x.goal.is_none() && e.x.route.is_empty() {
            let here = &e.x.here;
            self.trip = if self.loaded.as_ref().is_some_and(|p| {
                here.path.star == Some(p.id)
                    && here.system.as_ref().is_some_and(|s| s.name == p.name)
            }) {
                Trip::Arrived
            } else {
                Trip::Lost
            };
        }
        if self.trip != Trip::Town {
            return;
        }
        if self.loaded.is_none()
            && !self.failed
            && let Some(h) = e.c.folk.tale.as_ref()
        {
            self.failed = self.develop(&e.x, h).is_none();
        }
        if self.clear()
            && let Some(turns) = self.delivery.take()
        {
            self.failed = self.start_library(e, turns).is_none();
        }
        let (years, era) = self.time();
        e.x.years = years;
        if e.c.folk.tale.is_some() {
            e.c.folk.go(era);
        }
    }

    pub(super) fn peek(&self) -> String {
        if let Some(q) = &self.library {
            return q.peek(self.landmark);
        }
        let phase = match self.trip {
            Trip::Arrived => "arrived",
            Trip::Moving => "flight",
            Trip::Lost => "lost",
            _ if self.invalid || self.failed => "invalid",
            _ if !self.clear() => "loading",
            _ if self.south => "south",
            _ => match self.roll.phase {
                Phase::Gap => "gap",
                Phase::First => "first",
                Phase::Second => "second",
                Phase::Focus => "focus",
                Phase::Fixed => "fixed",
            },
        };
        let mut details = String::new();
        if let Some(p) = &self.loaded {
            let n = self.roll.night(p);
            let ready = self.roll.ready(p).is_ok() && self.clear() && !self.south;
            let angle = if matches!(self.roll.phase, Phase::Focus | Phase::Fixed) {
                self.roll.pair(p).map_or(0., |q| q.angle)
            } else {
                0.
            };
            details = format!(
                r#","target":"{}","dates":{:?},"alt":{:.5},"angle":{:.6},"ready":{ready},"heights":{:?}"#,
                p.name,
                p.interval,
                n.altitude(p.target),
                angle,
                self.heights
            );
        }
        format!(
            r#","glass":{{"phase":"{phase}","site":{},"city":"{}","landmark":"{}","nights":{:?},"dial":{},"view":{},"stopped":{},"replayed":{}{details}}}"#,
            self.request.site,
            self.place,
            self.landmark,
            self.roll.nights,
            self.roll.dial,
            self.view,
            self.stopped,
            self.request.record.is_some() && self.clear()
        )
    }

    /// Return None on the single handover to free exploration.
    pub(super) fn frame(&mut self, e: &mut Explore, cx: &mut Cx) -> Option<Go> {
        if self.trip == Trip::Town {
            let visit = self.position();
            let year = History::step(self.time().1);
            let square = e.c.wild.town.as_ref().filter(|v| v.place == visit.city);
            let first = square.and_then(|v| v.plan.plots.first());
            self.landmark = match first.map(|v| v.house) {
                Some(House::Orrery) => "星仪",
                Some(House::Stele) => "石碑",
                Some(House::Well) => "水井",
                Some(_) => "广场",
                None => "",
            };
            if let Some(book) = self.library.as_mut() {
                let here = square.is_some() && e.c.solid;
                book.update(e, first.map(|v| v.house), here, cx.dt, cx.profile.calm);
                let act = book.panel(
                    cx,
                    &self.place,
                    self.loaded.as_ref().map_or("", |q| &q.name),
                    self.landmark,
                );
                return book.control(act, e, cx);
            }
            self.stopped = e.c.solid
                && square.is_some()
                && History::step(e.c.folk.year()) == year
                && (self.roll.phase == Phase::Gap) == (self.landmark != "星仪")
                && first.is_some();
        }
        let action = self.panel(cx, e);
        match action {
            Act::Back => return Some(Go::Pop(Reply::Left)),
            Act::Explore if self.trip == Trip::Arrived => {
                e.x.pace = 1.;
                e.say("这里就是两张底片指向的恒星。\n双指张开，去看看它的行星。");
                return None;
            }
            Act::North | Act::Retry | Act::Site(_) => {
                let next = match action {
                    Act::North => Explore::station(Card::visit(self.request.site), false),
                    Act::Site(i) => Explore::glass(Card::visit(i)),
                    _ => Explore::glass(Card::visit(self.request.site)),
                };
                if let Some(e) = next {
                    return Some(Go::Swap(Box::new(e)));
                }
            }
            Act::Toggle => {
                self.view = !self.view;
            }
            Act::Library
                if self.stopped && self.roll.phase == Phase::Fixed && self.trip == Trip::Town =>
            {
                if self.start_library(e, [0, 0]).is_none() {
                    self.message("暂时无法寄出");
                }
            }
            Act::Copy => {
                let Some(card) = self.roll.card(self.request.site).and_then(|c| c.save()) else {
                    return Some(Go::Stay);
                };
                self.message(if cx.host.copy(&card.to_code()) {
                    "已请求复制双片码"
                } else {
                    "无法使用剪贴板"
                });
            }
            Act::Lower | Act::Higher | Act::Adjust(_) => {
                let delta = if action == Act::Lower { -1i16 } else { 1 };
                if self.roll.phase == Phase::Focus {
                    let d = if let Act::Adjust(x) = action {
                        x
                    } else {
                        (i16::from(self.roll.dial) + delta) as u8
                    };
                    self.roll.tune(d);
                } else {
                    let i = self.roll.nights[self.roll.page()];
                    let j = if let Act::Adjust(x) = action {
                        usize::from(x)
                    } else {
                        (i as i16 + delta).rem_euclid(NIGHTS as i16) as usize
                    };
                    self.roll.choose(j);
                }
                self.message = None;
            }
            Act::Rewind => {
                self.roll.rewind();
                self.view = false;
                self.message = None;
                self.request.record = None;
                self.stopped = false;
            }
            Act::Advance
                if self.clear() && self.stopped && !self.south && self.trip == Trip::Town =>
            {
                let p = self.loaded.as_ref()?;
                if self.roll.phase == Phase::Fixed {
                    let dst = p.destination(&e.x);
                    e.x.travel(dst, None, e.small());
                    self.trip = Trip::Moving;
                    self.message = None;
                    cx.play(Kind::Goal, 0.78, 1.);
                } else if let Err(reason) = self.roll.advance(p) {
                    self.message(match reason {
                        Block::Sun => "天色还亮，换一夜",
                        Block::Below => "目标低于 8°，换一夜",
                        Block::NoReturn => "这晚没有合适的第二张，换一夜",
                        Block::Small => "不到 1 角秒，换个轨道位置",
                        Block::Near => "蓝点偏得太远，调大距离",
                        Block::Far => "蓝点偏得不够，调小距离",
                    });
                    cx.play(Kind::Deny, 0.52, 1.);
                } else {
                    self.stopped = false;
                    self.view = false;
                    self.message = None;
                    self.flash = if cx.profile.calm { 0. } else { 1. };
                    cx.play(
                        if self.roll.phase == Phase::Fixed {
                            Kind::Goal
                        } else {
                            Kind::Bell
                        },
                        0.65,
                        if self.roll.page() == 1 { 1.28 } else { 1. },
                    );
                }
            }
            _ => {}
        }
        Some(Go::Stay)
    }
}
