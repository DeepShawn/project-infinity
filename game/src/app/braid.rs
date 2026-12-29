//! The title leads to a route across three existing rooms. The stars
//! in its instrument come from the player's experiment, not a preview.
use super::{Cx, Go, Host, Profile, Reply, Screen, axiom, imprint, play, touch::Key};
use crate::{
    axiom::{
        Point,
        book::{self, Book},
    },
    braid::{
        self, Record,
        exposure::{Exposure, SLOT},
    },
    facets::{
        Pose,
        workshop::{self, Album},
    },
    levels,
};
use inf_audio::Kind;
use inf_core::Codec;
use inf_renderer::Look;

mod art;
mod draw;
#[derive(Default)]
struct Findings {
    point: Option<Point>,
    pose: Option<Pose>,
    chamber: Option<usize>,
}
impl Findings {
    fn gather(h: &dyn Host, profile: &Profile) -> Self {
        let point = h
            .load(book::SLOT)
            .and_then(|b| Book::read(&b))
            .and_then(|b| b.boundary());
        let pose = h
            .load(workshop::SLOT)
            .and_then(|b| Album::read(&b))
            .and_then(|a| a.first_pose());
        let chamber = profile.has("chime").and_then(|_| Self::stage());
        Self {
            point,
            pose,
            chamber,
        }
    }
    fn stage() -> Option<usize> {
        levels::STAGES.iter().position(|s| s.id == "chime")
    }
    fn marks(&self) -> [bool; 3] {
        [
            self.point.is_some(),
            self.pose.is_some(),
            self.chamber.is_some(),
        ]
    }
    fn next(&self) -> Option<usize> {
        self.marks().iter().position(|ready| !*ready)
    }
    fn make(&self) -> Option<Record> {
        self.chamber?;
        Record::make(self.point?, self.pose?)
    }
}

struct Scope {
    record: Record,
    exposure: Exposure,
    yaw: f32,
    pitch: f32,
    hint: bool,
    chosen: usize,
}
impl Scope {
    fn sightings(&self) -> Vec<(usize, braid::Event)> {
        let mut hits = Vec::with_capacity(8);
        let cut = self.exposure.cut(&self.record);
        for (i, line) in self.record.stars.iter().enumerate() {
            braid::crossings(line, cut, |e| hits.push((i, e)));
        }
        hits
    }
    fn new(record: Record, h: &dyn Host) -> Self {
        let exposure = h
            .load(SLOT)
            .and_then(|b| Exposure::read(&b))
            .filter(|s| s.matched(&record))
            .unwrap_or_else(|| Exposure::start(&record));
        Self {
            record,
            exposure,
            yaw: -0.42,
            pitch: 0.31,
            hint: false,
            chosen: 0,
        }
    }
}

#[derive(Default)]
pub(super) struct Voyage {
    findings: Findings,
    loaded: bool,
    scope: Option<Scope>,
    inside: bool,
    guide: bool,
    deny: f32,
    flash: f32,
    save_in: f32,
}
#[derive(Clone, Copy, Debug, Default)]
enum Act {
    #[default]
    None,
    Back,
    Seek(usize),
    Enter,
    Sea,
    Sling,
    Survey,
    Dark,
    Narrows,
    Lens,
    Help,
    Orbit(f32, f32),
    ResetView,
    Move(i16),
    Pin,
    Undo,
    Recall,
    Again,
    Examine,
    Hint,
}

impl Voyage {
    pub(super) fn resume() -> Self {
        Self {
            inside: true,
            ..Self::default()
        }
    }
    fn load(&mut self, h: &dyn Host, profile: &Profile) {
        self.findings = Findings::gather(h, profile);
        self.scope = self.findings.make().map(|r| Scope::new(r, h));
        self.inside &= self.scope.is_some();
        self.loaded = true;
    }
    fn save(&mut self, h: &mut dyn Host) {
        if self.save_in > 0.
            && let Some(s) = &self.scope
        {
            h.save(SLOT, Some(&s.exposure.to_bytes()));
        }
        self.save_in = 0.;
    }
    fn seek(&self, index: usize, h: &dyn Host) -> Go {
        match index {
            0 => Go::Push(Box::new(axiom::Desk::boundary(h))),
            1 => Go::Push(Box::new(imprint::Desk::mirror(h))),
            2 => Findings::stage().map_or(Go::Stay, |i| Go::Push(Box::new(play::Play::station(i)))),
            _ => Go::Stay,
        }
    }
    fn act(&mut self, cx: &mut Cx, a: Act) -> Go {
        if let Act::Back = a {
            if self.guide {
                self.guide = false;
            } else if self.inside {
                self.save(cx.host);
                self.inside = false;
            } else {
                return Go::Pop(Reply::Left);
            }
            return Go::Stay;
        }
        if let Act::Help = a {
            self.guide = true;
            return Go::Stay;
        }
        if !self.inside {
            match a {
                Act::Seek(i) => return self.seek(i, cx.host),
                Act::Lens => return Go::Push(Box::new(super::caustic::Camera::open(cx.host))),
                Act::Narrows => return Go::Push(Box::new(super::narrows::Port::open(cx.host))),
                Act::Dark => return Go::Push(Box::new(super::dark_star::Watch::open(cx.host))),
                Act::Survey => return Go::Push(Box::new(super::meridian::Bridge::new(cx.profile.seed, cx.host))),
                Act::Sling => return Go::Push(Box::new(super::sling::Range::open(cx.host))),
                Act::Sea => return Go::Push(Box::new(super::ripple::Coast::open(cx.host))),
                Act::Enter => {
                    if let Some(i) = self.findings.next() {
                        return self.seek(i, cx.host);
                    }
                    self.inside = self.scope.is_some();
                    self.flash = 0.68;
                    cx.play(Kind::Bell, 0.45, 0.65);
                }
                _ => (),
            }
            return Go::Stay;
        }
        let Some(s) = &mut self.scope else {
            self.inside = false;
            return Go::Stay;
        };
        let q = &mut s.exposure;
        let instant = match a {
            Act::Move(k) => {
                if q.move_to(k) {
                    if self.save_in <= 0. {
                        self.save_in = 0.32;
                    }
                    self.deny = 0.;
                }
                false
            }
            Act::Pin => {
                if q.pin(&s.record) {
                    self.deny = 0.;
                    self.flash = 0.9;
                    let i = q.pins();
                    cx.play(
                        if i == 3 { Kind::Goal } else { Kind::Bell },
                        0.62,
                        0.68 + 0.13 * i as f32,
                    );
                    true
                } else {
                    self.deny = 2.;
                    cx.play(Kind::Deny, 0.51, 0.89);
                    false
                }
            }
            Act::Undo => q.undo(),
            Act::Recall => q.recall(),
            Act::Again => {
                q.again();
                s.hint = false;
                true
            }
            Act::Examine => {
                if q.pins() == 3 {
                    let count = s.sightings().len();
                    if count > 0 {
                        s.chosen = (s.chosen + 1) % count;
                    }
                }
                false
            }
            Act::Hint => {
                s.hint = !s.hint;
                false
            }
            Act::Orbit(x, y) => {
                s.yaw = (s.yaw + x * 0.008) % std::f32::consts::TAU;
                s.pitch = (s.pitch - y * 0.008).clamp(-1.53, 1.53);
                false
            }
            Act::ResetView => {
                s.yaw = -0.42;
                s.pitch = 0.31;
                false
            }
            _ => false,
        };
        if instant {
            self.deny = 0.;
            self.save_in = 1.;
            self.save(cx.host)
        }
        Go::Stay
    }
}
impl Screen for Voyage {
    fn name(&self) -> &'static str {
        "braid"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(if self.inside { SLOT } else { "braid" })
    }
    fn hide(&mut self, cx: &mut Cx) {
        self.save(cx.host)
    }
    fn back(&mut self, _: &mut Cx, _: &Reply) {
        self.loaded = false;
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if !self.loaded {
            self.load(cx.host, cx.profile);
        }
        self.deny = (self.deny - cx.dt).max(0.);
        self.flash = (self.flash - cx.dt).max(0.);
        if self.save_in > 0. {
            if self.save_in <= cx.dt {
                self.save(cx.host)
            } else {
                self.save_in -= cx.dt;
            }
        }
        let calm = cx.profile.calm;
        let mut a = self.draw(&mut cx.pen(), calm);
        if cx.touch.back || cx.touch.struck(Key::Escape) {
            a = Act::Back;
        }
        let go = self.act(cx, a);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let mut details = String::new();
        if let Some(s) = &self.scope {
            let r = &s.record;
            let q = &s.exposure;
            let cut = q.cut(r);
            let mut counts = [0; 3];
            for (hits, line) in counts.iter_mut().zip(&r.stars) {
                braid::crossings(line, cut, |_| *hits += 1);
            }
            let gap = q.gap(r);
            let focus = s.chosen;
            let distances = r.pulses.map(|p| cut.distance(p));
            details = format!(
                r#","ticks":{:?},"mark":{},"pins":{},"framed":{},"gaps":{distances:?},"gap":{gap},"chosen":{focus},"ready":{},"crossings":{counts:?},"pose":{:?},"orbit":[{},{}],"hint":{}"#,
                r.ticks,
                q.mark(),
                q.pins(),
                q.framed(),
                gap.abs() <= braid::CAPTURE,
                r.pose,
                s.yaw,
                s.pitch,
                s.hint
            );
        }
        let point = self.findings.point.map_or(-1, |p| p.index() as i32);
        format!(
            r#"{{"loaded":{},"inside":{},"guide":{},"marks":{:?},"point":{point}{details}}}"#,
            self.loaded,
            self.inside,
            self.guide,
            self.findings.marks()
        )
    }
}
