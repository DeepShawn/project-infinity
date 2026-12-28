//! The six branches of the journey share one star field.
use super::{Cx, Go, Host, Reply, Screen, bezel, reef, ripple, sling, sonar, touch::Key, undertow};
use crate::meridian::{
    Reading, Review, SLOT, SLOTS, Sighting, Survey,
    sky::{LAST, POSTS, au},
};
use inf_audio::Kind;
use inf_renderer::Look;

mod art;
mod darkroom;
mod develop;
mod draw;
use develop::{Desk, Move, Outcome};
const NAMES: [&str; POSTS] = ["相位海", "绘海", "一箭双界", "归光钟", "听见第四维", "逆潮"];

#[derive(Default, Clone, Copy)]
enum Act {
    #[default]
    None,
    Back,
    Help,
    Develop,
    Travel(usize),
    Tune(u8),
    Commit,
    Orbit(f32),
    Toggle,
}

pub(super) struct Bridge {
    survey: Survey,
    profile_seed: u64,
    focus: u8,
    saved: Option<Sighting>,
    pending: Option<Review>,
    next: usize,
    guide: bool,
    deny: f32,
    flash: f32,
    yaw: f32,
    flat: bool,
    desk: Option<Box<Desk>>,
}
impl Bridge {
    pub(super) fn new(seed: u64, h: &dyn Host) -> Self {
        Self {
            survey: Survey::new(seed),
            profile_seed: seed,
            focus: 0,
            saved: None,
            pending: h.load(SLOT).and_then(|b| Review::parse(&b)),
            next: 0,
            guide: false,
            deny: 0.,
            flash: 0.,
            yaw: -0.56,
            flat: false,
            desk: None,
        }
    }
    // Recover at most one world per rendered frame. Do not run all six
    // simulations during a screen change, or repeat them for a readback.
    fn recover(&mut self, h: &dyn Host) {
        if let Some(slot) = SLOTS.get(self.next) {
            self.survey
                .update(self.next, h.load(slot).as_deref(), self.profile_seed);
            self.next += 1;
        } else if let Some(check) = &mut self.pending
            && let std::ops::ControlFlow::Break(saved) = check.advance(Some(&self.survey))
        {
            if let Some(print) = saved {
                if self.survey.seed != print.seed {
                    self.survey.retune(print.seed);
                }
                self.focus = print.focus;
                self.saved = Some(print);
            }
            self.pending = None;
        }
    }
    fn loaded(&self) -> bool {
        self.next == POSTS && self.pending.is_none()
    }
    fn matched(&self) -> bool {
        self.saved
            .as_ref()
            .is_some_and(|s| s.seed == self.survey.seed && s.focus == self.focus)
    }
    fn recommend(&self) -> usize {
        [0, 4, 3, 1, 5, 2]
            .into_iter()
            .find(|&i| self.survey.reading(i).is_none())
            .unwrap_or(0)
    }
    fn travel(&self, j: usize, h: &dyn Host) -> Go {
        let to: Box<dyn Screen> = match j {
            0 => Box::new(ripple::Coast::open(h)),
            1 => Box::new(reef::Artist::new(h)),
            2 => Box::new(sling::Range::open(h)),
            3 => {
                let Some(reference) = bezel::Source::reference() else {
                    return Go::Stay;
                };
                Box::new(bezel::Watch::open(h, reference))
            }
            4 => Box::new(sonar::Bank::open(h)),
            5 => Box::new(undertow::Harbour::open(h, self.profile_seed)),
            _ => return Go::Stay,
        };
        Go::Push(to)
    }
    fn act(&mut self, a: Act, cx: &mut Cx) -> Go {
        match a {
            Act::None => {}
            Act::Toggle => self.flat = !self.flat,
            Act::Orbit(y) => self.yaw = (self.yaw + y) % std::f32::consts::TAU,
            Act::Back if self.guide => self.guide = false,
            Act::Back => return Go::Pop(Reply::Left),
            Act::Help => self.guide = true,
            Act::Develop => {
                if self.loaded() && self.matched() {
                    self.desk = self.saved.as_ref().and_then(Desk::open).map(Box::new);
                }
            }
            Act::Travel(j) => return self.travel(j, cx.host),
            Act::Tune(_) if self.pending.is_some() => {}
            Act::Tune(k) => {
                let m = k.min(LAST);
                if m != self.focus {
                    self.deny = 0.;
                    self.focus = m;
                    if self.survey.origin.candidate(m) {
                        self.flash = 0.22;
                        cx.play(Kind::Tick, 0.35, 0.7 + f32::from(m) * 0.008);
                    }
                }
            }
            Act::Commit if !self.loaded() => {}
            Act::Commit if self.matched() => {
                let seed = self.survey.seed.wrapping_add(5);
                self.survey.retune(seed);
                self.flat = false;
                self.focus = 0;
                self.flash = 0.36;
                cx.play(Kind::Sew, 0.5, 1.);
            }
            Act::Commit if self.survey.count() < 2 => {
                return self.travel(self.recommend(), cx.host);
            }
            Act::Commit => {
                if let Some(print) = self.survey.sight(self.focus) {
                    cx.host.save(SLOT, Some(&print.write()));
                    self.saved = Some(print);
                    self.flat = false;
                    self.flash = 1.1;
                    self.deny = 0.;
                    cx.play(Kind::Goal, 0.78, 1.);
                } else {
                    self.deny = 2.;
                    cx.play(Kind::Deny, 0.35, 1.);
                }
            }
        }
        Go::Stay
    }
}
impl Screen for Bridge {
    fn name(&self) -> &'static str {
        "meridian"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(SLOT)
    }
    fn back(&mut self, _: &mut Cx, _: &Reply) {
        // A coast visit may also have changed an island or a reverse-wave
        // record. Re-read all slots, including erased maps.
        self.next = 0;
        self.deny = 0.;
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if cx.draw && cx.dt > 0. {
            self.recover(cx.host)
        }
        self.deny = (self.deny - cx.dt).max(0.);
        self.flash = (self.flash - cx.dt).max(0.);
        let calm = cx.profile.calm;
        if let Some(desk) = self.desk.as_mut()
            && let Some(record) = self.saved.as_mut()
        {
            desk.deny = (desk.deny - cx.dt).max(0.);
            desk.pulse = (desk.pulse - cx.dt).max(0.);
            let mut action = desk.draw(&mut cx.pen(), calm);
            if cx.touch.back || cx.touch.struck(Key::Escape) {
                action = Move::Back
            }
            match desk.handle(action, record) {
                Outcome::Still => {}
                Outcome::Tick => {
                    cx.play(Kind::Tick, 0.41, 0.8 + 0.1 * desk.taps.count_ones() as f32)
                }
                Outcome::Exit => self.desk = None,
                Outcome::Denied => cx.play(Kind::Deny, 0.37, 1.),
                Outcome::Certified => {
                    cx.host.save(SLOT, Some(&record.write()));
                    cx.play(Kind::Goal, 0.77, 1.1);
                }
            }
            cx.show(&[], Look::default(), false);
            return Go::Stay;
        }
        let mut a = self.draw(&mut cx.pen(), calm);
        if cx.touch.back || cx.touch.struck(Key::Escape) {
            a = Act::Back
        }
        let go = self.act(a, cx);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let counts: [_; POSTS] =
            std::array::from_fn(|i| self.survey.reading(i).map_or(0, Reading::count));
        let eyes: [_; POSTS] =
            std::array::from_fn(|i| self.survey.reading(i).map_or(0, Reading::eye));
        format!(
            r#"{{"progress":{counts:?},"eyes":{eyes:?},"ready":{},"help":{},"focus":{},"au":{},"sites":{},"lights":{},"possible":{},"saved":{},"confirmed":{},"angle":{},"flat":{},"miss":{},"develop":{},"second":{}}}"#,
            self.loaded(),
            self.guide,
            self.focus,
            au(self.focus),
            self.survey.count(),
            self.survey.matches(self.focus),
            self.survey.common().count_ones(),
            self.saved.as_ref().map_or(-1, |s| i32::from(s.focus)),
            self.matched(),
            self.yaw,
            self.flat,
            self.deny > 0.,
            self.desk
                .as_ref()
                .map_or_else(|| "null".into(), |d| d.peek()),
            self.saved
                .as_ref()
                .and_then(Sighting::supplement)
                .map_or(-1, |q| i32::from(q.focus)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Quiet;

    #[test]
    fn a_checked_plate_survives_a_missing_source_but_cannot_add_live_eyes() {
        let mut h = Quiet::default();
        h.save(SLOTS[0], Some(&[1, 12, 255, 255]));
        h.save(SLOTS[4], Some(&[1, 5, 0, 0, 0]));
        let mut b = Bridge::new(7, &h);
        while !b.loaded() {
            b.recover(&h);
        }
        let mut print = b.survey.sight(48).unwrap().write();
        h.save(SLOT, Some(&print));
        let mut other = Bridge::new(63, &h);
        assert!(!other.matched());
        for _ in 0..POSTS + 1 {
            other.recover(&h);
        }
        assert!(!other.loaded() && !other.matched());
        other.recover(&h);
        assert!(other.loaded() && other.matched());
        assert_eq!(other.survey.seed, 7);
        assert_eq!(other.survey.matches(48), 3);
        h.save(SLOTS[0], None);
        h.save(SLOTS[4], Some(&[1, 0, 0, 0, 0]));
        other.next = 0;
        while !other.loaded() {
            other.recover(&h);
        }
        assert_eq!(other.survey.count(), 0);
        assert_eq!(other.survey.matches(48), 1);
        assert_eq!(other.survey.common().count_ones(), 7);
        assert!(other.matched());
        let mut old = Bridge::new(63, &h);
        while !old.loaded() {
            old.recover(&h);
        }
        assert!(old.matched() && old.survey.count() == 0);
        print[1] = 42;
        h.save(SLOT, Some(&print));
        let mut invalid = Bridge::new(63, &h);
        while !invalid.loaded() {
            invalid.recover(&h);
        }
        assert_eq!(invalid.survey.seed, 63);
        assert!(!invalid.matched());
        assert!(invalid.saved.is_none());
    }

    #[test]
    fn six_routes_recover_their_live_instruments() {
        let mut h = Quiet::default();
        h.save(SLOTS[0], Some(&[1, 12, 255, 255]));
        h.save(SLOTS[4], Some(&[1, 5, 0, 0, 0]));
        let mut bridge = Bridge::new(7, &h);
        assert_eq!(bridge.survey.common().count_ones(), 7);
        bridge.recover(&h);
        assert_eq!(bridge.survey.common().count_ones(), 2);
        while !bridge.loaded() {
            bridge.recover(&h)
        }
        assert_eq!(bridge.survey.common().count_ones(), 1);
        for (j, name) in ["ripple", "reef", "sling", "bezel", "sonar", "undertow"]
            .iter()
            .enumerate()
        {
            let Go::Push(s) = bridge.travel(j, &h) else {
                panic!("station {j}")
            };
            assert_eq!(s.name(), *name)
        }
        assert!(h.load("sandbox").is_none());
    }
}
