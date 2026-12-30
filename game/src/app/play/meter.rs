//! One instant of the real arena. The scope can use the current eye and
//! image plane, or a level's fixed instrument. Rendering depth is irrelevant
//! to the measurement; the reticle and the ray use the same lens.
use super::*;
use crate::survey::{self, Objective, Station};
use inf_physics::rigid::{
    What,
    ruler::{self, End, Extent, Reading},
};

mod panel;
mod knock;
type Eye = (u16, V4, M4, f64);
use crate::app::strand::MARKS;

#[derive(Default)]
pub(super) struct Meter {
    station: Option<usize>,
    acoustic: Option<knock::Scope>,
    origin: [f64; 2],
    laps: u32,
    selected: Option<u16>,
    help: bool,
    warned: bool,
    tangent: [f64; 2],
}
fn axis(dir: V4) -> M4 {
    let up = if dir.y.abs() > 0.5 { V4::Z } else { V4::Y };
    let w = if dir.w.abs() > 0.5 { V4::Z } else { V4::W };
    M4 {
        c: [V4::cross3(up, -dir, w), up, -dir, w],
    }
}
fn distance(v: f64) -> String {
    if v.abs() >= 1e6 {
        format!("{v:.2e}")
    } else if (v - v.round()).abs() <= 1e-10 {
        format!("{v:.0}")
    } else {
        format!("{v:.3}")
    }
}
fn extent(goal: Objective) -> String {
    match goal {
        Objective::Horizon(v) => format!("{} 米", distance(v)),
        Objective::Divergent => "发散".into(),
    }
}
fn sheet(s: &Session) -> usize {
    let c = s.now();
    c.sheet_of(view::eye(s, 1.).0)
}
impl Meter {
    pub(super) fn chapter(&self) -> &'static str {
        if self.acoustic.is_some() { "sonar" } else { "ruler" }
    }

    pub fn take_sonar(&mut self) -> bool {
        self.acoustic.as_mut().is_some_and(|s| std::mem::take(&mut s.sonar))
    }
    pub fn open(&mut self, s: &Session) {
        let c = s.now();
        let stations = &c.built.stations;
        let sh = &c.sheets[sheet(s)];
        let station = stations
            .iter()
            .position(|t| sh.levers & t.bit == 0)
            .or((!stations.is_empty()).then_some(0));
        *self = Self {
            station,
            laps: 3,
            tangent: [1.; 2],
            ..Self::default()
        };
    }
    fn mounted(&self, s: &Session) -> Option<Station> {
        s.now().built.stations.get(self.station?).copied()
    }
    pub fn eye(&self, s: &Session) -> Eye {
        let Some(t) = self.mounted(s) else {
            return view::eye(s, 1.);
        };
        (
            (sheet(s) * s.now().places() + t.space as usize) as u16,
            t.origin,
            axis(t.direction),
            1.,
        )
    }
    fn read(&self, s: &Session) -> Option<Reading> {
        let c = s.now();
        if let Some(t) = self.mounted(s) {
            return t.read(c, sheet(s));
        }
        let (space, pos, a, unit) = self.eye(s);
        let aim = a.c[0] * (self.origin[0] * self.tangent[0])
            + a.c[1] * (self.origin[1] * self.tangent[1])
            - a.c[2];
        // A carried object may obstruct this ray like any other body.
        ruler::measure(
            &c.ar,
            &c.bodies,
            space,
            pos,
            aim,
            survey::REACH * unit,
            None,
        )
    }
    fn stamped(&self, s: &Session) -> bool {
        self.mounted(s)
            .is_some_and(|t| s.now().sheets[sheet(s)].levers & t.bit != 0)
    }
    pub fn peek(&self, s: &Session) -> String {
        let Some(r) = self.read(s) else {
            return "null".into();
        };
        let unit = self.eye(s).3;
        let mut ratio = 0.;
        let mut horizon = None;
        let mut projected = None;
        let mut period = 0;
        let kind = match r.end {
            End::Hit(What::Body(_)) => "body",
            End::Hit(What::Solid(_)) => "wall",
            End::Budget => "budget",
            End::Range => "range",
            End::Loop(c) => {
                ratio = c.ratio;
                period = c.period;
                projected = c.after(self.laps).map(|v| v / unit);
                match c.extent {
                    Extent::Finite(v) => {
                        horizon = Some(v / unit);
                        "finite"
                    }
                    Extent::Infinite => "infinite",
                    Extent::Indeterminate => "uncertain",
                }
            }
        };
        fn number(x: Option<f64>) -> String {
            x.filter(|v| v.is_finite())
                .map_or("null".into(), |v| v.to_string())
        }
        let parts = r
            .legs
            .iter()
            .map(|l| number(Some(l.apparent() / unit)))
            .collect::<Vec<_>>()
            .join(",");
        let order = r
            .legs
            .iter()
            .filter_map(|l| l.exit)
            .map(|k| k.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let sh = &s.now().sheets[sheet(s)];
        let links = sh
            .links
            .iter()
            .map(|a| a.map_or(-1, i32::from))
            .collect::<Vec<_>>();
        let count = s
            .now()
            .built
            .stations
            .iter()
            .filter(|t| sh.levers & t.bit != 0)
            .count();
        let station = self.station.map_or(-1, |v| v as i32);
        let selected = self.selected.map_or(-1, i32::from);
        let met = self.mounted(s).is_some_and(|t| t.goal.holds(&r));
        let ear=self.acoustic.as_ref().map_or_else(||"null".into(),|p|p.peek());
        format!(
            r#"{{"station":{station},"kind":"{kind}","ratio":{ratio},"period":{period},"horizon":{},"laps":{},"after":{},"parts":[{parts}],"path":[{order}],"stamped":{},"count":{count},"met":{met},"links":{links:?},"selected":{selected},"ear":{ear},"help":{}}}"#,
            number(horizon),
            self.laps,
            number(projected),
            self.stamped(s),
            self.help
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_scope_view_is_proper_and_on_axis() {
        for direction in [V4::X, V4::Y, V4::Z, V4::W] {
            for dir in [direction, -direction] {
                let a = axis(dir);
                assert_eq!(a.det(), 1.);
                assert_eq!(a.t().mul_m(&a), M4::ID);
                assert_eq!(-a.c[2], dir);
            }
        }
    }
    #[test]
    fn camera_and_scope_see_the_same_unobstructed_central_ray() {
        let s = Session::new(levels::build(levels::stage("horizon").unwrap()));
        let mut meter = Meter::default();
        meter.open(&s);
        let fixed = meter.read(&s).unwrap();
        meter.station = None;
        assert_eq!(fixed, meter.read(&s).unwrap());
        meter.origin = [0.2, 0.];
        assert!(matches!(meter.read(&s).unwrap().end, End::Hit(_)));
    }
}
