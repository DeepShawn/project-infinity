//! Two real, rewindable futures. Only the last tap transfers them into the
//! sandbox. The practice room never claims the player's autosave slot.
use super::{
    Clock, Cx, Eye, Go, Kind, Plan, Recipe, Sandbox, Sheet, Visit, World, lever, needle, scenes,
};
use crate::sandbox::flutter::{Fault, Forecast, Stop, Trio};
use inf_renderer::Look;

mod panel;
mod print;

pub(super) struct Table {
    practice: Option<World>,
    trio: Option<Trio>,
    power: i32,
    forecast: Result<Forecast, Fault>,
    index: usize,
    playing: Option<f64>,
    best: Option<i32>,
    angle: [f64; 2],
    /// XZ or XW projection, independent of the four-dimensional measurement.
    fourth: bool,
}

enum Act {
    Stay,
    Back,
    Practice,
    Choose(usize),
    Power(i32),
    Slide(f64),
    First,
    Play,
    Commit,
}

impl Table {
    fn new(w: &World, pick: Option<u32>, exercise: bool) -> Self {
        let practice =
            exercise.then(|| World::new(Recipe::new(scenes::find("eight").unwrap(), 1, 0), w.tier));
        let world = practice.as_ref().unwrap_or(w);
        let trio = Trio::new(world, if exercise { None } else { pick });
        let power = 300;
        let forecast = trio.and_then(|t| Forecast::start(world, t, power));
        Self {
            practice,
            trio: trio.ok(),
            power,
            forecast,
            index: 0,
            playing: None,
            best: None,
            angle: [0., 0.],
            fourth: false,
        }
    }
    fn world<'a>(&'a self, w: &'a World) -> &'a World {
        self.practice.as_ref().unwrap_or(w)
    }
    fn refresh(&mut self, w: &World) {
        if let Some(t) = self.trio {
            self.forecast = Forecast::start(self.world(w), t, self.power);
            self.index = 0;
            self.playing = None;
        }
    }
    fn update(&mut self, cx: &mut Cx) {
        let Ok(f) = &mut self.forecast else { return };
        if f.stop.is_none() {
            // A redraw budget, independent of the physical clock. Behind a
            // heavy scene the ink simply takes longer to draw.
            let jobs = if cx.gov.tier == 0 { 8 } else { 16 };
            f.run(jobs);
            self.index = f.samples.len() - 1;
            if f.stop == Some(Stop::Horizon)
                && let Some(first) = f.first
                && self.power != 0
                && self.best.is_none_or(|p| self.power.abs() < p.abs())
            {
                self.best = Some(self.power);
                self.index = first;
                cx.play(Kind::Bell, 0.64, 1.18);
            }
        } else if let Some(frac) = self.playing {
            let q = (frac + f64::from(cx.dt.min(0.1)) / 6.).min(1.);
            self.index = nearest(f, q);
            self.playing = (q < 1.).then_some(q);
        }
    }
    pub(super) fn peek(&self, w: &World) -> String {
        let active = self.world(w);
        let pair = self
            .trio
            .map_or([0, 0, 0], |t| [t.witness, t.pair[0], t.pair[1]]);
        let state = match &self.forecast {
            Ok(f) => {
                let s = f.samples[self.index];
                let stop = match f.stop {
                    None => "pending",
                    Some(Stop::Horizon) => "complete",
                    Some(Stop::Contact(_)) => "contact",
                    Some(Stop::Range) => "range",
                };
                format!(
                    r#""sample":{},"count":{},"first":{},"apart":{},"elapsed":{},"stop":"{stop}""#,
                    self.index,
                    f.samples.len(),
                    f.first.map_or(-1, |k| k as i32),
                    s.apart,
                    s.elapsed
                )
            }
            Err(_) => r#""stop":"unavailable""#.into(),
        };
        format!(
            r#"{{"flutter":true,"practice":{},"power":{},"best":{},"fourth":{},"trio":{pair:?},"playing":{},"tick":{},"hash":"{:016x}","lines":{},"source":"{:016x}",{state}}}"#,
            self.practice.is_some(),
            self.power,
            self.best.map_or("null".into(), |i| i.to_string()),
            self.fourth,
            self.playing.is_some(),
            active.tick(),
            inf_spacetime::World::hash(active.now()),
            active.many.lines.len(),
            inf_spacetime::World::hash(w.now())
        )
    }
}

fn nearest(f: &Forecast, q: f64) -> usize {
    let t = f.samples.last().unwrap().elapsed * q.clamp(0., 1.);
    let k = f
        .samples
        .partition_point(|s| s.elapsed < t)
        .min(f.samples.len() - 1);
    if k > 0 && t - f.samples[k - 1].elapsed < f.samples[k].elapsed - t {
        k - 1
    } else {
        k
    }
}

impl Sandbox {
    pub(super) fn flutter_open(&mut self, exercise: bool) {
        self.wings = Some(Box::new(Table::new(&self.w, self.pick, exercise)));
        self.drag = None;
        self.needle = needle::Needle::default();
    }
    fn after_flutter(&mut self, id: u32) {
        self.art.clear();
        self.art.show_ghost = true;
        self.plan = Plan::default();
        self.lean = false;
        self.handle = lever::Lever::default();
        self.clock = Clock::default();
        self.sheet = Sheet::None;
        self.tool = None;
        self.pick = Some(id);
        self.taught = 9.;
        self.said.clear();
        self.say("时间已停。淡影是没推过的那条线。");
    }
    pub(super) fn flutter_frame(&mut self, cx: &mut Cx) -> Go {
        let mut table = self.wings.take().unwrap();
        table.update(cx);
        let a = table.panel(&mut cx.pen(), &self.w);
        cx.show(&[], Look::default(), false);
        match a {
            Act::Back => return Go::Stay,
            Act::Practice => {
                table = Box::new(Table::new(&self.w, self.pick, table.practice.is_none()))
            }
            Act::Power(p) if table.power != p => {
                table.power = p;
                table.refresh(&self.w)
            }
            Act::Choose(i) => {
                if let Some(mut t) = table.trio {
                    t.next(table.world(&self.w).now(), i);
                    table.trio = Some(t);
                    table.best = None;
                    table.refresh(&self.w);
                }
            }
            Act::Slide(q) => {
                if let Ok(f) = &table.forecast {
                    table.playing = None;
                    table.index = nearest(f, q);
                }
            }
            Act::First => {
                if let Ok(f) = &table.forecast {
                    table.playing = None;
                    table.index = f.first.unwrap_or_else(|| {
                        f.samples
                            .iter()
                            .enumerate()
                            .max_by(|a, b| a.1.apart.total_cmp(&b.1.apart))
                            .unwrap()
                            .0
                    });
                }
            }
            Act::Play => {
                if let Ok(f) = &table.forecast {
                    if table.playing.is_some() {
                        table.playing = None
                    } else {
                        if table.index + 1 >= f.samples.len() {
                            table.index = 0
                        }
                        table.playing = Some(
                            f.samples[table.index].elapsed / f.samples.last().unwrap().elapsed,
                        );
                    }
                }
            }
            Act::Commit => {
                let Table {
                    mut practice,
                    forecast,
                    index,
                    ..
                } = *table;
                let Ok(f) = forecast else { return Go::Stay };
                let witness = f.trio.witness;
                let world = practice.as_mut().unwrap_or(&mut self.w);
                match f.commit(world, index) {
                    Ok(()) => {
                        cx.play(Kind::Cross, 0.86, 1.10);
                        if let Some(world) = practice {
                            let eye = Eye::new(&world.recipe, world.now());
                            let mut other = Sandbox::of(world, eye);
                            other.fit = true;
                            other.visit = Some(Visit::Flutter);
                            other.after_flutter(witness);
                            other.say("临时沙盒。想带走两条线，请存成文件。");
                            return Go::Push(Box::new(other));
                        }
                        self.after_flutter(witness);
                        self.keep(cx);
                    }
                    Err(e) => {
                        self.sheet = Sheet::None;
                        self.say(e.message());
                    }
                }
                return Go::Stay;
            }
            _ => (),
        }
        self.wings = Some(table);
        Go::Stay
    }
}
