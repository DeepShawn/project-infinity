//! Three shutters, one clock. Only the active room asks the workers for
//! history. A saved plate is replayed after the new censuses are ready.
use super::{Cx, Done, Go, Host, Reply, Screen, explore::Explore, touch::Key, work};
use crate::umbra::{self, Exposure, LAST, Network, Plate, SLOT};
use inf_audio::Kind;
use inf_renderer::Look;

mod draw;
mod prints;
use crate::umbra::dayfall::{self, Album};

enum Act {
    Stay,
    Back,
    Guide,
    Album,
    Visit(usize),
    Compare(usize),
    Book,
    City(usize),
    Street,
    Seek(u16),
    Play,
    Take,
    Recall,
    Retry,
}

#[derive(Default)]
pub(super) struct Desk {
    network: Option<Network>,
    pending: Option<u64>,
    book: bool,
    error: bool,
    guide: bool,
    prints: bool,
    album: Album,
    album_bad: bool,
    returning: Option<Plate>,
    saved: Option<Plate>,
    plate: Plate,
    run: bool,
    elapsed: f32,
    selected: usize,
    message: &'static str,
    curve: Vec<[Option<f32>; 3]>,
    flash: f32,
}
impl Desk {
    pub fn open(h: &dyn Host) -> Self {
        let data = h.load(SLOT);
        let returning = data.as_deref().and_then(Plate::read);
        let photos = h.load(dayfall::SLOT);
        let album = photos.as_deref().and_then(Album::read);
        Self {
            returning,
            album_bad: photos.is_some() && album.is_none(),
            album: album.unwrap_or_default(),
            selected: 2,
            book: returning.is_some(),
            message: if data.is_some() && returning.is_none() {
                "底片已损，仍可重新观测"
            } else {
                ""
            },
            ..Self::default()
        }
    }
    fn need(&self) -> bool {
        self.network.as_ref().is_none_or(|n| self.book && !n.pair())
    }
    fn chart(&mut self) {
        if let Some(n) = &self.network {
            self.curve = n.curve(self.plate.mask).to_vec()
        }
    }
    fn show_plate(&mut self, p: Plate) {
        self.plate = p;
        self.run = false;
        self.message = "";
        self.chart();
    }
    fn change(&mut self, cx: &mut Cx, act: Act) -> Go {
        match act {
            Act::Stay => {}
            Act::Back => return Go::Pop(Reply::Left),
            Act::Guide => {
                self.guide = !self.guide;
                self.run = false
            }
            Act::Retry => self.error = false,
            Act::Book => {
                self.run = false;
                self.book = true;
                self.message = "";
                cx.play(Kind::Turn, 0.9, 0.8);
            }
            Act::City(i) => {
                self.selected = i;
                self.message = "";
                if self.network.as_ref().is_some_and(Network::pair) {
                    self.plate.mask ^= 1 << i;
                    self.chart();
                    cx.play(Kind::Glass, 0.5, 0.8 + i as f32 * 0.16);
                }
            }
            Act::Seek(t) => {
                self.run = false;
                self.message = "";
                self.plate.second = t.min(LAST)
            }
            Act::Play => {
                self.run = !self.run;
                if self.run && self.plate.second == LAST {
                    self.plate.second = 0
                }
                self.elapsed = 0.;
                self.message = "";
            }
            Act::Take => {
                self.run = false;
                let Some(shot) = self.exposure() else {
                    return Go::Stay;
                };
                if shot.matches() {
                    self.saved = Some(self.plate);
                    self.message = "";
                    self.flash = if cx.profile.calm { 0. } else { 1. };
                    cx.host.save(SLOT, Some(&self.plate.pack()));
                    cx.play(Kind::Goal, 0.82, 0.94);
                    if cx.profile.buzz {
                        cx.host.buzz(20)
                    }
                } else {
                    self.message = if shot.eyes.iter().any(Option::is_none) {
                        "缺一座星仪，点镜面切换历史"
                    } else if !shot.total {
                        "等娜玛港进入全食"
                    } else if !shot.crossing {
                        "左入影，右复明，两侧都要露出日面"
                    } else if shot.delta.unwrap_or_default() < 0. {
                        "右侧更暗，向后拨几秒"
                    } else {
                        "左侧更暗，向前拨几秒"
                    };
                    cx.play(Kind::Deny, 0.55, 0.85)
                }
            }
            Act::Recall => {
                if let Some(p) = self.saved {
                    self.show_plate(p);
                }
            }
            Act::Album => {
                self.prints = !self.prints;
                self.run = false;
            }
            Act::Compare(i) => {
                if let Some(s) = self.album.shot(i) {
                    self.plate.second = s.second;
                    self.selected = i;
                    self.prints = false;
                    self.message = "已对时，镜面显示星仪的读数"
                }
            }
            Act::Street | Act::Visit(_) => {
                if let Act::Visit(i) = act {
                    self.selected = i;
                }

                self.run = false;
                if let Some(n) = &self.network
                    && let Some((a, e)) = n.street(self.plate, self.selected)
                {
                    let alternate = n
                        .street(
                            Plate {
                                mask: self.plate.mask ^ (1 << self.selected),
                                ..self.plate
                            },
                            self.selected,
                        )
                        .map(|(_, e)| e);
                    let finder = super::explore::dayfall::Finder::new(
                        &n.sites[self.selected],
                        self.plate.second,
                        self.prints,
                    );
                    return Go::Push(Box::new(Explore::observatory(&a, e, alternate, finder)));
                }
            }
        }
        Go::Stay
    }
    fn exposure(&self) -> Option<Exposure> {
        Some(self.network.as_ref()?.expose(self.plate))
    }
}

impl Screen for Desk {
    fn name(&self) -> &'static str {
        "umbra"
    }
    fn done(&mut self, _: &mut Cx, id: u64, d: &mut Done) -> bool {
        if !work::claim(&mut self.pending, id) {
            return false;
        }
        let Done::Folk(h, _) = d else {
            self.error = true;
            return true;
        };
        if let Some(n) = &mut self.network {
            self.error = n.revise(h).is_none();
        } else {
            self.network = Network::new(h);
            self.error = self.network.is_none();
        }
        if !self.error && !self.need() {
            if let Some(p) = self.returning.take() {
                if self.network.as_ref().is_some_and(|n| n.expose(p).matches()) {
                    self.saved = Some(p);
                    self.plate = p;
                } else {
                    self.message = "复算未通过，请重新拍摄"
                }
            }
            self.chart();
        }
        true
    }
    fn chapter(&self) -> String {
        if self.prints { "dayfall" } else { "eclipse" }.into()
    }
    fn back(&mut self, cx: &mut Cx, reply: &Reply) {
        if let Reply::Sun(shot) = reply
            && let Some(n) = self.network.as_ref()
            && self.album.keep(n, self.selected, *shot)
        {
            self.album_bad = false;
            self.prints = true;
            self.plate.second = shot.second;
            self.message = "";
            self.run = false;
            cx.host.save(dayfall::SLOT, Some(&self.album.write()));
            cx.play(Kind::Goal, 0.82, 0.87 + 0.11 * self.album.count() as f32);
            if cx.profile.buzz {
                cx.host.buzz(15)
            }
        }
    }
    fn hide(&mut self, _: &mut Cx) {
        self.run = false
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.need() && self.pending.is_none() && !self.error {
            self.pending = Some(cx.submit(umbra::history(self.network.is_some())));
        }
        if self.run {
            self.elapsed += cx.dt * 12.;
            self.plate.second = (self.plate.second + self.elapsed as u16).min(LAST);
            self.elapsed = self.elapsed.fract();
            self.run = self.plate.second < LAST;
        }
        self.flash = (self.flash - cx.dt * 2.3).max(0.);
        let act = self.draw(&mut cx.pen());
        let act = if cx.touch.struck(Key::Escape) || cx.touch.back {
            if self.guide {
                Act::Guide
            } else if self.prints {
                Act::Album
            } else {
                Act::Back
            }
        } else {
            act
        };
        let go = self.change(cx, act);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let Some(n) = &self.network else {
            return format!(r#"{{"ready":false,"error":{}}}"#, self.error);
        };
        let s = n.expose(self.plate);
        let light = s.eyes.map(|v| v.map_or(-1., |a| a.covered));
        let names = n.sites.each_ref().map(|q| q.name.as_str());
        let works = n
            .sites
            .each_ref()
            .map(|q| q.original.works() as u8 + 2 * q.revised.is_some_and(|c| c.works()) as u8);
        format!(
            r#"{{"ready":{},"error":{},"pair":{},"time":{},"mask":{},"selected":{},"captured":{},"match":{},"running":{},"names":{:?},"works":{:?},"light":{:?},"dayBook":{},"prints":{:?},"damaged":{}}}"#,
            !self.need(),
            self.error,
            n.pair(),
            self.plate.second,
            self.plate.mask,
            self.selected,
            self.saved == Some(self.plate),
            s.matches(),
            self.run,
            names,
            works,
            light,
            self.prints,
            self.album.times(),
            self.album_bad
        )
    }
}
