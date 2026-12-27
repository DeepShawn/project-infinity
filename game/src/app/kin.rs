//! Trace two inherited features in a selected species. This screen owns only
//! a replay. The live herd waits below it until a body is actually borrowed.
use super::{
    Cx, Done, Go, Reply, Screen,
    touch::Key,
    work::{self, Task},
};
use crate::kin::{Reading, Search};
use inf_audio::Kind;
use inf_life::fauna::{Fauna, Genome, family::Origin};
use inf_renderer::Look;

mod draw;
mod figure;

pub struct Return {
    pub(super) seed: u64,
    pub(super) id: u32,
    pub(super) kind: usize,
    pub(super) body: Genome,
    pub(super) generation: usize,
    pub(super) source: u8,
}

pub(super) struct Kin {
    live: Box<Fauna>,
    seed: u64,
    id: u32,
    origin: Origin,
    pending: Option<u64>,
    search: Option<Search>,
    failed: bool,
    message: Option<Reading>,
    yaw: f32,
    figures: Vec<figure::Figure>,
    guide: bool,
}
enum Act {
    Stay,
    Back,
    Help,
    Switch,
    Seek(usize),
    Mark,
    Return,
}

impl Kin {
    pub fn open(seed: u64, live: &Fauna, kind: usize, id: u32) -> Option<Self> {
        Some(Self {
            live: Box::new(live.clone()),
            seed,
            id,
            origin: Origin::at(seed, live, kind)?,
            pending: None,
            search: None,
            failed: false,
            message: None,
            yaw: 0.28,
            figures: vec![],
            guide: false,
        })
    }
    fn act(&mut self, cx: &mut Cx, act: Act) -> Go {
        if matches!(act, Act::Help) || matches!(act, Act::Back) && self.guide {
            self.guide = !self.guide;
            return Go::Stay;
        }
        if matches!(act, Act::Back) {
            return Go::Pop(Reply::Left);
        }
        let Some(s) = self.search.as_mut() else {
            return Go::Stay;
        };
        match act {
            Act::Switch => {
                s.select(1);
                self.message = None;
            }
            Act::Seek(t) if s.age() != t => {
                s.seek(t);
                self.message = None;
                cx.play(Kind::Tick, 0.3, 0.68 + t as f32 * 0.016)
            }
            Act::Mark => {
                self.message = s.mark();
                if self.message == Some(Reading::Found) {
                    cx.play(Kind::Arrive, 0.8, 1.24);
                    cx.host.buzz(25);
                }
            }
            Act::Return => {
                if let Some(q) = s.ancestor() {
                    return Go::Pop(Reply::Ancestor(Box::new(Return {
                        seed: self.seed,
                        id: self.id,
                        kind: self.origin.kind(),
                        body: q.body,
                        generation: s.pair().expect("recorded pair").join.together + 1,
                        source: q.slot + 1,
                    })));
                }
            }
            _ => {}
        }
        Go::Stay
    }
}

impl Screen for Kin {
    fn name(&self) -> &'static str {
        "kin"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        None
    }
    fn done(&mut self, _: &mut Cx, id: u64, d: &mut Done) -> bool {
        if !work::claim(&mut self.pending, id) {
            return false;
        }
        match std::mem::replace(d, Done::Nothing) {
            Done::Kin(f) if f.origin() == self.origin && f.confirms(self.seed, &self.live) => {
                self.search = Some(Search::new(f))
            }
            _ => self.failed = true,
        }
        true
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.search.is_none() && self.pending.is_none() && !self.failed {
            self.pending = Some(cx.submit(Task::Kin(self.origin)))
        }
        let mut act = self.draw(&mut cx.pen());
        if cx.touch.struck(Key::Escape) || cx.touch.back {
            act = Act::Back
        }
        let go = self.act(cx, act);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let Some(s) = &self.search else {
            return format!(r#"{{"ready":false,"error":{}}}"#, self.failed);
        };
        let parts = s.view();
        let forms = parts.map(|t| t.body.form(self.origin.role(), self.origin.legs()));
        format!(
            r#"{{"ready":true,"help":{},"questions":{},"index":{},"age":{},"slots":{:?},"mass":{:?},"leg":{:?},"changed":{:?},"leaders":{:?},"vertices":{:?},"found":{},"feedback":"{:?}","angle":{}}}"#,
            self.guide,
            s.count(),
            s.number(),
            s.age() + 1,
            parts.map(|v| v.slot + 1),
            forms.map(|v| v.mass),
            forms.map(|v| v.leg),
            parts.map(|v| v.changed),
            parts.map(|v| v.winner),
            self.figures.iter().map(|q| q.verts()).collect::<Vec<_>>(),
            s.recorded(),
            self.message,
            self.yaw
        )
    }
}
