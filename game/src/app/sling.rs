//! Launch identical probes in the two measured figure-eight systems.
use super::{Cx, Go, Host, Reply, Screen, touch::Key};
use crate::sling::{Aim, Atlas, Book, Burst, DELAYS, Histories, Pair, ROOMS, SLOT, Shot};
use inf_audio::Kind;
use inf_physics::sling::End;
use inf_renderer::Look;
mod draw;

#[derive(Default, Clone, Copy)]
enum Act {
    #[default]
    None,
    Back,
    Guide,
    Room(usize),
    Pick(Aim),
    Shoot,
    Rain,
    Lens,
    Seek(f64),
}
pub(super) struct Range {
    stars: Histories,
    book: Book,
    room: usize,
    survey: Atlas,
    scan: Option<(u32, u32)>,
    shot: Shot,
    rain: Option<Burst>,
    clock: f64,
    flying: bool,
    delivered: bool,
    inspecting: bool,
    lens: usize,
    help: bool,
}
impl Range {
    pub(super) fn open(h: &dyn Host) -> Self {
        let stars = Histories::build().expect("two unmerged figure-eight fields");
        let book = h
            .load(SLOT)
            .and_then(|b| Book::read(&b, &stars))
            .unwrap_or_default();
        let room = book.next();
        let shot = stars
            .pair(room)
            .unwrap()
            .fire(book.mark_at(room).unwrap_or_default());
        Self {
            stars,
            book,
            room,
            survey: Atlas::new(room),
            scan: None,
            shot,
            rain: None,
            clock: 0.,
            flying: false,
            delivered: false,
            inspecting: false,
            lens: 0,
            help: false,
        }
    }
    fn pair(&self) -> Pair<'_> {
        self.stars.pair(self.room).unwrap()
    }
    fn duration(&self) -> f64 {
        self.rain
            .as_ref()
            .map_or_else(|| self.shot.duration(), Burst::duration)
    }
    fn set(&mut self, aim: Aim) {
        self.rain = None;
        self.shot = self.pair().fire(aim);
        self.clock = 0.;
        self.delivered = false;
        self.inspecting = false;
        self.flying = false;
    }
    fn act(&mut self, a: Act, cx: &mut Cx) -> Go {
        match a {
            Act::Back if !self.help => return Go::Pop(Reply::Left),
            Act::Back | Act::Guide => self.help = !self.help,
            Act::Room(r) if r < ROOMS && r != self.room => {
                self.room = r;
                self.survey = Atlas::new(r);
                self.scan = None;
                self.set(self.book.mark_at(r).unwrap_or_default());
                self.lens = 0;
            }
            Act::Pick(aim) if aim != self.shot.aim => {
                self.set(aim);
                cx.play(Kind::Tick, 0.24, 0.75 + 0.012 * f32::from(aim.at()[1]));
            }
            Act::Shoot | Act::Rain => {
                self.rain = matches!(a, Act::Rain).then(|| Burst::new(self.pair(), self.shot.aim));
                self.clock = 0.;
                self.flying = true;
                self.inspecting = false;
                self.delivered = false;
                self.lens = 0;
                cx.play(Kind::Choose, 0.58, 0.80)
            }
            Act::Lens => self.lens = (self.lens + 1) % 3,
            // The cursor is read-only. Reaching the rim by hand must never
            // finish a launch or change the player's seven-byte record.
            Act::Seek(phase) if !self.flying && phase.is_finite() => {
                self.clock = self.duration() * phase.clamp(0., 1.);
                self.inspecting = true;
            }
            _ => {}
        }
        Go::Stay
    }
    fn tick(&mut self, cx: &mut Cx) {
        // Give the foreground measurement the frame budget first. No
        // member of the cloud moves until every trajectory is available.
        if let Some(b) = &mut self.rain
            && !b.ready()
        {
            b.advance(&self.stars, [9, 18, 27, 41][cx.gov.tier]);
            return;
        }
        if !self.survey.complete() {
            let budget = [19, 36, 54, 80][cx.gov.tier];
            let pair = self.stars.pair(self.room).unwrap();
            self.survey.advance(pair, budget)
        }
        if !self.flying {
            return;
        }
        if let Some(b) = &self.rain {
            self.clock = (self.clock + cx.dt as f64 * 44.).min(b.duration());
            if self.clock >= b.duration() {
                self.flying = false;
                cx.play(Kind::Tick, 0.52, 1.08);
            }
            // This is a measurement. Even 81/81 must never unlock a room.
            return;
        }
        let last = self.shot.duration();
        let old = self.clock;
        self.clock = (old + cx.dt as f64 * 76.).min(last);
        for (i, path) in self.shot.lines.iter().enumerate() {
            if old < path.impact.tick && self.clock >= path.impact.tick && last != path.impact.tick
            {
                let k = if self.shot.mask & (1 << i) != 0 {
                    Kind::Bell
                } else {
                    Kind::Deny
                };
                cx.play(k, 0.46, 0.87 + i as f32 * 0.23);
            }
        }
        if self.clock >= last {
            self.delivered = true;
            self.flying = false;
            let pair = self.stars.pair(self.room).unwrap();
            if self.book.mark(pair, self.shot.aim) {
                cx.host.save(SLOT, Some(&self.book.write()));
                cx.play(Kind::Bell, 0.78, 1.19);
            } else {
                cx.play(Kind::Deny, 0.43, 0.84)
            }
        }
    }
}
impl Screen for Range {
    fn name(&self) -> &'static str {
        "sling"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(SLOT)
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if !self.help {
            self.tick(cx);
        }
        if cx.draw {
            self.scan = if self.help {
                None
            } else {
                let pair = self.pair();
                let edge = crate::sling::LAST;
                let problem = inf_renderer::spectrum::Problem {
                    skies: pair.sky,
                    gm: pair.gm,
                    dt: crate::axiom::DT,
                    gates: pair.goals,
                    low: Aim::new(0, 0).unwrap().velocity(),
                    high: Aim::new(edge, edge).unwrap().velocity(),
                };
                cx.r.velocity_spectrum(problem)
            };
        }
        let mut a = self.draw(&mut cx.pen());
        if cx.touch.back || cx.touch.struck(Key::Escape) {
            a = Act::Back;
        }
        let go = self.act(a, cx);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let end = self.shot.lines.each_ref().map(|l| match l.impact.end {
            End::Gate(n) => n as i16,
            End::Hot(_) => -1,
            End::Drifting => -2,
        });
        let pair = self.pair();
        let views: [crate::sling::Reading; 2] =
            std::array::from_fn(|i| self.shot.lines[i].observe(pair.sky[i], self.clock));
        format!(
            r#"{{"rain":{},"pairs":{},"ready":{},"counts":{:?},"room":{},"aim":{:?},"goals":{:?},"delay":{},"ends":{:?},"mask":{},"neighbours":{:?},"clock":{},"flying":{},"delivered":{},"marked":{},"solved":{},"done":{},"survey":{},"scan":{:?},"lens":{},"guide":{},"inspecting":{},"duration":{},"moments":{:?},"distances":{:?}}}"#,
            self.rain.is_some(),
            self.rain.as_ref().map_or(0, Burst::total),
            self.rain.as_ref().map_or(0, |b| b.drops().len()),
            self.rain.as_ref().map_or([0; 3], |b| b.counts(self.clock)),
            self.room,
            self.shot.aim.at(),
            self.pair().goals,
            DELAYS[self.room],
            end,
            self.shot.mask,
            self.shot.neighbours,
            self.clock,
            self.flying,
            self.delivered,
            self.book.mark_at(self.room) == Some(self.shot.aim),
            self.shot.solved,
            self.book.count(),
            self.survey.cells().len(),
            self.scan.map_or([0, 0], |(r, s)| [r, s]),
            self.lens,
            self.help,
            self.inspecting,
            self.duration(),
            [views[0].tick, views[1].tick + DELAYS[self.room] as f64],
            views.map(|v| v.distance)
        )
    }
}
