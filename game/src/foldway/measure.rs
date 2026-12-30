//! Observe a delivery at the normal time step, including the moments
//! when the cargo and its carrier are in different cities. The script
//! below has exactly the controls of the player. It lives only in the
//! laboratory and the independent measurements.
use super::{Route, Stride};
use crate::{
    chamber::{Act, Input},
    level::Level,
    session::Session,
};

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub tick: u64,
    pub person: u16,
    pub scale: f64,
    pub seal: u16,
    pub mass: f64,
    pub latched: bool,
    pub held: bool,
    pub done: bool,
}
impl Sample {
    fn capture(s: &Session) -> Option<Self> {
        let c = s.now();
        let a = c.me()?;
        let b = c.bodies.first()?;
        Some(Self {
            tick: c.tick,
            person: a.space,
            scale: a.size,
            seal: b.space,
            mass: b.mass,
            latched: c.sheets[0].kept & 1 != 0,
            held: a.held == Some(b.id),
            done: c.done,
        })
    }
}
pub fn measure(level: Level, r: &Route) -> Option<Vec<Sample>> {
    let mut s = Session::new(level);
    let mut data = vec![Sample::capture(&s)?];
    let mut stride = Stride::Off;
    let mut stop = 0;
    let mut rest = 0;
    let mut run = false;
    for _ in 0..1600 {
        let c = s.now();
        let mut input = Input::default();
        if c.tick == 40 {
            input.act = Act::Tap;
            input.tap = Stride::reach(c)?;
            run = true;
        } else if stride == Stride::Braking && stop >= 60 {
            run = false;
            stop = 0;
            if c.bodies.first()?.mass >= f64::from(r.limit) {
                input.act = Act::Drop;
                rest = 60;
            } else {
                rest = 1
            }
        } else if rest > 0 {
            rest -= 1;
            run = rest == 0;
        }
        stride.press(c, run);
        input.walk = stride.next_input(c, [0; 2]);
        if stride == Stride::Braking {
            stop += 1;
        }
        s.step(input);
        let z = Sample::capture(&s)?;
        data.push(z);
        if z.done {
            return Some(data);
        }
    }
    None
}
