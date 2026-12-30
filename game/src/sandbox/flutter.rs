//! A paired experiment in the player's universe. The observer receives no
//! impulse. The same *recorded* time intervals drive both histories.
use super::*;
use inf_spacetime::{Line, World as _};

/// 12 nominal seconds at the usual rate. The two universes take the shorter
/// safe interval at each step, so the displayed physical time can be shorter.
pub const STEPS: usize = 360;
pub const LIMIT: i32 = 1000;
pub const CAP: usize = 12;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Fault {
    NeedThree,
    Heavy,
    Gate,
    Script,
    Full,
    Distance,
    Range,
    Changed,
    NoSample,
}

impl Fault {
    pub fn message(self) -> &'static str {
        match self {
            Self::NeedThree => "至少要有三颗星。试试「三体之舞」。",
            Self::Heavy => "选 3 到 12 颗星、没有尘粒的宇宙。",
            Self::Gate => "先关掉时间门，让两条线独立演算。",
            Self::Script => "这里有律文。换到没有律文的宇宙。",
            Self::Full => "需要两条空时间线。先去时间轴整理。",
            Self::Distance => "这两颗星重合或没有引力。换一对试试。",
            Self::Range => "步长或星体读数超出范围。换个起点。",
            Self::Changed => "宇宙已经变化。请重新试验。",
            Self::NoSample => "没有可进入的时刻。",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trio {
    pub witness: u32,
    pub pair: [u32; 2],
}

impl Trio {
    pub fn new(w: &World, id: Option<u32>) -> Result<Self, Fault> {
        admissible(w)?;
        let c = w.now();
        let witness = id
            .and_then(|k| c.get(k))
            .unwrap_or_else(|| c.bodies.last().unwrap())
            .id;
        let mut others = c.bodies.iter().map(|b| b.id).filter(|k| *k != witness);
        Ok(Self {
            witness,
            pair: [others.next().unwrap(), others.next().unwrap()],
        })
    }

    /// The third button can rotate through any unselected body. With only
    /// three bodies, exchanging with the observer is the useful alternative.
    pub fn next(&mut self, c: &Cosmos, slot: usize) {
        let mut ids = [self.witness, self.pair[0], self.pair[1]];
        if slot >= 3 || c.bodies.len() < 3 {
            return;
        }
        let Some(at) = c.bodies.iter().position(|b| b.id == ids[slot]) else {
            return;
        };
        for i in 1..c.bodies.len() {
            let id = c.bodies[(at + i) % c.bodies.len()].id;
            if !ids.contains(&id) {
                ids[slot] = id;
                break;
            }
            if c.bodies.len() == 3 {
                // Swap the tapped member with the next star by index, so
                // all three possible witnesses remain reachable.
                let Some(other) = ids.iter().position(|k| *k == id) else {
                    return;
                };
                ids.swap(slot, other);
                break;
            }
        }
        [self.witness, self.pair[0], self.pair[1]] = ids;
    }

    fn bodies(self, c: &Cosmos) -> Result<[&Body; 3], Fault> {
        let [a, b] = self.pair;
        if a == b || self.pair.contains(&self.witness) {
            return Err(Fault::NeedThree);
        }
        let get = |k| c.get(k).ok_or(Fault::NeedThree);
        Ok([get(self.witness)?, get(a)?, get(b)?])
    }
}

fn admissible(w: &World) -> Result<(), Fault> {
    let c = w.now();
    if w.gate.is_some() {
        return Err(Fault::Gate);
    }
    if w.mind().is_some() {
        return Err(Fault::Script);
    }
    if c.bodies.len() < 3 {
        return Err(Fault::NeedThree);
    }
    if c.bodies.len() > CAP || !c.dust.is_empty() {
        return Err(Fault::Heavy);
    }
    if w.tick() > (1 << 52) - STEPS as u64 - 1
        || !validation::state(&w.many.cur().now)
        || !validation::scale(w.unit, w.rate)
    {
        return Err(Fault::Range);
    }
    Ok(())
}

fn identity(w: &World) -> Vec<u8> {
    let mut out = Writer::default();
    w.many.cur().now.save(&mut out);
    w.rate.enc(&mut out);
    w.unit.enc(&mut out);
    out.buf
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Sample {
    /// Time since the impulse in internal years, separate from the large
    /// absolute epoch. The underlying laws still see the original epoch.
    pub elapsed: f64,
    /// Positions of the untouched star, then each pair member, in each world.
    pub positions: [[V4; 3]; 2],
    /// Shortest distance between the two witnesses / initial diameter.
    pub apart: f64,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Stop {
    Horizon,
    /// Bits for the reference and nudged worlds. No ambiguous post-impact
    /// body is silently substituted for a witness.
    Contact(u8),
    Range,
}

/// The preview owns both independent timelines. Leaving it alone edits nothing.
pub struct Forecast {
    pub trio: Trio,
    pub strength: i32,
    pub samples: Vec<Sample>,
    pub stop: Option<Stop>,
    pub first: Option<usize>,
    base: usize,
    born: u64,
    source: Vec<u8>,
    diameter: f64,
    step: f64,
    lines: [Timeline<Realm>; 2],
}

impl Forecast {
    /// strength in ten-thousandths of a pair's Newtonian circular speed.
    /// The reference scale is defined even for a non-Newtonian power law.
    pub fn start(w: &World, trio: Trio, strength: i32) -> Result<Self, Fault> {
        admissible(w)?;
        if !(-LIMIT..=LIMIT).contains(&strength) {
            return Err(Fault::Range);
        }
        let c = w.now();
        let [witness, a, b] = trio.bodies(c)?;
        let d = c.laws.shape.nearest(b.pos - a.pos);
        let r = d.len();
        let total = a.mass + b.mass;
        let scale = (c.laws.big_g().abs() * total / r).sqrt();
        if r <= 0. || !r.is_finite() || scale <= 0. || !scale.is_finite() {
            return Err(Fault::Distance);
        }
        // Positive means moving apart. The pair's centre of mass receives
        // no impulse, including for unequal masses. No torque about the local
        // centre, with the nearest image on a periodic axis.
        let dv = d * (scale * (strength as f64 / 10000.) / r);
        let (va, vb) = (a.vel - dv * (b.mass / total), b.vel + dv * (a.mass / total));
        if !va.is_finite() || !vb.is_finite() || strength != 0 && (a.vel == va || b.vel == vb) {
            return Err(Fault::Range);
        }
        let origin = &w.many.cur().now;
        let mut lines = std::array::from_fn(|_| {
            Timeline::starting_at(origin.clone(), w.tick(), EVERY, BUDGET[w.tier])
        });
        // Give both logs a zero-duration intervention tick. It is possible
        // to rewind even the impulse after committing the two histories.
        lines[0].step(Turn::default());
        let cmds = if strength == 0 {
            vec![]
        } else {
            vec![
                Cmd::Launch { id: a.id, vel: va },
                Cmd::Launch { id: b.id, vel: vb },
            ]
        };
        lines[1].step(Turn {
            matter: Input { dt: 0., cmds },
            ..Turn::default()
        });
        let mut f = Self {
            trio,
            strength,
            lines,
            samples: Vec::with_capacity(STEPS + 1),
            stop: None,
            first: None,
            base: w.many.active,
            born: w.tick(),
            source: identity(w),
            diameter: 2. * witness.radius,
            step: w.rate / 30.,
        };
        f.capture(0.).map_err(|_| Fault::Range)?;
        Ok(f)
    }

    fn capture(&mut self, elapsed: f64) -> Result<(), Stop> {
        let mut impact = 0;
        for (i, l) in self.lines.iter().enumerate() {
            if !l.now.events.is_empty() {
                impact |= 1 << i
            }
        }
        if impact != 0 {
            return Err(Stop::Contact(impact));
        }
        let mut positions = [[V4::ZERO; 3]; 2];
        for (l, p) in self.lines.iter().zip(positions.iter_mut()) {
            let c = &l.now.cosmos;
            if !validation::state(&l.now)
                || !c.years.is_finite()
                || !c.pace.is_finite()
                || !c.dust.is_empty()
                || c.bodies.len() > CAP
            {
                return Err(Stop::Range);
            }
            *p = self.trio.bodies(c).map_err(|_| Stop::Range)?.map(|b| b.pos);
        }
        let apart = self.lines[0]
            .now
            .laws
            .shape
            .nearest(positions[1][0] - positions[0][0])
            .len()
            / self.diameter;
        if !apart.is_finite() || !elapsed.is_finite() {
            return Err(Stop::Range);
        }
        if apart >= 1. && self.first.is_none() {
            self.first = Some(self.samples.len())
        }
        self.samples.push(Sample {
            elapsed,
            positions,
            apart,
        });
        Ok(())
    }

    fn advance(&mut self) -> Result<(), Stop> {
        let dt = self
            .lines
            .iter()
            .map(|l| l.now.reach(4))
            .fold(self.step, f64::min);
        let prev = self.samples.last().unwrap().elapsed;
        if !dt.is_finite()
            || prev + dt <= prev
            || self.lines[0].now.years + dt <= self.lines[0].now.years
        {
            return Err(Stop::Range);
        }
        for l in &mut self.lines {
            l.step(Turn {
                matter: Input { dt, cmds: vec![] },
                ..Turn::default()
            });
        }
        if let Err(stop) = self.capture(prev + dt) {
            // Neither log may contain a sample the instrument didn't show.
            for l in &mut self.lines {
                l.seek(l.tick - 1);
                l.forget();
            }
            return Err(stop);
        }
        Ok(())
    }

    /// Caller chooses how much work to do this frame. Chunk size never
    /// determines the integrator interval.
    pub fn run(&mut self, limit: usize) {
        for _ in 0..limit {
            if self.stop.is_some() {
                break;
            }
            if let Err(stop) = self.advance() {
                self.stop = Some(stop);
            } else if self.samples.len() == STEPS + 1 {
                self.stop = Some(Stop::Horizon)
            }
        }
    }

    pub fn room(w: &World) -> bool {
        w.many.lines.len() + 2 <= w.many.max
    }

    /// Append siblings at the current tick, retain the parent and all of
    /// its future. Until all checks pass the sandbox stays byte-identical.
    pub fn commit(mut self, w: &mut World, index: usize) -> Result<(), Fault> {
        admissible(w)?;
        if !Self::room(w) {
            return Err(Fault::Full);
        }
        if self.base != w.many.active || self.born != w.tick() || self.source != identity(w) {
            return Err(Fault::Changed);
        }
        if self.stop.is_none() || index >= self.samples.len() || self.samples.len() <= 1 {
            return Err(Fault::NoSample);
        }
        let at = self.born + 1 + index as u64;
        for l in &mut self.lines {
            if !validation::history(l.log()) || l.start() > at || l.end() < at {
                return Err(Fault::Range);
            }
            l.seek(at);
            if !validation::state(&l.now) {
                return Err(Fault::Range);
            }
        }
        w.many.cur_mut().settle();
        let control = w.many.lines.len();
        for time in self.lines {
            w.many.lines.push(Line {
                time,
                parent: Some(self.base),
                born: self.born,
            });
        }
        w.many.switch(control + 1);
        w.twin = Some(control);
        w.shadow = None;
        w.goal = None;
        w.pure = false;
        w.lever = 0.;
        w.due = 0.;
        w.inside.clear();
        w.clear_events();
        w.fingers.clear();
        w.lean = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
