//! Three cameras share the same shutter movement. Touch input changes
//! detector offsets, so making a measurement is the puzzle itself.
use super::draw::INKS;
use crate::app::pen::BRASS;
use crate::meridian::{
    Sighting,
    dither::{Camera, Proof, Reduction, TAKE, TAPS},
};

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Move {
    #[default]
    None,
    Back,
    Shift(usize),
    Clear,
    Compare,
    Select(u8),
    Save,
    Notes,
}

pub(super) struct Desk {
    pub(super) image: Option<Reduction>,
    pub(super) taps: u16,
    pub(super) selected: Option<u8>,
    pub(super) inks: [[f32; 3]; 3],
    pub(super) notes: bool,
    pub(super) deny: f32,
    pub(super) pulse: f32,
    pub(super) sites: [usize; 2],
    camera: Camera,
    stored: Option<Proof>,
}

impl Desk {
    pub(super) fn open(print: &Sighting) -> Option<Self> {
        let camera = print.camera()?;
        let sites = print.eyes().map(|i| (i - 1) / crate::meridian::sky::TIMES);
        let stored = print.supplement();
        let taps = stored.map_or(0, |v| v.taps);
        let image = camera.stack(taps);
        Some(Self {
            image,
            taps,
            stored,
            camera,
            sites,
            selected: stored.map(|v| v.focus),
            inks: [BRASS, INKS[sites[0]], INKS[sites[1]]],
            notes: false,
            deny: 0.,
            pulse: 0.,
        })
    }

    pub(super) fn ready(&self) -> bool {
        self.taps.count_ones() == TAKE && self.image.as_ref().is_some_and(Reduction::ready)
    }
    fn proof(&self) -> Option<Proof> {
        Some(Proof {
            taps: self.taps,
            focus: self.selected?,
        })
    }
    pub(super) fn saved(&self) -> bool {
        self.stored.is_some() && self.proof() == self.stored
    }
    fn expose(&mut self, mask: u16) -> bool {
        if self.selected.is_some() || mask.count_ones() > TAKE {
            return false;
        }
        let image = self.camera.stack(mask);
        if mask != 0 && image.is_none() {
            return false;
        }
        self.image = image;
        self.taps = mask;
        self.pulse = 0.42;
        self.deny = 0.;
        true
    }
    // Keep previews separate. A failed attempt, edit or back gesture
    // cannot erase the last successful exposure or advance the record.
    pub(super) fn handle(&mut self, action: Move, record: &mut Sighting) -> Outcome {
        use Outcome::*;
        let ok = match action {
            Move::None => return Still,
            Move::Notes => {
                self.notes = true;
                return Still;
            }
            Move::Back if self.notes => {
                self.notes = false;
                return Still;
            }
            Move::Back if self.selected.is_some() => {
                self.selected = None;
                self.deny = 0.;
                return Still;
            }
            Move::Back => return Exit,
            Move::Clear => self.expose(0),
            Move::Shift(i) if i < TAPS => self.expose(self.taps ^ (1 << i)),
            Move::Compare if self.ready() => {
                let Some(r) = self.image.as_ref() else {
                    return Still;
                };
                self.selected = r.choices().next();
                self.pulse = 0.6;
                self.deny = 0.;
                return Still;
            }
            Move::Select(k)
                if self.selected.is_some()
                    && self
                        .image
                        .as_ref()
                        .is_some_and(|r| r.choices().any(|q| q == k)) =>
            {
                self.selected = Some(k);
                self.deny = 0.;
                self.pulse = 0.38;
                true
            }
            Move::Save if self.saved() => return Exit,
            Move::Save if self.ready() => {
                if let Some(proof) = self.proof()
                    && record.record(proof)
                {
                    self.stored = Some(proof);
                    self.pulse = 1.25;
                    self.deny = 0.;
                    return Certified;
                }
                false
            }
            _ => false,
        };
        if ok {
            Tick
        } else {
            self.deny = 2.4;
            Denied
        }
    }
    pub(super) fn peek(&self) -> String {
        let mut candidates = Vec::new();
        let mut masks = Vec::new();
        let mut error = -1.;
        let mut span = [0, 0];
        if let Some(image) = &self.image {
            error = image.uncertainty;
            span = image.widest().span();
            if self.selected.is_some() {
                for k in image.choices() {
                    candidates.push(k);
                    masks.push(image.masks.map(|m| u8::from(m & (1 << k) != 0)));
                }
            }
        }
        format!(
            r#"{{"taps":{},"count":{},"error":{error},"span":{span:?},"clear":{},"chosen":{},"choices":{candidates:?},"lights":{masks:?},"saved":{},"notes":{},"miss":{}}}"#,
            self.taps,
            self.taps.count_ones(),
            self.ready(),
            self.selected.map_or(-1, i32::from),
            self.saved(),
            self.notes,
            self.deny > 0.
        )
    }
}

#[derive(PartialEq, Debug)]
pub(super) enum Outcome {
    Still,
    Exit,
    Tick,
    Denied,
    Certified,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meridian::{Reading, Survey};

    #[test]
    fn provisional_edits_cannot_replace_a_checked_photograph() {
        use Outcome::*;
        let mut sky = Survey::new(7);
        sky.add(Reading::read(0, &[1, 12, 255, 255]).unwrap());
        sky.add(Reading::read(4, &[1, 5, 0, 0, 0]).unwrap());
        let mut record = sky.sight(48).unwrap();
        let mut d = Desk::open(&record).unwrap();
        let first = record.write();
        assert_eq!(d.handle(Move::Compare, &mut record), Denied);
        assert_eq!(d.handle(Move::Select(54), &mut record), Denied);
        assert_eq!(d.handle(Move::Shift(usize::MAX), &mut record), Denied);
        for pos in [9, 3, 12, 6] {
            assert_eq!(d.handle(Move::Shift(pos), &mut record), Tick);
        }
        assert_eq!(d.handle(Move::Shift(0), &mut record), Denied);
        assert_eq!(d.handle(Move::Save, &mut record), Denied);
        assert_eq!(d.handle(Move::Compare, &mut record), Still);
        assert_eq!(d.handle(Move::Shift(3), &mut record), Denied);
        assert_eq!(d.handle(Move::Select(255), &mut record), Denied);
        let wrong = d
            .image
            .as_ref()
            .unwrap()
            .choices()
            .find(|&k| k != 54)
            .unwrap();
        assert_eq!(d.handle(Move::Select(wrong), &mut record), Tick);
        assert_eq!(d.handle(Move::Save, &mut record), Denied);
        assert_eq!(record.write(), first);
        assert_eq!(d.handle(Move::Select(54), &mut record), Tick);
        assert_eq!(d.handle(Move::Save, &mut record), Certified);
        let checked = record.write();
        assert!(d.saved());
        assert_eq!(d.handle(Move::Notes, &mut record), Still);
        assert_eq!(d.handle(Move::Back, &mut record), Still);
        assert!(d.saved());
        assert_eq!(d.handle(Move::Back, &mut record), Still);
        assert_eq!(d.handle(Move::Clear, &mut record), Tick);
        assert!(!d.saved());
        assert_eq!(d.handle(Move::Back, &mut record), Exit);
        assert_eq!(record.write(), checked);
        let mut reopened = Desk::open(&Sighting::read(&checked).unwrap()).unwrap();
        assert!(reopened.saved());
        assert_eq!(reopened.taps, 0x1248);
        assert_eq!(reopened.selected, Some(54));
        assert_eq!(reopened.handle(Move::Save, &mut record), Exit);
        assert_eq!(record.write(), checked);
    }
}
