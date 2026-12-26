//! A field notebook on the headland. The same watch drives navigation,
//! sky, water, sound, tide ruler and the visitor's landing address.
use super::{Cx, Done, Go, Host, Reply, Screen, Task};
use crate::tide::{
    Coast, LENS, STEPS,
    voyage::{Hazard, Log, SLOT},
    watch::Watch,
    years,
};
use draw::Frame;
use inf_audio::{Cmd, Kind, Nature};
use scene::View;

mod draw;
mod scene;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Stay,
    Back,
    Set(u16),
    Sail,
    Undo,
    Rewind,
    Focus,
    Land,
    Guide,
}

pub(super) struct Beacon {
    coast: Coast,
    watch: Watch,
    survey: scene::Survey,
    close: f32,
    zoom: bool,
    guide: bool,
    ear: Option<u16>,
    elapsed: f32,
    success: f32,
    error: bool,
}

impl Beacon {
    pub fn open(h: &dyn Host) -> Option<Self> {
        let coast = Coast::new()?;
        let saved = h.load(SLOT);
        let log = saved.as_deref().and_then(|b| Log::unpack(&coast, b));
        Some(Self {
            coast,
            watch: Watch::open(log.unwrap_or_default()),
            survey: Default::default(),
            close: 0.,
            zoom: false,
            guide: false,
            ear: None,
            elapsed: 0.,
            success: 0.,
            error: saved.is_some() && log.is_none(),
        })
    }
    fn keep(&self, h: &mut dyn Host) {
        let log = self.watch.log();
        if log.count() > 0 {
            h.save(SLOT, Some(&log.pack()))
        } else {
            h.save(SLOT, None)
        }
    }
    fn sound(&mut self, cx: &mut Cx) {
        if self.ear.is_none() {
            cx.sound.push(Cmd::Space(0.47));
            cx.sound.push(Cmd::Pad {
                root: 49.,
                scale: 2,
                bright: 0.3,
                gain: 0.26,
            });
        }
        let tick = self.watch.now();
        if self.ear.is_none_or(|t| t.abs_diff(tick) >= STEPS) {
            self.ear = Some(tick);
            let sea = self.coast.sample(tick, LENS);
            let swell = ((sea.water as f32 + 16.) / 37.).clamp(0., 1.);
            cx.sound.push(Cmd::Nature(Nature {
                wind: 0.28,
                grass: 0.09,
                leaves: 0.,
                waves: 0.23 + swell * 0.55,
                beat: 5.8 - 2. * swell,
            }));
        }
    }
    fn update(&mut self, cx: &mut Cx) {
        self.success = (self.success - cx.dt).max(0.);
        let t = if self.zoom { 1. } else { 0. };
        self.close += (t - self.close) * (1. - (-cx.dt * 9.).exp());
        if (t - self.close).abs() < 0.001 {
            self.close = t;
        }
        if self.watch.underway() && !self.watch.paused() && !self.guide {
            self.elapsed += cx.dt * 18.;
            let n = self.elapsed.floor() as u16;
            self.elapsed -= f32::from(n);
            let old = self.watch.step();
            if let Some(out) = self.watch.advance(&self.coast, n) {
                self.elapsed = 0.;
                if let Some(h) = out.obstacle {
                    cx.play(
                        if h == Hazard::Arch {
                            Kind::Metal
                        } else {
                            Kind::Deny
                        },
                        0.7,
                        0.74,
                    );
                    cx.host.buzz(18)
                } else {
                    self.success = 2.8;
                    self.error = false;
                    self.keep(cx.host);
                    cx.play(
                        if self.watch.finished() {
                            Kind::Goal
                        } else {
                            Kind::Bell
                        },
                        0.9,
                        0.96,
                    );
                    cx.host.buzz(28);
                }
            } else if old / 6 != self.watch.step() / 6 && self.watch.log().count() == 0 {
                cx.play(Kind::Step, 0.3, 0.91);
            }
        }
        self.sound(cx);
    }
    fn act(&mut self, cx: &mut Cx, act: Act) -> Go {
        match act {
            Act::Stay => {}
            Act::Guide => self.guide = !self.guide,
            Act::Back if self.guide => self.guide = false,
            Act::Back => {
                cx.sound.push(Cmd::Nature(Nature::default()));
                return Go::Pop(Reply::Left);
            }
            Act::Set(t) => {
                self.watch.select(t);
                self.success = 0.;
            }
            Act::Sail => {
                self.watch.launch_or_pause();
                self.success = 0.;
                self.elapsed = 0.;
            }
            Act::Undo => {
                let before = self.watch.log();
                self.watch.edit();
                if before != self.watch.log() {
                    self.keep(cx.host)
                }
                self.success = 0.;
                self.elapsed = 0.;
            }
            Act::Rewind => {
                self.watch.rewind(&self.coast);
                self.elapsed = 0.;
                cx.play(Kind::Turn, 0.6, 0.86);
            }
            Act::Focus => self.zoom = !self.zoom,
            Act::Land if self.watch.finished() => {
                let addr = self.coast.shore.approach(years(self.watch.now()));
                cx.sound.push(Cmd::Nature(Nature::default()));
                self.ear = None;
                return Go::Push(Box::new(super::explore::Explore::coast(&addr)));
            }
            _ => {}
        }
        Go::Stay
    }
}

impl Screen for Beacon {
    fn name(&self) -> &'static str {
        "beacon"
    }
    fn done(&mut self, cx: &mut Cx, id: u64, d: &mut Done) -> bool {
        self.survey.accept(cx, id, d)
    }
    fn hide(&mut self, cx: &mut Cx) {
        if self.watch.underway() && !self.watch.paused() {
            self.watch.launch_or_pause();
        }
        cx.sound.push(Cmd::Nature(Nature::default()));
        self.ear = None;
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.survey.prepare(cx);
        self.update(cx);
        let layout = Frame::new(cx.w, cx.h, cx.safe, cx.u);
        let view = View::new(
            &self.coast,
            self.watch,
            layout,
            f64::from(self.close),
            cx.time as f32,
        );
        let act = self.draw(&mut cx.pen(), layout, view);
        self.show(cx, view);
        self.act(cx, act)
    }
    fn peek(&self) -> String {
        let w = self.watch;
        let current = w.position(&self.coast).point;
        let next = w.report(&self.coast);
        let block = match next.obstacle {
            None => "clear",
            Some(Hazard::Flood) => "flood",
            Some(Hazard::Ground) => "ground",
            Some(Hazard::Arch) => "arch",
            Some(Hazard::Dark) => "dark",
            Some(Hazard::Sun) => "sun",
        };
        format!(
            r#"{{"leg":{},"starts":{:?},"depart":{},"now":{},"step":{},"tick":{},"index":{},"range":[{},{}],"moving":{},"paused":{},"stopped":{},"block":"{}","arrival":{},"tide":{:.7},"bed":{:.7},"light":{:.7},"focus":{},"guide":{},"tiles":{},"ready":{}}}"#,
            w.log().count(),
            w.log().starts(),
            w.depart(),
            w.now(),
            w.step(),
            next.point.tick,
            current.index,
            w.range().0,
            w.range().1,
            w.underway(),
            w.paused(),
            w.hit().is_some(),
            block,
            w.trip().arrival(),
            current.water,
            current.bed,
            current.light,
            self.zoom,
            self.guide,
            self.survey.visible.len(),
            self.survey.visible.len() == scene::COUNT
        )
    }
}
