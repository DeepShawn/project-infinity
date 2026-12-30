//! The same live room as Play, driven by a bounded recording. The viewer
//! can move the camera independently and take over the simulated controls.
mod coach;
mod draw;
use super::{
    Cx, Go, Host, Reply, Screen,
    play::{self, Play},
    touch::{Key, id},
};
use crate::{
    session::reel::{Cue, Projection, Reel, Source},
    view,
};
use inf_audio::{Cmd, Kind};
use inf_core::Rot4;
use inf_renderer::{Layer, Look};
use inf_spacetime::World;

pub(super) fn measure(
    s: &crate::session::Session,
    guest: bool,
    paused: bool,
    verified: bool,
) -> String {
    let c = s.now();
    let p = s.me().map_or(inf_core::V4::ZERO, |a| a.feet);
    format!(
        r#"{{"tick":{},"hash":"{:016x}","lives":{},"guest":{},"paused":{},"verified":{},"x":{},"y":{},"z":{},"w":{}}}"#,
        c.tick,
        c.hash(),
        c.lives.len(),
        guest,
        paused,
        verified,
        p.x,
        p.y,
        p.z,
        p.w
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum From {
    Local,
    File,
    Practice,
    /// Only available from the active journey's own interrupted room.
    Resume,
}

#[derive(Clone, Copy, Debug)]
enum Action {
    Back,
    Export,
    ResetView,
    Play,
    Step(i8),
    Watch,
    Seek(u64),
    End,
    Take,
    Rate,
}

pub(super) struct Relay {
    projection: Option<Projection>,
    scene: view::Scene,
    from: From,
    marks: [(u8, bool, bool); 96],
    copy: Option<Vec<u8>>,
    running: bool,
    // Elapsed inputs rather than the local room clock. Backtracking in the
    // solution must not move, duplicate or miss the next stopping point.
    cues: Vec<Cue>,
    until: Option<u64>,
    seek: Option<u64>,
    credit: f64,
    rate: u8,
    pending: bool,
    failed: Option<&'static str>,
    notice: Option<(&'static str, f64)>,
    first: bool,
    turn: [f64; 3],
    zoom: f64,
}

impl Relay {
    pub(super) fn local(reel: Reel) -> Option<Self> {
        Self::new(reel, From::Local)
    }
    pub(super) fn practice(data: &[u8], stage: usize) -> Option<Self> {
        let reel = Reel::read(data)?;
        if reel.source().number() != Some(stage) || !reel.claimed_win() {
            return None;
        }
        let cues = reel.cues();
        let first = cues.first()?.at;
        let mut viewer = Self::new(reel, From::Practice)?;
        viewer.cues = cues;
        viewer.move_to(first);
        Some(viewer)
    }

    fn stop(&self, t: u64, forward: bool) -> u64 {
        if forward {
            self.cues
                .iter()
                .find(|c| c.at > t)
                .map_or(self.film().reel().ticks(), |c| c.at)
        } else {
            self.cues
                .iter()
                .rev()
                .find(|c| c.at < t)
                .map_or(0, |c| c.at)
        }
    }

    pub(super) fn file(data: &[u8]) -> Option<Self> {
        Self::new(Reel::read(data)?, From::File)
    }
    pub(super) fn resume(data: &[u8]) -> Option<Self> {
        let reel = Reel::read(data)?;
        if reel.claimed_win() || matches!(reel.source(), Source::Drawing(_)) {
            return None;
        }
        Self::new(reel, From::Resume)
    }
    fn new(reel: Reel, from: From) -> Option<Self> {
        let marks = reel.marks();
        let copy = (from == From::Local).then(|| reel.encode()).flatten();
        let seek = (from == From::Resume).then_some(reel.ticks());
        Some(Self {
            projection: Some(reel.start()?),
            scene: Default::default(),
            from,
            marks,
            copy,
            running: false,
            cues: Vec::new(),
            until: None,
            seek,
            credit: 0.,
            rate: 1,
            pending: false,
            failed: None,
            notice: None,
            first: true,
            turn: [0.; 3],
            zoom: 1.,
        })
    }
    fn film(&self) -> &Projection {
        self.projection
            .as_ref()
            .expect("transferred only as the viewer is closed")
    }
    fn takeable(&self) -> bool {
        let f = self.film();
        self.failed.is_none()
            && self.seek.is_none()
            && !self.running
            && !f.session().now().done
            && (self.from != From::Resume || f.verified())
    }
    fn move_to(&mut self, t: u64) {
        if self.failed.is_some() || self.from == From::Resume {
            return;
        }
        self.running = false;
        self.until = None;
        self.seek = Some(t.min(self.film().reel().ticks()));
        self.credit = 0.;
        self.notice = None;
    }
    fn act(&mut self, cx: &mut Cx, a: Action) -> Go {
        match a {
            Action::Back => return Go::Pop(Reply::Left),
            Action::ResetView => {
                self.turn = [0.; 3];
                self.zoom = 1.;
            }
            Action::Export => {
                if let Some(copy) = &self.copy {
                    let ok = cx.host.export("infinity-relay.infinity", copy);
                    self.notice = Some((
                        if ok {
                            "已请求导出接力文件"
                        } else {
                            "系统未响应，请重试"
                        },
                        cx.time + 2.6,
                    ));
                }
            }
            Action::Play => {
                self.until = None;
                if self.film().verified() {
                    self.move_to(0);
                }
                self.running = !self.running;
                self.credit = 0.;
                self.notice = None;
            }
            Action::Step(delta) => {
                let t = self.seek.unwrap_or_else(|| self.film().elapsed());
                if self.from == From::Practice {
                    self.move_to(self.stop(t, delta > 0));
                    self.turn = [0.; 3];
                    self.zoom = 1.;
                } else {
                    self.move_to(t.saturating_add_signed(delta as i64));
                }
            }
            Action::Watch => {
                if self.from == From::Practice && self.takeable() {
                    self.until = Some(self.stop(self.film().elapsed(), true));
                    self.turn = [0.; 3];
                    self.zoom = 1.;
                    self.notice = None;
                    self.credit = 0.;
                    self.running = true;
                }
            }
            Action::Rate => self.rate = if self.rate == 4 { 1 } else { self.rate * 2 },
            Action::Seek(t) => self.move_to(t),
            Action::End => self.move_to(self.film().reel().ticks()),
            Action::Take if self.takeable() => {
                self.pending = true;
                return Go::HandOff;
            }
            _ => {}
        }
        Go::Stay
    }
    /// A long seek must never force 36,000 physics ticks into one frame.
    /// Even on a coarse or absent platform clock the count has a hard cap.
    fn advance(&mut self, cx: &mut Cx) -> Result<(), &'static str> {
        if cx.dt == 0. || self.pending || self.failed.is_some() {
            return Ok(());
        }
        let before = self.film().segment();
        let f = self.projection.as_mut().unwrap();
        let total = f.reel().ticks();
        let target = if let Some(wanted) = self.seek {
            if wanted < f.elapsed() {
                *f = f.reel().clone().start().ok_or("房间无法重建")?;
                self.scene = Default::default();
            }
            wanted
        } else if self.running {
            self.credit += f64::from(cx.dt.min(0.25)) * 60. * f64::from(self.rate);
            let due = self.credit.floor() as u64;
            self.credit -= due as f64;
            (f.elapsed() + due).min(self.until.unwrap_or(total))
        } else {
            return Ok(());
        };
        let start = cx.host.clock();
        let mut left = 288usize;
        while left > 0 && !f.verified() && (f.elapsed() < target || target == total) {
            let batch = if target == total {
                8
            } else {
                (target - f.elapsed()).min(8) as usize
            };
            f.advance(batch)?;
            left -= batch;
            if cx.host.clock() - start > 0.005 {
                break;
            }
        }
        if f.verified() {
            self.until = None;
            self.seek = None;
            self.running = false;
            cx.play(Kind::Bell, 0.7, 1.2);
        } else if f.elapsed() == target && target < total {
            self.seek = None;
            if self.until == Some(target) {
                self.until = None;
                self.running = false;
                self.notice = None;
                self.credit = 0.;
                cx.play(Kind::Tick, 0.9, 1.2);
            }
        } else {
            self.seek = Some(target);
        }
        if before != f.segment() && self.from != From::Practice {
            cx.play(Kind::Arrive, 0.72, 0.95);
            self.notice = Some((
                if f.reel()
                    .cuts()
                    .nth(f.segment().saturating_sub(1))
                    .is_some_and(|(_, fork)| fork)
                {
                    "折回过去 · 留下一条平行线"
                } else {
                    "折回过去 · 旧日的我仍在行动"
                },
                cx.time + 1.6,
            ));
        }
        Ok(())
    }

    fn view(&mut self, cx: &mut Cx) {
        let f = self.projection.as_ref().unwrap();
        let s = f.session();
        let g = cx.touch.gesture();
        // This rotation belongs to the observer alone. No controls are
        // written to the recording, including dimension turns.
        let scale = 0.006 / f64::from(cx.u);
        if g.n > 0 {
            self.turn[0] += f64::from(g.pan[0]) * scale;
            self.turn[1] = (self.turn[1] + f64::from(g.pan[1]) * scale).clamp(-1.53, 1.53);
        }
        if s.level().four {
            self.turn[2] += f64::from(g.twist);
        }
        self.zoom = (self.zoom * f64::from(-g.zoom).exp()).clamp(0.38, 1.45);
        let time = cx.time;
        self.scene.update(s, 1., time);
        let mut eye = view::eye(s, 1.);
        for ((a, b), angle) in [(0, 2), (1, 2), (0, 3)].into_iter().zip(self.turn) {
            if angle != 0. {
                eye.2 = eye.2.mul_m(&Rot4::plane(a, b, angle).mat())
            }
        }
        let tan = play::lens(cx.w, cx.h).map(|t| t * self.zoom);
        let room = self.scene.room(s.now(), eye, tan, time);
        let look = Look {
            ao: 0.9,
            tan: tan.map(|x| x as f32),
            time: time as f32,
            grain: 0.012,
            bloom: 0.07,
            tint: [0.96, 1., 1.04],
            ..Look::default()
        };
        cx.show(&[Layer::Room(room, false)], look, self.scene.mirror)
    }
}
impl Screen for Relay {
    fn name(&self) -> &'static str {
        "relay"
    }
    fn chapter(&self) -> String {
        if self.from == From::Practice { "practice" } else { "relay" }.into()
    }
    fn checkpoint(&self) -> Option<&'static str> {
        None
    }
    fn handoff_measure(&self) -> Option<String> {
        Some(measure(
            self.film().session(),
            self.from != From::Resume,
            !self.running,
            self.film().verified(),
        ))
    }
    fn peek(&self) -> String {
        let f = self.film();
        let r = f.reel();
        let c = f.session().now();
        let lesson = if self.from == From::Practice {
            let next = self.cues.iter().position(|cue| cue.at == f.elapsed());
            format!(
                r#","lesson":true,"stops":{},"cue":{},"until":{},"held":{}"#,
                self.cues.len(),
                next.map_or(-1, |n| n as i32),
                self.until.map_or(-1, |t| t as i64),
                f.session().me().is_some_and(|a| a.held.is_some())
            )
        } else {
            String::new()
        };
        format!(
            r#"{{"level":{},"played":{},"ticks":{},"tick":{},"hash":"{:016x}","lives":{},"turns":{},"forks":{},"life":{},"done":{},"running":{},"seeking":{},"rate":{},"ready":{},"resume":{},"verified":{},"failed":{},"zoom":{},"yaw":{},"rotation":{}{}}}"#,
            inf_core::codec::quoted(&c.level.name),
            f.elapsed(),
            r.ticks(),
            c.tick,
            c.hash(),
            c.lives.len(),
            r.turns(),
            r.forks(),
            f.segment(),
            c.done,
            self.running,
            self.seek.is_some(),
            self.rate,
            self.takeable(),
            self.from == From::Resume,
            f.verified(),
            self.failed.is_some(),
            self.zoom,
            self.turn[0],
            self.turn[2],
            lesson
        )
    }
    fn hand_off(&mut self, host: &mut dyn Host) -> Option<Box<dyn Screen>> {
        if !self.pending || !self.takeable() {
            return None;
        }
        let f = self.projection.take()?;
        let source = f.reel().source().clone();
        let own = self.from == From::Resume && f.verified();
        let cue = self.cues.iter().find(|c| c.at == f.elapsed()).copied();
        let mut play = Play::takeover(f.take(), source, own);
        if self.from == From::Practice {
            play.try_step(cue);
        }
        if own {
            host.save("visit", None)
        }
        Some(Box::new(play))
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.first {
            let s = self.film().session();
            let (root, scale, bright) =
                play::tune(s.level().places[s.level().start.space as usize].mood);
            cx.sound.push(Cmd::Pad {
                root,
                scale,
                bright,
                gain: 0.4,
            });
            cx.sound.push(Cmd::Space(0.61));
            cx.sound.push(Cmd::Back(0.));
            self.first = false;
        }
        if let Err(e) = self.advance(cx) {
            self.running = false;
            self.seek = None;
            self.failed = Some(e);
            cx.play(Kind::Deny, 1., 1.);
        }
        let mut pen = cx.pen();
        let action = self.draw(&mut pen);
        let back = pen.touch.back || pen.touch.struck(Key::Escape);
        // Cx::show submits both the world and the queued ink in one pass.
        self.view(cx);
        if self.pending {
            return Go::Stay;
        }
        if back {
            return Go::Pop(Reply::Left);
        }
        if let Some(a) = action {
            return self.act(cx, a);
        }
        Go::Stay
    }
}
