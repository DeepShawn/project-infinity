//! A partial solution contains positions of the three dials, never a
//! fitted plane or a success flag. Validate every claimed contact on load.
use super::{CAPTURE, Cut, MAX, Record};
use crate::axiom::Point;
use crate::facets::Pose;
use inf_core::{Codec, codec_struct};

pub const SLOT: &str = "exposure";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exposure {
    edition: u8,
    point: u8,
    pose: Pose,
    pins: u8,
    marks: [i16; 3],
    print: Option<[i16; 3]>,
}
codec_struct!(Exposure {
    edition,
    point,
    pose,
    pins,
    marks,
    print
});
impl Exposure {
    pub fn start(r: &Record) -> Self {
        Self {
            edition: 1,
            point: r.point.index() as u8,
            pose: r.pose,
            pins: 0,
            marks: [-135, 0, 0],
            print: None,
        }
    }
    pub fn matched(&self, r: &Record) -> bool {
        self.point as usize == r.point.index() && self.pose == r.pose
    }
    fn allowed(r: &Record, m: [i16; 3], n: usize) -> bool {
        m.iter()
            .enumerate()
            .all(|(i, &k)| (-MAX..=MAX).contains(&k) && (i >= n || r.gap(i, k).abs() <= CAPTURE))
    }
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 32 {
            return None;
        }
        let q = Self::from_bytes(bytes).ok()?;
        if q.to_bytes() != bytes
            || q.edition != 1
            || q.pins > 3
            || (q.pins == 3 && q.print != Some(q.marks))
        {
            return None;
        }
        let r = Record::make(Point::new(q.point as usize)?, q.pose)?;
        if !Self::allowed(&r, q.marks, q.pins())
            || q.print.is_some_and(|m| !Self::allowed(&r, m, 3))
        {
            return None;
        }
        Some(q)
    }
    pub fn mark(&self) -> i16 {
        self.marks.get(self.pins()).copied().unwrap_or(0)
    }
    pub fn pins(&self) -> usize {
        self.pins.into()
    }
    pub fn framed(&self) -> bool {
        self.print.is_some()
    }
    pub fn cut(&self, r: &Record) -> Cut {
        r.plane(self.pins(), self.mark())
    }
    pub fn gap(&self, r: &Record) -> f64 {
        r.gap(self.pins(), self.mark())
    }
    pub fn move_to(&mut self, k: i16) -> bool {
        let i = self.pins();
        let Some(mark) = self.marks.get_mut(i) else {
            return false;
        };
        let next = k.clamp(-MAX, MAX);
        let changed = *mark != next;
        *mark = next;
        changed
    }
    pub fn pin(&mut self, r: &Record) -> bool {
        if self.pins >= 3 || !self.matched(r) || self.gap(r).abs() > CAPTURE {
            return false;
        }
        self.pins += 1;
        if self.pins == 3 {
            self.print = Some(self.marks);
        }
        true
    }
    pub fn undo(&mut self) -> bool {
        if self.pins == 0 {
            return false;
        }
        self.pins -= 1;
        true
    }
    pub fn recall(&mut self) -> bool {
        let Some(marks) = self.print else {
            return false;
        };
        self.pins = 3;
        self.marks = marks;
        true
    }
    pub fn again(&mut self) {
        self.marks = [-135, 0, 0];
        self.pins = 0;
    }
    /// A hint gives a direction, never snaps a live control or credits
    /// a pulse. There can be two approaches to the same oriented edge.
    pub fn nudge(&self, r: &Record) -> i16 {
        if self.pins() == 3 || self.gap(r).abs() <= CAPTURE {
            return 0;
        }
        let from = self.mark();
        for d in 1..=MAX * 2 {
            for sign in [-1, 1] {
                let k = from + d * sign;
                if (-MAX..=MAX).contains(&k) && r.gap(self.pins(), k).abs() <= CAPTURE {
                    return sign;
                }
            }
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::braid::crossings;

    pub fn play(r: &Record) -> Exposure {
        let mut x = Exposure::start(r);
        for i in 0..3 {
            let mut steps = 0;
            while !x.pin(r) {
                let step = x.nudge(r);
                assert_eq!(step.abs(), 1);
                assert!(x.move_to(x.mark() + step));
                steps += 1;
                assert!(steps < 361);
            }
            assert_eq!(x.pins(), i + 1);
            assert_eq!(Some(x.clone()), Exposure::read(&x.to_bytes()));
            for s in 0..x.pins() {
                let mut count = 0;
                crossings(&r.stars[s], x.cut(r), |e| {
                    if e.tick <= r.ticks[s] as f64 && e.until >= r.ticks[s] as f64 {
                        count += 1;
                    }
                });
                assert_eq!(count, 1)
            }
        }
        assert!(x.framed());
        x
    }

    #[test]
    fn taps_can_carry_all_ten_instruments_to_the_end_and_back() {
        let mut n = 0;
        for i in 0..49 {
            let Some(r) = Record::make(Point::new(i).unwrap(), [2, 0, 0]) else {
                continue;
            };
            n += 1;
            let mut q = play(&r);
            let full = q.clone();
            assert!(!q.pin(&r));
            assert!(!q.move_to(42));
            assert!(q.undo());
            assert!(q.framed());
            assert_eq!(q.pins(), 2);
            assert!(q.pin(&r));
            assert_eq!(q, full);
            q.again();
            assert_eq!(q.pins(), 0);
            assert!(!q.undo());
            assert!(q.recall());
            assert_eq!(q, full);
        }
        assert_eq!(n, 10);
    }

    #[test]
    fn an_incoming_stamp_must_be_a_geometric_solution() {
        let r = Record::make(Point::new(21).unwrap(), [2, 0, 0]).unwrap();
        let mut e = play(&r);
        for i in 0..3 {
            let mut fake = e.clone();
            fake.marks[i] = 181;
            fake.print = Some(fake.marks);
            assert!(Exposure::read(&fake.to_bytes()).is_none());
        }
        let mut bad = e.to_bytes();
        bad.push(0);
        assert!(Exposure::read(&bad).is_none());
        e.again();
        e.print = Some([-180, 0, 0]);
        assert!(Exposure::read(&e.to_bytes()).is_none());
        e.print = None;
        e.pins = 2;
        assert!(Exposure::read(&e.to_bytes()).is_none());
        e.pins = 0;
        e.point = 24;
        assert!(Exposure::read(&e.to_bytes()).is_none());
    }
}
