//! An optical clock taken from the largest apparent black hole on the table.
//! A separate screen keeps the parent world suspended at the chosen instant.
use super::{Cx, Go, Host, Reply, Screen, touch::Key};
use crate::{
    bezel::{Book, Course, Dials, RAD, ROOMS, SLOT},
    sandbox::{Eye, World},
};
use inf_audio::Kind;
use inf_core::{Quat, V3, m, v3};
use inf_renderer::{
    Layer, Look,
    deep::Camera,
    space::{Hole, SpaceView},
};

mod draw;

#[derive(Clone, Copy)]
pub(super) struct Source {
    sun: f64,
    seconds: f64,
}
impl Source {
    /// Set up the standard source for a visit from the star atlas.
    /// This temporary world never replaces the player's live sandbox.
    pub(super) fn reference()->Option<Self>{
        use crate::sandbox::scenes::{Recipe,find};
        let recipe=Recipe::new(find("feast")?,7,96);
        let world=World::new(recipe,0);
        Self::at(&world,&Eye::new(&world.recipe,world.now()))
    }
    pub(super) fn at(w: &World, eye: &Eye) -> Option<Self> {
        let c = w.now();
        let (radius, hole) = crate::sandbox::view::lens(c, eye.eye(c))?;
        let seconds = crate::bezel::tick_seconds(radius, c.laws.light(), w.unit.year);
        let sun = hole.mass * w.unit.sun;
        if seconds.is_finite() && sun.is_finite() && seconds > 0. && sun > 0. {
            Some(Self { seconds, sun })
        } else {
            None
        }
    }
}

#[derive(Default, Clone, Copy)]
enum Act {
    #[default]
    None,
    Back,
    Guide,
    Camera,
    Stage(usize),
    Dial(usize, i32),
    Run,
    Scrub(f64),
    Turn(f64, f64),
}

pub(super) struct Watch {
    source: Source,
    probe: Option<crate::bezel::Ring>,
    book: Book,
    course: Course,
    clock: f64,
    running: bool,
    judged: bool,
    help: bool,
    camera: bool,
    yaw: f64,
    elevation: f64,
}
impl Watch {
    pub(super) fn open(h: &dyn Host, source: Source) -> Self {
        let book = h
            .load(SLOT)
            .and_then(|d| Book::read(&d))
            .unwrap_or_default();
        let stage = book.next();
        let course = Self::course(&book, stage);
        Self {
            source,
            probe: None,
            book,
            course,
            clock: 0.,
            running: false,
            judged: false,
            help: false,
            camera: false,
            yaw: 0.,
            elevation: 0.22,
        }
    }
    fn course(book: &Book, stage: usize) -> Course {
        Course::new(
            stage,
            book.record(stage).unwrap_or_else(|| Dials::begin(stage)),
        )
        .expect("validated station instrument")
    }
    fn reset(&mut self) {
        self.clock = 0.;
        self.running = false;
        self.judged = false;
    }
    fn input(&mut self, a: Act, cx: &mut Cx) -> Go {
        match a {
            Act::Back if self.camera => self.camera = false,
            Act::Back if self.help => self.help = false,
            Act::Back => return Go::Pop(Reply::Left),
            Act::Guide => self.help = !self.help,
            Act::Camera => self.camera = !self.camera,
            Act::Turn(x, y) => {
                self.yaw = (self.yaw + x).rem_euclid(m::TAU);
                self.elevation = (self.elevation + y).clamp(-1.48, 1.48);
            }
            Act::Stage(stage) if stage < ROOMS => {
                self.reset();
                self.course = Self::course(&self.book, stage);
            }
            Act::Dial(j, n) => {
                if self.course.change(j, n) {
                    self.reset();
                    cx.play(Kind::Tick, 0.23, 0.8 + 0.002 * n.clamp(0, 320) as f32);
                }
            }
            Act::Run => {
                if self.judged || self.clock >= self.course.reading.last {
                    self.reset();
                }
                self.running = !self.running;
                if self.running {
                    cx.play(Kind::Choose, 0.52, 1.15)
                }
            }
            Act::Scrub(q) => {
                self.clock = q.clamp(0., 1.) * self.course.reading.last;
                self.running = false;
                self.judged = false;
            }
            _ => {}
        }
        Go::Stay
    }
    fn step(&mut self, cx: &mut Cx) {
        if !self.running || self.camera || self.help {
            return;
        }
        let old = self.clock;
        let read = self.course.reading;
        self.clock = (old + cx.dt as f64 * 11.).min(read.last);
        if self.clock >= read.last {
            self.running = false;
            self.judged = true;
            if self.book.mark(&self.course) {
                cx.host.save(SLOT, Some(&self.book.write()));
                cx.play(Kind::Bell, 0.78, 1.18);
            } else {
                cx.play(Kind::Deny, 0.45, 0.84);
            }
        } else if self.course.count() == 2 {
            for (j, t) in read.times.into_iter().enumerate() {
                if old < t && t <= self.clock {
                    cx.play(
                        if read.hit[j] { Kind::Bell } else { Kind::Deny },
                        0.43,
                        0.94,
                    )
                }
            }
        }
    }
    fn cabin(&self, cx: &mut Cx) {
        let k = 0.98 / f64::from(cx.w.min(cx.h).max(1.));
        let tan = [f64::from(cx.w) * k, f64::from(cx.h) * k];
        let rot = Quat::axis_angle(V3::Y, self.yaw) * Quat::axis_angle(V3::X, -self.elevation);
        let axes = [V3::X, V3::Y, V3::Z].map(|v| rot.rot(v));
        let cam = Camera {
            eye: axes[2] * RAD,
            axes,
            tan,
            time: cx.time as f32,
        };
        let view = SpaceView {
            cam,
            fade: 1.,
            near: 0.001,
            far: 2000.,
            balls: &[],
            suns: [None, None],
            hole: Some(Hole {
                pos: V3::ZERO,
                horizon: 1.,
                axis: v3(0.1, 1., 0.14).norm(),
                glow: 1.18,
            }),
            lines: &[],
            specks: &[],
            speck_size: 1.,
            sky: 0.15,
            sky_turn: Quat::ID,
            stars: None,
            living: None,
            realm: 0.,
        };
        cx.show(
            &[Layer::Space(view)],
            Look {
                tan: tan.map(|v| v as f32),
                exposure: 1.2,
                grain: 0.012,
                bloom: 0.6,
                ao: 0.,
                time: cx.time as f32,
                ..Default::default()
            },
            false,
        );
    }
}
impl Screen for Watch {
    fn name(&self) -> &'static str {
        "bezel"
    }
    // A lost graphics device restores the source sandbox or guest parcel.
    fn checkpoint(&self) -> Option<&'static str> {
        None
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.step(cx);
        let mut a = self.draw(&mut cx.pen());
        if cx.touch.back || cx.touch.struck(Key::Escape) {
            a = Act::Back;
        }
        if self.camera {
            self.cabin(cx)
        } else {
            cx.show(&[], Look::default(), false);
        }
        self.input(a, cx)
    }
    fn peek(&self) -> String {
        let c = &self.course;
        let obs = c.reading;
        format!(
            r#"{{"stage":{},"clock":{},"running":{},"judged":{},"book":{},"solved":{},"rays":{:?},"errors":{:?},"arrivals":{:?},"lag":{},"dial":{:?},"help":{},"cabin":{},"eye":[{},{}],"solar":{},"seconds":{},"probe":{}}}"#,
            c.stage,
            self.clock,
            self.running,
            self.judged,
            self.book.count(),
            obs.solved,
            obs.hit,
            obs.errors,
            obs.times,
            obs.delta,
            c.dials.raw(),
            self.help,
            self.camera,
            self.yaw,
            self.elevation,
            self.source.sun,
            self.source.seconds,
            self.reading_json()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mass_and_light_speed_change_the_reading_in_seconds() {
        use crate::sandbox::scenes::{self, Recipe};
        let recipe = Recipe::new(scenes::find("feast").unwrap(), 7, 0);
        let mut w = World::new(recipe, 0);
        let eye = Eye::new(&recipe, w.now());
        let a = Source::at(&w, &eye).unwrap();
        assert_eq!(a.sun, 400.);
        let mut law = w.now().laws.clone();
        law.c *= 2.;
        w.set_laws(law);
        let b = Source::at(&w, &eye).unwrap();
        assert!((a.seconds / b.seconds - 8.).abs() < 1e-9);
    }
}
