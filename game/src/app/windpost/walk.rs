//! A walk through the posted picture. Map marks follow the actor's
//! continuous coordinates, including the part of a crossing between floors.
mod atlas;
mod chase;
pub(in crate::app) use chase::receive;
mod controls;
mod mural;
use crate::{
    app::{
        Cx, Go, Reply, Screen,
        play::{Play, lens},
    },
    chamber::{ANGLE, Input},
    session::Session,
    view,
    windpost::{
        airmail::Postcard,
        walk::{Map, Move, Walker, shadow::Trail},
    },
};
use inf_audio::Kind;
use inf_core::{V4, clock::FixedClock};
use inf_dimension::maze::Cell;
use inf_renderer::{Layer, Look};

#[derive(Clone, Copy)]
enum Act {
    None,
    Leave,
    Again,
    Chase,
    Hint,
    Pause,
    Step(Move),
    Look([f32; 2]),
}
fn number(c: Cell) -> usize {
    (c[0] + 4 * c[1] + 16 * c[2]) as usize
}
fn label(d: Move) -> &'static str {
    match d {
        Move::North => "北",
        Move::East => "东",
        Move::South => "南",
        Move::West => "西",
        Move::Across => "换层",
    }
}
fn index(d: Option<Move>) -> i32 {
    d.map_or(-1, |m| m as i32)
}
pub(super) struct Gallery {
    guest: bool,
    map: Map,
    print: mural::Print,
    session: Session,
    scene: view::Scene,
    clock: FixedClock,
    player: Walker,
    trail: Trail,
    seen: u32,
    landed: u64,
    paused: bool,
    hint: Option<Move>,
    deny: f32,
    aim: [f32; 2],
    flash: f32,
    shake: f32,
}
impl Gallery {
    pub(super) fn open(letter: &Postcard, guest: bool) -> Option<Self> {
        let map = Map::from_letter(letter)?;
        let mut clock = FixedClock::new(60.);
        // Never perform more than a fifth of one second of physics per frame.
        clock.max_steps = 12;
        Some(Self {
            guest,
            session: Session::new(map.level()),
            print: mural::Print::new(&map),
            map,
            player: Walker::default(),
            trail: Trail::default(),
            clock,
            scene: Default::default(),
            seen: 1,
            landed: 0,
            paused: false,
            hint: None,
            deny: 0.,
            aim: [0.; 2],
            flash: 0.,
            shake: 0.,
        })
    }
    fn restart(&mut self) {
        self.session = Session::new(self.map.level());
        self.clock.reset();
        self.player = Walker::default();
        self.trail = Trail::default();
        self.seen = 1;
        self.landed = 0;
        self.paused = false;
        self.hint = None;
        self.deny = 0.;
        self.aim = [0.; 2];
        self.flash = 0.;
        self.shake = 0.;
    }
    fn won(&self) -> bool {
        self.session.now().done && self.player.at() == self.map.weave.maze.goal
    }
    fn idle(&self) -> bool {
        !self.paused && !self.player.blocked() && !self.player.moving() && !self.won()
    }
    fn handle(&mut self, cx: &mut Cx, act: Act) -> Go {
        match act {
            Act::Leave => return Go::Pop(Reply::Left),
            Act::Again => self.restart(),
            Act::Chase if self.won() => {
                if let Some(pursuit) =
                    chase::Pursuit::open(&self.map, &self.trail, &self.print, self.guest)
                {
                    return Go::Push(Box::new(pursuit));
                }
            }
            Act::Pause if !self.won() => {
                self.aim = [0.; 2];
                self.paused = !self.paused;
                self.clock.reset();
            }
            Act::Hint if self.idle() => {
                self.hint = if self.hint.is_none() {
                    self.map.hint(self.player.at())
                } else {
                    None
                };
                self.deny = 0.;
            }
            Act::Step(dir) if self.idle() => {
                if self.player.start(&self.map, dir) {
                    self.hint = None;
                    self.aim = [0.; 2];
                    self.deny = 0.;
                    if dir == Move::Across {
                        cx.play(
                            Kind::Turn,
                            0.55,
                            if self.player.at()[2] == 0 { 1.1 } else { 0.8 },
                        );
                    }
                } else {
                    self.deny = 1.15;
                    cx.play(Kind::Deny, 0.4, 0.8);
                }
            }
            Act::Look(by) if self.idle() => {
                let scale = 0.0055 * cx.profile.sense;
                let flip = if cx.profile.flip { -1. } else { 1. };
                self.aim[0] = (self.aim[0] - by[0] * scale).clamp(-2.9, 2.9);
                self.aim[1] = (self.aim[1] + flip * by[1] * scale).clamp(-1.5, 1.5);
            }
            _ => {}
        }
        Go::Stay
    }
    fn tick(&mut self, cx: &mut Cx, budget: &mut usize) {
        let Some(body) = self.session.me() else {
            return;
        };
        let dir = self.player.heading();
        let cmd = if dir.is_some() {
            self.player.drive(&self.map, body)
        } else {
            let look = self
                .aim
                .map(|v| (v.clamp(-0.14, 0.14) / ANGLE as f32).round() as i16);
            for (rem, step) in self.aim.iter_mut().zip(look) {
                *rem -= step as f32 * ANGLE as f32;
            }
            Input {
                look,
                ..Input::default()
            }
        };
        self.session.step(cmd);
        Play::listen_to(&self.session, cx, budget, &mut self.shake, &mut self.flash);
        if let Some(body) = self.session.me()
            && self
                .player
                .measure(&self.map, body, self.session.now().done)
        {
            // Save only positions that the room's physics actually reached.
            self.trail.land(self.player.at());
            self.landed = self.session.now().tick;
            self.seen |= 1u32 << number(self.player.at());
            if dir == Some(Move::Across) {
                self.flash = 0.5;
                if cx.profile.buzz {
                    cx.host.buzz(16);
                }
            }
        }
    }
    fn feet(&self) -> V4 {
        self.session.me().map_or(V4::ZERO, |a| a.feet)
    }
    fn render(&mut self, cx: &mut Cx) {
        let k = if self.paused || self.won() {
            1.
        } else {
            self.clock.alpha()
        };
        self.scene.update(&self.session, k, cx.time);
        self.illuminate();
        let eye = view::eye(&self.session, k);
        let mix = (self.feet().w / crate::levels::CELL).clamp(0., 1.) as f32;
        self.hang(eye.1, eye.2, mix);
        let tan = lens(cx.w, cx.h);
        let glow = if cx.profile.calm { 0. } else { self.flash };
        let look = Look {
            ao: 0.93,
            tan: tan.map(|v| v as f32),
            time: cx.time as f32,
            fringe: glow * 0.45,
            tint: [1. - mix * 0.21, 0.96 + mix * 0.04, 0.87 + mix * 0.13],
            contrast: 1.02,
            grain: 0.012,
            exposure: 1.0 + glow * 0.13,
            bloom: 0.07 + glow * 0.14,
            ..Look::default()
        };
        let mut room = self.scene.room(self.session.now(), eye, tan, cx.time);
        // The two diagrams already show the neighbours. On this dense
        // grid the extra off-slice ghosts would cover the entire view.
        room.hint = 0.;
        cx.show(&[Layer::Room(room, false)], look, self.scene.mirror);
    }
}
impl Screen for Gallery {
    fn name(&self) -> &'static str {
        "inkwalk"
    }
    fn guest_attempt(&self) -> bool {
        self.guest
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        let op = self.controls(&mut cx.pen());
        let go = self.handle(cx, op);
        if !self.paused && !self.won() {
            self.deny = (self.deny - cx.dt).max(0.);
            self.flash = (self.flash - cx.dt * 1.3).max(0.);
            let mut budget = 8;
            let step = if self.player.moving() { 1.25 } else { 1. };
            for _ in 0..self.clock.advance(cx.dt as f64 * step) {
                self.tick(cx, &mut budget);
                if self.won() || self.player.blocked() {
                    break;
                }
            }
        }
        self.render(cx);
        go
    }
    fn peek(&self) -> String {
        let m = &self.map.weave;
        let cell = self.player.at();
        let pos = self.feet();
        let heading = self.session.me().map_or(0., |a| a.frame.c[3].w);
        let links = Move::ALL.map(|dir| self.map.next(cell, dir).is_some());
        // The hint is revealed only after the actual instrument is used.
        format!(
            r#"{{"cell":{cell:?},"allowed":{links:?},"pos":[{:.6},{:.6},{:.6},{:.6}],"hiddenW":{heading:.7},"shafts":{:?},"trace":{},"moving":{},"paused":{},"blocked":{},"denied":{},"hint":{},"steps":{},"crossed":{},"left":{},"well":"{}","shortest":{},"landed":{},"solved":{}}}"#,
            pos.x,
            pos.y,
            pos.z,
            pos.w,
            m.shafts,
            self.seen,
            index(self.player.heading()),
            self.paused,
            self.player.blocked(),
            self.deny > 0.,
            index(self.hint),
            self.player.moves(),
            self.player.crossed(),
            m.crossings_left(cell),
            self.crossing_label(),
            m.maze.path.len() - 1,
            self.landed,
            self.won()
        )
    }
}
