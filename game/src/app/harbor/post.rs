//! Flight's B world is the recording. The receiver has a separate clock.
//! This screen owns neither the player's sandbox nor the source chart.
mod panel;
use super::{Cx, Dial, Go, Lens, Reply, Sandbox, Screen, Sky, chart::Scene, draw::Layout};
use crate::postlight::{Axis, Post, Task};
use inf_audio::{Cmd, Hit, Kind};
use inf_core::m;

const BIT: u8 = 43;

enum Act {
    Back,
    Guide,
    Eye,
    Project,
    Choose(Task),
    Axis(usize),
    Set(i16),
    Hint,
    Launch,
    Pause,
    Slow,
    Retune,
    Focus(f64),
    Image(usize),
    Read(usize),
    Visit,
}
pub(super) struct Mailbox {
    own: (Sky, Dial),
    p: Post,
    lens: Lens,
    knob: usize,
    passed: u8,
    paused: bool,
    slow: bool,
    guide: bool,
    hint: bool,
    warn: f32,
}

impl Mailbox {
    pub(super) fn new(own: (Sky, Dial), custom: bool) -> Option<Self> {
        let p = Post::new(if custom { Task::Free } else { Task::Reverse }, own)?;
        Some(Self {
            own,
            lens: Lens::new(p.flight.sky),
            p,
            knob: 0,
            passed: 0,
            paused: false,
            slow: false,
            guide: false,
            hint: false,
            warn: 0.,
        })
    }
    fn axis(&self) -> Axis {
        self.p.axes()[self.knob]
    }
    fn act(&mut self, cx: &mut Cx, act: Act) -> Option<Go> {
        match act {
            Act::Back => return Some(Go::Pop(Reply::Left)),
            Act::Guide => self.guide = !self.guide,
            Act::Eye => self.lens = Lens::new(self.p.flight.sky),
            Act::Project => {
                self.lens.fourth = if self.lens.fourth.abs() > 0.05 {
                    0.
                } else {
                    1.12
                }
            }
            Act::Choose(task) => {
                self.p = Post::new(task, self.own)?;
                self.lens = Lens::new(self.p.flight.sky);
                self.knob = 0;
                self.hint = false;
                self.paused = false;
                self.warn = 0.;
            }
            Act::Axis(i) if i < self.p.axes().len() => self.knob = i,
            Act::Set(value) => {
                self.p.adjust(self.axis(), value);
            }
            Act::Hint => self.hint = !self.hint,
            Act::Launch => {
                self.hint = false;
                self.paused = false;
                self.p.launch();
                cx.play(Kind::Throw, 0.46, 1.09);
            }
            Act::Pause => self.paused = !self.paused,
            Act::Slow => self.slow = !self.slow,
            Act::Retune => {
                self.p.stop();
                self.paused = false;
            }
            Act::Focus(t) if !self.p.playing => self.p.look(t),
            Act::Image(i) if i < self.p.images.len() => self.p.selected = i,
            Act::Read(i) => {
                self.p.on_letter(i)?;
                cx.play(Kind::Bell, 0.27, 0.8 + i as f32 * 0.245);
            }
            Act::Visit if self.p.finished() => {
                self.p.visit()?;
                let world = Sandbox::crossing(&self.p.flight.world, cx.gov.tier)?;
                return Some(Go::Push(Box::new(world)));
            }
            _ => {}
        }
        Some(Go::Stay)
    }
    fn tick(&mut self, cx: &mut Cx) {
        self.warn = (self.warn - cx.dt).max(0.);
        if self.paused || !self.p.playing || cx.veil > 0. || self.guide {
            return;
        }
        let p = &mut self.p;
        let n = p.received.len();
        let before = p.now;
        let speed = (p.end - p.start) / if self.slow { 23. } else { 5.9 };
        p.advance(f64::from(cx.dt) * speed);
        // Each sending point makes a short click. The bell is heard only on
        // reception, panned in the camera's right direction.
        for (i, l) in p.letters.iter().enumerate() {
            if l.send.t > before && l.send.t <= p.now {
                cx.play(Kind::Tick, 0.42, 0.88 + i as f32 * 0.24);
            }
        }
        for &i in &p.received[n..] {
            let v = (p.letters[i].send.x - p.site).norm();
            let (s, c) = m::sincos(self.lens.azimuth);
            cx.sound.push(Cmd::Hit(Hit {
                kind: Kind::Bell,
                gain: 0.49,
                pitch: 0.8 + i as f32 * 0.245,
                pan: (v.x * c - v.z * s).clamp(-1., 1.) as f32,
            }));
            if cx.profile.buzz {
                cx.host.buzz(12);
            }
        }
        if p.solved && p.task != Task::Free && cx.profile.once(BIT + p.task as u8) {
            cx.keep();
            cx.play(Kind::Goal, 0.38, 1.18)
        }
    }
}
impl Screen for Mailbox {
    fn name(&self) -> &'static str {
        "postlight"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        None
    }
    fn hide(&mut self, _: &mut Cx) {
        if self.p.playing {
            self.paused = true;
        }
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.tick(cx);
        self.passed = ((cx.profile.told >> BIT) & 7) as u8;
        if !self.guide {
            self.lens.gestures(cx, self.p.flight.sky.course == 2);
        }
        let mut l = Layout::new(cx);
        let graph = panel::plot_area(&mut l);
        let view = Scene::post(&self.p, self.lens, cx, &l);
        view.signals(&self.p, cx, &l);
        let action = if self.guide {
            self.instructions(&mut cx.pen())
        } else {
            let image = view.targets(&self.p, &mut cx.pen(), &l);
            self.controls(&mut cx.pen(), &l, graph)
                .or(image.map(Act::Image))
        };
        view.show(cx);
        if let Some(act) = action {
            self.act(cx, act).unwrap_or_else(|| {
                self.warn = 3.;
                cx.play(Kind::Deny, 0.38, 1.);
                Go::Stay
            })
        } else {
            Go::Stay
        }
    }
    fn peek(&self) -> String {
        let p = &self.p;
        let times = |list: Vec<f64>| format!("{list:.9?}");
        let arrivals = times(p.letters.iter().map(|l| l.receive.t).collect());
        let images = times(p.images.iter().map(|l| l.first.t).collect());
        let source = times(p.letters.iter().map(|l| l.send.t).collect());
        format!(
            r#"{{"task":{},"passed":{},"guide":{},"hint":{},"axis":{},"dials":{},"speed":{},"angle":{},"w":{:.5},"course":{},"gate":{},"turn":{},"zoom":{:.4},"projection":{:.4},"playing":{},"paused":{},"slow":{},"finished":{},"success":{},"ready":{},"spread":{:.8},"lag":{:.8},"focus":{:.9},"now":{:.9},"selected":{},"sent":{},"arrivals":{},"received":{:?},"images":{},"hash":"{:016x}","tick":{},"time":{},"warning":{}}}"#,
            p.task as u8,
            self.passed,
            self.guide,
            self.hint,
            self.knob,
            p.axes().len(),
            p.dials.per_year(),
            p.dials.degrees(),
            p.dials.fourth(),
            p.flight.sky.course,
            p.flight.dial.gate(),
            p.flight.dial.turn,
            self.lens.zoom,
            self.lens.fourth,
            p.playing,
            self.paused,
            self.slow,
            p.finished(),
            p.solved,
            p.reachable(),
            p.spread(),
            p.lag(),
            p.focus,
            p.now,
            p.selected,
            source,
            arrivals,
            p.received,
            images,
            p.flight.digest(),
            p.flight.sample().tick,
            p.flight.time(),
            self.warn > 0.
        )
    }
}
